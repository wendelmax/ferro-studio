import type { EditorState, Extension } from "@codemirror/state";
import type { SourceLanguage } from "../files/document-language.ts";
import type { ExerciseDocument } from "../learning/exercises.ts";
import type { ContextMenuEntry } from "../shell/context-menu.ts";
import type { Tab } from "./tab.ts";
import { createTabCloser } from "./tab-closer.ts";
import { createTabCollection } from "./tab-collection.ts";
import {
  type CloseScope,
  moveTab as reorderTab,
  tabsToClose,
  withPinnedFirst,
} from "./tab-order.ts";
import { createTabFactory, FERRO_TEMPLATE, isTabDirty, tabName } from "./tabs.ts";
import { createTabsView } from "./tabs-view.ts";

export interface TabsShellDependencies {
  homeId: number;
  setHomeVisible?: (visible: boolean) => void;
  helpId: number;
  document: Pick<Document, "createElement"> & { title: string };
  container: HTMLElement;
  icon: (file: string) => HTMLElement;
  extensions: (language: SourceLanguage) => Extension[];
  activate: (id: number) => void;
  helpOpen: () => boolean;
  setHelpOpen: (open: boolean) => void;
  currentDocumentText: () => string;
  editorState: () => EditorState;
  setCursorText: (text: string) => void;
  confirmDiscard: (tab: Tab) => Promise<boolean>;
  /** Menu de contexto das abas; sem ele, o botão direito não faz nada. */
  showMenu?: (entries: ContextMenuEntry[], x: number, y: number) => void;
  copyText?: (text: string) => Promise<void>;
  /** Mostra o arquivo da aba no Explorador. */
  reveal?: (tab: Tab) => void;
  setStatus?: (message: string, kind?: "error" | "ok") => void;
  /** Aba mostrada no editor ao lado (Ctrl+\), para marcá-la na faixa. */
  splitTabId?: () => number | null;
  /** "Abrir ao lado" do menu da aba. */
  openToSide?: (tab: Tab) => void;
  /** Depois de redesenhar a faixa (fechar, reordenar, recarregar…). */
  afterRender?: () => void;
}

