// Editor dividido (Ctrl+\): uma segunda aba à vista ao lado da ativa.
//
// Só a aba ativa vive no editor principal, que é o ligado a salvar, executar,
// diagnósticos, prévia Rust e designer. O painel ao lado mostra outra aba
// apenas para leitura; clicar nele troca as duas de lugar sem mexer nas
// posições: o editor principal passa a ocupar o lado clicado e recebe a aba
// dele, e o painel ao lado fica com a aba que estava ativa. Assim nenhuma aba
// fica em dois editores ao mesmo tempo.

import { EditorState, type Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import type { Tab } from "../state/tab";
import { createSplitOrientation, splitOrientationButtonState } from "./split-orientation";

export interface SplitEditorDependencies {
  /** `.editor-area`: o editor principal e o painel ao lado ficam nela. */
  area: HTMLElement;
  mainView: EditorView;
  tabs: () => Tab[];
  activeId: () => number;
  activate: (id: number) => void;
  /** Extensões de exibição (realce e números de linha), sem linter nem eventos. */
  extensions: (tab: Tab) => Extension[];
  tabName: (tab: Tab) => string;
  /** O painel abriu, fechou ou trocou de aba: redesenha a faixa de abas. */
  changed: () => void;
  setStatus: (message: string, kind?: "error" | "ok") => void;
}

/** Ordem dos filhos da `.editor-area` dividida: principal e lateral nas pontas, o resto depois. */
const LEFT = "1";
const RIGHT = "3";

export function createSplitEditor(dependencies: SplitEditorDependencies) {
  let secondaryId: number | null = null;
  let mainOnLeft = true;
  /** Aba ativa antes da atual: a que abre ao lado com Ctrl+\. */
  let previousId: number | null = null;
  let renderedDoc: unknown = null;
  const orientation = createSplitOrientation();

  const pane = document.createElement("section");
  pane.id = "editor-secondary";
  pane.className = "editor editor-secondary";
  pane.hidden = true;
  pane.setAttribute("aria-label", "Editor ao lado");
  const header = document.createElement("header");
  header.className = "editor-secondary-header";
  const title = document.createElement("span");
  title.className = "editor-secondary-title";
  const direction = document.createElement("button");
  direction.type = "button";
  direction.className = "editor-secondary-orientation";
  direction.textContent = "↕";
  direction.setAttribute("aria-pressed", "false");
  function updateOrientation() {
    const state = splitOrientationButtonState(orientation.current());
    direction.title = state.title;
    direction.setAttribute("aria-label", state.label);
    direction.setAttribute("aria-pressed", String(state.pressed));
    direction.textContent = orientation.current() === "side-by-side" ? "↕" : "↔";
    dependencies.area.classList.toggle("split-stacked", orientation.current() === "stacked");
  }
  const close = document.createElement("button");
  close.type = "button";
  close.className = "editor-secondary-close";
  close.textContent = "×";
  close.title = "Fechar a divisão (Ctrl+\\)";
  close.setAttribute("aria-label", "Fechar a divisão do editor");
  header.append(title, direction, close);
  const host = document.createElement("div");
  host.className = "editor-secondary-host";
  host.title = "Clique para editar esta aba";
  pane.append(header, host);
  const view = new EditorView({ parent: host });
  dependencies.area.append(pane);

  const tabById = (id: number | null) => dependencies.tabs().find((tab) => tab.id === id);
  const activeTab = () => tabById(dependencies.activeId());

  function placeSlots() {
    const main = mainOnLeft ? LEFT : RIGHT;
    const side = mainOnLeft ? RIGHT : LEFT;
    for (const id of ["editor", "design-surface"]) {
      const element = document.getElementById(id);
      if (element) element.style.order = pane.hidden ? "" : main;
    }
    pane.style.order = pane.hidden ? "" : side;
    pane.classList.toggle("is-left", !mainOnLeft);
  }

  function hide() {
    secondaryId = null;
    renderedDoc = null;
    pane.hidden = true;
    dependencies.area.classList.remove("split");
    orientation.reset();
    updateOrientation();
    mainOnLeft = true;
    placeSlots();
    dependencies.changed();
  }

  /** Mostra a aba lateral; fecha a divisão se ela sumiu. */
  function render(force = false) {
    if (secondaryId === null) return;
    const tab = tabById(secondaryId);
    if (!tab || tab.id === dependencies.activeId()) {
      hide();
      return;
    }
    if (force || renderedDoc !== tab.state.doc) {
      view.setState(EditorState.create({
        doc: tab.state.doc,
        selection: tab.state.selection,
        extensions: dependencies.extensions(tab),
      }));
      renderedDoc = tab.state.doc;
    }
    title.textContent = dependencies.tabName(tab);
    pane.title = tab.path ?? "";
    pane.hidden = false;
    dependencies.area.classList.add("split");
    placeSlots();
  }

  /** Põe `id` ao lado da aba ativa. */
  function show(id: number) {
    if (!tabById(id) || id === dependencies.activeId()) return;
    const changed = secondaryId !== id;
    secondaryId = id;
    render(true);
    if (changed) dependencies.changed();
  }

  function open() {
    const active = activeTab();
    if (!active) {
      dependencies.setStatus("Abra um arquivo para dividir o editor.", "error");
      return;
    }
    const candidate = tabById(previousId) && previousId !== active.id
      ? previousId
      : dependencies.tabs().find((tab) => tab.id !== active.id)?.id ?? null;
    if (candidate === null) {
      dependencies.setStatus("Abra outro arquivo para vê-lo ao lado deste.", "error");
      return;
    }
    show(candidate);
  }

  /** "Abrir ao lado" de uma aba: a ativa vai para o lado e a anterior volta ao principal. */
  function openToSide(id: number) {
    const active = activeTab();
    if (!active) return;
    if (id !== active.id) {
      show(id);
      return;
    }
    const other = (tabById(previousId) && previousId !== id ? previousId : null)
      ?? dependencies.tabs().find((tab) => tab.id !== id)?.id;
    if (other === undefined || other === null) return;
    secondaryId = id;
    dependencies.activate(other);
    render(true);
    dependencies.changed();
  }

  /** O painel lateral foi clicado: as duas abas trocam de editor, não de lugar. */
  function swap(coords?: { x: number; y: number }) {
    const target = secondaryId;
    const current = activeTab();
    if (target === null || !current) return;
    const mainScroll = dependencies.mainView.scrollDOM.scrollTop;
    const sideScroll = view.scrollDOM.scrollTop;
    secondaryId = current.id;
    mainOnLeft = !mainOnLeft;
    dependencies.activate(target);
    render(true);
    requestAnimationFrame(() => {
      dependencies.mainView.scrollDOM.scrollTop = sideScroll;
      view.scrollDOM.scrollTop = mainScroll;
      if (coords) {
        const position = dependencies.mainView.posAtCoords(coords);
        if (position !== null) dependencies.mainView.dispatch({ selection: { anchor: position } });
      }
      dependencies.mainView.focus();
    });
  }

  host.addEventListener("mousedown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    swap({ x: event.clientX, y: event.clientY });
  });
  direction.addEventListener("click", () => {
    orientation.toggle();
    updateOrientation();
  });
  close.onclick = hide;

  return {
    open,
    close: hide,
    toggle() {
      if (secondaryId === null) open();
      else hide();
    },
    openToSide,
    isOpen: () => secondaryId !== null,
    secondaryId: () => secondaryId,
    /**
     * Antes de ativar `id`: escolher na faixa a aba que está ao lado troca as
     * duas, como clicar no painel.
     */
    beforeActivate(id: number) {
      const current = dependencies.activeId();
      if (current > 0 && current !== id) previousId = current;
      if (secondaryId !== null && id === secondaryId && current > 0 && tabById(current)) {
        secondaryId = current;
        mainOnLeft = !mainOnLeft;
      }
    },
    /** Depois de ativar ou redesenhar as abas: mantém o painel coerente. */
    refresh: () => render(),
    /** O tema ou as preferências mudaram: refaz o painel com as extensões novas. */
    restyle: () => render(true),
  };
}
