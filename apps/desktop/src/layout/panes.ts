// Divisórias redimensionáveis (explorador, painel inferior e utilitários) e
// modo de editor expandido. Os tamanhos são frações do espaço disponível,
// salvas por workspace.

import { $ } from "../dom.ts";
import { setIcon } from "../icons.ts";
import {
  calculateSidePaneMinimums,
  clampPaneSize,
  DEFAULT_PANE_LAYOUT,
  DEFAULT_PANEL_PLACEMENT,
  loadPaneLayout,
  loadPanelPlacement,
  normalizePaneLayout,
  type PaneLayout,
  type PanelPlacement,
  resetPaneLayout,
  resizePaneForKey,
  savePaneLayout,
  savePanelPlacement,
} from "./pane-layout.ts";

type Orientation = "horizontal" | "vertical";
type Bounds = { minimum: number; maximum: number; available: number };
type AppliedSize = Bounds & { size: number };

export interface PaneLayoutOptions {
  /** Chave das preferências do workspace da aba ativa. */
  preferenceKey: () => string | undefined;
  /** Expandir o editor e abrir utilitários só fazem sentido com uma aba aberta. */
  hasActiveTab: () => boolean;
}

function loadSavedPaneLayout(preferenceKey?: string): PaneLayout {
  try {
    return loadPaneLayout(localStorage, preferenceKey);
  } catch {
    return { ...DEFAULT_PANE_LAYOUT };
  }
}

function setSeparatorValue(
  separator: HTMLElement,
  value: number,
  bounds: { minimum: number; maximum: number },
) {
  separator.setAttribute("aria-valuemin", String(Math.round(bounds.minimum)));
  separator.setAttribute("aria-valuemax", String(Math.round(bounds.maximum)));
  separator.setAttribute("aria-valuenow", String(Math.round(value)));
}

function installPointerResize(
  separator: HTMLElement,
  orientationOf: Orientation | (() => Orientation),
  readSize: () => number,
  applySize: (size: number) => AppliedSize,
  onCommit: (size: number, available: number) => void,
  deltaSign: 1 | -1,
) {
  separator.addEventListener("pointerdown", (start) => {
    if (start.button !== 0) return;
    separator.setPointerCapture(start.pointerId);
    const orientation = typeof orientationOf === "function" ? orientationOf() : orientationOf;
    const origin = orientation === "horizontal" ? start.clientY : start.clientX;
    const initial = readSize();
    const move = (event: PointerEvent) => {
      const coordinate = orientation === "horizontal" ? event.clientY : event.clientX;
      applySize(initial + (coordinate - origin) * deltaSign);
    };
    const finish = () => {
      const bounds = applySize(readSize());
      onCommit(bounds.size, bounds.available);
      separator.removeEventListener("pointermove", move);
      separator.removeEventListener("pointerup", finish);
      separator.removeEventListener("pointercancel", finish);
      separator.removeEventListener("lostpointercapture", finish);
    };
    separator.addEventListener("pointermove", move);
    separator.addEventListener("pointerup", finish, { once: true });
    separator.addEventListener("pointercancel", finish, { once: true });
    separator.addEventListener("lostpointercapture", finish, { once: true });
  });
}

function installKeyboardResize(
  separator: HTMLElement,
  orientationOf: Orientation | (() => Orientation),
  readSize: () => number,
  applySize: (size: number) => AppliedSize,
  onCommit: (size: number, available: number) => void,
  direction: 1 | -1,
) {
  separator.addEventListener("keydown", (event) => {
    const orientation = typeof orientationOf === "function" ? orientationOf() : orientationOf;
    const bounds = applySize(readSize());
    const next = resizePaneForKey(event.key, orientation, direction, bounds.size, bounds);
    if (next === null) return;
    event.preventDefault();
    const updated = applySize(next);
    onCommit(updated.size, updated.available);
  });
}

