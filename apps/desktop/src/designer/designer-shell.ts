/**
 * Modo visual das telas (ADR 0018, Fase 2): as vistas de uma aba `.design`.
 *
 * - *Design*: só a janela desenhada;
 * - *Dividido*: a janela em cima e o pseudo-XAML embaixo;
 * - *Marcação*: só o pseudo-XAML (é como o `.design` abre direto);
 * - *Tela*: marcação, code-behind e desenho lado a lado, o desenho à direita;
 * - F7: abre o code-behind `.fer` da tela.
 *
 * No canvas, *Editar | Executar* (#558): Editar é o designer; Executar roda a
 * tela ao vivo ali mesmo (`live-run.ts`). Cenas (`.cena`) só têm Editar.
 *
 * Abrir o nó de tela no Explorador apresenta a vista selecionada: Tela quando
 * a tela já tem código, Dividido quando ainda não tem. O canvas e o painel lateral compartilham a seleção e as edições.
 */

import {
  attributeOf,
  buildCanvasModel,
  buildSceneCanvasModel,
  type DefaultSizes,
  hasTabs,
  imagePaths,
  nodeAt,
  pathAtOffset,
  pathFromKey,
  pathKey,
} from "../../../shared/designer/canvas-model.ts";
import type { DataField, DesignAccessibilityFinding, DesignEdit, DesignNode, DesignSchema } from "../api.ts";
import { acceptedExtensions, fileExtension, fileKind, stripFileExtension } from "../files/file-formats.ts";
import type { Tab } from "../state/tab.ts";
import { markSelection, renderCanvas } from "./canvas-dom.ts";
import { codeBehindTemplate, handlerName, placeHandler } from "./handlers.ts";
import type { CanvasInteractionHost } from "./interactions.ts";
import { insertPlan, keyboardTarget } from "./interactions.ts";
import { schemaFor } from "./properties-model.ts";
import { SCENE_DESIGN_SCHEMA } from "./scene-schema.ts";
import { renderSceneToolbox, renderToolbox } from "./toolbox.ts";
import {
  findOverflowingControls,
  type OverflowControl,
  PREVIEW_PRESETS,
  type PreviewSize,
  parseCustomPreviewSize,
} from "./window-viewport.ts";
import { renderOverflowList } from "./window-viewport-view.ts";

export type DesignView = "design" | "split" | "text" | "tela";
export type DesignMode = "edit" | "run";

/** A tela ao vivo no canvas, vista pelo shell (`createLiveRun`). */
export interface DesignerLiveRun {
  start: () => unknown;
  schedule: () => void;
  stop: () => void;
}

/** O que o canvas e o painel lateral recebem do shell. */
export type DesignerHost = CanvasInteractionHost & {
  schema: () => DesignSchema | null;
  sizes: () => DefaultSizes;
  dataFields: () => DataField[] | null;
  createHandler: (path: string, event?: string) => Promise<boolean>;
  imageFiles: () => string[];
  browseImage: () => Promise<string | null>;
  accessibilityFindings: () => DesignAccessibilityFinding[];
};

