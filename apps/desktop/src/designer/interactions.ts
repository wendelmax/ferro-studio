/**
 * Interações do canvas (ADR 0018, Fase 2): soltar controles da caixa de
 * ferramentas, arrastar para mover, alças para redimensionar e teclado
 * (setas, Delete, Esc). Nada aqui escreve texto: tudo vira {@link DesignEdit}
 * e passa por `edit_design` no núcleo, que reescreve o `.design`.
 */

import {
  attributeOf,
  isComponentTag,
  layoutOf,
  nodeAt,
  pathFromKey,
  pathKey,
} from "../../../shared/designer/canvas-model.ts";
import type { DesignEdit, DesignNode } from "../api.ts";
import {
  type DropPlan,
  type DropTarget,
  dockInsertIndex,
  elementCount,
  planInsert,
  planInsertComponent,
  planMove,
} from "./drop-edits.ts";
import {
  dockSide,
  freePosition,
  gridCell,
  type Handle,
  type Point,
  parseTracks,
  type Rect,
  resizeRect,
  snap,
  stackIndex,
} from "./placement.ts";
import { DEFAULT_SCENE_GRID_STEP, sceneAlignmentGuides, sceneLogicalPoint, snapScenePoint } from "./scene-grid.ts";

/** Tipo MIME do arrastar e soltar a partir da caixa de ferramentas. */
export const TOOL_MIME = "application/x-ferro-design-tool";

const CONTAINER_SELECTOR = ".design-window, .design-scene, .design-panel, .design-stack, .design-grid, .design-dock";
const DRAG_THRESHOLD = 4;
const ALL_HANDLES: Handle[] = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];
const GROW_HANDLES: Handle[] = ["e", "se", "s"];

export interface CanvasInteractionHost {
  viewport: HTMLElement;
  frame: () => HTMLElement | null;
  tree: () => DesignNode | null;
  selected: () => string | null;
  select: (path: string | null, moveCursor: boolean) => void;
  apply: (plan: DropPlan | { edits: DesignEdit[]; select: number[] | null }) => Promise<boolean>;
  setStatus: (message: string, kind?: "error" | "ok") => void;
}

function contentOrigin(element: HTMLElement): Point {
  const rect = element.getBoundingClientRect();
  const style = getComputedStyle(element);
  return {
    x: rect.left + element.clientLeft + (Number.parseFloat(style.paddingLeft) || 0),
    y: rect.top + element.clientTop + (Number.parseFloat(style.paddingTop) || 0),
  };
}

function toRect(rect: DOMRect): Rect {
  return { x: rect.left, y: rect.top, width: rect.width, height: rect.height };
}

/** Contêiner sob o ponteiro, ignorando o controle arrastado e o que há dentro dele. */
function containerAt(client: Point, excluded: number[] | null): HTMLElement | null {
  for (const element of document.elementsFromPoint(client.x, client.y)) {
    const container = (element as HTMLElement).closest<HTMLElement>(CONTAINER_SELECTOR);
    if (!container || container.dataset.path === undefined) continue;
    const path = pathFromKey(container.dataset.path);
    if (excluded && excluded.length <= path.length && excluded.every((v, i) => path[i] === v)) continue;
    return container;
  }
  return null;
}