export function mountPaneLayout(options: PaneLayoutOptions) {
  const panel = document.querySelector<HTMLElement>(".panel")!;
  const bottomSplitter = $("splitter");
  const explorer = $("workspace-explorer");
  const explorerSplitter = $("workspace-explorer-splitter");
  const utilities = $("utilities");
  const utilitiesSplitter = $("utilities-splitter");

  const workspace = panel.parentElement as HTMLElement;

  let layout = loadSavedPaneLayout();
  let placement: PanelPlacement = (() => {
    try {
      return loadPanelPlacement(localStorage);
    } catch {
      return { ...DEFAULT_PANEL_PLACEMENT };
    }
  })();
  /** Maximizado: o painel ocupa o lugar do editor até restaurar; não é salvo. */
  let maximized = false;
  const panelRight = () => placement.position === "right";

  function paneChromeWidth() {
    const rail =
      $("code").querySelector<HTMLElement>(".activity-rail")?.getBoundingClientRect().width || 56;
    const editorMinimum = 100;
    return rail + editorMinimum;
  }

  function sideMinimums(available: number) {
    return calculateSidePaneMinimums(
      available,
      paneChromeWidth(),
      explorerSplitter.offsetWidth || 8,
      utilitiesSplitter.offsetWidth || 8,
      !explorer.hidden,
      !utilities.hidden,
    );
  }

  function explorerBounds(): Bounds {
    const available = Math.max(1, $("code").clientWidth || window.innerWidth);
    const minimum = sideMinimums(available).explorer;
    const utilitiesWidth = utilities.hidden ? 0 : utilities.getBoundingClientRect().width;
    const maximum = Math.max(
      minimum,
      Math.min(
        420,
        available * 0.42,
        available -
          paneChromeWidth() -
          (explorer.hidden ? 0 : explorerSplitter.offsetWidth) -
          (utilities.hidden ? 0 : utilitiesSplitter.offsetWidth) -
          utilitiesWidth,
      ),
    );
    return { minimum, maximum, available };
  }

  function bottomBounds(): Bounds {
    const available = Math.max(280, panel.parentElement?.clientHeight || window.innerHeight - 100);
    const minimum = 90;
    const maximum = Math.max(minimum, Math.min(available - 90, available * 0.65));
    return { minimum, maximum, available };
  }

  function utilitiesBounds(): Bounds {
    const available = Math.max(1, $("code").clientWidth || window.innerWidth);
    const minimum = sideMinimums(available).utilities;
    const explorerWidth = explorer.hidden ? 0 : explorer.getBoundingClientRect().width;
    const maximum = Math.max(
      minimum,
      Math.min(
        available * 0.55,
        720,
        available -
          paneChromeWidth() -
          (explorer.hidden ? 0 : explorerSplitter.offsetWidth) -
          (utilities.hidden ? 0 : utilitiesSplitter.offsetWidth) -
          explorerWidth,
      ),
    );
    return { minimum, maximum, available };
  }

  function applyExplorer(width = layout.explorer * explorerBounds().available): AppliedSize {
    const bounds = explorerBounds();
    const size = clampPaneSize(width, bounds.minimum, bounds.maximum);
    explorer.style.minWidth = `${bounds.minimum}px`;
    explorer.style.flexBasis = `${size}px`;
    setSeparatorValue(explorerSplitter, size, bounds);
    return { size, ...bounds };
  }

  function sideBounds(): Bounds {
    const available = Math.max(1, workspace.clientWidth || window.innerWidth);
    const minimum = Math.min(240, available * 0.4);
    const maximum = Math.max(minimum, Math.min(available - 260, available * 0.7));
    return { minimum, maximum, available };
  }

  function applySide(width = layout.side * sideBounds().available): AppliedSize {
    const bounds = sideBounds();
    const size = clampPaneSize(width, bounds.minimum, bounds.maximum);
    panel.style.flex = "";
    workspace.style.setProperty("--panel-side-width", `${size}px`);
    setSeparatorValue(bottomSplitter, size, bounds);
    return { size, ...bounds };
  }

  function applyBottom(height = layout.bottom * bottomBounds().available): AppliedSize {
    const bounds = bottomBounds();
    const size = clampPaneSize(height, bounds.minimum, bounds.maximum);
    panel.style.flex = `0 0 ${size}px`;
    setSeparatorValue(bottomSplitter, size, bounds);
    return { size, ...bounds };
  }

  function applyUtilities(width = layout.utilities * utilitiesBounds().available): AppliedSize {
    const bounds = utilitiesBounds();
    const size = clampPaneSize(width, bounds.minimum, bounds.maximum);
    utilities.style.minWidth = `${bounds.minimum}px`;
    utilities.style.flex = `0 0 ${size}px`;
    setSeparatorValue(utilitiesSplitter, size, bounds);
    return { size, ...bounds };
  }

  function persist() {
    try {
      savePaneLayout(localStorage, layout, options.preferenceKey());
    } catch {
      // A configuração permanece ativa enquanto a janela estiver aberta.
    }
  }

  function installPaneResize(
    separator: HTMLElement,
    orientation: Orientation,
    readSize: () => number,
    applySize: (size: number) => AppliedSize,
    key: keyof PaneLayout,
    direction: 1 | -1,
  ) {
    const commit = (size: number, available: number) => {
      layout = normalizePaneLayout({ ...layout, [key]: size / available });
      persist();
    };
    installPointerResize(separator, orientation, readSize, applySize, commit, direction);
    installKeyboardResize(separator, orientation, readSize, applySize, commit, direction);
  }

  function persistPlacement() {
    try {
      savePanelPlacement(localStorage, placement);
    } catch {
      // Vale enquanto a janela estiver aberta.
    }
  }

  /** Mostra, oculta, maximiza ou move o painel conforme `placement` e `maximized`. */
  function applyPlacement() {
    const right = panelRight();
    const expanded = $("code").classList.contains("expanded");
    const hidden = !placement.visible || expanded;
    if (hidden) maximized = false;
    workspace.classList.toggle("panel-right", right);
    workspace.classList.toggle("panel-hidden", hidden);
    workspace.classList.toggle("panel-maximized", maximized);
    panel.hidden = hidden;
    bottomSplitter.hidden = hidden || maximized;
    bottomSplitter.setAttribute("aria-orientation", right ? "vertical" : "horizontal");
    bottomSplitter.setAttribute(
      "aria-keyshortcuts",
      right ? "ArrowLeft ArrowRight Home End" : "ArrowUp ArrowDown Home End",
    );
    bottomSplitter.setAttribute(
      "aria-label",
      right ? "Redimensionar painel lateral" : "Redimensionar painel inferior",
    );
    if (!right) workspace.style.removeProperty("--panel-side-width");

    const position = document.getElementById("panel-position");
    if (position) {
      const label = right ? "Mover o painel para baixo" : "Mover o painel para a direita";
      position.title = label;
      position.setAttribute("aria-label", label);
      const glyph = position.querySelector<HTMLElement>("[data-icon]");
      if (glyph) setIcon(glyph, right ? "panel-bottom" : "panel-right");
    }
    const maximize = document.getElementById("panel-maximize");
    if (maximize) {
      const label = maximized ? "Restaurar o tamanho do painel" : "Maximizar o painel";
      maximize.title = label;
      maximize.setAttribute("aria-label", label);
      maximize.setAttribute("aria-pressed", String(maximized));
      const glyph = maximize.querySelector<HTMLElement>("[data-icon]");
      if (glyph) setIcon(glyph, maximized ? "minimize-2" : "maximize-2");
    }
    if (!hidden && !maximized) {
      if (right) applySide();
      else applyBottom();
    }
  }

  function setPanelVisible(visible: boolean) {
    if (visible && $("code").classList.contains("expanded")) setExpanded(false);
    if (placement.visible === visible) {
      applyPlacement();
      return;
    }
    placement = { ...placement, visible };
    if (!visible) maximized = false;
    persistPlacement();
    applyPlacement();
  }

  /** Reaplica os tamanhos dos painéis visíveis. */
  function applyAll() {
    applyPlacement();
    if (!explorer.hidden) applyExplorer();
    if (!utilities.hidden) applyUtilities();
  }

  function toggleExpanded() {
    if (!options.hasActiveTab()) return;
    setExpanded(!$("code").classList.contains("expanded"));
  }

  function setExpanded(expanded: boolean) {
    $("code").classList.toggle("expanded", expanded);
    $("btn-unexpand").hidden = !expanded;
    applyPlacement();
  }

  function showUtilities(visible: boolean) {
    if (visible && $("code").classList.contains("expanded")) toggleExpanded();
    utilities.hidden = utilitiesSplitter.hidden = !visible;
    $("btn-utilities").setAttribute("aria-expanded", String(visible));
    if (visible) {
      if (!explorer.hidden) applyExplorer();
      applyUtilities();
    } else if (!explorer.hidden) applyExplorer();
  }

  function setExplorerVisible(visible: boolean) {
    if (visible && $("code").classList.contains("expanded")) toggleExpanded();
    explorer.hidden = !visible;
    explorerSplitter.hidden = !visible;
    $("btn-explorer").setAttribute("aria-expanded", String(visible));
    if (visible) {
      applyExplorer();
      if (!utilities.hidden) applyUtilities();
    } else if (!utilities.hidden) applyUtilities();
  }

  installPaneResize(
    explorerSplitter,
    "vertical",
    () => explorer.getBoundingClientRect().width,
    applyExplorer,
    "explorer",
    1,
  );
  // A mesma divisória serve o painel embaixo (altura) e à direita (largura).
  {
    const commit = (size: number, available: number) => {
      layout = normalizePaneLayout({
        ...layout,
        [panelRight() ? "side" : "bottom"]: size / available,
      });
      persist();
    };
    const orientation = (): Orientation => (panelRight() ? "vertical" : "horizontal");
    const readSize = () =>
      panelRight() ? panel.getBoundingClientRect().width : panel.getBoundingClientRect().height;
    const apply = (size: number) => (panelRight() ? applySide(size) : applyBottom(size));
    installPointerResize(bottomSplitter, orientation, readSize, apply, commit, -1);
    installKeyboardResize(bottomSplitter, orientation, readSize, apply, commit, -1);
  }
  installPaneResize(
    utilitiesSplitter,
    "vertical",
    () => utilities.getBoundingClientRect().width,
    applyUtilities,
    "utilities",
    -1,
  );
  applyPlacement();
  window.addEventListener("resize", applyAll);
  document.getElementById("panel-close")?.addEventListener("click", () => setPanelVisible(false));
  document.getElementById("panel-maximize")?.addEventListener("click", () => {
    maximized = !maximized;
    applyPlacement();
  });
  document.getElementById("panel-position")?.addEventListener("click", () => {
    placement = { ...placement, position: panelRight() ? "bottom" : "right" };
    maximized = false;
    persistPlacement();
    applyPlacement();
  });

  return {
    /** Carrega os tamanhos salvos para o workspace; `applyAll` os aplica. */
    load(preferenceKey: string | undefined) {
      layout = loadSavedPaneLayout(preferenceKey);
    },
    /** Restaura os tamanhos padrão dos painéis e limpa a preferência salva. */
    reset() {
      try {
        layout = resetPaneLayout(localStorage, options.preferenceKey());
      } catch {
        layout = { ...DEFAULT_PANE_LAYOUT };
      }
      placement = { ...DEFAULT_PANEL_PLACEMENT };
      maximized = false;
      persistPlacement();
      applyAll();
    },
    /** Ctrl+J: mostra ou oculta o painel de Console, Testes, Mensagens e Depuração. */
    togglePanel() {
      setPanelVisible(!placement.visible || $("code").classList.contains("expanded"));
    },
    /** Garante o painel à vista (ao executar, ao abrir Console ou Mensagens…). */
    revealPanel() {
      if (!placement.visible) setPanelVisible(true);
    },
    panelVisible: () => !panel.hidden,
    togglePanelMaximized() {
      if (!placement.visible) setPanelVisible(true);
      maximized = !maximized;
      applyPlacement();
    },
    togglePanelPosition() {
      document.getElementById("panel-position")?.click();
    },
    applyAll,
    applyUtilities,
    setExplorerVisible,
    showUtilities,
    toggleUtilities() {
      if (options.hasActiveTab()) showUtilities(utilities.hidden === true);
    },
    toggleExpanded,
    collapseExpanded() {
      if ($("code").classList.contains("expanded")) setExpanded(false);
    },
    utilitiesVisible: () => !utilities.hidden,
  };
}
