import type { Tab } from "./tab.ts";

export interface TabsViewDependencies {
  container: HTMLElement;
  document: Pick<Document, "createElement"> & { title: string };
  tabs: () => Tab[];
  activeId: () => number;
  homeId: number;
  helpId: number;
  helpOpen: () => boolean;
  homeOpen?: () => boolean;
  splitTabId?: () => number | null;
  tabName: (tab: Tab) => string;
  isDirty: (tab: Tab) => boolean;
  icon: (file: string) => HTMLElement;
  activate: (id: number) => void;
  newTab: () => void;
  closeTab: (id: number) => Promise<boolean>;
  closeHome?: () => void;
  /** Arrastar e soltar: põe a aba `id` antes ou depois de `targetId`. */
  moveTab?: (id: number, targetId: number, after: boolean) => void;
  /** Botão direito ou Shift+F10 numa aba. */
  tabMenu?: (tab: Tab, x: number, y: number) => void;
  /** Dois cliques: a aba de visualização vira uma aba comum. */
  keepTab?: (id: number) => void;
  /** Clique no alfinete de uma aba fixada. */
  togglePin?: (id: number) => void;
}

const TAB_DRAG_TYPE = "application/x-ferro-tab";

/** Renderiza a faixa de abas; decisões de navegação continuam na shell. */
export function createTabsView(dependencies: TabsViewDependencies) {
  function render() {
    const { container, document } = dependencies;
    const activeId = dependencies.activeId();
    const home = document.createElement("button");
    home.className = "tab home-tab" + (activeId === dependencies.homeId ? " active" : "");
    home.append(dependencies.icon("home"), "Início");
    home.title = "Guia Início (Alt+Home)";
    home.setAttribute("aria-current", String(activeId === dependencies.homeId));
    home.onclick = () => dependencies.activate(dependencies.homeId);
    const homeTab = document.createElement("div");
    homeTab.className =
      "file-tab tab home-tab" + (activeId === dependencies.homeId ? " active" : "");
    homeTab.append(home);
    if (dependencies.homeOpen?.() !== false) {
      const closeHome = document.createElement("button");
      closeHome.className = "close";
      closeHome.append(dependencies.icon("window-close"));
      closeHome.title = "Fechar Início";
      closeHome.setAttribute("aria-label", "Fechar Início");
      closeHome.onclick = () => dependencies.closeHome?.();
      homeTab.append(closeHome);
    }
    const add = document.createElement("button");
    add.className = "tab add-tab";
    add.append(dependencies.icon("plus"));
    add.title = "Novo arquivo (Ctrl+N)";
    add.setAttribute("aria-label", "Novo arquivo");
    add.onclick = dependencies.newTab;

    const helpTab = document.createElement("div");
    helpTab.className = "file-tab tab" + (activeId === dependencies.helpId ? " active" : "");
    const helpButton = document.createElement("button");
    helpButton.textContent = "Ajuda";
    helpButton.setAttribute("aria-current", String(activeId === dependencies.helpId));
    helpButton.onclick = () => dependencies.activate(dependencies.helpId);
    const closeHelp = document.createElement("button");
    closeHelp.className = "close";
    closeHelp.append(dependencies.icon("window-close"));
    closeHelp.setAttribute("aria-label", "Fechar ajuda");
    closeHelp.onclick = () => void dependencies.closeTab(dependencies.helpId);
    helpTab.append(helpButton, closeHelp);

    container.replaceChildren(
      ...(dependencies.homeOpen?.() === false ? [] : [homeTab]),
      ...(dependencies.helpOpen() ? [helpTab] : []),
      ...dependencies.tabs().map((tab) => {
        const element = document.createElement("div");
        element.className =
          "file-tab tab" +
          (tab.id === activeId ? " active" : "") +
          (tab.pinned ? " pinned" : "") +
          (tab.preview ? " preview" : "") +
          (tab.id === dependencies.splitTabId?.() ? " in-split" : "");
        element.title =
          (tab.path ?? "Arquivo ainda não salvo") +
          (tab.preview ? " · visualização: dois cliques mantêm a aba aberta" : "");
        const name = document.createElement("button");
        name.setAttribute("aria-current", String(tab.id === activeId));
        name.textContent = dependencies.tabName(tab);
        if (dependencies.isDirty(tab)) name.className = "dirty";
        const close = document.createElement("button");
        close.className = tab.pinned ? "close pin" : "close";
        if (tab.pinned) {
          close.append(dependencies.icon("pin"));
          close.title = "Desafixar";
          close.setAttribute("aria-label", `Desafixar ${dependencies.tabName(tab)}`);
          close.onclick = (event) => {
            event.stopPropagation();
            dependencies.togglePin?.(tab.id);
          };
        } else {
          close.append(dependencies.icon("window-close"));
          close.title = "Fechar (Ctrl+Q)";
          close.setAttribute("aria-label", `Fechar ${dependencies.tabName(tab)}`);
          close.onclick = (event) => {
            event.stopPropagation();
            void dependencies.closeTab(tab.id);
          };
        }
        name.prepend(dependencies.icon("file-code"));
        element.append(name, close);
        name.onclick = () => dependencies.activate(tab.id);
        element.onauxclick = (event) => event.button === 1 && void dependencies.closeTab(tab.id);
        element.ondblclick = () => dependencies.keepTab?.(tab.id);
        element.oncontextmenu = (event) => {
          if (!dependencies.tabMenu) return;
          event.preventDefault();
          dependencies.tabMenu(tab, event.clientX, event.clientY);
        };
        name.onkeydown = (event) => {
          if (!dependencies.tabMenu) return;
          if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) {
            event.preventDefault();
            const box = element.getBoundingClientRect();
            dependencies.tabMenu(tab, box.left, box.bottom);
          }
        };
        if (dependencies.moveTab) {
          const move = dependencies.moveTab;
          element.draggable = true;
          element.ondragstart = (event) => {
            event.dataTransfer?.setData(TAB_DRAG_TYPE, String(tab.id));
            if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
            element.classList.add("dragging");
          };
          element.ondragend = () => element.classList.remove("dragging");
          element.ondragover = (event) => {
            if (!event.dataTransfer?.types.includes(TAB_DRAG_TYPE)) return;
            event.preventDefault();
            const box = element.getBoundingClientRect();
            const after = event.clientX > box.left + box.width / 2;
            element.classList.toggle("drop-before", !after);
            element.classList.toggle("drop-after", after);
          };
          element.ondragleave = () => element.classList.remove("drop-before", "drop-after");
          element.ondrop = (event) => {
            element.classList.remove("drop-before", "drop-after");
            const id = Number(event.dataTransfer?.getData(TAB_DRAG_TYPE));
            if (!id) return;
            event.preventDefault();
            const box = element.getBoundingClientRect();
            move(id, tab.id, event.clientX > box.left + box.width / 2);
          };
        }
        return element;
      }),
      add,
    );
    const tab = dependencies.tabs().find(({ id }) => id === activeId);
    const title = tab
      ? dependencies.tabName(tab)
      : activeId === dependencies.homeId
        ? "Início"
        : activeId === dependencies.helpId
          ? "Ajuda"
          : "";
    document.title = title ? `${title} — Ferro Studio` : "Ferro Studio";
  }

  return { render };
}