/** Composes tab state, lifecycle, rendering, and cursor presentation for the IDE shell. */
export function createTabsShell(dependencies: TabsShellDependencies) {
  const tabCollection = createTabCollection(dependencies.homeId);
  const activeTab = () => tabCollection.activeTab();
  let homeOpen = true;
  const isDirty = (tab: Tab) =>
    isTabDirty(tab, tabCollection.activeId(), dependencies.currentDocumentText());
  const tabFactory = createTabFactory({
    extensions: dependencies.extensions,
    addTab: (tab) => tabCollection.add(tab),
    activate: dependencies.activate,
  });

  function newTab(
    text = FERRO_TEMPLATE,
    path: string | null = null,
    exampleName?: string,
    examplePath?: string,
    exercise?: ExerciseDocument,
    explicitLanguage?: SourceLanguage,
    workspaceFile?: import("./tab.ts").WorkspaceFileRef,
  ): Tab {
    return tabFactory.create({
      text,
      path,
      exampleName,
      examplePath,
      exercise,
      explicitLanguage,
      workspaceFile,
    });
  }

  let tabsView: ReturnType<typeof createTabsView>;
  function renderTabs() {
    // Editar uma aba de visualização a mantém aberta.
    for (const tab of tabCollection.tabs()) if (tab.preview && isDirty(tab)) tab.preview = false;
    tabsView.render();
    dependencies.afterRender?.();
  }

  const tabCloser = createTabCloser({
    tabs: tabCollection.tabs,
    activeId: tabCollection.activeId,
    homeId: dependencies.homeId,
    helpId: dependencies.helpId,
    setHelpOpen: dependencies.setHelpOpen,
    isDirty,
    tabName,
    confirmDiscard: dependencies.confirmDiscard,
    removeTab: tabCollection.removeAt,
    activate: dependencies.activate,
    renderTabs,
  });
  function closeTab(id: number): Promise<boolean> {
    return tabCloser.close(id);
  }

  function closeHome() {
    homeOpen = false;
    dependencies.setHomeVisible?.(false);
    renderTabs();
    const tabs = tabCollection.tabs();
    if (tabCollection.activeId() === dependencies.homeId && tabs.length)
      dependencies.activate(tabs[tabs.length - 1].id);
  }

  function openHome() {
    homeOpen = true;
    dependencies.setHomeVisible?.(true);
    dependencies.activate(dependencies.homeId);
  }

  function moveTab(id: number, targetId: number, after: boolean) {
    tabCollection.replace(reorderTab(tabCollection.tabs(), id, targetId, after));
    renderTabs();
  }

  function togglePin(id: number) {
    const tab = tabCollection.tabs().find((candidate) => candidate.id === id);
    if (!tab) return;
    tab.pinned = !tab.pinned;
    if (tab.pinned) tab.preview = false;
    // Ao desafixar, a aba vai para o começo das não fixadas.
    const others = tabCollection.tabs().filter((candidate) => candidate !== tab);
    tabCollection.replace(withPinnedFirst(tab.pinned ? [...others, tab] : [tab, ...others]));
    renderTabs();
  }

  function keepTab(id: number) {
    const tab = tabCollection.tabs().find((candidate) => candidate.id === id);
    if (!tab?.preview) return;
    tab.preview = false;
    renderTabs();
  }

  async function closeScope(id: number, scope: CloseScope) {
    for (const target of tabsToClose(tabCollection.tabs(), id, scope, isDirty)) {
      if (!(await closeTab(target))) return;
    }
  }

  async function copy(text: string, what: string) {
    try {
      await dependencies.copyText?.(text);
      dependencies.setStatus?.(`${what} copiado.`, "ok");
    } catch (error) {
      dependencies.setStatus?.(String(error), "error");
    }
  }

  function menuFor(tab: Tab): ContextMenuEntry[] {
    const tabs = tabCollection.tabs();
    const index = tabs.indexOf(tab);
    const closable = (scope: CloseScope) => tabsToClose(tabs, tab.id, scope, isDirty).length > 0;
    return [
      { label: "Fechar", shortcut: "Ctrl+Q", action: () => closeTab(tab.id) },
      {
        label: "Fechar outras",
        disabled: !closable("others"),
        action: () => closeScope(tab.id, "others"),
      },
      {
        label: "Fechar à direita",
        disabled: index < 0 || !closable("right"),
        action: () => closeScope(tab.id, "right"),
      },
      {
        label: "Fechar salvas",
        disabled: !closable("saved"),
        action: () => closeScope(tab.id, "saved"),
      },
      {
        label: "Fechar todas",
        disabled: !closable("all"),
        action: () => closeScope(tab.id, "all"),
      },
      "separator",
      { label: tab.pinned ? "Desafixar" : "Fixar", action: () => togglePin(tab.id) },
      ...(dependencies.openToSide
        ? [
            {
              label: "Abrir ao lado",
              shortcut: "Ctrl+\\",
              disabled: tabs.length < 2,
              action: () => dependencies.openToSide?.(tab),
            },
          ]
        : []),
      ...(tab.preview ? [{ label: "Manter aberta", action: () => keepTab(tab.id) }] : []),
      "separator",
      {
        label: "Copiar caminho",
        disabled: !tab.path || !dependencies.copyText,
        action: () => copy(tab.path ?? "", "Caminho"),
      },
      {
        label: "Copiar caminho relativo",
        disabled: !tab.workspacePath || !dependencies.copyText,
        action: () => copy(tab.workspacePath ?? "", "Caminho relativo"),
      },
      {
        label: "Revelar no Explorador",
        disabled: !tab.workspacePath || !dependencies.reveal,
        action: () => dependencies.reveal?.(tab),
      },
    ];
  }

  tabsView = createTabsView({
    container: dependencies.container,
    document: dependencies.document,
    tabs: tabCollection.tabs,
    activeId: tabCollection.activeId,
    homeId: dependencies.homeId,
    helpId: dependencies.helpId,
    helpOpen: dependencies.helpOpen,
    homeOpen: () => homeOpen,
    closeHome,
    splitTabId: dependencies.splitTabId,
    tabName,
    isDirty,
    icon: dependencies.icon,
    activate: dependencies.activate,
    newTab: () => {
      newTab();
    },
    closeTab,
    moveTab,
    togglePin,
    keepTab,
    tabMenu: dependencies.showMenu
      ? (tab, x, y) => dependencies.showMenu?.(menuFor(tab), x, y)
      : undefined,
  });

  function renderCursor() {
    if (!activeTab()) return;
    const state = dependencies.editorState();
    const head = state.selection.main.head;
    const line = state.doc.lineAt(head);
    dependencies.setCursorText(`Linha ${line.number}, coluna ${head - line.from + 1}`);
  }

  return {
    tabCollection,
    activeTab,
    isDirty,
    newTab,
    closeTab,
    openHome,
    closeHome,
    homeOpen: () => homeOpen,
    renderTabs,
    renderCursor,
    menuFor,
    togglePin,
    moveTab,
  };
}