function sceneDropTarget(
  host: CanvasInteractionHost,
  x: number,
  y: number,
  grab: Point,
  excluded: number[],
  snapEnabled: boolean,
  step: number,
): DropPlan | null {
  const scene = host.viewport.querySelector<HTMLElement>(".design-scene");
  const tree = host.tree();
  if (!scene || !tree) return null;
  const rect = scene.getBoundingClientRect();
  const node = nodeAt(tree, excluded);
  if (!node || excluded.length === 0) return null;
  const logical = {
    width: Number(attributeOf(tree, "Largura") ?? scene.offsetWidth),
    height: Number(attributeOf(tree, "Altura") ?? scene.offsetHeight),
  };
  const raw = sceneLogicalPoint({ x, y }, rect, logical, {
    x: grab.x / (rect.width / logical.width || 1),
    y: grab.y / (rect.height / logical.height || 1),
  });
  const position = snapEnabled
    ? snapScenePoint(raw, step)
    : { x: Math.max(0, Math.round(raw.x)), y: Math.max(0, Math.round(raw.y)) };
  return {
    edits: [
      {
        kind: "setAttribute",
        path: excluded,
        name: "X",
        value: String(position.x),
      },
      {
        kind: "setAttribute",
        path: excluded,
        name: "Y",
        value: String(position.y),
      },
    ],
    select: excluded,
  };
}

/** Destino de um soltar no ponto `client`. `grab` é onde o controle foi pego. */
export function dropTargetAt(
  tree: DesignNode,
  client: Point,
  grab: Point,
  snapping: boolean,
  excluded: number[] | null,
): DropTarget | null {
  const container = containerAt(client, excluded);
  if (!container) return null;
  const parent = pathFromKey(container.dataset.path ?? "");
  const node = nodeAt(tree, parent);
  if (!node) return null;
  const origin = contentOrigin(container);
  const local = { x: client.x - origin.x, y: client.y - origin.y };
  const style = getComputedStyle(container);
  const count = elementCount(tree, parent);
  switch (layoutOf(node.tag)) {
    case "free": {
      const { x, y } = freePosition(local, grab, snapping);
      return { kind: "free", parent, index: count, x, y };
    }
    case "stack": {
      const children = [...container.querySelectorAll<HTMLElement>(":scope > [data-path]")]
        .filter((child) => !excluded || child.dataset.path !== pathKey(excluded))
        .map((child) => {
          const childPath = pathFromKey(child.dataset.path ?? "");
          return { index: childPath[childPath.length - 1], rect: toRect(child.getBoundingClientRect()) };
        });
      const index = stackIndex(client, children, style.flexDirection.startsWith("row"), count);
      return { kind: "stack", parent, index };
    }
    case "grid": {
      const cell = gridCell(
        local,
        parseTracks(style.gridTemplateRows),
        parseTracks(style.gridTemplateColumns),
        Number.parseFloat(style.rowGap) || 0,
        Number.parseFloat(style.columnGap) || 0,
      );
      return { kind: "grid", parent, index: count, ...cell };
    }
    case "dock":
      return {
        kind: "dock",
        parent,
        index: dockInsertIndex(node),
        side: dockSide(client, toRect(container.getBoundingClientRect())),
      };
    default:
      return null;
  }
}

/** Primeira posição livre para um controle inserido pelo teclado: em cascata a partir de (16, 16). */
function cascadePosition(tree: DesignNode, parent: number[]): Point {
  const node = nodeAt(tree, parent);
  const taken = new Set((node?.children ?? []).map((child) => `${attributeOf(child, "X")},${attributeOf(child, "Y")}`));
  let offset = 16;
  while (taken.has(`${offset},${offset}`)) offset += 16;
  return { x: offset, y: offset };
}

/** Destino de um controle inserido sem arrastar (clique ou Enter na caixa): o contêiner selecionado, ou a janela. */
export function keyboardTarget(tree: DesignNode, selected: string | null): DropTarget | null {
  let parent = selected === null ? [] : pathFromKey(selected);
  let node = nodeAt(tree, parent);
  while (node && layoutOf(node.tag) === "none" && parent.length > 0) {
    parent = parent.slice(0, -1);
    node = nodeAt(tree, parent);
  }
  if (!node) return null;
  const count = node.children.length;
  switch (layoutOf(node.tag)) {
    case "free":
      return { kind: "free", parent, index: count, ...cascadePosition(tree, parent) };
    case "stack":
      return { kind: "stack", parent, index: count };
    case "grid":
      return { kind: "grid", parent, index: count, row: 0, column: 0 };
    case "dock":
      return { kind: "dock", parent, index: dockInsertIndex(node), side: "Cima" };
    default:
      return null;
  }
}

