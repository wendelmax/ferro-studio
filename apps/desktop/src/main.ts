import type { Completion, CompletionContext, CompletionResult } from "@codemirror/autocomplete";
import { redo, undo } from "@codemirror/commands";
import { createContextualGuidance } from "./help/contextual-guidance.ts";
import { mountTips } from "./help/tips.ts";
// IDE: abas de arquivos, editor CodeMirror, console e execução.
//
// Atalhos seguem convenções de IDEs educacionais:
// Shift+F6 executa, Shift+F7 interrompe, Ctrl+Q fecha a aba,
// Alt+←/→ troca de aba, Shift+Esc expande o editor.

import "./style.css";
import { forceLinting, setDiagnostics } from "@codemirror/lint";
import { openSearchPanel } from "@codemirror/search";
import { EditorState } from "@codemirror/state";
import { EditorView, lineNumbers } from "@codemirror/view";
import { ask, open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import license from "../../../LICENSE?raw";
import { version } from "../package.json";
import * as api from "./api/index.ts";
import { createPaletteContext } from "./commands/command-palette.ts";
import { mountIdeCommandShell } from "./commands/ide-command-shell.ts";
import { cycleIdeTab } from "./commands/keyboard-dispatch.ts";
import { mountAnimationPreview } from "./designer/animation-preview.ts";
import { setScreenDeclarationsInEditor } from "./designer/codebehind-declarations.ts";
import { mountDesignerShell, textChange } from "./designer/designer-shell.ts";
import { workspaceRelativeImagePath } from "./designer/image-resource.ts";
import { mountCanvasInteractions } from "./designer/interactions.ts";
import { createLiveRun, createLiveView } from "./designer/live-run.ts";
import { createScreenEventNavigator } from "./designer/screen-event-navigation.ts";
import { createScreenExecution } from "./designer/screen-execution.ts";
import {
  formatSource,
  inspectMarkupFile,
  inspectSource,
  isScreenFile,
  projectFolderOf,
  type ScreenFilesHost,
  screenCodeFor,
  screenDesignFor,
  screenFileSource,
} from "./designer/screen-files.ts";
import { mountSidePanel } from "./designer/side-panel.ts";
import { renderToolbox } from "./designer/toolbox.ts";
import { $, requiredElement } from "./dom.ts";
import { createEditorActionsShell } from "./editor/actions-shell.ts";
import { createAutoSave } from "./editor/auto-save.ts";
import {
  breakpoints,
  conditionalBreakpoints,
  debugLine,
  inlineDebugValues,
  runtimeError,
  setDebugLine,
  temporaryBreakpoints,
} from "./editor/decorations.ts";
import { createEditorShell } from "./editor/editor-shell.ts";
import { completeMarkup, markup } from "./editor/markup-language.ts";
import {
  type EditorPreferences,
  editorPreferenceExtensions,
  loadEditorPreferences,
  saveEditorPreferences,
} from "./editor/preferences.ts";
import { applyTextQuickFix, quickFixContextIsCurrent, runQuickFix, setQuickFixHandler } from "./editor/quick-fix.ts";
import { createSplitEditor } from "./editor/split-editor.ts";
import { applyPageTheme, editorColors, editorTheme, onSystemThemeChange, themeChoice } from "./editor/theme.ts";
import { createUtilityInsertions } from "./editor/utility-insertions.ts";
import { detectSourceLanguage, ensureSourceExtension, type SourceLanguage } from "./files/document-language.ts";
import { applyWorkspacePermissionFix, reloadManifestDocument } from "./files/file-edits.ts";
import { fileKind } from "./files/file-formats.ts";
import { mountSystemFilesShell } from "./files/system-files-shell.ts";
import { createWorkspaceFilesShell } from "./files/workspace-files-shell.ts";
import { resolveHelpTopicForEditor } from "./help/help-navigation.ts";
import { icon, mountIcons } from "./icons.ts";
import { jumpToDiagnostic, renderDiagnostics } from "./language/diagnostics.ts";
import {
  FERRO_MODULES,
  FERRO_SNIPPETS,
  ferroRust,
  screenComponentCompletions,
  screenPropertyCompletions,
} from "./language/ferro-language.ts";
import { editorSearchKeys, findDialog } from "./language/find.ts";
import { ferroFolding } from "./language/folding.ts";
import { mountOutline } from "./language/outline.ts";
import { createPanelNavigation } from "./layout/panel-navigation.ts";
import { type PanelName, panelContentId, panelNameForKey } from "./layout/panel-tabs.ts";
import { mountPaneLayout } from "./layout/panes.ts";
import { mountExamples } from "./learning/examples.ts";
import { notifyExerciseProgressChanged } from "./learning/exercise-progress.ts";
import { createExerciseWorkbenchShell } from "./learning/exercise-workbench.ts";
import { type ExerciseDocument, readExercise } from "./learning/exercises.ts";
import { type LearningMode, learningModeFor } from "./learning/learning-mode.ts";
import { mountLearningModeShell } from "./learning/mode-shell.ts";
import { browserLearningBackend, configureLearningStore, createLearningStore } from "./learning/progress-store.ts";
import { mountLessonBar, mountStartPage } from "./learning/start-page.ts";
import { createBuildActions } from "./run/build-action.ts";
import { mountBuildDialogs } from "./run/build-dialogs.ts";
import { appendConsole, appendProcessOutput, clearConsole, consoleText } from "./run/console.ts";
import { isExecutionBusy } from "./run/execution-state.ts";
import { createGameWebExportAction } from "./run/game-web-export.ts";
import { createRunShell } from "./run/run-shell.ts";
import { canRunAsRust } from "./run/runtime-capabilities.ts";
import { mountActivityBar } from "./shell/activity-bar.ts";
import { installDesktopContextMenuPolicy, showContextMenu } from "./shell/context-menu.ts";
import { mountProjectDialogs } from "./shell/project-dialogs.ts";
import { mountSettingsShell } from "./shell/settings-shell.ts";
import { setStatus } from "./shell/status.ts";
import { mountStatusBar } from "./shell/status-bar.ts";
import { createToolchainState } from "./shell/toolchain-state.ts";
import { mountToolchainStatusShell } from "./shell/toolchain-status-shell.ts";
import { mountWindowControls } from "./shell/window.ts";
import type { WorkspaceExerciseRef } from "./state/exercise-tab.ts";
import { createLanguageControlsView } from "./state/language-controls-view.ts";
import type { Tab } from "./state/tab.ts";
import { createTabActivationShell } from "./state/tab-activation-shell.ts";
import { FERRO_TEMPLATE, tabName } from "./state/tabs.ts";
import { createTabsShell } from "./state/tabs-shell.ts";
import { GAME_CARGO_RUN_HINT } from "./workspace/explorer.ts";

// === Fase 1: Estado compartilhado, editor e abas ===

let tabsShell: ReturnType<typeof createTabsShell>;
let autoSave: ReturnType<typeof createAutoSave> | undefined;
const toolchainState = createToolchainState();

function activeTab() {
  return tabsShell.activeTab();
}
function isDirty(tab: Tab) {
  return tabsShell.isDirty(tab);
}
function newTab(...args: Parameters<typeof tabsShell.newTab>) {
  return tabsShell.newTab(...args);
}
function closeTab(id: number) {
  return tabsShell.closeTab(id);
}
let renderStatusBar: () => void = () => {};
/** Modo visual das telas `.design` (ADR 0018); montado depois do Explorador. */
let designer: ReturnType<typeof mountDesignerShell> | null = null;
/** Os dois arquivos de cada tela, para analisar um com o outro. */
const screenFiles: ScreenFilesHost = {
  tabs: () => tabCollection.tabs(),
  tabSource: (tab) => (tab === activeTab() ? view.state.doc.toString() : tab.state.doc.toString()),
  hasFile: (workspaceId, path) => workspaceExplorer.hasFile(workspaceId, path),
  filesIn: (workspaceId, folder) => workspaceExplorer.filesIn(workspaceId, folder),
  readFile: async (workspaceId, path) => (await api.readWorkspaceFile(workspaceId, path)).source,
};
const screenEventNavigator = createScreenEventNavigator({
  resolveName: api.screenEventHandlerAt,
  references: api.screenEventReferences,
  openDesign: (workspaceId, path) => workspaceExplorer.openFile(workspaceId, path),
  select: (path, source, range) => designer?.selectElement(path, source, range) ?? Promise.resolve(false),
  choose: async (references) => {
    const labels = references.map(
      (reference, index) => `${index + 1}. ${reference.event} — elemento ${reference.path.join(".") || "raiz"}`,
    );
    const answer = window.prompt(
      `Este handler está ligado a vários eventos. Escolha a referência:\n${labels.join("\n")}`,
      "1",
    );
    const index = Number(answer) - 1;
    return Number.isInteger(index) && index >= 0 ? (references[index] ?? null) : null;
  },
});
let screenComponentCompletionCache:
  | { workspaceId: string; path: string; source: string; windowType: string; memberPath: string; options: Completion[] }
  | undefined;
let screenDesignDataCache: { workspaceId: string; path: string; source: string; tree: api.DesignNode } | undefined;
let designerSchemaCache: Promise<api.DesignSchema> | undefined;
function loadDesignerSchema(): Promise<api.DesignSchema> {
  designerSchemaCache ??= api.designSchema().catch((error) => {
    designerSchemaCache = undefined;
    throw error;
  });
  return designerSchemaCache;
}
async function screenDesignData(
  tab: Tab | undefined,
): Promise<{ workspaceId: string; path: string; source: string; tree: api.DesignNode } | null> {
  const path = screenDesignFor(screenFiles, tab);
  if (!tab?.workspaceId || !path) return null;
  const source = await screenFileSource(screenFiles, tab.workspaceId, path);
  if (source === null) return null;
  const cached = screenDesignDataCache;
  if (cached?.workspaceId === tab.workspaceId && cached.path === path && cached.source === source) return cached;
  let tree: api.DesignNode | null;
  try {
    tree = await api.designTree(source);
  } catch {
    return null;
  }
  if (!tree) return null;
  screenDesignDataCache = { workspaceId: tab.workspaceId, path, source, tree };
  return screenDesignDataCache;
}
async function activeScreenComponentCompletions(
  windowType: string,
  memberPath: readonly string[],
): Promise<readonly Completion[]> {
  const tab = activeTab();
  const data = await screenDesignData(tab);
  if (!data || !tab?.workspaceId) return [];
  const memberKey = memberPath.join(".");
  const cached = screenComponentCompletionCache;
  if (
    cached?.workspaceId === tab.workspaceId &&
    cached.path === data.path &&
    cached.source === data.source &&
    cached.windowType === windowType &&
    cached.memberPath === memberKey
  ) {
    return cached.options;
  }
  let options: Completion[];
  if (memberPath.length === 0) {
    options = screenComponentCompletions(data.tree, windowType);
  } else {
    try {
      const schema = await loadDesignerSchema();
      options = screenPropertyCompletions(data.tree, schema, windowType, memberPath);
    } catch {
      return [];
    }
  }
  if (options.length === 0) return [];
  screenComponentCompletionCache = {
    workspaceId: tab.workspaceId,
    path: data.path,
    source: data.source,
    windowType,
    memberPath: memberKey,
    options,
  };
  return options;
}
async function activeMarkupCompletions(context: CompletionContext): Promise<CompletionResult | null> {
  const tab = activeTab();
  if (!tab || fileKind(tab.workspacePath ?? tab.path ?? "") !== "design") return null;
  try {
    const schema = await loadDesignerSchema();
    if (activeTab()?.id !== tab.id) return null;
    return completeMarkup(context, schema);
  } catch {
    return null;
  }
}
async function syncCodeBehindDeclarations(tab: Tab | undefined): Promise<void> {
  if (tab?.language !== "ferro-rust") {
    setScreenDeclarationsInEditor(view, "", []);
    return;
  }
  const data = await screenDesignData(tab);
  if (activeTab()?.id !== tab.id) return;
  if (!data) {
    setScreenDeclarationsInEditor(view, "", []);
    return;
  }
  const windowType = data.tree.attributes.find((attribute) => attribute.name === "Nome")?.value ?? "Janela";
  const components = screenComponentCompletions(data.tree, windowType).map(({ label, detail }) => ({ label, detail }));
  setScreenDeclarationsInEditor(view, windowType, components);
}
function renderTabs() {
  tabsShell.renderTabs();
  renderStatusBar();
}
function renderCursor() {
  tabsShell.renderCursor();
  renderStatusBar();
}

// ---------------------------------------------------------------------------
// Editor
// ---------------------------------------------------------------------------

let editorPreferences: EditorPreferences = loadEditorPreferences(localStorage);

const {
  theme,
  preferences,
  sourceLanguage,
  ferroTools,
  centerSource,
  breakpointGutter,
  ferroLinter,
  markupLinter,
  view,
  openHelp,
  learningPanel,
  extensions,
  applyTheme,
} = createEditorShell({
  parent: $("editor"),
  setup: {
    storage: () => localStorage,
    hasActiveTab: () => activeTab() !== undefined,
    centerSelection,
    setCenterPressed: (pressed) => $("editor-center").setAttribute("aria-pressed", String(pressed)),
    syncBreakpoints: (state) => syncBreakpoints(state),
    bugIcon: () => icon("bug"),
    activeTab,
    inspectFerroRust: async (source, tab) =>
      (await workspaceExplorer.inspectPrograma(tab, source)) ?? inspectSource(screenFiles, api, source, tab),
    inspectMarkup: async (source, _path, tab) =>
      (await workspaceExplorer.inspectPrograma(tab, source)) ?? inspectMarkupFile(screenFiles, api, source, tab),
    renderMessages,
    showOutline: (symbols) => outline.show(symbols),
    updateLibraryButtons,
  },
  activeTab,
  learningMode: () => learningMode,
  help: {
    openExample: (source, file) => newTab(source, null, file),
    runExample: (source, file) => {
      newTab(source, null, file);
      void runProgram(false, false);
    },
    isActive: () => tabCollection.activeId() === helpId,
  },
  learningPanel: {
    openFerroExercise: async (exerciseId) => {
      await exerciseWorkbench?.openFerroById(exerciseId);
    },
    openFerroExample: (fileName) => openCatalogExample(fileName),
    openTrail: () => startPage.show("learn"),
  },
  update: {
    renderMessages,
    renderExerciseTests,
    renderTabs,
    learningPanelVisible: () => !$<HTMLElement>("learning-panel").hidden,
    renderLearningPanel: () => learningPanel.render(),
    renderCursor,
    centerSelection,
    designerChanged: (docChanged, selectionSet) => designer?.editorChanged(docChanged, selectionSet),
    documentChanged: (tab) => {
      if (tab.path || (tab.workspaceId && tab.workspacePath)) autoSave?.schedule(tab.id);
    },
  },
  navigation: { goToDeclarationAt },
  extensions: {
    editorPreferences: () => editorPreferenceExtensions(editorPreferences),
    ferroExtensions: () => [
      ferroFolding,
      ferroLinter,
      runtimeError,
      breakpoints,
      conditionalBreakpoints,
      temporaryBreakpoints,
      breakpointGutter,
      debugLine,
      inlineDebugValues,
    ],
    markupExtensions: () => [markupLinter],
    ferroRustLanguage: () => ferroRust(activeProgramaNamespaces, activeScreenComponentCompletions),
    markupLanguage: () => markup(activeMarkupCompletions),
    findDialog,
    editorSearchKeys,
  },
  theme: { applyPageTheme, onSystemThemeChange },
});

/** Linguagem CodeMirror de cada tipo de documento. */
function languageSupportFor(language: SourceLanguage) {
  if (language === "markup") return markup(activeMarkupCompletions);
  return ferroRust(activeProgramaNamespaces, activeScreenComponentCompletions);
}

function activeProgramaNamespaces() {
  return workspaceExplorer.namespacesForTab(activeTab());
}

/** Linter e ferramentas de cada tipo de documento; marcação não tem depuração. */
function languageToolsFor(language: SourceLanguage) {
  if (language === "rust") return [];
  if (language === "markup") return [markupLinter];
  return [
    ferroFolding,
    ferroLinter,
    runtimeError,
    breakpoints,
    conditionalBreakpoints,
    temporaryBreakpoints,
    breakpointGutter,
    debugLine,
    inlineDebugValues,
  ];
}

// ---------------------------------------------------------------------------
// Abas
// ---------------------------------------------------------------------------

// Progresso de aprendizado em `aprendizado.json` (pasta de configuração da IDE);
// fora do app, no localStorage. Lido antes de tudo para a trilha continuar de onde parou.
const learningLocalStorage = (() => {
  try {
    return globalThis.localStorage;
  } catch {
    return null;
  }
})();
const learningStore = createLearningStore(
  "__TAURI_INTERNALS__" in window
    ? { load: api.loadLearningProgress, save: api.saveLearningProgress }
    : browserLearningBackend(learningLocalStorage),
  learningLocalStorage,
);
configureLearningStore(learningStore);
void learningStore.hydrate().then(notifyExerciseProgressChanged);

const homeId = 0;
const helpId = -1;
let helpOpen = false;
// Visão do painel Aprender conforme o arquivo aberto.
let learningMode: LearningMode = learningModeFor(undefined);
let exerciseWorkbench: ReturnType<typeof createExerciseWorkbenchShell> | null = null;
let splitEditor: ReturnType<typeof createSplitEditor> | null = null;
let lessonBar: ReturnType<typeof mountLessonBar> | null = null;
/** Sai da janela de início (só a página inicial à vista) para a IDE completa. */
function leaveStartWindow() {
  if (!document.body.classList.contains("start-window")) return;
  document.body.classList.remove("start-window");
  splitEditor?.refresh();
}
function activate(id: number) {
  if (id > 0) lastCodeTabId = id;
  if (id !== homeId) leaveStartWindow();
  splitEditor?.beforeActivate(id);
  try {
    return tabActivator.activate(id);
  } finally {
    splitEditor?.refresh();
    lessonBar?.render();
    if (id !== homeId) activityBarControls?.release(["home"]);
    designer?.sync();
    void syncCodeBehindDeclarations(activeTab());
    // O irmão da tela pode ter mudado desde a última análise desta aba.
    if (isScreenFile(screenFiles, activeTab())) forceLinting(view);
  }
}

const protectManifest = EditorState.transactionFilter.of((transaction) => {
  const tab = activeTab();
  return transaction.docChanged && tab && (fileIO.fileEdits.isLocked(tab) || workspaceExplorer.isClosingRootTab(tab))
    ? []
    : transaction;
});
const tabExtensions = (language: SourceLanguage) => [...extensions(language), protectManifest];

function reloadOpenManifest(tab: Tab, source: string) {
  const active = activeTab() === tab;
  reloadManifestDocument(tab, source, (active ? view.state : tab.state).selection.main.head, tabExtensions);
  if (active) {
    view.setState(tab.state);
    forceLinting(view);
  }
}

tabsShell = createTabsShell({
  homeId,
  helpId,
  setHomeVisible: (visible) => {
    $("home").hidden = !visible;
  },
  document,
  container: $("tabs"),
  icon,
  extensions: tabExtensions,
  activate,
  helpOpen: () => helpOpen,
  setHelpOpen: (open) => {
    helpOpen = open;
  },
  currentDocumentText: () => view.state.doc.toString(),
  editorState: () => view.state,
  setCursorText: (text) => {
    $("cursor").textContent = text;
  },
  confirmDiscard: (tab) =>
    ask(`"${tabName(tab)}" tem alterações não salvas. Fechar mesmo assim?`, {
      title: "Fechar aba",
      kind: "warning",
      okLabel: "Fechar sem salvar",
      cancelLabel: "Cancelar",
    }),
  showMenu: (entries, x, y) => showContextMenu(entries, x, y, "Ações da aba"),
  copyText: (text) => navigator.clipboard.writeText(text),
  reveal: (tab) => workspaceExplorer.reveal(tab.workspaceId, tab.workspacePath ?? ""),
  setStatus: (message, kind) => setStatus(message, kind),
  splitTabId: () => splitEditor?.secondaryId() ?? null,
  openToSide: (tab) => splitEditor?.openToSide(tab.id),
  afterRender: () => splitEditor?.refresh(),
});
splitEditor = createSplitEditor({
  area: requiredElement<HTMLElement>(document, ".editor-area"),
  tabs: () => tabsShell.tabCollection.tabs(),
  activeId: () => tabsShell.tabCollection.activeId(),
  activate,
  extensions: (tab) => [
    lineNumbers(),
    languageSupportFor(tab.language),
    editorColors,
    editorTheme(),
    editorPreferenceExtensions(editorPreferences),
  ],
  isLocked: (tab) => fileIO.fileEdits.isLocked(tab) || workspaceExplorer.isClosingRootTab(tab),
  documentChanged: (tab) => {
    if (tab.path || (tab.workspaceId && tab.workspacePath)) autoSave?.schedule(tab.id);
    designer?.codeChanged(tab);
  },
  tabName,
  changed: () => tabsShell.renderTabs(),
  setStatus,
});
const { tabCollection } = tabsShell;

const languageControlsView = createLanguageControlsView({
  button: (id) => $<HTMLButtonElement>(id),
  argumentsInput: () => $<HTMLInputElement>("args"),
  formatButton: () => $<HTMLButtonElement>("editor-format"),
  libraryButtons: () => utilityInsertions.libraryButtons(),
  state: () => ({
    rustcAvailable: toolchainState.rustcAvailable(),
    cargoAvailable: toolchainState.cargoAvailable(),
    runId: runState.runId,
    paused: runState.paused,
    busy: isExecutionBusy(runState),
  }),
  isScreen: (tab) =>
    isScreenFile(screenFiles, tab) || (workspaceExplorer.handlesPrograma(tab) && !editorProgramaVm(tab)),
});

function syncLanguageControls(tab: Tab) {
  languageControlsView.sync(tab);
  exerciseWorkbench?.renderTests();
  if (workspaceExplorer.handlesPrograma(tab)) {
    $<HTMLButtonElement>("btn-run").title = "Executar programa Ferro (Shift+F6)";
    if (!editorProgramaVm(tab)) {
      $<HTMLButtonElement>("btn-export").disabled = true;
      $<HTMLButtonElement>("btn-export").title =
        "Compilação de programas com vários projetos ainda não está disponível.";
      $<HTMLButtonElement>("btn-export-menu").disabled = true;
    }
  }
  workspaceExplorer.renderProgramaControls();
}

// ---------------------------------------------------------------------------
// Arquivos
// ---------------------------------------------------------------------------

const contextualGuidance = createContextualGuidance();
let debugSessionActive = false;
function renderDebugEmptyGuidance(sessionActive = debugSessionActive) {
  debugSessionActive = sessionActive;
  const guidance = $<HTMLElement>("debug-empty-guidance");
  const copy = $("debug-empty-guidance-copy");
  const level = contextualGuidance.level();
  const empty = $<HTMLOListElement>("debug-stack").childElementCount === 0;
  guidance.hidden = level === "off" || sessionActive || !empty;
  copy.textContent =
    level === "complete"
      ? "Clique na margem esquerda do editor para marcar um ponto de parada e use Depurar. Quando pausar, a pilha de chamadas e as variáveis aparecem aqui."
      : "Marque um ponto de parada na margem do editor e inicie Depurar.";
}
const workspaceFilesShell = createWorkspaceFilesShell({
  state: {
    tabs: tabCollection.tabs,
    replaceTabs: (next) => tabCollection.replace(next),
    activeTab,
    activate,
    newWorkspaceTab: () => {
      newTab();
    },
    newFileTab: (text, path) => {
      newTab(text, path);
    },
    isDirty,
  },
  workspace: {
    activeId: tabCollection.activeId,
    homeId,
    flushAutoSave: (tabId) => autoSave?.flush(tabId) ?? Promise.resolve(true),
    cancelAutoSave: (tabId) => autoSave?.cancel(tabId),
    scheduleAutoSave: (tabId) => autoSave?.schedule(tabId),
    reloadTab: (tab, text) => {
      tab.saved = text;
      if (activeTab() === tab) view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
      else tab.state = EditorState.create({ doc: text, extensions: tabExtensions(tab.language) });
    },
    reloadManifestTab: reloadOpenManifest,
    exportProgramaWeb: () => exportGameWeb(),
    showMenu: showContextMenu,
    programaChanged: () => {
      const tab = activeTab();
      if (tab) syncLanguageControls(tab);
      forceLinting(view);
    },
    openWorkspaceSource: (source, path, workspaceFile) =>
      newTab(source, path, undefined, undefined, undefined, undefined, workspaceFile),
    openExercise,
    renderTabs,
    setExplorerVisible: (visible) => setWorkspaceExplorerVisible(visible),
    cargoProjectDetected: (tab, checked) => {
      if (activeTab() !== tab) return;
      syncLanguageControls(tab);
      if (checked) forceLinting(view);
    },
    screenOpened: () => designer?.screenOpened(),
    contextualGuidance,
  },
  files: {
    readFile: api.readFile,
    openDialog,
    saveDialog,
    writeFile: api.writeFile,
    writeWorkspaceFile: api.writeWorkspaceFile,
    currentText: () => view.state.doc.toString(),
    detectSourceLanguage,
    ensureSourceExtension,
    renderTabs,
    setStatus,
    afterSave: (tab, _previousLanguage, languageChanged) => {
      if (languageChanged) tab.diagnosticsAnalysis = undefined;
      if (tab.id === tabCollection.activeId()) {
        view.dispatch({
          effects: [
            sourceLanguage.reconfigure(languageSupportFor(tab.language)),
            ferroTools.reconfigure(languageToolsFor(tab.language)),
          ],
        });
        syncLanguageControls(tab);
        renderStatusBar();
      }
      if (tab.language === "rust") {
        if (tab.id === tabCollection.activeId()) view.dispatch(setDiagnostics(view.state, []));
        tab.diagnostics = [];
        tab.symbols = [];
        renderMessages();
        outline.show([]);
        updateLibraryButtons([]);
      }
    },
  },
  recentView: {
    recent: $("recent"),
    empty: $("recent-empty"),
    list: $("recent-files"),
    document,
    icon,
  },
});
const { fileIO, recentWorkspaces, recentWorkspacesView, workspaceExplorer } = workspaceFilesShell;
autoSave = createAutoSave({ saveTab: (tabId) => fileIO.saveTab(tabId), delayMs: 1000 });

/** Executar no canvas do designer (#558): a tela roda ao vivo dentro do desenho. */
const liveRun = createLiveRun({
  api: {
    start: api.startLiveScreen,
    dispatch: api.dispatchLiveScreen,
    open: api.openLiveScreen,
    close: api.closeLiveScreen,
    stop: api.stopLiveScreens,
  },
  sources: async () => {
    const tab = activeTab();
    if (!tab?.workspaceId || !tab.workspacePath) return null;
    const code = screenCodeFor(screenFiles, tab);
    const codeSource = code ? await screenFileSource(screenFiles, tab.workspaceId, code) : null;
    return {
      design: view.state.doc.toString(),
      code: codeSource ?? "",
      workspaceId: tab.workspaceId,
      designPath: tab.workspacePath,
      name: tab.workspacePath.split("/").pop() ?? tab.workspacePath,
    };
  },
  screenSources: async (name) => {
    const tab = activeTab();
    if (!tab?.workspaceId || !tab.workspacePath) return null;
    const folder = projectFolderOf(tab.workspacePath);
    const prefix = folder ? `${folder}/` : "";
    const design = [`${prefix}${name}.design`, `${prefix}${name}.tela/${name}.design`].find((path) =>
      screenFiles.hasFile(tab.workspaceId, path),
    );
    if (!design) return null;
    const designSource = await screenFileSource(screenFiles, tab.workspaceId, design);
    if (designSource === null) return null;
    const code = screenCodeFor(screenFiles, { ...tab, workspacePath: design });
    const codeSource = code ? await screenFileSource(screenFiles, tab.workspaceId, code) : null;
    return { design: designSource, code: codeSource ?? "" };
  },
  view: createLiveView({
    stage: $("design-live-stage"),
    error: $("design-live-error"),
    state: $("design-live-state"),
    sizes: () => designer?.canvasResources().sizes ?? {},
    images: () => designer?.canvasResources().images ?? new Map(),
    previewSize: () => designer?.canvasResources().previewSize,
  }),
  clock: {
    setInterval: (callback, ms) => window.setInterval(callback, ms),
    clearInterval: (handle) => window.clearInterval(handle as number),
  },
  setTimeout: (callback, delay) => window.setTimeout(callback, delay),
  clearTimeout: (handle) => window.clearTimeout(handle as number),
  output: (text, error) => appendConsole(text, error ? "error" : undefined),
  setStatus,
});
let runSceneGame: ((tab: Tab, restart: boolean) => void) | null = null;
mountAnimationPreview({
  trigger: $<HTMLButtonElement>("design-animation-preview-open"),
  dialog: $<HTMLDialogElement>("design-animation-preview"),
  fileInput: $<HTMLInputElement>("design-animation-preview-files"),
  choose: $<HTMLButtonElement>("design-animation-preview-choose"),
  canvas: $<HTMLCanvasElement>("design-animation-preview-canvas"),
  frames: $<HTMLOListElement>("design-animation-preview-frames"),
  status: $("design-animation-preview-status"),
  previous: $<HTMLButtonElement>("design-animation-preview-previous"),
  play: $<HTMLButtonElement>("design-animation-preview-play"),
  pause: $<HTMLButtonElement>("design-animation-preview-pause"),
  next: $<HTMLButtonElement>("design-animation-preview-next"),
  restart: $<HTMLButtonElement>("design-animation-preview-restart"),
  loop: $<HTMLInputElement>("design-animation-preview-loop"),
});
designer = mountDesignerShell({
  area: requiredElement<HTMLElement>(document, ".editor-area"),
  toolbar: $("design-toolbar"),
  surface: $("design-surface"),
  viewport: $("design-viewport"),
  status: $("design-status"),
  preview: {
    select: $("design-preview-size"),
    width: $("design-preview-width"),
    height: $("design-preview-height"),
    custom: $("design-preview-custom"),
    dimensions: $("design-preview-dimensions"),
    overflow: $("design-preview-overflow"),
  },
  toolbox: $("design-toolbox"),
  sceneResources: (tab) =>
    workspaceExplorer
      .namespacesForTab(tab)
      .filter((namespace) => namespace.purpose === "resources")
      .flatMap((namespace) => namespace.constants),
  imageFiles: (tab) => workspaceExplorer.allFiles(tab.workspaceId),
  browseImage: async (tab) => {
    if (!tab.workspaceId) return null;
    try {
      const root = await api.workspaceRootPath(tab.workspaceId);
      const selected = await openDialog({
        multiple: false,
        defaultPath: root,
        title: "Escolher imagem dentro do projeto",
        filters: [{ name: "Imagens", extensions: ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"] }],
      });
      if (typeof selected !== "string") return null;
      const relative = workspaceRelativeImagePath(root, selected);
      if (!relative) setStatus("Escolha uma imagem que esteja dentro da pasta do projeto.", "error");
      return relative;
    } catch (error) {
      setStatus(String(error).replace(/^Error: /, ""), "error");
      return null;
    }
  },
  loadImage: (tab, path) =>
    tab.workspaceId ? api.workspaceImageDataUrl(tab.workspaceId, path) : Promise.resolve(null),
  buttons: {
    design: $<HTMLButtonElement>("design-view-design"),
    split: $<HTMLButtonElement>("design-view-split"),
    text: $<HTMLButtonElement>("design-view-text"),
    tela: $<HTMLButtonElement>("design-view-tela"),
  },
  activeTab,
  source: () => view.state.doc.toString(),
  cursorOffset: () => view.state.selection.main.head,
  selectInEditor: (from) => {
    const anchor = Math.min(from, view.state.doc.length);
    view.dispatch({ selection: { anchor }, scrollIntoView: true });
  },
  selectRangeInEditor: (from, to) => {
    view.dispatch({ selection: { anchor: from, head: to }, effects: EditorView.scrollIntoView(from, { y: "center" }) });
  },
  designTree: api.designTree,
  accessibilityAudit: api.designAccessibilityAudit,
  designSchema: api.designSchema,
  editDesign: api.editDesign,
  editScene: api.editScene,
  replaceSource: (source) => {
    const change = textChange(view.state.doc.toString(), source);
    if (change) view.dispatch({ changes: change });
  },
  mountInteractions: (host) => {
    const canvas = mountCanvasInteractions(host);
    const side = mountSidePanel($("design-side"), host);
    return {
      refresh() {
        canvas.refresh();
        side.refresh();
      },
    };
  },
  dataFields: async (tab, designSource) => {
    const code = screenCodeFor(screenFiles, tab);
    const codeSource = code && tab.workspaceId ? await screenFileSource(screenFiles, tab.workspaceId, code) : null;
    return codeSource === null ? [] : api.screenDataFields(designSource, codeSource);
  },
  undo: () => undo(view),
  redo: () => redo(view),
  hasFile: (workspaceId, path) => workspaceExplorer.hasFile(workspaceId, path),
  openFile: (workspaceId, path) => workspaceExplorer.openFile(workspaceId, path),
  createFile: (workspaceId, path) => workspaceExplorer.createFile(workspaceId, path),
  codeBeside: {
    isShowing: (workspaceId, path) => {
      const id = splitEditor?.secondaryId() ?? null;
      const tab = id === null ? undefined : tabsShell.tabCollection.tabs().find((item) => item.id === id);
      return Boolean(tab && tab.workspaceId === workspaceId && tab.workspacePath === path);
    },
    /** Abre o code-behind e o põe ao lado: a tela volta ao editor principal. */
    show: async (workspaceId, path) => {
      const screen = activeTab();
      const opened = await workspaceExplorer.openFile(workspaceId, path);
      const code = activeTab();
      if (!opened || !code || code === screen) return opened;
      splitEditor?.openToSide(code.id);
      return true;
    },
    close: () => splitEditor?.close(),
  },
  mode: {
    bar: $("design-mode"),
    edit: $<HTMLButtonElement>("design-mode-edit"),
    run: $<HTMLButtonElement>("design-mode-run"),
    restart: $<HTMLButtonElement>("design-live-restart"),
    live: liveRun,
  },
  sceneGame: {
    bar: $("design-scene-mode"),
    runButton: $<HTMLButtonElement>("design-scene-run"),
    restartButton: $<HTMLButtonElement>("design-scene-restart"),
    eligible: (tab) => Boolean(editorProgramaVm(tab, false)),
    run: (tab, restart) => {
      setStatus(
        "O jogo usa o buffer da cena e os arquivos .fer não salvos. Se a entrada não usar esta cena, ela não aparecerá na execução.",
        "ok",
      );
      runSceneGame?.(tab, restart);
    },
  },
  editActive: (insert, cursor) => {
    view.dispatch({
      changes: insert ?? undefined,
      selection: { anchor: Math.min(cursor, view.state.doc.length + (insert?.insert.length ?? 0)) },
      scrollIntoView: true,
    });
    view.focus();
  },
  setStatus,
});
$("btn-undo").addEventListener("click", () => undo(view));
$("btn-redo").addEventListener("click", () => redo(view));
void api
  .designSchema()
  .then((schema) => {
    renderToolbox($("design-toolbox"), schema, (tag) => void designer?.insertTool(tag));
  })
  .catch(() => undefined);

// ---------------------------------------------------------------------------
// Execução e console
// ---------------------------------------------------------------------------

const consoleBox = $("console");
const inputForm = $<HTMLFormElement>("console-form");
const inputField = $<HTMLInputElement>("console-input");

/** Executar telas (ADR 0018, seção 5). */
const screenExecution = createScreenExecution({
  files: screenFiles,
  start: api.startScreenRun,
  setStatus,
  appendConsole,
  showConsole: () => showPanel("console"),
});
function editorProgramaVm(tab: Tab, debug = true): api.ProgramaVmContext | undefined {
  const current = workspaceExplorer.currentPrograma();
  const scene = fileKind(tab.workspacePath ?? tab.path ?? "") === "scene";
  if (
    !current ||
    current.workspaceId !== tab.workspaceId ||
    (scene ? current.initial.kind !== "game" : current.initial.kind !== "game" && current.initial.kind !== "console") ||
    !tab.workspacePath ||
    (!scene && tab.language !== "ferro-rust") ||
    !current.programa.projects.some(
      (project) => project.key === tab.projectKey && (scene || debug || project.kind !== "library"),
    )
  )
    return;
  return {
    workspaceId: current.workspaceId,
    manifestPath: current.programa.manifestPath,
    relativeSource: tab.workspacePath,
    sourceOverrides: tabCollection
      .tabs()
      .filter(
        (candidate) =>
          candidate.id !== tab.id &&
          candidate.workspaceId === current.workspaceId &&
          candidate.language === "ferro-rust" &&
          candidate.workspacePath !== undefined &&
          isDirty(candidate),
      )
      .flatMap((candidate) =>
        candidate.workspacePath
          ? [{ relativeSource: candidate.workspacePath, source: candidate.state.doc.toString() }]
          : [],
      ),
  };
}

const programaExecution = {
  handles: workspaceExplorer.handlesPrograma,
  editorVm: editorProgramaVm,
  async run(tab: Tab, asRust: boolean, debug: boolean) {
    const current = workspaceExplorer.currentPrograma();
    if (!current || current.workspaceId !== tab.workspaceId) {
      setStatus("Reabra o programa no Explorador para executá-lo.", "error");
      return;
    }
    if (debug) {
      setStatus("A execução multi-projeto ainda não usa o depurador da IDE.", "error");
      return;
    }
    if (current.programa.projects.some((project) => project.key === tab.projectKey && project.kind === "library")) {
      if (
        await ask("Bibliotecas não são pontos de entrada. Abrir o projeto de partida?", {
          title: "Executar programa",
          okLabel: "Abrir projeto de partida",
          cancelLabel: "Cancelar",
        })
      )
        await workspaceExplorer.showInitial();
      return;
    }
    await runWorkspacePrograma(asRust);
  },
};

async function saveProgramaTabs(workspaceId: string) {
  const modified = () => tabCollection.tabs().filter((tab) => tab.workspaceId === workspaceId && isDirty(tab));
  const dirty = modified();
  if (
    dirty.length &&
    !(await ask("Salve as alterações do programa antes de continuar. Deseja salvar agora?", {
      title: "Salvar programa",
      okLabel: "Salvar",
      cancelLabel: "Cancelar",
    }))
  )
    return false;
  for (const tab of dirty) {
    if (!(await (autoSave?.flush(tab.id) ?? Promise.resolve(true)))) return false;
    if (isDirty(tab) && !(await fileIO.saveTab(tab.id))) return false;
  }
  return !modified().length;
}

async function runWorkspacePrograma(asRust: boolean) {
  const current = workspaceExplorer.currentPrograma();
  if (!current || isExecutionBusy(runState)) return;
  const { workspaceId, programa, initial } = current;
  if (asRust && (initial.kind === "game" || toolchainState.cargoAvailable() !== true)) {
    setStatus(initial.kind === "game" ? GAME_CARGO_RUN_HINT : "Instale Cargo para executar como Rust.", "error");
    return;
  }
  // Console: roda pela VM da IDE, com a entrada e a saída no console.
  if (initial.kind === "console" && !asRust) {
    await workspaceExplorer.showInitial();
    if (activeTab()?.projectKey === initial.key) await runProgram(false, false);
    return;
  }
  runState.ferroRunPending = true;
  const sync = () => {
    const tab = activeTab();
    if (tab) syncLanguageControls(tab);
    else workspaceExplorer.renderProgramaControls();
    $<HTMLButtonElement>("btn-stop").disabled = runState.runId === null;
  };
  sync();
  try {
    if (!(await saveProgramaTabs(workspaceId)) || workspaceExplorer.currentPrograma()?.workspaceId !== workspaceId)
      return;
    if (
      asRust &&
      !(await ask(
        "Cargo compila o workspace gerado e pode acessar a rede e executar scripts de build, macros e dependências na sua conta. Não há sandbox. Continue apenas se confiar no programa.",
        {
          title: "Executar workspace Cargo sem sandbox",
          kind: "warning",
          okLabel: "Executar como Rust",
          cancelLabel: "Cancelar",
        },
      ))
    )
      return;
    if (workspaceExplorer.currentPrograma()?.workspaceId !== workspaceId) return;
    showPanel("console");
    clearConsole();
    if (asRust) {
      const id = await api.registerRustSourceRun();
      runState.runId = id;
      runState.runTabId = activeTab()?.id ?? null;
      sync();
      setStatus(`Compilando workspace Cargo: ${initial.key}…`);
      const result = await api.runProgramaCargo(id, workspaceId, programa.manifestPath, true);
      appendProcessOutput(result);
      const success = result.status === "executed" && result.exitCode === 0;
      setStatus(
        success
          ? "Workspace Cargo executado."
          : result.status === "cancelled"
            ? "Execução interrompida."
            : "Não foi possível executar o workspace Cargo. Consulte o console.",
        success || result.status === "cancelled" ? "ok" : "error",
      );
    } else {
      await api.startProgramaRun(workspaceId, programa.manifestPath);
      setStatus(`Programa executado: ${initial.key}`, "ok");
    }
  } catch (error) {
    appendConsole(String(error), "error");
    setStatus(String(error), "error");
  } finally {
    runState.runId = null;
    runState.runTabId = null;
    runState.ferroRunPending = false;
    sync();
  }
}

const exportGameWeb = createGameWebExportAction({
  currentWorkspace: () => workspaceExplorer.currentPrograma()?.workspaceId,
  load: api.workspaceProgramaInfo,
  save: saveProgramaTabs,
  exportWeb: api.exportGameWeb,
  setStatus,
});
const runShell = createRunShell({
  activeTab,
  tabs: tabCollection.tabs,
  activeTabId: tabCollection.activeId,
  view,
  activate,
  goTo,
  rustcAvailable: toolchainState.rustcAvailable,
  cargoAvailable: toolchainState.cargoAvailable,
  isDirty,
  save: () => fileIO.save(),
  syncLanguageControls,
  showPanel,
  showUtilities: (visible) => showUtilities(visible),
  setStatus,
  consoleBox,
  inputForm,
  inputField,
  clearConsole,
  appendConsole,
  appendProcessOutput,
  consoleText,
  copyText: (text) => navigator.clipboard.writeText(text),
  sendInput: api.sendInput,
  pause: (id) => {
    void api.debugPause(id);
  },
  debugContinue: api.debugContinue,
  debugStepOver: api.debugStepOver,
  debugStepInto: api.debugStepInto,
  debugStepOut: api.debugStepOut,
  renderMessages,
  renderExerciseTests,
  renderDebugGuidance: renderDebugEmptyGuidance,
  screenExecution,
  programaExecution,
  sceneExecution: { handles: (tab) => Boolean(editorProgramaVm(tab, false)) },
});
runSceneGame = (tab, restart) => void runShell.runSceneGame(tab, restart);
renderDebugEmptyGuidance(false);
void api.listenScreenOutput((output) => appendConsole(output.text, output.error ? "error" : undefined));
const buildActions = createBuildActions({
  api,
  activeTab,
  currentSource: () => view.state.doc.toString(),
  // Programas e telas de um workspace têm ações de build quando suportadas.
  kind: (tab) =>
    !tab
      ? "none"
      : programaExecution.handles(tab) && !editorProgramaVm(tab)
        ? "none"
        : screenExecution.handles(tab)
          ? tab.workspaceId
            ? "program"
            : "screen"
          : tab.language === "ferro-rust"
            ? "program"
            : "none",
  unsavedInProject: (tab) =>
    Boolean(tab.workspaceId) &&
    tabCollection.tabs().some((other) => other.workspaceId === tab.workspaceId && isDirty(other)),
  busy: () => runState.runId !== null || runState.ferroRunPending,
  showMenu: showContextMenu,
  setStatus,
  dom: mountBuildDialogs(),
});
// Compilar gera o executável Ferro, sem exportar o código gerado.
$("btn-export").onclick = () => void buildActions.build();
$("btn-export-menu").onclick = (event) => buildActions.showMenu(event.currentTarget as HTMLElement);
const { runState, syncBreakpoints, debugCommand, runProgram, runOrContinue, stepDebugOrStart, stopProgram } = runShell;

const bottomPanelNames: PanelName[] = ["console", "tests", "messages", "debug"];

const panelNavigation = createPanelNavigation({
  bottomPanels: bottomPanelNames,
  inspectorElements: ["utilities-insert", "outline", "variable-inspector"],
  setInspectorElementHidden: (id, hidden) => {
    $<HTMLElement>(id).hidden = hidden;
  },
  setInspectorTitle: (title) => {
    $("utilities-title").textContent = title;
  },
  showUtilities: (visible) => panes.showUtilities(visible),
  renderLearningPanel: () => learningPanel.render(),
  setTabState: (name, active, selected) => {
    $(`tab-${name}`).classList.toggle("active", active);
    $(`tab-${name}`).setAttribute("aria-selected", String(selected));
  },
  setPanelContentHidden: (name, hidden) => {
    $(panelContentId(name)).hidden = hidden;
  },
  setConsoleToolsHidden: (hidden) => {
    $("console-tools").hidden = hidden;
  },
  renderExerciseTests,
});
const { setInspectorView } = panelNavigation;

function showPanel(which: PanelName) {
  panelNavigation.showPanel(which);
  // Abrir Console, Mensagens… traz de volta o painel oculto com Ctrl+J.
  if (which !== "learning") panes.revealPanel();
}

const statusBar = mountStatusBar({
  activeTab,
  source: () => view.state.doc.toString(),
  tabSize: () => view.state.facet(EditorState.tabSize),
  learningMode: () => learningMode,
  rustcAvailable: toolchainState.rustcAvailable,
  openMessages: () => showPanel("messages"),
});
renderStatusBar = statusBar.render;

document.querySelector<HTMLElement>(".panel-tabs")?.addEventListener("keydown", (event) => {
  const target = event.target;
  if (!(target instanceof HTMLElement)) return;
  const current = bottomPanelNames.find((name) => target.id === `tab-${name}`);
  if (!current) return;
  const next = panelNameForKey(bottomPanelNames, current, event.key);
  if (!next) return;
  event.preventDefault();
  showPanel(next);
  $<HTMLButtonElement>(`tab-${next}`).focus();
});

function goTo(offset: number) {
  const position = Math.min(offset, view.state.doc.length);
  view.dispatch({ selection: { anchor: position }, scrollIntoView: true });
  view.focus();
}

function renderMessages() {
  const tab = activeTab();
  renderDiagnostics(
    [...(tab?.diagnostics ?? []), ...(tab?.runtimeCompileDiagnostics ?? [])],
    view.state.doc.lines,
    (file, offset) => {
      void jumpToDiagnostic(
        file,
        offset,
        async (path) => {
          if (path === tab?.path || path === tab?.workspacePath) return activeTab() === tab;
          return workspaceExplorer.openFile(tab?.workspaceId, path);
        },
        goTo,
      ).catch((error) => setStatus(String(error), "error"));
    },
    contextualGuidance.level(),
    openContextualHelp,
  );
  renderStatusBar();
}

function renderExerciseTests() {
  exerciseWorkbench?.renderTests();
}

// ---------------------------------------------------------------------------
// Divisória redimensionável e modo editor expandido
// ---------------------------------------------------------------------------

const panes = mountPaneLayout({
  preferenceKey: () => activeTab()?.workspacePreferenceKey,
  hasActiveTab: () => activeTab() !== undefined,
});
const { showUtilities, toggleUtilities, toggleExpanded } = panes;
const setWorkspaceExplorerVisible = panes.setExplorerVisible;

$("learning-inspector-slot").append($("learning-panel"));
const outline = mountOutline(goTo, renameAt);

const utilityInsertions = createUtilityInsertions({
  ferroLibraries: FERRO_MODULES,
  ferroSnippets: FERRO_SNIPPETS,
  createButton: () => document.createElement("button"),
  clearLibraryButtons: () => $("utilities-libraries").replaceChildren(),
  clearSnippetButtons: () => $("utilities-models").replaceChildren(),
  appendLibraryButton: (button) => $("utilities-libraries").append(button),
  appendSnippetButton: (button) => $("utilities-models").append(button),
  activeTab,
  isRunning: (tab) => tab.id === runState.runTabId && runState.runId !== null,
  insertText: (text) => {
    const { from, to } = view.state.selection.main;
    view.dispatch({ changes: { from, to, insert: text }, selection: { anchor: from + text.length } });
  },
  focusEditor: () => view.focus(),
  setStatus,
  createProgramTab: () => {
    newTab();
  },
  selection: () => view.state.selection.main,
  applySnippet: (snippet, from, to) => {
    if (typeof snippet.apply === "function") snippet.apply(view, snippet, from, to);
  },
  utilityTabButton: (name) => $<HTMLButtonElement>(`utilities-${name}-tab`),
  utilityPanel: (name) => $<HTMLElement>(`utilities-${name}`),
});
utilityInsertions.mount();

function updateLibraryButtons(symbols: api.SymbolInfo[]) {
  utilityInsertions.updateLibraryButtons(symbols, activeTab()?.language);
}

function clearDocumentControls() {
  const paused = runState.paused !== null;
  const running = runState.runId !== null;
  for (const id of ["btn-run", "btn-debug"]) {
    $<HTMLButtonElement>(id).disabled = !paused;
  }
  $<HTMLButtonElement>("btn-stop").disabled = !running;
  $<HTMLButtonElement>("btn-debug-pause").disabled = true;
  for (const id of ["btn-debug-continue", "btn-debug-step-over", "btn-debug-step-into", "btn-debug-step-out"]) {
    $<HTMLButtonElement>(id).disabled = !paused;
  }
  $<HTMLInputElement>("args").disabled = true;
  $<HTMLButtonElement>("editor-format").disabled = true;
  for (const id of ["editor-definition", "editor-rename", "editor-refactor"]) {
    $<HTMLButtonElement>(id).disabled = true;
  }
}

const tabActivator = createTabActivationShell({
  tabs: {
    all: tabCollection.tabs,
    homeOpen: tabsShell.homeOpen,
    current: activeTab,
    setActiveId: tabCollection.setActiveId,
    render: renderTabs,
    renderCursor,
  },
  ids: { home: homeId, help: helpId },
  help: {
    setOpen: (open) => {
      helpOpen = open;
    },
    open: () => {
      void openHelp();
    },
  },
  editor: {
    state: () => view.state,
    setState: (tab) => view.setState(tab.state),
    configure: (tab) =>
      view.dispatch({
        effects: [
          theme.reconfigure(editorTheme()),
          preferences.reconfigure(editorPreferenceExtensions(editorPreferences)),
          sourceLanguage.reconfigure(languageSupportFor(tab.language)),
          ferroTools.reconfigure(languageToolsFor(tab.language)),
          setDebugLine.of(tab.id === runState.runTabId ? (runState.paused?.position.line ?? null) : null),
        ],
      }),
    clearRustDiagnostics: () => view.dispatch(setDiagnostics(view.state, [])),
    centerSelectionEnabled: () => centerSource.isActive(),
    centerSelection,
    syncLanguageControls,
    focus: () => view.focus(),
  },
  workspace: {
    select: (tab) => workspaceExplorer.select(tab.workspaceId, tab.workspacePath ?? tab.workspaceExercisePath),
    loadPanes: (tab) => panes.load(tab.workspacePreferenceKey),
    applyPanes: () => panes.applyAll(),
    clearExpanded: () => panes.collapseExpanded(),
  },
  panels: {
    renderExerciseTests,
    renderMessages,
    showOutline: (tab, changed) => outline.show(tab.symbols, changed),
    updateLibraryButtons: (tab) => updateLibraryButtons(tab.symbols),
    clearDocumentState: () => {
      renderMessages();
      outline.show([], true);
      updateLibraryButtons([]);
      clearDocumentControls();
    },
  },
  learning: {
    applyForTab: (tab) => learningView.refresh(tab.language),
    bridgeMode: () => learningMode === "bridge",
  },
});

// ---------------------------------------------------------------------------
// Botões e atalhos
// ---------------------------------------------------------------------------

$("home-new").onclick = () => newTab();
$("home-open").onclick = () => void fileIO.openFiles();
$("btn-open").onclick = () => void fileIO.openFiles();
const editorOptions = $<HTMLDetailsElement>("editor-options");
const consoleOptions = $<HTMLDetailsElement>("console-tools");

const outlineOptions = $<HTMLDetailsElement>("outline-options");
const optionMenus = [editorOptions, consoleOptions, outlineOptions];
function centerSelection() {
  editorActions.centerSelection();
}

function toggleCenterSource() {
  editorActions.toggleCenterSource();
}

const editorActions = createEditorActionsShell({
  view,
  activeTab,
  runId: () => runState.runId,
  runTabId: () => runState.runTabId,
  formatFerroRust: (source) => formatSource(screenFiles, api, source, activeTab()),
  centerSelection: () =>
    view.dispatch({ effects: EditorView.scrollIntoView(view.state.selection.main.head, { y: "center" }) }),
  toggleCenterSource: () => centerSource.toggle(),
});

function renameAt(offset: number) {
  return editorActions.renameAt(offset);
}

async function goToDeclarationAt(offset: number, quiet = false): Promise<void> {
  const tab = activeTab();
  const designPath = screenDesignFor(screenFiles, tab);
  if (tab?.language === "ferro-rust" && tab.workspaceId && designPath) {
    const doc = view.state.doc;
    const codeSource = doc.toString();
    const designTab = tab;
    const designSource = await screenFileSource(screenFiles, tab.workspaceId, designPath).catch(() => null);
    if (designSource === null || activeTab() !== designTab || view.state.doc !== doc) return;
    const result = await screenEventNavigator(
      codeSource,
      offset,
      designSource,
      () => {
        const currentDoc = activeTab() === designTab ? view.state.doc : designTab.state.doc;
        return currentDoc === doc && currentDoc.toString() === codeSource;
      },
      tab.workspaceId as string,
      designPath,
    );
    if (result === "navigated" || result === "stale") return;
    if (activeTab() === designTab && view.state.doc === doc) await editorActions.goToDeclarationAt(offset, quiet);
    return;
  }
  await editorActions.goToDeclarationAt(offset, quiet);
}

function renameSelection() {
  return editorActions.renameSelection();
}

function goToDeclarationSelection() {
  return goToDeclarationAt(view.state.selection.main.head);
}

function formatCode() {
  return editorActions.formatCode();
}

function editorMenuAction(id: string, action: () => unknown) {
  $(id).onclick = () => {
    editorOptions.open = false;
    action();
  };
}
function openExercise(exerciseDocument: ExerciseDocument, workspaceExercise?: WorkspaceExerciseRef) {
  exerciseWorkbench?.openExercise(exerciseDocument, workspaceExercise);
}
exerciseWorkbench = createExerciseWorkbenchShell({
  tabs: tabCollection.tabs,
  replaceTabs: (next) => tabCollection.replace(next),
  activeTab,
  activeId: tabCollection.activeId,
  isDirty,
  template: FERRO_TEMPLATE,
  newTab,
  activate,
  selectWorkspace: (id, path) => workspaceExplorer.select(id, path),
  currentDocument: () => view.state.doc,
  documentForTab: (tab) => tab.state.doc,
  cargoAvailable: toolchainState.cargoAvailable,
  runId: () => runState.runId,
  runPending: () => runState.ferroRunPending,
  tabName,
  registerCargoTest: api.registerRustSourceRun,
  runCargoProjectTest: (id, target) => api.testCargoProject(id, target.workspaceId, target.workspacePath, true),
  stopCargoTest: api.stop,
  confirmCargoTest: async (target) =>
    (await ask(
      "Cargo compila e executa testes que podem acessar a rede e rodar scripts de build, macros e código de teste na sua conta. Não há sandbox. Continue apenas se confiar no projeto.",
      {
        title: `Executar testes Cargo — ${target.name}`,
        kind: "warning",
        okLabel: "Executar testes",
        cancelLabel: "Cancelar",
      },
    )) === true,
  contextualHelpLevel: () => contextualGuidance.level(),
  exerciseBrowseUsed: () => contextualGuidance.isUsed("tests-exercises"),
  markExerciseBrowseUsed: () => contextualGuidance.markUsed("tests-exercises"),
  onAuthorLesson: () => {
    void openLessonAuthor();
  },
});
type LessonAuthor = ReturnType<typeof import("./learning/lesson-author.ts").mountLessonAuthor>;
let lessonAuthor: LessonAuthor | undefined;
let lessonAuthorLoading: Promise<LessonAuthor> | undefined;
async function openLessonAuthor() {
  if (!lessonAuthor) {
    lessonAuthorLoading ??= import("./learning/lesson-author.ts").then(({ mountLessonAuthor }) => {
      lessonAuthor = mountLessonAuthor({
        inspectExercise: api.inspectFerroExercise,
        saveLessonFile: async (suggestedFileName, contents) => {
          const path = await saveDialog({
            defaultPath: suggestedFileName,
            filters: [{ name: "Lição Ferro (.licao)", extensions: ["licao"] }],
          });
          if (typeof path !== "string") return null;
          await api.writeFile(path, contents);
          return path;
        },
        openExercise: (document) => {
          leaveStartWindow();
          returnToEditor();
          exerciseWorkbench?.openExercise(document);
        },
        setStatus,
      });
      return lessonAuthor;
    });
    try {
      await lessonAuthorLoading;
    } catch (error) {
      lessonAuthorLoading = undefined;
      setStatus(String(error), "error");
      return;
    }
  }
  lessonAuthor?.open();
}
async function openCatalogExample(fileName: string) {
  const examples = await api.listFerroExamples();
  const example = examples.find((item) => item.file_name === fileName);
  if (!example) throw new Error(`Exemplo ${fileName} não encontrado`);
  newTab(example.source, null, example.file_name, undefined, undefined, "ferro-rust");
}
/** Abre a lição da trilha; se já estiver aberta numa aba, volta a ela. */
async function openTrailLesson(id: string) {
  const open = tabCollection.tabs().find((tab) => tab.exercise?.ferro?.id === id);
  if (open) activate(open.id);
  else await exerciseWorkbench?.openFerroById(id);
  lessonBar?.render();
}
const startPage = mountStartPage({
  store: learningStore,
  activateHome: () => tabsShell.openHome(),
  openLesson: openTrailLesson,
  openExample: openCatalogExample,
  openProjectExample: (project) =>
    workspaceExplorer.newDesktopProject({ id: project.id, name: project.name, kind: project.kind }),
  openConcepts: () => {
    leaveStartWindow();
    returnToEditor();
    showPanel("learning");
  },
  openLessonAuthor: () => {
    void openLessonAuthor();
  },
  setStatus,
});
learningStore.setErrorHandler((message) => setStatus(message, "error"));
{
  const show = startPage.show;
  startPage.show = (view) => {
    show(view);
    activityBarControls?.setPressed("home");
  };
}
for (const button of document.querySelectorAll<HTMLButtonElement>("[data-home-view]")) {
  button.addEventListener("click", () => activityBarControls?.setPressed("home"));
}
lessonBar = mountLessonBar({
  activeTab,
  lessons: startPage.lessons,
  passed: startPage.passed,
  store: learningStore,
  openLesson: (lesson) => startPage.openLesson(lesson),
  runChecks: () => {
    showPanel("tests");
    void exerciseWorkbench?.runTests();
  },
  showTrail: () => startPage.show("learn"),
  setStatus,
});
function resetLayout() {
  panes.reset();
  setStatus("Layout dos painéis restaurado para o padrão.", "ok");
}

editorMenuAction("editor-exercise", () => exerciseWorkbench?.gradeActiveExercise());
editorMenuAction("editor-search", () => openSearchPanel(view));
editorMenuAction("editor-definition", goToDeclarationSelection);
editorMenuAction("editor-rename", renameSelection);
editorMenuAction("editor-refactor", () => editorActions.refactorSelection());
editorMenuAction("editor-format", formatCode);
editorMenuAction("editor-center", toggleCenterSource);
editorMenuAction("editor-expand", toggleExpanded);
editorMenuAction("btn-utilities", toggleUtilities);
editorMenuAction("editor-open-settings", () => openSettings("theme"));
$("btn-unexpand").onclick = toggleExpanded;

document.addEventListener("click", (event) => {
  if (!(event.target instanceof Node)) return;
  for (const options of optionMenus) {
    if (options.open && !options.contains(event.target)) options.open = false;
  }
});
let lastCodeTabId: number | null = null;
function returnToEditor() {
  const openTabs = tabCollection.tabs();
  if (!openTabs.length) {
    activate(homeId);
    return;
  }
  const target = openTabs.find(({ id }) => id === lastCodeTabId) ?? openTabs[0];
  activate(target.id);
}
const ideExamplesView = $("ide-examples-view");
const editorArea = requiredElement<HTMLElement>(document, ".editor-area");
function openExamplesView() {
  if (tabCollection.activeId() === homeId) {
    startPage.show("examples");
    return;
  }
  ideExamplesView.hidden = false;
  editorArea.classList.add("examples-open");
  $("ide-examples-back").focus();
}
function closeExamplesView() {
  ideExamplesView.hidden = true;
  editorArea.classList.remove("examples-open");
}
$<HTMLButtonElement>("ide-examples-back").onclick = () => {
  closeExamplesView();
  view.focus();
};
function applyEditorPreferences(next: EditorPreferences) {
  editorPreferences = next;
  saveEditorPreferences(localStorage, next);
  splitEditor?.restyle();
  settingsShell.syncEditorPreferences(next);
  const effect = preferences.reconfigure(editorPreferenceExtensions(next));
  const current = activeTab();
  if (current) {
    view.dispatch({ effects: effect });
    current.state = view.state;
  }
  for (const tab of tabCollection.tabs()) {
    if (tab !== current) tab.state = tab.state.update({ effects: effect }).state;
  }
  renderStatusBar();
}
const learningView = mountLearningModeShell({
  rustcAvailable: toolchainState.rustcAvailable,
  activeTab,
  setMode: (mode) => {
    learningMode = mode;
    renderStatusBar();
  },
  panelVisible: () => !$<HTMLElement>("learning-panel").hidden,
  renderPanel: () => learningPanel.render(),
  setBridgePressed: () => {},
});

// === Fase 4: Shell, barra de atividades, comandos e preferências ===

const activityBarControls = mountActivityBar(document.querySelectorAll<HTMLButtonElement>("[data-activity]"), {
  setInspectorView,
  showPanel,
  activateHome: () => startPage.show("start"),
  showUtilities,
  openSettings: () => settingsShell.openSettings("theme"),
  isDebugActive: () => panes.panelVisible() && !$<HTMLElement>("debug").hidden,
  hidePanel: () => panes.togglePanel(),
});
const settingsShell = mountSettingsShell({
  contextualGuidance,
  onGuidanceChanged: () => {
    workspaceExplorer.render();
    exerciseWorkbench?.renderTests();
    renderMessages();
    renderDebugEmptyGuidance();
  },
  closeEditorOptions: () => {
    editorOptions.open = false;
  },
  resetLayout,
  onSettingsClose: () => {
    const onHome = tabCollection.activeId() === homeId;
    activityBarControls.setPressed(onHome ? "home" : null);
  },
  getEditorPreferences: () => editorPreferences,
  applyEditorPreferences,
  applyTheme,
  restyleSplitEditor: () => splitEditor?.restyle(),
});
const openSettings = settingsShell.openSettings;
$("utilities-close").onclick = () => {
  showUtilities(false);
  activityBarControls.setPressed(null);
  view.focus();
};
$("btn-save").onclick = () => void fileIO.save();
$("btn-save-as").onclick = () => void fileIO.save(true);
function cycleTab(step: number) {
  cycleIdeTab(step, {
    homeId,
    helpId,
    helpOpen,
    tabs: tabCollection.tabs(),
    activeId: tabCollection.activeId(),
    activate,
  });
}

function paletteContext() {
  const tab = activeTab();
  return createPaletteContext({
    activeTab: tab,
    workspaceKind: workspaceExplorer.kind(),
    cargoAvailable: toolchainState.cargoAvailable(),
    rustcAvailable: toolchainState.rustcAvailable(),
    runActive: runState.runId !== null,
    paused: runState.paused !== null,
    ferroRunPending: runState.ferroRunPending,
    screen: isScreenFile(screenFiles, activeTab()),
    programa: !!tab && workspaceExplorer.handlesPrograma(tab),
    programaVm: !!tab && Boolean(editorProgramaVm(tab)),
    canCloseNestedProject: Boolean(workspaceExplorer.activeProjectKey()),
    canRunAsRust: (language, available) => {
      const tab = activeTab();
      if (!tab || !workspaceExplorer.handlesPrograma(tab)) return canRunAsRust(language, available);
      const current = workspaceExplorer.currentPrograma();
      return (
        current?.workspaceId === tab.workspaceId &&
        current?.initial.kind !== "game" &&
        toolchainState.cargoAvailable() === true
      );
    },
  });
}

const filterOutlineType = (type: string) => () => {
  if (!activeTab()) return;
  showUtilities(true);
  outline.filterType(type);
};
const filterOutlineKind = (kind: "variable" | "array" | "matrix" | "function" | "constant") => () => {
  if (!activeTab()) return;
  showUtilities(true);
  outline.filterKind(kind);
};
function openContextualHelp(explicitTopicId?: string) {
  const active = activeTab();
  const topicId =
    explicitTopicId ??
    (active?.language === "ferro-rust" || active?.language === "markup"
      ? (resolveHelpTopicForEditor(
          view.state.doc.toString(),
          view.state.selection.main.head,
          activeProgramaNamespaces(),
        ) ?? undefined)
      : undefined);
  activate(helpId);
  if (topicId) void openHelp(topicId);
}
view.dom.addEventListener("ferro-open-help", (event) => {
  const detail = (event as CustomEvent<{ topicId?: string }>).detail;
  openContextualHelp(detail?.topicId);
});
mountIdeCommandShell({
  paletteContext,
  optionMenus,
  actions: {
    runOrContinue,
    stepDebugOrStart,
    stopProgram,
    pauseDebug: () => {
      if (runState.runId !== null && !runState.ferroRunPending) void api.debugPause(runState.runId);
    },
    continueDebug: () => debugCommand(api.debugContinue),
    stepOver: () => debugCommand(api.debugStepOver),
    stepInto: () => debugCommand(api.debugStepInto),
    stepOut: () => debugCommand(api.debugStepOut),
    help: () => openContextualHelp(),
    renameSymbol: renameSelection,
    refactorCode: () => editorActions.refactorSelection(),
    formatCode,
    runAsRust: () => runProgram(false, true),
    openTips: () => tips.open(),
    about: () => $<HTMLDialogElement>("about").showModal(),
    home: () => tabsShell.openHome(),
    previousTab: () => cycleTab(-1),
    nextTab: () => cycleTab(1),
    toggleCenter: toggleCenterSource,
    toggleExpanded,
    newFile: () => newTab(),
    openFile: () => fileIO.openFiles(),
    toggleExplorer: () => workspaceExplorer.toggleExplorer(),
    save: () => fileIO.save(),
    saveAs: () => fileIO.save(true),
    executionParameters: () => {
      if (!activeTab()) return;
      openSettings("args");
    },
    openSettings: () => openSettings("theme"),
    resetLayout,
    buildExecutable: () => {
      return buildActions.build();
    },
    releaseProgram: () => buildActions.openRelease(),
    createInstallers: () => buildActions.openInstallers(),
    openFolder: () => $<HTMLButtonElement>("home-open-folder").click(),
    closeFolder: () => workspaceExplorer.close(),
    closeProject: () => workspaceExplorer.close(workspaceExplorer.activeProjectKey()),
    closeWorkspace: () => workspaceExplorer.close(),
    openProject: () => $<HTMLButtonElement>("home-open-project").click(),
    newProject: () => $<HTMLButtonElement>("home-new-project").click(),
    newScreen: () => workspaceExplorer.newScreen(),
    quickFix: () => runQuickFix(view, (message) => setStatus(message)),
    toggleScreenCode: () => designer?.toggleCode(),
    openExercises: () => $<HTMLButtonElement>("home-exercises").click(),
    openLessonAuthor: () => {
      void openLessonAuthor();
    },
    openThemeEditor: () => settingsShell.openThemeEditor(),
    openLearningPanel: () => {
      showPanel("learning");
    },
    openExamples: openExamplesView,
    toggleSplitEditor: () => splitEditor?.toggle(),
    togglePanel: () => panes.togglePanel(),
    togglePanelMaximized: () => panes.togglePanelMaximized(),
    togglePanelPosition: () => panes.togglePanelPosition(),
    showConsolePanel: () => showPanel("console"),
    showMessagesPanel: () => showPanel("messages"),
    showTestsPanel: () => showPanel("tests"),
    showDebugPanel: () => showPanel("debug"),
    clearConsoleAction: () => $<HTMLButtonElement>("btn-clear").click(),
    copyConsoleAction: () => $<HTMLButtonElement>("btn-copy").click(),
    toggleWordWrap: () => {
      applyEditorPreferences({ ...editorPreferences, wordWrap: !editorPreferences.wordWrap });
      setStatus(editorPreferences.wordWrap ? "Quebra de linha ativada." : "Quebra de linha desativada.", "ok");
    },
    utilities: toggleUtilities,
    searchOutline: () => {
      if (!activeTab()) return;
      showUtilities(true);
      outline.focus();
    },
    closeTab: () => closeTab(tabCollection.activeId()),
    closeAllTabs: async () => {
      for (const tab of tabCollection.tabs()) if (!(await closeTab(tab.id))) return;
      if (helpOpen) await closeTab(helpId);
    },
    findReplace: () => openSearchPanel(view),
    filterTypeInteger: filterOutlineType("inteiro"),
    filterTypeCharacter: filterOutlineType("caracter"),
    filterTypeReal: filterOutlineType("real"),
    filterTypeString: filterOutlineType("cadeia"),
    filterTypeLogical: filterOutlineType("logico"),
    filterTypeVoid: filterOutlineType("vazio"),
    showAllTypes: filterOutlineType(""),
    filterVariable: filterOutlineKind("variable"),
    filterArray: filterOutlineKind("array"),
    filterMatrix: filterOutlineKind("matrix"),
    filterFunction: filterOutlineKind("function"),
    filterConstant: filterOutlineKind("constant"),
  },
});
mountProjectDialogs({ version, license });
$("home-help").onclick = () => activate(helpId);
$("home-skip").onclick = () => {
  leaveStartWindow();
  activityBarControls?.setPressed("home");
};
$("btn-help").onclick = () => openContextualHelp();
$("help-back-editor").onclick = returnToEditor;
$("help-go-home").onclick = () => tabsShell.openHome();
$("help-close").onclick = () => void closeTab(helpId);

// Confirma antes de fechar a janela com alterações não salvas.
mountWindowControls(() => {
  const current = activeTab();
  if (current) current.state = view.state;
  return tabCollection.tabs().filter(isDirty).map(tabName);
});

installDesktopContextMenuPolicy();
mountIcons();
recentWorkspacesView.render(recentWorkspaces.list());
const openExample = (source: string, file: string, workPath: string) =>
  newTab(source, null, file, workPath || undefined, undefined, "ferro-rust");
const openDesktopExample = (id: string, name: string, kind: api.ProjectKind) =>
  workspaceExplorer.newDesktopProject({ id, name, kind });
mountExamples($("home-examples-browser"), openExample, openDesktopExample);
mountExamples(
  $("ide-examples-browser"),
  (...args) => {
    closeExamplesView();
    openExample(...args);
  },
  (...args) => {
    closeExamplesView();
    openDesktopExample(...args);
  },
);
activate(0);
applyTheme(themeChoice());
panelNavigation.showPanel("console");
setWorkspaceExplorerVisible(window.innerWidth >= 1440);
showUtilities(window.innerWidth >= 1440);
mountToolchainStatusShell({
  state: toolchainState,
  restoreLearningMode: () => {
    learningView.refresh();
    exerciseWorkbench?.renderTests();
    renderStatusBar();
    workspaceExplorer.renderProgramaControls();
  },
  activeTab,
  syncLanguageControls,
  forceRustLint: () => forceLinting(view),
});
const tips = mountTips(
  () => {
    const tipsDialog = $<HTMLDialogElement>("tips");
    if (tipsDialog.open) tipsDialog.close();
    openSettings("theme");
  },
  (topicId) => {
    activate(helpId);
    void openHelp(topicId);
  },
);
$("home-tips").onclick = tips.open;

mountSystemFilesShell({
  readExercise,
  openExercise,
  openFile: (path) => fileIO.openFile(path),
  setStatus,
});

// Correções rápidas (Ctrl+.): a permissão ou referência que falta vai para o .projeto correspondente.
setQuickFixHandler(async (fix, context, currentSource) => {
  const tab = activeTab();
  if (!quickFixContextIsCurrent(context, currentSource, tab)) {
    setStatus("O diagnóstico ficou desatualizado. Aguarde a nova análise e tente de novo.", "error");
    return;
  }
  if (fix.kind === "create-handler") {
    if (!designer || !tab || fileKind(tab.workspacePath ?? tab.path ?? "") !== "design") {
      setStatus("Abra o arquivo .design da tela para criar o handler.", "error");
      return;
    }
    const created = await designer.createHandler(fix.path.join("."), fix.event);
    if (created) forceLinting(view);
    return;
  }
  if (fix.kind === "replace-text") {
    applyTextQuickFix(view, fix);
    setStatus(fix.title, "ok");
    forceLinting(view);
    return;
  }
  if (!tab?.workspaceId || !tab.workspacePath) return;
  if (fix.kind === "add-reference") {
    const result = await workspaceExplorer.addReferenceForTab(tab, fix.project);
    if (result.status === "applied") {
      setStatus(`Referência ${fix.project} adicionada ao projeto (${result.manifestPath}).`, "ok");
      forceLinting(view);
    } else if (result.status === "unavailable") {
      setStatus(`Adicione <Referencia Projeto="${fix.project}" /> ao .projeto do projeto.`);
    }
    return;
  }
  const design = fileKind(tab.workspacePath) === "design" ? tab.workspacePath : screenDesignFor(screenFiles, tab);
  if (!design) return;
  try {
    const manifestPath = await applyWorkspacePermissionFix(fileIO.fileEdits, tab.workspaceId, design, fix.module, {
      resolve: api.workspacePermissionTarget,
      add: api.addWorkspacePermission,
      tabs: tabCollection.tabs,
      isDirty,
      refresh: reloadOpenManifest,
      resumeAutoSave: (item) => autoSave?.schedule(item.id),
    });
    setStatus(`Permissão ${fix.module} adicionada ao projeto (${manifestPath}).`, "ok");
    forceLinting(view);
  } catch (error) {
    setStatus(String(error).replace(/^Error: /, ""), "error");
  }
});