export interface DesignerShellDependencies {
  area: HTMLElement;
  toolbar: HTMLElement;
  surface: HTMLElement;
  /** Onde a janela desenhada é montada, ao lado da caixa de ferramentas. */
  viewport: HTMLElement;
  status: HTMLElement;
  preview?: {
    select: HTMLSelectElement;
    width: HTMLInputElement;
    height: HTMLInputElement;
    custom: HTMLElement;
    dimensions: HTMLElement;
    overflow: HTMLElement;
  };
  toolbox?: HTMLElement;
  sceneResources?: (tab: Tab) => string[];
  imageFiles?: (tab: Tab) => string[];
  browseImage?: (tab: Tab) => Promise<string | null>;
  loadImage?: (tab: Tab, path: string) => Promise<string | null>;
  /** A vista Tela é opcional: sem `codeBeside`, o designer fica com as três vistas clássicas. */
  buttons: Record<Exclude<DesignView, "tela">, HTMLButtonElement> & { tela?: HTMLButtonElement };
  activeTab: () => Tab | undefined;
  source: () => string;
  cursorOffset: () => number;
  selectInEditor: (from: number) => void;
  selectRangeInEditor?: (from: number, to: number) => void;
  designTree: (source: string) => Promise<DesignNode | null>;
  accessibilityAudit?: (source: string) => Promise<DesignAccessibilityFinding[]>;
  designSchema: () => Promise<DesignSchema>;
  /** Aplica edições estruturais e devolve o novo texto (rejeita com a mensagem). */
  editDesign: (source: string, edits: DesignEdit[]) => Promise<string>;
  editScene?: (source: string, edits: DesignEdit[]) => Promise<string>;
  /** Troca o texto do editor pelo novo `.design`. */
  replaceSource: (source: string) => void;
  /** Arrastar, redimensionar e teclado no canvas; opcional para testes sem DOM. */
  mountInteractions?: (host: DesignerHost) => { refresh: () => void };
  /** Campos do registro de `Dados` da tela, lidos do code-behind (para os dados de exemplo). */
  dataFields?: (tab: Tab, designSource: string) => Promise<DataField[]>;
  /** Desfazer e refazer do editor: o designer só muda o texto, então o histórico é um só. */
  undo?: () => boolean;
  redo?: () => boolean;
  /** Desenho do canvas; o padrão monta o DOM com `canvas-dom.ts`. Substituível em testes sem DOM. */
  canvas?: {
    paint: (
      tree: DesignNode,
      sizes: DefaultSizes,
      selected: string | null,
      images?: ReadonlyMap<string, string>,
      previewSize?: PreviewSize,
    ) => void;
    highlight: (selected: string | null) => void;
  };
  hasFile: (workspaceId: string | undefined, path: string) => boolean;
  openFile: (workspaceId: string | undefined, path: string) => Promise<boolean>;
  /** Cria um arquivo vazio no workspace e o abre numa aba (duplo clique numa tela sem código). */
  createFile?: (workspaceId: string | undefined, path: string) => Promise<boolean>;
  /** Insere texto no editor ativo (`insert` nulo só move o cursor) e o foca. */
  editActive?: (insert: { from: number; insert: string } | null, cursor: number) => void;
  /**
   * O code-behind no editor ao lado, para a vista Tela. `show` abre o arquivo
   * ao lado da aba ativa sem tirá-la do editor principal.
   */
  codeBeside?: {
    isShowing: (workspaceId: string | undefined, path: string) => boolean;
    show: (workspaceId: string | undefined, path: string) => Promise<boolean>;
    close: () => void;
  };
  /**
   * Editar | Executar no canvas. Sem `mode`, o canvas só edita.
   */
  mode?: {
    bar: HTMLElement;
    edit: HTMLButtonElement;
    run: HTMLButtonElement;
    restart: HTMLButtonElement;
    live: DesignerLiveRun;
  };
  /** Execução de jogo iniciada a partir do buffer da cena visual. */
  sceneGame?: {
    bar: HTMLElement;
    runButton: HTMLButtonElement;
    restartButton: HTMLButtonElement;
    eligible: (tab: Tab) => boolean;
    run: (tab: Tab, restart: boolean) => void;
  };
  setStatus: (message: string, kind?: "error" | "ok") => void;
  setTimeout?: (callback: () => void, delay: number) => unknown;
  clearTimeout?: (handle: unknown) => void;
}

const RENDER_DELAY_MS = 120;
const VIEW_LABELS: Record<DesignView, string> = { design: "Design", split: "Dividido", text: "Marcação", tela: "Tela" };

type PreviewSelection = {
  preset: string;
  size?: PreviewSize;
  customWidth: string;
  customHeight: string;
};

/** Se a aba é o desenho de uma tela (e não o manifesto). */
export function isDesignTab(tab: Tab | undefined): boolean {
  return Boolean(tab && ["design", "scene"].includes(fileKind(tab.workspacePath ?? tab.path ?? "") ?? ""));
}

function isSceneTab(tab: Tab | undefined): boolean {
  return Boolean(tab && fileKind(tab.workspacePath ?? tab.path ?? "") === "scene");
}

/** Caminho canônico do code-behind de um `.design`: `App/JanelaPrincipal.design` → `App/JanelaPrincipal.fer`. */
export function codeBehindPath(designPath: string): string {
  return codeBehindCandidates(designPath)[0];
}

/**
 * Candidatos de code-behind baseados nas extensões aceitas para código-fonte.
 */
export function codeBehindCandidates(designPath: string): string[] {
  const slash = designPath.lastIndexOf("/");
  const folder = slash >= 0 ? designPath.slice(0, slash + 1) : "";
  const stem = stripFileExtension(designPath.slice(slash + 1));
  return acceptedExtensions("source").map((extension) => `${folder}${stem}.${extension}`);
}

/** Caminho do `.design` de um code-behind, se o arquivo for código-fonte. */
export function designPathForCode(codePath: string): string | null {
  if (fileKind(codePath) !== "source") return null;
  const slash = codePath.lastIndexOf("/");
  const folder = slash >= 0 ? codePath.slice(0, slash + 1) : "";
  return `${folder}${stripFileExtension(codePath.slice(slash + 1))}.${fileExtension("design")}`;
}

/**
 * Menor troca que leva `previous` a `next`: o designer reescreve o arquivo
 * inteiro, mas o editor recebe só o trecho que mudou (preserva rolagem e
 * deixa o desfazer do editor com passos pequenos).
 */
