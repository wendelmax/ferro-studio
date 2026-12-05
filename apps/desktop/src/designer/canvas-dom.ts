/**
 * Monta o DOM do canvas a partir de {@link CanvasModel}. Só usa
 * `createElement` e `textContent` (nada de HTML bruto), como o renderizador da
 * prévia visual. Os controles são desenhados com elementos inertes (`div` e
 * `span`), não com `button` ou `input` reais: no designer, clicar seleciona o
 * controle em vez de acioná-lo.
 */
import { tableCells, type CanvasBox, type CanvasModel, type TextRun } from "../../../shared/designer/canvas-model.ts";

const LABELS: Record<string, string> = {
  Temporizador: "Temporizador",
  DialogoArquivo: "Diálogo de arquivo",
  Menu: "Menu",
  MenuContexto: "Menu de contexto",
};

/** Escreve o texto num único `span`, para que o layout flexível do controle não separe os pedaços. */
function runs(parent: HTMLElement, text: readonly TextRun[]): void {
  const wrapper = document.createElement("span");
  wrapper.className = "design-text";
  for (const run of text) {
    const span = document.createElement("span");
    span.textContent = run.text;
    if (run.kind === "access") span.className = "design-access-key";
    else if (run.kind === "binding") {
      span.className = "design-binding";
      span.title = "Vínculo: o valor aparece quando o programa roda";
    } else if (run.kind === "sample") {
      span.className = "design-sample";
      span.title = "Valor de exemplo (DadosExemplo): na execução aparece o valor de verdade";
    }
    wrapper.append(span);
  }
  parent.append(wrapper);
}

/** Espaço invisível do tamanho do conteúdo da `Rolagem`, para as barras aparecerem. */
export function scrollSpace([width, height]: [number | null, number | null]): HTMLElement {
  const space = document.createElement("div");
  space.className = "scroll-space";
  space.setAttribute("aria-hidden", "true");
  space.style.width = `${width ?? 1}px`;
  space.style.height = `${height ?? 1}px`;
  return space;
}

/** Posição do valor entre o mínimo e o máximo, de 0 a 100. */
function percent(value: number, min: number, max: number): number {
  if (max <= min) return 0;
  return Math.min(100, Math.max(0, ((value - min) / (max - min)) * 100));
}

function content(element: HTMLElement, box: CanvasBox): void {
  switch (box.kind) {
    case "label":
    case "button":
      if (box.text) runs(element, box.text);
      break;
    case "checkbox":
    case "radio": {
      const mark = document.createElement("span");
      mark.className = "design-check-mark";
      mark.setAttribute("aria-hidden", "true");
      mark.textContent = box.kind === "checkbox" ? (box.checked ? "☑" : "☐") : box.checked ? "◉" : "○";
      element.append(mark);
      if (box.text) runs(element, box.text);
      break;
    }
    case "switch": {
      const track = document.createElement("span");
      track.className = `design-switch-track${box.checked ? " is-on" : ""}`;
      track.setAttribute("aria-hidden", "true");
      element.append(track);
      if (box.text) runs(element, box.text);
      break;
    }
    case "slider": {
      const [min, max] = box.range;
      const fill = document.createElement("span");
      fill.className = "design-slider-track";
      const handle = document.createElement("span");
      handle.className = "design-slider-handle";
      handle.style.left = `${percent(box.value, min, max)}%`;
      fill.append(handle);
      element.append(fill);
      break;
    }
    case "spinbox": {
      const value = document.createElement("span");
      value.textContent = String(box.value);
      const arrows = document.createElement("span");
      arrows.className = "design-combo-arrow";
      arrows.setAttribute("aria-hidden", "true");
      arrows.textContent = "⇕";
      element.append(value, arrows);
      break;
    }
    case "progress": {
      const bar = document.createElement("span");
      bar.className = `design-progress-bar${box.busy ? " is-busy" : ""}`;
      bar.style.width = box.busy ? "35%" : `${percent(box.value, 0, 100)}%`;
      element.append(bar);
      break;
    }
    case "spinner": {
      const ring = document.createElement("span");
      ring.className = `design-spinner-ring${box.busy ? " is-busy" : ""}`;
      ring.setAttribute("aria-hidden", "true");
      element.append(ring);
      break;
    }
    case "date":
    case "time": {
      const value = document.createElement("span");
      value.textContent = box.stamp?.shown ?? "";
      const button = document.createElement("span");
      button.className = "design-picker-button";
      button.setAttribute("aria-hidden", "true");
      button.textContent = "…";
      element.append(value, button);
      break;
    }
    case "tabs": {
      // Clicar no título seleciona a aba (e o designer passa a mostrá-la).
      const strip = document.createElement("div");
      strip.className = "design-tab-strip";
      box.pages.forEach((page, index) => {
        const title = document.createElement("span");
        title.className = `design-tab-title${index === box.selected ? " is-current" : ""}`;
        title.dataset.path = page.path;
        runs(title, page.title);
        strip.append(title);
      });
      element.append(strip);
      break;
    }
    case "scroll":
      if (box.content) element.append(scrollSpace(box.content));
      break;
    case "table": {
      const table = document.createElement("div");
      table.className = "design-table-grid";
      table.style.gridTemplateColumns = `repeat(${Math.max(box.columns.length, 1)}, minmax(0, 1fr))`;
      for (const column of box.columns) {
        const head = document.createElement("span");
        head.className = "design-table-head";
        head.textContent = column;
        table.append(head);
      }
      for (const row of box.items) {
        const cells = tableCells(row);
        for (let index = 0; index < Math.max(box.columns.length, 1); index++) {
          const cell = document.createElement("span");
          cell.className = "design-table-cell";
          cell.textContent = cells[index] ?? "";
          table.append(cell);
        }
      }
      element.append(table);
      break;
    }
    case "group":
      if (box.text) {
        const legend = document.createElement("span");
        legend.className = "design-panel-title";
        runs(legend, box.text);
        element.append(legend);
      }
      break;
    case "textbox":
      if (box.text) runs(element, box.text);
      else if (box.placeholder) {
        const placeholder = document.createElement("span");
        placeholder.className = "design-placeholder";
        placeholder.textContent = box.placeholder;
        element.append(placeholder);
      }
      break;
    case "list":
      for (const item of box.items) {
        const row = document.createElement("div");
        row.className = "design-list-item";
        row.textContent = item;
        element.append(row);
      }
      break;
    case "combo": {
      const value = document.createElement("span");
      value.textContent = box.items[0] ?? "";
      const arrow = document.createElement("span");
      arrow.className = "design-combo-arrow";
      arrow.setAttribute("aria-hidden", "true");
      arrow.textContent = "▾";
      element.append(value, arrow);
      break;
    }
    case "image":
      if (box.imageUrl) {
        const image = document.createElement("img");
        image.className = "design-image-preview";
        image.src = box.imageUrl;
        image.alt = box.name ?? "";
        element.append(image);
      } else if (box.text) runs(element, box.text);
      break;
    case "panel":
      if (box.text) {
        const legend = document.createElement("span");
        legend.className = "design-panel-title";
        runs(legend, box.text);
        element.append(legend);
      }
      break;
  }
}

