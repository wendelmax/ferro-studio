/**
 * A tela em execução: o mesmo modelo de caixas do canvas (mesmo layout), mas
 * com controles de verdade — botões, campos, caixas de seleção e listas — que
 * avisam os eventos para a VM. Só `createElement` e `textContent`.
 */
import {
  type CanvasBox,
  type CanvasModel,
  type MenuEntry,
  type TextRun,
  tableCells,
} from "./canvas-model.ts";

/** Espaço invisível do tamanho do conteúdo da `Rolagem`, para as barras aparecerem. */
export function scrollSpace([width, height]: [number | null, number | null]): HTMLElement {
  const space = document.createElement("div");
  space.className = "scroll-space";
  space.setAttribute("aria-hidden", "true");
  space.style.width = `${width ?? 1}px`;
  space.style.height = `${height ?? 1}px`;
  return space;
}

/** Evento de um controle, no formato da sessão de execução. */
export type LiveEvent = { control: string; event: string; value?: string | boolean | number };

function plain(text: readonly TextRun[] | null): string {
  return (text ?? []).map((run) => run.text).join("");
}

function runs(parent: HTMLElement, text: readonly TextRun[] | null): void {
  for (const run of text ?? []) {
    const span = document.createElement("span");
    span.textContent = run.text;
    if (run.kind === "access") span.className = "design-access-key";
    parent.append(span);
  }
}

function control(box: CanvasBox, emit: (event: LiveEvent) => void): HTMLElement {
  const name = box.name;
  const send = (event: string, value?: LiveEvent["value"]) => {
    if (name) emit({ control: name, event, value });
  };
  switch (box.kind) {
    case "button": {
      const button = document.createElement("button");
      button.type = "button";
      runs(button, box.text);
      button.disabled = box.disabled;
      button.addEventListener("click", () => send("AoClicar"));
      return button;
    }
    case "textbox": {
      if (box.multiline) {
        const area = document.createElement("textarea");
        area.value = plain(box.text);
        area.placeholder = box.placeholder ?? "";
        area.disabled = box.disabled;
        area.addEventListener("input", () => send("AoAlterar", area.value));
        return area;
      }
      const input = document.createElement("input");
      input.type = "text";
      input.value = plain(box.text);
      input.placeholder = box.placeholder ?? "";
      input.disabled = box.disabled;
      input.addEventListener("input", () => send("AoAlterar", input.value));
      return input;
    }
    case "slider":
    case "spinbox": {
      const input = document.createElement("input");
      input.type = box.kind === "slider" ? "range" : "number";
      input.min = String(box.range[0]);
      input.max = String(box.range[1]);
      input.step = "1";
      input.value = String(box.value);
      input.disabled = box.disabled;
      input.addEventListener("input", () => {
        const number = Number(input.value);
        if (input.value !== "" && Number.isFinite(number)) send("AoAlterar", Math.round(number));
      });
      return input;
    }
    case "switch": {
      const label = document.createElement("label");
      const input = document.createElement("input");
      input.type = "checkbox";
      input.setAttribute("role", "switch");
      input.checked = box.checked;
      input.disabled = box.disabled;
      input.addEventListener("change", () => send("AoAlterar", input.checked));
      label.append(input);
      runs(label, box.text);
      return label;
    }
    case "progress": {
      const progress = document.createElement("progress");
      progress.max = 100;
      if (!box.busy) progress.value = Math.min(100, Math.max(0, box.value));
      return progress;
    }
    case "spinner": {
      const ring = document.createElement("span");
      ring.className = `live-spinner${box.busy ? " is-busy" : ""}`;
      ring.setAttribute("role", "progressbar");
      ring.setAttribute("aria-label", "Ocupado");
      return ring;
    }
    case "date":
    case "time": {
      const input = document.createElement("input");
      input.type = box.kind;
      input.value = box.stamp?.iso ?? "";
      input.disabled = box.disabled;
      input.addEventListener("change", () => {
        if (input.value) send("AoAlterar", input.value);
      });
      return input;
    }
    case "table": {
      const table = document.createElement("table");
      const head = document.createElement("tr");
      for (const column of box.columns) {
        const th = document.createElement("th");
        th.textContent = column;
        head.append(th);
      }
      const thead = document.createElement("thead");
      thead.append(head);
      const body = document.createElement("tbody");
      box.items.forEach((row, index) => {
        const tr = document.createElement("tr");
        tr.tabIndex = 0;
        if (index === box.selected) tr.className = "is-selected";
        for (const cell of tableCells(row)) {
          const td = document.createElement("td");
          td.textContent = cell;
          tr.append(td);
        }
        const choose = () => {
          if (!box.disabled) send("AoSelecionar", index);
        };
        tr.addEventListener("click", choose);
        tr.addEventListener("keydown", (event) => {
          if (event.key === "Enter" || event.key === " ") choose();
        });
        body.append(tr);
      });
      table.append(thead, body);
      return table;
    }
    case "checkbox":
    case "radio": {
      const label = document.createElement("label");
      const input = document.createElement("input");
      input.type = box.kind;
      input.checked = box.checked;
      input.disabled = box.disabled;
      input.addEventListener("change", () => send("AoAlterar", input.checked));
      label.append(input);
      runs(label, box.text);
      return label;
    }
    case "combo":
    case "list": {
      const select = document.createElement("select");
      if (box.kind === "list") select.size = Math.max(2, box.items.length);
      for (const item of box.items) {
        const option = document.createElement("option");
        option.textContent = item;
        select.append(option);
      }
      select.selectedIndex = box.selected;
      select.disabled = box.disabled;
      select.addEventListener("change", () => send("AoSelecionar", select.selectedIndex));
      return select;
    }
    case "label":
    case "image": {
      const span = document.createElement("span");
      runs(span, box.text);
      return span;
    }
    default:
      return document.createElement("span");
  }
}