export function textChange(previous: string, next: string): { from: number; to: number; insert: string } | null {
  if (previous === next) return null;
  let start = 0;
  const limit = Math.min(previous.length, next.length);
  while (start < limit && previous.charCodeAt(start) === next.charCodeAt(start)) start++;
  let endPrevious = previous.length;
  let endNext = next.length;
  while (
    endPrevious > start &&
    endNext > start &&
    previous.charCodeAt(endPrevious - 1) === next.charCodeAt(endNext - 1)
  ) {
    endPrevious--;
    endNext--;
  }
  return { from: start, to: endPrevious, insert: next.slice(start, endNext) };
}

export function mountDesignerShell(dependencies: DesignerShellDependencies) {
  const setTimer = dependencies.setTimeout ?? ((callback, delay) => setTimeout(callback, delay));
  const clearTimer = dependencies.clearTimeout ?? ((handle) => clearTimeout(handle as number));
  const views = new Map<number, DesignView>();
  const modes = new Map<number, DesignMode>();
  const previewSelections = new Map<number, PreviewSelection>();
  /** Aba cuja tela está rodando no canvas agora. */
  let liveTabId: number | null = null;
  const selections = new Map<number, string | null>();
  let tree: DesignNode | null = null;
  let sizes: DefaultSizes = {};
  let schema: DesignSchema | null = null;
  let dataFields: DataField[] | null = null;
  let accessibilityFindings: DesignAccessibilityFinding[] = [];
  let imageSources: ReadonlyMap<string, string> = new Map();
  let timer: unknown = null;
  let renderGeneration = 0;
  let interactions: { refresh: () => void } | null = null;
  const currentFrame = () => dependencies.viewport.querySelector<HTMLElement>(".design-frame");
  const canvas = dependencies.canvas ?? {
    paint(
      next: DesignNode,
      defaults: DefaultSizes,
      selected: string | null,
      images: ReadonlyMap<string, string> = new Map(),
      previewSize?: PreviewSize,
    ) {
      const frame = renderCanvas(
        isSceneTab(dependencies.activeTab())
          ? buildSceneCanvasModel(next)
          : buildCanvasModel(next, defaults, true, selected, images, previewSize),
      );
      dependencies.viewport.replaceChildren(frame);
      markSelection(frame, selected);
    },
    highlight(selected: string | null) {
      const frame = currentFrame();
      if (frame) markSelection(frame, selected);
    },
  };

  function documentPreviewSize(root: DesignNode): PreviewSize {
    const width = Number(attributeOf(root, "Largura"));
    const height = Number(attributeOf(root, "Altura"));
    return {
      width: Number.isSafeInteger(width) && width > 0 ? width : 400,
      height: Number.isSafeInteger(height) && height > 0 ? height : 300,
    };
  }

  function selectionFor(tab: Tab, root: DesignNode): PreviewSelection {
    const current = previewSelections.get(tab.id);
    if (current) return current;
    const original = documentPreviewSize(root);
    return { preset: "original", customWidth: String(original.width), customHeight: String(original.height) };
  }

  function previewSizeFor(tab: Tab | undefined, root: DesignNode | null = tree): PreviewSize | undefined {
    if (!tab || !root || isSceneTab(tab)) return undefined;
    const selection = selectionFor(tab, root);
    return selection.preset === "original" ? undefined : selection.size;
  }

  function updatePreviewControls(tab: Tab, root: DesignNode) {
    const preview = dependencies.preview;
    if (!preview) return;
    const selection = selectionFor(tab, root);
    preview.select.value = selection.preset;
    preview.custom.hidden = selection.preset !== "custom";
    preview.width.value = selection.customWidth;
    preview.height.value = selection.customHeight;
    const size = previewSizeFor(tab, root) ?? documentPreviewSize(root);
    preview.dimensions.textContent = `Prévia: ${size.width} × ${size.height} unidades lógicas`;
  }

  function redrawPreview() {
    const tab = dependencies.activeTab();
    if (tab && tree) updatePreviewControls(tab, tree);
    refresh();
    if (tab && liveTabId === tab.id) dependencies.mode?.live.schedule();
  }

  function changePreviewPreset() {
    const tab = dependencies.activeTab();
    const root = tree;
    const preview = dependencies.preview;
    if (!tab || !root || !preview || isSceneTab(tab)) return;
    const originalSize = documentPreviewSize(root);
    const current = selectionFor(tab, root);
    const preset = PREVIEW_PRESETS.find((item) => item.id === preview.select.value);
    if (preview.select.value === "original") {
      previewSelections.set(tab.id, { ...current, preset: "original", size: undefined });
    } else if (preset) {
      previewSelections.set(tab.id, {
        ...current,
        preset: preset.id,
        size: { width: preset.width, height: preset.height },
      });
    } else if (preview.select.value === "custom") {
      const size = previewSizeFor(tab, root) ?? originalSize;
      previewSelections.set(tab.id, {
        ...current,
        preset: "custom",
        size,
        customWidth: String(size.width),
        customHeight: String(size.height),
      });
    } else {
      preview.select.value = current.preset;
      return;
    }
    redrawPreview();
  }

  function changeCustomPreviewSize() {
    const tab = dependencies.activeTab();
    const root = tree;
    const preview = dependencies.preview;
    if (!tab || !root || !preview || isSceneTab(tab)) return;
    const current = selectionFor(tab, root);
    if (current.preset !== "custom") return;
    current.customWidth = preview.width.value;
    current.customHeight = preview.height.value;
    const size = parseCustomPreviewSize(current.customWidth, current.customHeight);
    if (!size) {
      previewSelections.set(tab.id, current);
      preview.dimensions.textContent = `Prévia ativa: ${(current.size ?? documentPreviewSize(root)).width} × ${(current.size ?? documentPreviewSize(root)).height}. Informe inteiros de 1 a 4096.`;
      dependencies.setStatus("Use números inteiros de 1 a 4096 para o tamanho personalizado da prévia.", "error");
      return;
    }
    current.size = size;
    previewSelections.set(tab.id, current);
    redrawPreview();
  }

  function updateOverflow(tab: Tab) {
    const container = dependencies.preview?.overflow;
    if (!container) return;
    if (modeOf(tab) === "run") {
      renderOverflowList(container, [], () => {});
      return;
    }
    const windowElement = dependencies.viewport.querySelector<HTMLElement>(".design-window");
    if (!windowElement) {
      renderOverflowList(container, [], () => {});
      return;
    }
    const rect = windowElement.getBoundingClientRect();
    const windowBounds = { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom };
    const controls: OverflowControl[] = [...windowElement.querySelectorAll<HTMLElement>(".design-el[data-path]")]
      .filter((element) => element.dataset.path !== undefined && element.dataset.path !== "")
      .map((element) => {
        const bounds = element.getBoundingClientRect();
        return {
          path: element.dataset.path ?? "",
          name: element.dataset.name ?? null,
          tag: element.dataset.tag ?? "Controle",
          bounds: { left: bounds.left, top: bounds.top, right: bounds.right, bottom: bounds.bottom },
        };
      });
    renderOverflowList(container, findOverflowingControls(windowBounds, controls), selectOverflow);
  }

  function selectOverflow(path: string) {
    const tab = dependencies.activeTab();
    const node = tree ? nodeAt(tree, pathFromKey(path)) : null;
    if (!tab || !node) return;
    select(path, false);
    const name = attributeOf(node, "Nome") ?? path;
    dependencies.setStatus(`Controle ${name} selecionado`, "ok");
  }

  void dependencies
    .designSchema()
    .then((loaded) => {
      schema = loaded;
      sizes = Object.fromEntries(
        loaded.elements.map((element) => [element.name, [element.defaultWidth, element.defaultHeight] as const]),
      );
      refresh();
    })
    .catch(() => undefined);

  /** Code-behind que existe no workspace, em qualquer extensão aceita. */
  function existingCodeBehind(tab: Tab): string | null {
    if (!tab.workspaceId || !tab.workspacePath) return null;
    return codeBehindCandidates(tab.workspacePath).find((path) => dependencies.hasFile(tab.workspaceId, path)) ?? null;
  }

  /** Tela com código abre lado a lado com ele; sem código (ou cena), na vista dividida. */
  function defaultView(tab: Tab): DesignView {
    return dependencies.codeBeside && !isSceneTab(tab) && existingCodeBehind(tab) !== null ? "tela" : "split";
  }

  const viewOf = (tab: Tab) => views.get(tab.id) ?? defaultView(tab);
  const modeOf = (tab: Tab): DesignMode => (isSceneTab(tab) ? "edit" : (modes.get(tab.id) ?? "edit"));

  /** Executar só vale com o canvas à vista: em Marcação, numa cena ou fora das telas, a sessão para. */
  function syncLive(tab: Tab | undefined) {
    const mode = dependencies.mode;
    if (!mode) return;
    const wanted = tab && isDesignTab(tab) && viewOf(tab) !== "text" && modeOf(tab) === "run" ? tab.id : null;
    if (wanted === liveTabId) return;
    liveTabId = wanted;
    if (wanted === null) mode.live.stop();
    else mode.live.start();
  }

  function applyMode(tab: Tab) {
    const mode = dependencies.mode;
    const sceneGame = dependencies.sceneGame;
    if (sceneGame) {
      const eligible = isSceneTab(tab) && sceneGame.eligible(tab);
      sceneGame.bar.hidden = !eligible;
      sceneGame.runButton.disabled = !eligible;
      sceneGame.restartButton.disabled = !eligible;
    }
    if (!mode) return;
    const current = modeOf(tab);
    mode.bar.hidden = isSceneTab(tab);
    dependencies.surface.dataset.mode = current;
    mode.edit.setAttribute("aria-pressed", String(current === "edit"));
    mode.run.setAttribute("aria-pressed", String(current === "run"));
    mode.restart.hidden = current !== "run";
  }

  dependencies.sceneGame?.runButton.addEventListener("click", () => {
    const tab = dependencies.activeTab();
    if (tab && isSceneTab(tab) && dependencies.sceneGame?.eligible(tab)) dependencies.sceneGame.run(tab, false);
  });
  dependencies.sceneGame?.restartButton.addEventListener("click", () => {
    const tab = dependencies.activeTab();
    if (tab && isSceneTab(tab) && dependencies.sceneGame?.eligible(tab)) dependencies.sceneGame.run(tab, true);
  });

  let codeBesideOpening = false;

  /** Na vista Tela, mantém o code-behind no editor ao lado; fora dela, tira o que a vista pôs lá. */
  function syncCodeBeside(tab: Tab, view: DesignView) {
    const beside = dependencies.codeBeside;
    if (!beside) return;
    const code = existingCodeBehind(tab);
    if (view !== "tela") {
      if (code !== null && beside.isShowing(tab.workspaceId, code)) beside.close();
      return;
    }
    if (code === null) {
      dependencies.setStatus("Esta tela ainda não tem código: ele é criado quando você liga o primeiro evento.");
      return;
    }
    if (codeBesideOpening || beside.isShowing(tab.workspaceId, code)) return;
    codeBesideOpening = true;
    void beside.show(tab.workspaceId, code).finally(() => {
      codeBesideOpening = false;
    });
  }

  function applyView(tab: Tab | undefined) {
    dependencies.toolbar.hidden = !tab || !isDesignTab(tab);
    if (!tab || !isDesignTab(tab)) {
      dependencies.surface.hidden = true;
      delete dependencies.area.dataset.designView;
      syncLive(tab);
      return;
    }
    if (dependencies.toolbox && schema) {
      if (isSceneTab(tab))
        renderSceneToolbox(
          dependencies.toolbox,
          (tag) => void insertTool(tag),
          dependencies.sceneResources?.(tab) ?? [],
        );
      else renderToolbox(dependencies.toolbox, schema, (tag) => void insertTool(tag));
    }
    const view = viewOf(tab);
    dependencies.surface.hidden = view === "text";
    if (view === "text") delete dependencies.area.dataset.designView;
    else dependencies.area.dataset.designView = view;
    for (const [name, button] of Object.entries(dependencies.buttons)) {
      button.setAttribute("aria-pressed", String(name === view));
    }
    if (dependencies.buttons.tela) dependencies.buttons.tela.hidden = isSceneTab(tab);
    applyMode(tab);
    syncCodeBeside(tab, view);
    syncLive(dependencies.activeTab());
  }

  async function render() {
    const tab = dependencies.activeTab();
    if (!tab || !isDesignTab(tab) || viewOf(tab) === "text") return;
    const generation = ++renderGeneration;
    const source = dependencies.source();
    accessibilityFindings = [];
    const audit =
      isSceneTab(tab) || !dependencies.accessibilityAudit
        ? Promise.resolve([])
        : dependencies.accessibilityAudit(source).catch(() => []);
    const next = await dependencies.designTree(source).catch(() => null);
    if (generation !== renderGeneration || dependencies.activeTab() !== tab || dependencies.source() !== source) return;
    if (!next) {
      dependencies.surface.classList.add("is-stale");
      dependencies.status.textContent = "Corrija o erro na marcação para atualizar o desenho.";
      return;
    }
    tree = next;
    dependencies.surface.classList.remove("is-stale");
    dependencies.status.textContent = "";
    updatePreviewControls(tab, next);
    let selected = selections.get(tab.id) ?? null;
    if (selected !== null && !nodeAt(next, pathFromKey(selected))) selected = null;
    selections.set(tab.id, selected);
    imageSources = new Map();
    canvas.paint(next, sizes, selected, imageSources, previewSizeFor(tab, next));
    interactions?.refresh();
    updateOverflow(tab);
    void audit.then((findings) => {
      if (generation !== renderGeneration || dependencies.activeTab() !== tab || dependencies.source() !== source)
        return;
      accessibilityFindings = findings;
      interactions?.refresh();
    });
    const loadImage = dependencies.loadImage;
    if (!isSceneTab(tab) && loadImage) {
      const paths = imagePaths(next);
      const loaded = await Promise.all(
        paths.map(async (path) => {
          try {
            const source = await loadImage(tab, path);
            return source ? ([path, source] as const) : null;
          } catch {
            return null;
          }
        }),
      );
      if (generation !== renderGeneration || dependencies.activeTab() !== tab) return;
      imageSources = new Map(loaded.filter((entry): entry is readonly [string, string] => entry !== null));
      canvas.paint(next, sizes, selected, imageSources, previewSizeFor(tab, next));
      updateOverflow(tab);
    }
    if (dependencies.dataFields) {
      const source = dependencies.source();
      void dependencies
        .dataFields(tab, source)
        .then((fields) => {
          if (generation !== renderGeneration || dependencies.activeTab() !== tab) return;
          dataFields = fields;
          interactions?.refresh();
        })
        .catch(() => undefined);
    }
  }

  /** Aplica edições do designer, troca o texto e redesenha já, sem esperar o atraso da digitação. */
  async function apply(plan: { edits: DesignEdit[]; select: number[] | null }): Promise<boolean> {
    const tab = dependencies.activeTab();
    if (!tab || !isDesignTab(tab) || plan.edits.length === 0) return false;
    const source = dependencies.source();
    try {
      const next = isSceneTab(tab)
        ? await (dependencies.editScene ?? dependencies.editDesign)(source, plan.edits)
        : await dependencies.editDesign(source, plan.edits);
      if (dependencies.activeTab() !== tab || dependencies.source() !== source) return false;
      selections.set(tab.id, plan.select ? pathKey(plan.select) : null);
      if (next !== source) dependencies.replaceSource(next);
      refresh();
      return true;
    } catch (error) {
      dependencies.setStatus(String(error).replace(/^Error: /, ""), "error");
      refresh();
      return false;
    }
  }

  function refresh() {
    if (timer !== null) clearTimer(timer);
    timer = null;
    void render();
  }

  function scheduleRender() {
    if (timer !== null) clearTimer(timer);
    timer = setTimer(() => {
      timer = null;
      void render();
    }, RENDER_DELAY_MS);
  }

  function setView(view: DesignView) {
    const tab = dependencies.activeTab();
    if (!tab || !isDesignTab(tab)) return;
    views.set(tab.id, view);
    applyView(tab);
    if (view !== "text") refresh();
    dependencies.setStatus(`Vista ${VIEW_LABELS[view]}`, "ok");
  }

  function setMode(mode: DesignMode) {
    const tab = dependencies.activeTab();
    if (!tab || !isDesignTab(tab) || isSceneTab(tab) || !dependencies.mode) return;
    modes.set(tab.id, mode);
    applyView(tab);
    updateOverflow(tab);
    if (mode === "edit") refresh();
    dependencies.setStatus(mode === "run" ? "Executando a tela no desenho" : "Editando o desenho da tela", "ok");
  }

  function select(path: string | null, moveCursor: boolean) {
    const tab = dependencies.activeTab();
    if (!tab) return;
    selections.set(tab.id, path);
    // Com Abas, a seleção decide qual aba aparece: redesenha em vez de só destacar.
    if (tree && hasTabs(tree)) {
      canvas.paint(tree, sizes, path, imageSources, previewSizeFor(dependencies.activeTab(), tree));
      const tab = dependencies.activeTab();
      if (tab) updateOverflow(tab);
    } else canvas.highlight(path);
    interactions?.refresh();
    if (moveCursor && path !== null && tree) {
      const node = nodeAt(tree, pathFromKey(path));
      if (node) dependencies.selectInEditor(node.from);
    }
  }

  async function addSceneObject(kind: string): Promise<boolean> {
    const tab = dependencies.activeTab();
    if (!tab || !isSceneTab(tab) || !tree) return false;
    const name = `objeto${tree.children.length + 1}`;
    const [objectKind, resource] = kind.split("|");
    const attrs: [string, string][] = [
      ["Nome", name],
      ["Tipo", objectKind],
      ["X", "16"],
      ["Y", "16"],
      ["Largura", "48"],
      ["Altura", "48"],
    ];
    if (resource) attrs.push(["Recurso", resource]);
    return apply({
      edits: [{ kind: "insert", parent: [], index: tree.children.length, tag: "Objeto", attributes: attrs }],
      select: [tree.children.length],
    });
  }

  async function insertTool(tag: string): Promise<boolean> {
    const tab = dependencies.activeTab();
    if (!tab || !isDesignTab(tab) || !tree) return false;
    if (isSceneTab(tab)) return addSceneObject(tag);
    const plan = insertPlan(tree, tag, keyboardTarget(tree, selections.get(tab.id) ?? null));
    return plan ? apply(plan) : false;
  }

  /** F7 alterna entre o desenho e o code-behind. */
  async function toggleCode(): Promise<boolean> {
    const tab = dependencies.activeTab();
    if (!tab?.workspaceId || !tab.workspacePath) return false;
    if (isDesignTab(tab)) {
      const code = existingCodeBehind(tab);
      if (code === null) {
        dependencies.setStatus("Esta tela ainda não tem código: ele é criado quando você liga o primeiro evento.");
        return true;
      }
      return dependencies.openFile(tab.workspaceId, code);
    }
    const design = designPathForCode(tab.workspacePath);
    if (!design || !dependencies.hasFile(tab.workspaceId, design)) return false;
    const opened = await dependencies.openFile(tab.workspaceId, design);
    const designTab = dependencies.activeTab();
    if (opened && designTab && isDesignTab(designTab) && viewOf(designTab) === "text") {
      views.set(designTab.id, "design");
      sync();
    }
    return opened;
  }

  function sync() {
    const tab = dependencies.activeTab();
    applyView(tab);
    tree = null;
    dataFields = null;
    dependencies.viewport.replaceChildren();
    if (dependencies.preview) renderOverflowList(dependencies.preview.overflow, [], () => {});
    if (tab && isDesignTab(tab) && viewOf(tab) !== "text") refresh();
  }

  dependencies.buttons.design.addEventListener("click", () => setView("design"));
  dependencies.buttons.split.addEventListener("click", () => setView("split"));
  dependencies.buttons.text.addEventListener("click", () => setView("text"));
  dependencies.buttons.tela?.addEventListener("click", () => setView("tela"));
  dependencies.preview?.select.addEventListener("change", changePreviewPreset);
  dependencies.preview?.width.addEventListener("change", changeCustomPreviewSize);
  dependencies.preview?.height.addEventListener("change", changeCustomPreviewSize);
  dependencies.mode?.edit.addEventListener("click", () => setMode("edit"));
  dependencies.mode?.run.addEventListener("click", () => setMode("run"));
  dependencies.mode?.restart.addEventListener("click", () => {
    const tab = dependencies.activeTab();
    if (tab && liveTabId === tab.id) dependencies.mode?.live.start();
  });

  interactions =
    dependencies.mountInteractions?.({
      viewport: dependencies.viewport,
      frame: currentFrame,
      tree: () => tree,
      selected: () => {
        const tab = dependencies.activeTab();
        return tab ? (selections.get(tab.id) ?? null) : null;
      },
      select: (path, moveCursor) => select(path, moveCursor),
      apply,
      setStatus: dependencies.setStatus,
      schema: () => (isSceneTab(dependencies.activeTab()) ? SCENE_DESIGN_SCHEMA : schema),
      sizes: () => sizes,
      dataFields: () => dataFields,
      accessibilityFindings: () => accessibilityFindings,
      createHandler,
      imageFiles: () => {
        const tab = dependencies.activeTab();
        return tab ? (dependencies.imageFiles?.(tab) ?? []) : [];
      },
      browseImage: () => {
        const tab = dependencies.activeTab();
        return tab ? (dependencies.browseImage?.(tab) ?? Promise.resolve(null)) : Promise.resolve(null);
      },
    }) ?? null;

  function history(direction: "undo" | "redo") {
    const run = direction === "undo" ? dependencies.undo : dependencies.redo;
    if (run?.()) refresh();
  }
  dependencies.viewport.addEventListener("keydown", (event) => {
    if (!(event.ctrlKey || event.metaKey) || event.altKey) return;
    const key = event.key.toLowerCase();
    if (key === "z" && !event.shiftKey) {
      event.preventDefault();
      history("undo");
    } else if (key === "y" || (key === "z" && event.shiftKey)) {
      event.preventDefault();
      history("redo");
    }
  });

  /**
   * Duplo clique num controle: liga o evento padrão a uma função (a que já
   * estiver ligada, ou `btnOk_clicar`) e leva ao code-behind, criando o
   * arquivo e a função quando faltam.
   */
  async function createHandler(path: string, requestedEvent?: string): Promise<boolean> {
    const tab = dependencies.activeTab();
    if (!tab || !isDesignTab(tab) || !tree || !schema || !tab.workspaceId || !tab.workspacePath) return false;
    const node = nodeAt(tree, pathFromKey(path));
    const info = node && schemaFor(schema, node.tag);
    if (!node || !info) return false;
    const event = requestedEvent ?? info.defaultEvent;
    if (!event) {
      dependencies.setStatus(`${info.label} não tem evento padrão; ligue um evento na aba Eventos.`);
      return false;
    }
    if (
      requestedEvent &&
      requestedEvent !== info.defaultEvent &&
      !info.attributes.some((attribute) => attribute.type === "event" && attribute.name === requestedEvent)
    ) {
      dependencies.setStatus(`${requestedEvent} não é um evento de ${info.label}.`);
      return false;
    }
    const window = attributeOf(tree, "Nome") ?? "Janela";
    const controlName =
      attributeOf(node, "Nome") ?? (path === "" ? window : node.tag.charAt(0).toLowerCase() + node.tag.slice(1));
    const handler = handlerName(attributeOf(node, event), controlName, event);
    if (attributeOf(node, event) !== handler) {
      const applied = await apply({
        edits: [{ kind: "setAttribute", path: pathFromKey(path), name: event, value: handler }],
        select: pathFromKey(path),
      });
      if (!applied) return false;
    }
    const workspaceId = tab.workspaceId;
    const existing = existingCodeBehind(tab);
    let created = false;
    if (existing) {
      if (!(await dependencies.openFile(workspaceId, existing))) return false;
    } else {
      if (!dependencies.createFile || !(await dependencies.createFile(workspaceId, codeBehindPath(tab.workspacePath))))
        return false;
      created = true;
    }
    let code = dependencies.source();
    if (created && code === "") {
      const template = codeBehindTemplate(window, attributeOf(tree, "Dados") ?? null);
      dependencies.editActive?.({ from: 0, insert: template }, template.length);
      code = template;
    }
    const plan = placeHandler(code, handler, window);
    dependencies.editActive?.(plan.insert === null ? null : { from: plan.from, insert: plan.insert }, plan.cursor);
    dependencies.setStatus(
      plan.insert === null ? `Função ${handler}` : `Função ${handler} criada no código da tela`,
      "ok",
    );
    return true;
  }

  dependencies.viewport.addEventListener("dblclick", (event) => {
    const target = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-path]");
    if (target?.dataset.path !== undefined) void createHandler(target.dataset.path);
  });

  dependencies.viewport.addEventListener("click", (event) => {
    const target = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-path]");
    select(target?.dataset.path ?? null, true);
  });

  return {
    /** Depois de trocar de aba. */
    sync,
    /** A aba ativa veio do nó de tela no Explorador: abre na vista dividida padrão. */
    screenOpened() {
      const tab = dependencies.activeTab();
      if (!tab || !isDesignTab(tab)) return;
      sync();
    },
    /** Mudanças no editor: redesenha o texto alterado e segue o cursor. */
    editorChanged(docChanged: boolean, selectionSet: boolean) {
      const tab = dependencies.activeTab();
      if (!tab || !isDesignTab(tab) || viewOf(tab) === "text") return;
      if (docChanged) {
        scheduleRender();
        if (liveTabId === tab.id) dependencies.mode?.live.schedule();
      } else if (selectionSet && tree) {
        const path = pathAtOffset(tree, dependencies.cursorOffset());
        select(path ? pathKey(path) : null, false);
      }
    },
    /** O code-behind mudou (no editor ao lado ou em outra aba): a tela em execução se refaz. */
    codeChanged(codeTab: Tab) {
      const tab = dependencies.activeTab();
      if (!tab || liveTabId !== tab.id || !codeTab.workspacePath) return;
      if (codeTab.workspaceId !== tab.workspaceId) return;
      if (designPathForCode(codeTab.workspacePath) !== tab.workspacePath) return;
      dependencies.mode?.live.schedule();
    },
    /** Tamanhos padrão e imagens já carregadas, para a tela em execução desenhar igual. */
    canvasResources: () => ({
      sizes,
      images: imageSources,
      previewSize: previewSizeFor(dependencies.activeTab()),
    }),
    /** Modo do canvas da aba ativa: Editar ou Executar. */
    mode(): DesignMode | null {
      const tab = dependencies.activeTab();
      return tab && isDesignTab(tab) ? modeOf(tab) : null;
    },
    setMode,
    /** Selects an AST path after opening the paired design tab. */
    async selectElement(
      path: number[],
      expectedSource?: string,
      range?: { from: number; to: number },
    ): Promise<boolean> {
      const tab = dependencies.activeTab();
      if (!tab || !isDesignTab(tab)) return false;
      if (expectedSource !== undefined && dependencies.source() !== expectedSource) return false;
      setView("design");
      await render();
      if (
        dependencies.activeTab() !== tab ||
        !tree ||
        (expectedSource !== undefined && dependencies.source() !== expectedSource)
      )
        return false;
      const key = pathKey(path);
      if (!nodeAt(tree, path)) return false;
      select(key, false);
      if (range) dependencies.selectRangeInEditor?.(range.from, range.to);
      return true;
    },
    toggleCode,
    createHandler,
    /**
     * Prévia visual numa tela (ADR 0021, Etapa B): o `.design` vai para a
     * vista Design; no código da tela, abre o `.design` nessa vista. Falso se a
     * aba não é de uma tela.
     */
    async showScreen(): Promise<boolean> {
      const tab = dependencies.activeTab();
      if (!tab) return false;
      if (isDesignTab(tab)) {
        setView("design");
        return true;
      }
      return toggleCode();
    },
    /** Clique ou Enter num item da caixa de ferramentas: insere no contêiner selecionado. */
    async insertTool(tag: string): Promise<boolean> {
      return insertTool(tag);
    },
    /** Esquece a vista e a seleção de uma aba fechada. */
    forget(tabId: number) {
      views.delete(tabId);
      modes.delete(tabId);
      selections.delete(tabId);
    },
  };
}