/** Plano para inserir `tag` em `target` (componentes vão sempre para a janela). */
export function insertPlan(tree: DesignNode, tag: string, target: DropTarget | null): DropPlan | null {
  if (isComponentTag(tag)) return planInsertComponent(tag, tree);
  return target ? planInsert(tag, target) : null;
}

export function mountCanvasInteractions(host: CanvasInteractionHost) {
  const { viewport } = host;
  let sceneSnap = true;
  let sceneGrid = true;
  let sceneStep = DEFAULT_SCENE_GRID_STEP;
  const sceneControls = document.createElement("div");
  sceneControls.className = "scene-grid-controls";
  sceneControls.setAttribute("aria-label", "Grade e alinhamento da cena");
  sceneControls.hidden = true;
  const gridLabel = document.createElement("label");
  const gridInput = document.createElement("input");
  gridInput.type = "checkbox";
  gridInput.checked = true;
  gridInput.setAttribute("aria-label", "Mostrar grade");
  gridLabel.append(gridInput, document.createTextNode(" Grade"));
  const snapLabel = document.createElement("label");
  const snapInput = document.createElement("input");
  snapInput.type = "checkbox";
  snapInput.checked = true;
  snapInput.setAttribute("aria-label", "Ajustar à grade");
  snapLabel.append(snapInput, document.createTextNode(" Ajustar"));
  const stepLabel = document.createElement("label");
  stepLabel.textContent = "Passo ";
  const stepSelect = document.createElement("select");
  stepSelect.setAttribute("aria-label", "Passo da grade");
  for (const value of [8, 16, 24, 32, 48]) {
    const option = document.createElement("option");
    option.value = String(value);
    option.textContent = String(value);
    option.selected = value === sceneStep;
    stepSelect.append(option);
  }
  stepLabel.append(stepSelect);
  sceneControls.append(gridLabel, snapLabel, stepLabel);
  viewport.append(sceneControls);
  const guideV = document.createElement("div");
  const guideH = document.createElement("div");
  guideV.className = "scene-alignment-guide scene-alignment-guide-v";
  guideH.className = "scene-alignment-guide scene-alignment-guide-h";
  guideV.hidden = guideH.hidden = true;
  viewport.append(guideV, guideH);
  const updateSceneView = () => {
    const scene = viewport.querySelector<HTMLElement>(".design-scene");
    const isScene = host.tree()?.tag === "Cena";
    sceneControls.hidden = !isScene;
    guideV.hidden = guideH.hidden = true;
    if (scene) {
      scene.style.setProperty("--scene-grid-step", `${sceneStep}px`);
      scene.classList.toggle("scene-grid-hidden", !sceneGrid);
    }
  };
  gridInput.addEventListener("change", () => {
    sceneGrid = gridInput.checked;
    updateSceneView();
  });
  snapInput.addEventListener("change", () => {
    sceneSnap = snapInput.checked;
  });
  stepSelect.addEventListener("change", () => {
    sceneStep = Number(stepSelect.value);
    updateSceneView();
  });
  const overlay = document.createElement("div");
  overlay.className = "design-overlay";
  overlay.hidden = true;
  const handles = new Map<Handle, HTMLElement>();
  for (const handle of ALL_HANDLES) {
    const element = document.createElement("div");
    element.className = `design-handle design-handle-${handle}`;
    element.dataset.handle = handle;
    element.setAttribute("aria-hidden", "true");
    overlay.append(element);
    handles.set(handle, element);
  }
  let suppressClick = false;

  const selectedElement = (): HTMLElement | null => {
    const frame = host.frame();
    const path = host.selected();
    if (!frame || path === null) return null;
    if (path === "") return frame.querySelector<HTMLElement>(".design-window");
    return frame.querySelector<HTMLElement>(`[data-path="${CSS.escape(path)}"]`);
  };

  function parentLayout(path: number[]) {
    const tree = host.tree();
    if (!tree || path.length === 0) return "none";
    const parent = nodeAt(tree, path.slice(0, -1));
    return parent ? layoutOf(parent.tag) : "none";
  }

  /** Reposiciona as alças sobre o controle selecionado. */
  function placeOverlay() {
    const element = selectedElement();
    const path = host.selected();
    if (!element || path === null || element.classList.contains("design-component")) {
      overlay.hidden = true;
      return;
    }
    if (!overlay.isConnected) viewport.append(overlay);
    const rect = element.getBoundingClientRect();
    const base = viewport.getBoundingClientRect();
    overlay.style.left = `${rect.left - base.left + viewport.scrollLeft}px`;
    overlay.style.top = `${rect.top - base.top + viewport.scrollTop}px`;
    overlay.style.width = `${rect.width}px`;
    overlay.style.height = `${rect.height}px`;
    const free = parentLayout(pathFromKey(path)) === "free";
    const visible = free ? ALL_HANDLES : GROW_HANDLES;
    for (const [handle, node] of handles) node.hidden = !visible.includes(handle);
    overlay.hidden = false;
  }

  // Soltar a partir da caixa de ferramentas.
  viewport.addEventListener("dragover", (event) => {
    if (!event.dataTransfer?.types.includes(TOOL_MIME)) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
  });
  viewport.addEventListener("drop", (event) => {
    const tag = event.dataTransfer?.getData(TOOL_MIME);
    const tree = host.tree();
    if (!tag || !tree) return;
    event.preventDefault();
    if (tree.tag === "Cena" && tag.startsWith("Imagem|")) {
      const scene = viewport.querySelector<HTMLElement>(".design-scene");
      if (!scene) return;
      const rect = scene.getBoundingClientRect();
      const index = tree.children.length;
      const resource = tag.slice("Imagem|".length);
      void host.apply({
        edits: [
          {
            kind: "insert",
            parent: [],
            index,
            tag: "Objeto",
            attributes: [
              ["Nome", `imagem${index + 1}`],
              ["Tipo", "Imagem"],
              ["Recurso", resource],
              ["X", String(Math.max(0, Math.round(event.clientX - rect.left)))],
              ["Y", String(Math.max(0, Math.round(event.clientY - rect.top)))],
              ["Largura", "48"],
              ["Altura", "48"],
            ],
          },
        ],
        select: [index],
      });
      return;
    }
    const target = dropTargetAt(tree, { x: event.clientX, y: event.clientY }, { x: 0, y: 0 }, !event.altKey, null);
    const plan = insertPlan(tree, tag, target);
    if (plan) void host.apply(plan);
    else host.setStatus("Solte o controle dentro da janela, de um Painel, Pilha, Grade ou Encaixe.", "error");
  });

  // Arrastar para mover.
  viewport.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    const target = event.target as HTMLElement;
    const handle = target.closest<HTMLElement>("[data-handle]");
    if (handle) {
      startResize(event, handle.dataset.handle as Handle);
      return;
    }
    const element = target.closest<HTMLElement>(".design-el[data-path]");
    if (!element || element.dataset.path === "" || element.classList.contains("design-component")) return;
    const path = pathFromKey(element.dataset.path ?? "");
    const start = { x: event.clientX, y: event.clientY };
    const rect = element.getBoundingClientRect();
    const grab = { x: start.x - rect.left, y: start.y - rect.top };
    let dragging = false;

    const move = (moveEvent: PointerEvent) => {
      const dx = moveEvent.clientX - start.x;
      const dy = moveEvent.clientY - start.y;
      if (!dragging && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
      if (!dragging) {
        dragging = true;
        element.classList.add("is-dragging");
        element.style.pointerEvents = "none";
        overlay.hidden = true;
      }
      element.style.transform = `translate(${dx}px, ${dy}px)`;
      const tree = host.tree();
      if (tree?.tag === "Cena") {
        const scene = viewport.querySelector<HTMLElement>(".design-scene");
        if (scene) {
          const sr = scene.getBoundingClientRect(),
            er = element.getBoundingClientRect();
          const logical = {
            width: Number(attributeOf(tree, "Largura") ?? scene.offsetWidth),
            height: Number(attributeOf(tree, "Altura") ?? scene.offsetHeight),
          };
          const sx = sr.width / logical.width || 1,
            sy = sr.height / logical.height || 1;
          const peers = Array.from(scene.children)
            .filter(
              (child): child is HTMLElement =>
                child instanceof HTMLElement && child !== element && child.dataset.path !== undefined,
            )
            .map((peer) => {
              const rect = peer.getBoundingClientRect();
              return {
                x: (rect.left - sr.left) / sx,
                y: (rect.top - sr.top) / sy,
                width: rect.width / sx,
                height: rect.height / sy,
              };
            });
          const guides = sceneAlignmentGuides(
            { x: (er.left - sr.left) / sx, y: (er.top - sr.top) / sy, width: er.width / sx, height: er.height / sy },
            logical,
            peers,
          );
          const vertical = guides.find((guide) => guide.axis === "vertical");
          const horizontal = guides.find((guide) => guide.axis === "horizontal");
          guideV.hidden = !vertical;
          guideH.hidden = !horizontal;
          if (vertical) guideV.style.left = `${scene.offsetLeft + vertical.position * sx}px`;
          guideV.style.top = `${scene.offsetTop}px`;
          guideV.style.height = `${sr.height}px`;
          guideH.style.left = `${scene.offsetLeft}px`;
          if (horizontal) guideH.style.top = `${scene.offsetTop + horizontal.position * sy}px`;
          guideH.style.width = `${sr.width}px`;
        }
      }
    };
    const up = (upEvent: PointerEvent) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      if (!dragging) return;
      suppressClick = true;
      const tree = host.tree();
      let plan: DropPlan | null;
      if (tree?.tag === "Cena") {
        plan = sceneDropTarget(
          host,
          upEvent.clientX,
          upEvent.clientY,
          grab,
          path,
          sceneSnap && !upEvent.altKey,
          sceneStep,
        );
      } else {
        const drop = tree
          ? dropTargetAt(tree, { x: upEvent.clientX, y: upEvent.clientY }, grab, !upEvent.altKey, path)
          : null;
        plan = drop ? planMove(path, drop) : null;
      }
      element.style.transform = "";
      element.style.pointerEvents = "";
      element.classList.remove("is-dragging");
      guideV.hidden = guideH.hidden = true;
      if (plan) void host.apply(plan);
      else {
        host.setStatus("Não dá para soltar o controle aí.", "error");
        placeOverlay();
      }
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  });

  function startResize(event: PointerEvent, handle: Handle) {
    const element = selectedElement();
    const selected = host.selected();
    if (!element || selected === null) return;
    event.preventDefault();
    event.stopPropagation();
    const path = pathFromKey(selected);
    const free = host.tree()?.tag === "Cena" || parentLayout(path) === "free";
    const scene = host.tree()?.tag === "Cena" ? viewport.querySelector<HTMLElement>(".design-scene") : null;
    const sceneTree = scene ? host.tree() : null;
    const sceneRect = scene?.getBoundingClientRect();
    const sceneLogical =
      scene && sceneTree
        ? {
            width: Number(attributeOf(sceneTree, "Largura") ?? scene.offsetWidth),
            height: Number(attributeOf(sceneTree, "Altura") ?? scene.offsetHeight),
          }
        : null;
    const startRect: Rect = {
      x: free ? element.offsetLeft : 0,
      y: free ? element.offsetTop : 0,
      width: element.offsetWidth,
      height: element.offsetHeight,
    };
    const start = { x: event.clientX, y: event.clientY };
    let current = startRect;
    const move = (moveEvent: PointerEvent) => {
      current = resizeRect(
        startRect,
        handle,
        {
          x:
            (moveEvent.clientX - start.x) / (sceneRect && sceneLogical ? sceneRect.width / sceneLogical.width || 1 : 1),
          y:
            (moveEvent.clientY - start.y) /
            (sceneRect && sceneLogical ? sceneRect.height / sceneLogical.height || 1 : 1),
        },
        scene ? sceneSnap && !moveEvent.altKey : !moveEvent.altKey,
        scene ? sceneStep : undefined,
      );
      element.style.width = `${current.width}px`;
      element.style.height = `${current.height}px`;
      if (free) {
        element.style.left = `${current.x}px`;
        element.style.top = `${current.y}px`;
      }
      placeOverlay();
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      suppressClick = true;
      if (current === startRect) return;
      const edits: DesignEdit[] = [
        { kind: "setAttribute", path, name: "Largura", value: String(current.width) },
        { kind: "setAttribute", path, name: "Altura", value: String(current.height) },
      ];
      if (free && (current.x !== startRect.x || current.y !== startRect.y)) {
        edits.push(
          { kind: "setAttribute", path, name: "X", value: String(current.x) },
          { kind: "setAttribute", path, name: "Y", value: String(current.y) },
        );
      }
      void host.apply({ edits, select: path });
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }

  // O clique que encerra um arrasto não deve mudar a seleção.
  viewport.addEventListener(
    "click",
    (event) => {
      if (!suppressClick) return;
      suppressClick = false;
      event.stopPropagation();
    },
    true,
  );

  // Teclado: setas movem (Shift: um passo da grade), Delete apaga, Esc sobe para o contêiner.
  viewport.addEventListener("keydown", (event) => {
    const selected = host.selected();
    const tree = host.tree();
    if (selected === null || !tree) return;
    const path = pathFromKey(selected);
    if (event.key === "Escape" && path.length > 0) {
      event.preventDefault();
      host.select(pathKey(path.slice(0, -1)), true);
      return;
    }
    if ((event.key === "Delete" || event.key === "Backspace") && path.length > 0) {
      event.preventDefault();
      void host.apply({ edits: [{ kind: "remove", path }], select: path.length > 1 ? path.slice(0, -1) : null });
      return;
    }
    const arrows: Record<string, Point> = {
      ArrowLeft: { x: -1, y: 0 },
      ArrowRight: { x: 1, y: 0 },
      ArrowUp: { x: 0, y: -1 },
      ArrowDown: { x: 0, y: 1 },
    };
    const arrow = arrows[event.key];
    if (!arrow || (tree.tag !== "Cena" && parentLayout(path) !== "free")) return;
    event.preventDefault();
    const node = nodeAt(tree, path);
    if (!node) return;
    const step = event.shiftKey ? 8 : 1;
    const x = Number(attributeOf(node, "X") ?? 0) + arrow.x * step;
    const y = Number(attributeOf(node, "Y") ?? 0) + arrow.y * step;
    const edits: DesignEdit[] = [];
    if (arrow.x)
      edits.push({ kind: "setAttribute", path, name: "X", value: String(Math.max(0, event.shiftKey ? snap(x) : x)) });
    if (arrow.y)
      edits.push({ kind: "setAttribute", path, name: "Y", value: String(Math.max(0, event.shiftKey ? snap(y) : y)) });
    void host.apply({ edits, select: path });
  });

  viewport.addEventListener("scroll", () => placeOverlay());

  return {
    /** Depois de redesenhar o canvas ou mudar a seleção. */
    refresh: () => {
      placeOverlay();
      updateSceneView();
    },
  };
}