const CONTROLS = new Set([
  "button",
  "textbox",
  "checkbox",
  "radio",
  "combo",
  "list",
  "label",
  "image",
  "slider",
  "spinbox",
  "switch",
  "progress",
  "spinner",
  "table",
  "date",
  "time",
]);

/** Lista de opções de um menu, para a barra e para o menu de contexto. */
function menuList(
  entries: readonly MenuEntry[],
  emit: (event: LiveEvent) => void,
  close: () => void,
): HTMLElement {
  const list = document.createElement("div");
  list.className = "live-menu";
  list.setAttribute("role", "menu");
  for (const entry of entries) {
    if (entry.separator) {
      const line = document.createElement("hr");
      line.className = "live-menu-separator";
      list.append(line);
      continue;
    }
    const item = document.createElement("button");
    item.type = "button";
    item.setAttribute("role", "menuitem");
    item.className = "live-menu-item";
    item.textContent = entry.title;
    item.disabled = !entry.enabled;
    if (entry.children.length) {
      // Submenu: abre ao lado, ao passar o mouse ou focar.
      const wrapper = document.createElement("div");
      wrapper.className = "live-submenu";
      item.textContent = `${entry.title} ▸`;
      wrapper.append(item, menuList(entry.children, emit, close));
      list.append(wrapper);
      continue;
    }
    item.addEventListener("click", () => {
      close();
      if (entry.name) emit({ control: entry.name, event: "AoClicar" });
    });
    list.append(item);
  }
  return list;
}

let openPopup: HTMLElement | null = null;

function closePopup() {
  openPopup?.remove();
  openPopup = null;
}

/** Abre um menu solto (o de contexto, ou um da barra) na posição dada. */
function popup(
  entries: readonly MenuEntry[],
  x: number,
  y: number,
  emit: (event: LiveEvent) => void,
) {
  closePopup();
  const menu = menuList(entries, emit, closePopup);
  menu.classList.add("live-menu-popup");
  menu.style.left = `${x}px`;
  menu.style.top = `${y}px`;
  document.body.append(menu);
  openPopup = menu;
  menu.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  const dismiss = (event: Event) => {
    if (event instanceof KeyboardEvent && event.key !== "Escape") return;
    if (event instanceof MouseEvent && menu.contains(event.target as Node)) return;
    closePopup();
    document.removeEventListener("mousedown", dismiss, true);
    document.removeEventListener("keydown", dismiss, true);
  };
  document.addEventListener("mousedown", dismiss, true);
  document.addEventListener("keydown", dismiss, true);
}