function describe(box: CanvasBox): string {
  return box.name ? `${box.name} (${box.tag})` : box.tag;
}

function build(box: CanvasBox): HTMLElement {
  const element = document.createElement("div");
  element.className = `design-el design-${box.kind}${box.disabled ? " is-disabled" : ""}`;
  for (const [property, value] of Object.entries(box.style)) element.style.setProperty(property, value);
  if (box.path !== null) {
    element.dataset.path = box.path;
    element.title = describe(box);
  }
  content(element, box);
  for (const child of box.children) element.append(build(child));
  return element;
}

/** Janela desenhada, com a barra de título, e a faixa de componentes abaixo dela. */
export function renderCanvas(model: CanvasModel): HTMLElement {
  const frame = document.createElement("div");
  frame.className = "design-frame";

  const titleBar = document.createElement("div");
  titleBar.className = "design-title-bar";
  titleBar.dataset.path = "";
  runs(titleBar, model.title.length ? model.title : [{ text: "Janela", kind: "plain" }]);

  const window = build(model.window);
  window.classList.add("design-window");
  if (model.window.tag === "Cena") window.classList.add("design-scene");
  if (model.title.length) frame.append(titleBar);
  if (model.menuBar) {
    // A barra de menus: clicar num item seleciona o <ItemMenu>.
    const bar = document.createElement("div");
    bar.className = "design-menu-bar";
    for (const entry of model.menuBar) {
      const item = document.createElement("span");
      item.className = "design-menu-title";
      item.dataset.path = entry.path;
      item.textContent = entry.title || "(sem texto)";
      item.title = entry.children.length
        ? `${entry.title}: ${entry.children.filter((child) => !child.separator).map((child) => child.title).join(", ")}`
        : entry.title;
      bar.append(item);
    }
    frame.append(bar);
  }
  frame.append(window);

  if (model.components.length) {
    const tray = document.createElement("div");
    tray.className = "design-components";
    tray.setAttribute("aria-label", "Componentes sem aparência");
    for (const component of model.components) {
      const chip = document.createElement("div");
      chip.className = "design-el design-component";
      chip.dataset.path = component.path;
      chip.textContent = component.name ?? LABELS[component.tag] ?? component.tag;
      chip.title = `${LABELS[component.tag] ?? component.tag}: não aparece na tela`;
      tray.append(chip);
    }
    frame.append(tray);
  }
  return frame;
}

/** Destaca o elemento selecionado no canvas. */
export function markSelection(frame: HTMLElement, path: string | null): void {
  for (const selected of frame.querySelectorAll(".is-selected")) selected.classList.remove("is-selected");
  if (path === null) return;
  const target = path === "" ? frame.querySelector(".design-window") : frame.querySelector(`[data-path="${CSS.escape(path)}"]`);
  target?.classList.add("is-selected");
}