function build(
  box: CanvasBox,
  emit: (event: LiveEvent) => void,
  menus: CanvasModel["contextMenus"] = [],
): HTMLElement {
  const element = document.createElement("div");
  const contextMenu = box.name ? menus.find((menu) => menu.target === box.name) : undefined;
  if (contextMenu) {
    element.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      popup(contextMenu.items, event.clientX, event.clientY, emit);
    });
  }
  element.className = `live-el live-${box.kind}`;
  for (const [property, value] of Object.entries(box.style)) {
    if (property === "opacity") continue;
    element.style.setProperty(property, value);
  }
  if (box.hidden) element.style.display = "none";
  if (box.name) element.dataset.name = box.name;
  if (CONTROLS.has(box.kind)) element.append(control(box, emit));
  if (box.kind === "tabs") {
    const strip = document.createElement("div");
    strip.className = "live-tab-strip";
    strip.setAttribute("role", "tablist");
    box.pages.forEach((page, index) => {
      const tab = document.createElement("button");
      tab.type = "button";
      tab.setAttribute("role", "tab");
      tab.setAttribute("aria-selected", String(index === box.selected));
      tab.className = index === box.selected ? "is-current" : "";
      runs(tab, page.title);
      tab.addEventListener("click", () => {
        if (box.name && index !== box.selected)
          emit({ control: box.name, event: "AoSelecionar", value: index });
      });
      strip.append(tab);
    });
    element.append(strip);
  }
  if (box.kind === "scroll" && box.content) element.append(scrollSpace(box.content));
  if ((box.kind === "panel" || box.kind === "group") && box.text) {
    const legend = document.createElement("span");
    legend.className = "live-panel-title";
    runs(legend, box.text);
    element.append(legend);
  }
  for (const child of box.children) element.append(build(child, emit, menus));
  return element;
}

/** A janela em execução (sem a barra de título: ela é a do sistema). */
export function renderLive(model: CanvasModel, emit: (event: LiveEvent) => void): HTMLElement {
  const window = build(model.window, emit, model.contextMenus);
  window.classList.add("live-window");
  if (!model.menuBar) return window;
  // Com <Menu>, a barra fica acima da área da janela.
  const app = document.createElement("div");
  app.className = "live-app";
  const bar = document.createElement("div");
  bar.className = "live-menu-bar";
  bar.setAttribute("role", "menubar");
  for (const entry of model.menuBar) {
    const title = document.createElement("button");
    title.type = "button";
    title.className = "live-menu-title";
    title.textContent = entry.title;
    title.addEventListener("click", () => {
      if (entry.children.length) {
        const rect = title.getBoundingClientRect();
        popup(entry.children, rect.left, rect.bottom, emit);
      } else if (entry.name) {
        emit({ control: entry.name, event: "AoClicar" });
      }
    });
    bar.append(title);
  }
  app.append(bar, window);
  return app;
}

/** Foco e cursor do controle focado, para não perder a digitação ao redesenhar. */
export function captureFocus(
  root: ParentNode,
): { name: string; start: number | null; end: number | null } | null {
  const active = document.activeElement as HTMLElement | null;
  const holder = active?.closest<HTMLElement>("[data-name]");
  if (!active || !holder || !root.contains(active)) return null;
  const input =
    active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement ? active : null;
  return {
    name: holder.dataset.name ?? "",
    start: input?.selectionStart ?? null,
    end: input?.selectionEnd ?? null,
  };
}

export function restoreFocus(root: ParentNode, focus: ReturnType<typeof captureFocus>): void {
  if (!focus) return;
  const holder = root.querySelector<HTMLElement>(`[data-name="${CSS.escape(focus.name)}"]`);
  const target = holder?.querySelector<HTMLElement>("input, button, select, textarea");
  if (!target) return;
  target.focus();
  const typed =
    (target instanceof HTMLInputElement && target.type === "text") ||
    target instanceof HTMLTextAreaElement;
  if (typed && focus.start !== null) {
    target.setSelectionRange(focus.start, focus.end ?? focus.start);
  }
}
