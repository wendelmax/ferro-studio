/**
 * Modelo do canvas do designer visual (ADR 0018, Fase 2): converte a árvore
 * do `.design` em caixas com estilo CSS, sem tocar no DOM. O DOM é montado por
 * `canvas-dom.ts`; separar as duas partes deixa as regras de layout testáveis.
 *
 * As regras seguem os três níveis do formato: posição livre por X/Y na
 * `Janela` e no `Painel`; `Pilha`, `Grade` e `Encaixe` posicionando os filhos;
 * e vínculos `{dados.campo}` mostrados como marcadores, porque o designer não
 * executa o programa.
 */
/** Elemento de um `.design` como o designer visual o recebe (ADR 0018). */
export type DesignNode = {
  tag: string;
  /** Posições entre os elementos filhos, a partir da `<Janela>`. */
  path: number[];
  attributes: { name: string; value: string }[];
  text: string | null;
  /** Início e fim da tag no texto, em UTF-16. */
  from: number;
  to: number;
  children: DesignNode[];
};

export type CanvasStyle = Record<string, string>;

/** Pedaço de texto: normal, a letra da tecla de acesso (`_Salvar`) ou um vínculo. */
/** Pedaço de texto: normal, a letra da tecla de acesso, um vínculo, ou o valor de exemplo de um vínculo. */
export type TextRun = { text: string; kind: "plain" | "access" | "binding" | "sample" };

export type CanvasKind =
  | "window"
  | "panel"
  | "stack"
  | "grid"
  | "dock"
  | "dock-rest"
  | "label"
  | "button"
  | "textbox"
  | "checkbox"
  | "radio"
  | "list"
  | "combo"
  | "image"
  | "slider"
  | "spinbox"
  | "switch"
  | "progress"
  | "spinner"
  | "group"
  | "tabs"
  | "tab"
  | "scroll"
  | "table"
  | "date"
  | "time"
  | "unknown";

export type CanvasBox = {
  /** Caminho do elemento (`"0.1"`; `""` é a janela); `null` em caixas auxiliares do `Encaixe`. */
  path: string | null;
  tag: string;
  name: string | null;
  kind: CanvasKind;
  style: CanvasStyle;
  text: TextRun[] | null;
  placeholder: string | null;
  items: string[];
  checked: boolean;
  disabled: boolean;
  /** `Visivel="falso"`: esmaecido no designer, escondido na execução. */
  hidden: boolean;
  /** Item escolhido de `Lista` e `Combo` (`-1` para nenhum). */
  selected: number;
  /** `Valor` de `Deslizante`, `CaixaNumero` e `BarraProgresso`. */
  value: number;
  /** `Minimo` e `Maximo` de `Deslizante` e `CaixaNumero`. */
  range: [number, number];
  /** `CaixaTexto Multilinha="verdadeiro"`. */
  multiline: boolean;
  /** `BarraProgresso Indeterminado` ou `IndicadorOcupado Ativo`: anima sem mostrar quanto falta. */
  busy: boolean;
  /** Abas: o título e o caminho de cada `<Aba>`; `selected` é a aberta. */
  pages: { title: TextRun[]; path: string }[];
  /** Títulos das colunas da `Tabela` (as linhas ficam em `items`). */
  columns: string[];
  /** Prévia carregada de `Imagem Arquivo`, quando o recurso está disponível. */
  imageUrl?: string | null;
  /** Tamanho do conteúdo da `Rolagem`, quando declarado. */
  content: [number | null, number | null] | null;
  /** `SeletorData` e `SeletorHora`: o valor para mostrar (`15/03/2026`) e no formato do navegador (`2026-03-15`). */
  stamp: { shown: string; iso: string } | null;
  children: CanvasBox[];
};

/** Um item de menu: opção (com `name` para o evento), submenu ou separador. */
export type MenuEntry = {
  path: string;
  name: string | null;
  title: string;
  enabled: boolean;
  separator: boolean;
  children: MenuEntry[];
};

/** Componente sem aparência, mostrado na faixa abaixo da janela. */
export type CanvasComponent = { path: string; tag: string; name: string | null };

export type CanvasModel = {
  window: CanvasBox;
  title: TextRun[];
  components: CanvasComponent[];
  /** Os itens da barra de menus (`<Menu>`), ou `null` sem menu. */
  menuBar: MenuEntry[] | null;
  /** Menus de contexto, pelo nome do controle do `Alvo`. */
  contextMenus: { target: string; items: MenuEntry[] }[];
};

/** Tamanho inicial de cada controle quando não há `Largura`/`Altura` (vem do esquema). */
export type DefaultSizes = Readonly<Record<string, readonly [number, number]>>;

/** Valores de `<DadosExemplo>`: o designer mostra `Resultado: 42` em vez de `{dados.resultado}`. */
export type SampleData = ReadonlyMap<string, string>;

type BuildContext = {
  sizes: DefaultSizes;
  sample: SampleData;
  selected: string | null;
  imageSources: ReadonlyMap<string, string>;
};

const KINDS: Record<string, CanvasKind> = {
  Janela: "window",
  Painel: "panel",
  Pilha: "stack",
  Grade: "grid",
  Encaixe: "dock",
  Rotulo: "label",
  Botao: "button",
  CaixaTexto: "textbox",
  CaixaSelecao: "checkbox",
  BotaoOpcao: "radio",
  Lista: "list",
  Combo: "combo",
  Imagem: "image",
  Deslizante: "slider",
  CaixaNumero: "spinbox",
  Interruptor: "switch",
  BarraProgresso: "progress",
  IndicadorOcupado: "spinner",
  Grupo: "group",
  Abas: "tabs",
  Aba: "tab",
  Rolagem: "scroll",
  Tabela: "table",
  SeletorData: "date",
  SeletorHora: "time",
};
const COMPONENTS = new Set(["Temporizador", "DialogoArquivo", "Menu", "MenuContexto"]);
const NOT_VISUAL = new Set(["Item", "DadosExemplo", "ItemMenu", "Separador", ...COMPONENTS]);
const LAYOUTS = new Set<CanvasKind>(["stack", "grid", "dock"]);
const ALIGN: Record<string, string> = {
  Inicio: "start",
  Centro: "center",
  Fim: "end",
  Esticar: "stretch",
};

/** Como um elemento posiciona os filhos. */
export type ContainerLayout = "free" | "stack" | "grid" | "dock" | "none";

export function layoutOf(tag: string): ContainerLayout {
  if (tag === "Janela" || tag === "Painel" || tag === "Grupo" || tag === "Aba" || tag === "Rolagem")
    return "free";
  if (tag === "Pilha") return "stack";
  if (tag === "Grade") return "grid";
  if (tag === "Encaixe") return "dock";
  return "none";
}

/** Componente sem aparência (`Temporizador`, `DialogoArquivo`): fica direto na `Janela`. */
export function isComponentTag(tag: string): boolean {
  return COMPONENTS.has(tag);
}

/** Elemento que aparece na janela (não é `Item`, `DadosExemplo` nem componente). */
export function isVisualTag(tag: string): boolean {
  return !NOT_VISUAL.has(tag);
}

export function attributeOf(node: DesignNode, name: string): string | undefined {
  return node.attributes.find((attribute) => attribute.name === name)?.value;
}

export const pathKey = (path: readonly number[]): string => path.join(".");

export function pathFromKey(key: string): number[] {
  return key === "" ? [] : key.split(".").map(Number);
}

function attributes(node: DesignNode): Map<string, string> {
  return new Map(node.attributes.map((attribute) => [attribute.name, attribute.value]));
}

function integer(value: string | undefined): number | null {
  if (value === undefined || !/^-?\d+$/.test(value.trim())) return null;
  return Number(value);
}

/** `"8"`, `"8,4"` (horizontal, vertical) ou `"1,2,3,4"` (esquerda, cima, direita, baixo), em CSS. */
export function thicknessCss(value: string | undefined): string | null {
  if (value === undefined) return null;
  const parts = value.split(",").map((part) => integer(part));
  if (parts.some((part) => part === null || part < 0)) return null;
  const n = parts as number[];
  if (n.length === 1) return `${n[0]}px`;
  if (n.length === 2) return `${n[1]}px ${n[0]}px`;
  if (n.length === 4) return `${n[1]}px ${n[2]}px ${n[3]}px ${n[0]}px`;
  return null;
}

/** Trilhas da `Grade` (`"Auto,*,2*,120"`) em `grid-template`. */
export function tracksCss(value: string | undefined): string {
  if (value === undefined || value.trim() === "") return "1fr";
  return value
    .split(",")
    .map((part) => {
      const track = part.trim();
      if (track === "Auto") return "auto";
      if (track === "*") return "1fr";
      const star = /^(\d+)\*$/.exec(track);
      if (star) return `${star[1]}fr`;
      return integer(track) !== null ? `${track}px` : "1fr";
    })
    .join(" ");
}

/**
 * Texto com vínculos e tecla de acesso. `{dados.campo}` vira um marcador,
 * `\{`/`\}` são chaves literais, `_X` marca a tecla de acesso e `__` é um
 * sublinhado. O texto da `Janela` não tem tecla de acesso.
 */
export function textRuns(
  value: string,
  accessKey = true,
  sample: SampleData = new Map(),
): TextRun[] {
  const runs: TextRun[] = [];
  let plain = "";
  let accessUsed = !accessKey;
  const flush = () => {
    if (plain) runs.push({ text: plain, kind: "plain" });
    plain = "";
  };
  for (let index = 0; index < value.length; index++) {
    const char = value[index];
    const next = value[index + 1];
    if (char === "\\" && (next === "{" || next === "}")) {
      plain += next;
      index++;
    } else if (char === "{") {
      const end = value.indexOf("}", index + 1);
      if (end < 0) {
        plain += value.slice(index);
        break;
      }
      flush();
      const binding = value.slice(index, end + 1);
      const example = sampleFor(binding, sample);
      runs.push(
        example === undefined
          ? { text: binding, kind: "binding" }
          : { text: example, kind: "sample" },
      );
      index = end;
    } else if (char === "_" && next === "_" && accessKey) {
      plain += "_";
      index++;
    } else if (char === "_" && !accessUsed && next !== undefined) {
      flush();
      runs.push({ text: next, kind: "access" });
      accessUsed = true;
      index++;
    } else {
      plain += char;
    }
  }
  flush();
  return runs;
}

/** Valor de exemplo de `{dados.campo}` (só campos diretos de `dados`). */
function sampleFor(binding: string, sample: SampleData): string | undefined {
  const match = /^\{\s*dados\.([A-Za-z_][A-Za-z0-9_]*)\s*\}$/.exec(binding);
  return match ? sample.get(match[1]) : undefined;
}

/** Atributo com o vínculo inteiro (`Habilitado="{dados.pode}"`) trocado pelo exemplo. */
function sampled(value: string | undefined, sample: SampleData): string | undefined {
  return value === undefined ? undefined : (sampleFor(value.trim(), sample) ?? value);
}

/** Lê `<DadosExemplo>` da janela. */
export function sampleData(root: DesignNode): SampleData {
  const element = root.children.find((child) => child.tag === "DadosExemplo");
  return new Map((element?.attributes ?? []).map((attribute) => [attribute.name, attribute.value]));
}

/** Caminhos únicos usados pelos controles `Imagem` da tela. */
export function imagePaths(root: DesignNode): string[] {
  const paths = new Set<string>();
  const visit = (node: DesignNode) => {
    if (node.tag === "Imagem") {
      const path = attributeOf(node, "Arquivo");
      if (path) paths.add(path);
    }
    node.children.forEach(visit);
  };
  visit(root);
  return [...paths];
}

function visualChildren(node: DesignNode): DesignNode[] {
  return node.children.filter((child) => !NOT_VISUAL.has(child.tag));
}

function box(
  node: DesignNode,
  kind: CanvasKind,
  style: CanvasStyle,
  sample: SampleData = new Map(),
): CanvasBox {
  const attrs = attributes(node);
  return {
    path: pathKey(node.path),
    tag: node.tag,
    name: attrs.get("Nome") ?? null,
    kind,
    style,
    text: null,
    placeholder: null,
    items: [],
    checked: attrs.get("Marcado") === "verdadeiro",
    disabled: sampled(attrs.get("Habilitado"), sample) === "falso",
    hidden: sampled(attrs.get("Visivel"), sample) === "falso",
    selected: integer(attrs.get("Selecionado")) ?? -1,
    value: integer(sampled(attrs.get("Valor"), sample)) ?? 0,
    range: [integer(attrs.get("Minimo")) ?? 0, integer(attrs.get("Maximo")) ?? 100],
    multiline: attrs.get("Multilinha") === "verdadeiro",
    busy: sampled(attrs.get("Indeterminado") ?? attrs.get("Ativo"), sample) === "verdadeiro",
    pages: [],
    columns: [],
    content: null,
    stamp: null,
    children: [],
  };
}

type ParentLayout =
  | "free"
  | "free-fill"
  | "stack-vertical"
  | "stack-horizontal"
  | "grid"
  | "dock"
  | "tabs";

function placement(node: DesignNode, parent: ParentLayout, ctx: BuildContext): CanvasStyle {
  const attrs = attributes(node);
  const style: CanvasStyle = {};
  const width = integer(attrs.get("Largura"));
  const height = integer(attrs.get("Altura"));
  const margin = thicknessCss(attrs.get("Margem"));
  if (margin) style.margin = margin;
  if (sampled(attrs.get("Visivel"), ctx.sample) === "falso") style.opacity = "0.45";
  const [defaultWidth, defaultHeight] = ctx.sizes[node.tag] ?? [100, 24];

  switch (parent) {
    case "free":
      style.position = "absolute";
      style.left = `${integer(attrs.get("X")) ?? 0}px`;
      style.top = `${integer(attrs.get("Y")) ?? 0}px`;
      style.width = `${width ?? defaultWidth}px`;
      style.height = `${height ?? defaultHeight}px`;
      break;
    case "free-fill":
      // Pilha, Grade ou Encaixe sozinhos na Janela ou no Painel ocupam tudo.
      style.width = width !== null ? `${width}px` : "100%";
      style.height = height !== null ? `${height}px` : "100%";
      break;
    case "stack-vertical":
    case "stack-horizontal": {
      const across =
        parent === "stack-vertical" ? attrs.get("Alinhamento") : attrs.get("AlinhamentoVertical");
      style["align-self"] = ALIGN[across ?? "Esticar"] ?? "stretch";
      if (width !== null) style.width = `${width}px`;
      if (height !== null) style.height = `${height}px`;
      if (parent === "stack-vertical" && height === null)
        style["min-height"] = `${defaultHeight}px`;
      if (parent === "stack-horizontal" && width === null) style["min-width"] = `${defaultWidth}px`;
      break;
    }
    case "grid":
      style["grid-row"] = String((integer(attrs.get("Linha")) ?? 0) + 1);
      style["grid-column"] = String((integer(attrs.get("Coluna")) ?? 0) + 1);
      style["justify-self"] = ALIGN[attrs.get("Alinhamento") ?? "Esticar"] ?? "stretch";
      style["align-self"] = ALIGN[attrs.get("AlinhamentoVertical") ?? "Esticar"] ?? "stretch";
      if (width !== null) style.width = `${width}px`;
      if (height !== null) style.height = `${height}px`;
      style["min-height"] = `${defaultHeight}px`;
      break;
    case "dock":
      if (width !== null) style.width = `${width}px`;
      if (height !== null) style.height = `${height}px`;
      break;
    case "tabs":
      // A página ocupa o espaço das Abas abaixo dos títulos.
      style.flex = "1 1 auto";
      style.position = "relative";
      style["min-height"] = "0";
      break;
  }
  return style;
}

function element(node: DesignNode, parent: ParentLayout, ctx: BuildContext): CanvasBox {
  const attrs = attributes(node);
  const kind = KINDS[node.tag] ?? "unknown";
  const style = placement(node, parent, ctx);
  const result = box(node, kind, style, ctx.sample);
  const padding = thicknessCss(attrs.get("Preenchimento"));
  if (padding) style.padding = padding;

  const text = attrs.get("Texto");
  switch (kind) {
    case "label":
    case "button":
    case "checkbox":
    case "radio":
    case "switch":
      result.text = textRuns(
        text ?? (kind === "label" ? (result.name ?? "Rótulo") : (result.name ?? node.tag)),
        true,
        ctx.sample,
      );
      break;
    case "textbox":
      result.text = text ? textRuns(text, false, ctx.sample) : null;
      result.placeholder = attrs.get("TextoVazio") ?? null;
      break;
    case "list":
    case "combo":
      result.items = node.children
        .filter((child) => child.tag === "Item")
        .map((child) => child.text ?? "");
      break;
    case "image":
      result.imageUrl = ctx.imageSources.get(attrs.get("Arquivo") ?? "") ?? null;
      result.text = [{ text: attrs.get("Arquivo") ?? "Imagem", kind: "plain" }];
      break;
    case "tabs": {
      const pages = visualChildren(node).filter((child) => child.tag === "Aba");
      result.pages = pages.map((page, index) => ({
        title: textRuns(attributeOf(page, "Titulo") ?? `Aba ${index + 1}`, false, ctx.sample),
        path: pathKey(page.path),
      }));
      // No designer, abre a aba que tem o elemento selecionado; senão, a AbaAtual.
      const holding =
        ctx.selected === null
          ? -1
          : result.pages.findIndex(
              (page) => ctx.selected === page.path || ctx.selected!.startsWith(`${page.path}.`),
            );
      const current = integer(sampled(attrs.get("AbaAtual"), ctx.sample)) ?? 0;
      result.selected =
        holding >= 0 ? holding : Math.min(Math.max(current, 0), Math.max(pages.length - 1, 0));
      style.display = "flex";
      style["flex-direction"] = "column";
      const page = pages[result.selected];
      result.children = page ? [element(page, "tabs", ctx)] : [];
      break;
    }
    case "tab":
      result.children = children(node, "free", ctx);
      break;
    case "scroll": {
      style.overflow = "auto";
      style.position ??= "relative";
      const contentWidth = integer(attrs.get("LarguraConteudo"));
      const contentHeight = integer(attrs.get("AlturaConteudo"));
      result.content =
        contentWidth !== null || contentHeight !== null ? [contentWidth, contentHeight] : null;
      result.children = children(node, "free", ctx);
      break;
    }
    case "date": {
      const two = (n: number) => String(n).padStart(2, "0");
      const day = integer(sampled(attrs.get("Dia"), ctx.sample)) ?? 1;
      const month = integer(sampled(attrs.get("Mes"), ctx.sample)) ?? 1;
      const year = integer(sampled(attrs.get("Ano"), ctx.sample)) ?? 2000;
      result.stamp = {
        shown: `${two(day)}/${two(month)}/${year}`,
        iso: `${String(year).padStart(4, "0")}-${two(month)}-${two(day)}`,
      };
      break;
    }
    case "time": {
      const two = (n: number) => String(n).padStart(2, "0");
      const hour = integer(sampled(attrs.get("Hora"), ctx.sample)) ?? 0;
      const minute = integer(sampled(attrs.get("Minuto"), ctx.sample)) ?? 0;
      result.stamp = { shown: `${two(hour)}:${two(minute)}`, iso: `${two(hour)}:${two(minute)}` };
      break;
    }
    case "table":
      result.columns = (attrs.get("Colunas") ?? "")
        .split(",")
        .map((title) => title.trim())
        .filter(Boolean);
      result.items = node.children
        .filter((child) => child.tag === "Item")
        .map((child) => child.text ?? "");
      break;
    case "group":
      result.text = textRuns(attrs.get("Titulo") ?? result.name ?? "Grupo", false, ctx.sample);
      style.border = "1px solid var(--design-border)";
      result.children = children(node, "free", ctx);
      style.position ??= "relative";
      break;
    case "panel":
      result.text = attrs.has("Titulo")
        ? textRuns(attrs.get("Titulo") ?? "", false, ctx.sample)
        : null;
      if (attrs.get("Borda") === "verdadeiro" || attrs.has("Titulo"))
        style.border = "1px solid var(--design-border)";
      result.children = children(node, "free", ctx);
      style.position ??= "relative";
      break;
    case "stack": {
      const horizontal = attrs.get("Orientacao") === "Horizontal";
      style.display = "flex";
      style["flex-direction"] = horizontal ? "row" : "column";
      style.gap = `${integer(attrs.get("Espaco")) ?? 0}px`;
      result.children = visualChildren(node).map((child) =>
        element(child, horizontal ? "stack-horizontal" : "stack-vertical", ctx),
      );
      break;
    }
    case "grid":
      style.display = "grid";
      style["grid-template-rows"] = tracksCss(attrs.get("Linhas"));
      style["grid-template-columns"] = tracksCss(attrs.get("Colunas"));
      style.gap = `${integer(attrs.get("Espaco")) ?? 0}px`;
      result.children = visualChildren(node).map((child) => element(child, "grid", ctx));
      break;
    case "dock":
      style.display = "flex";
      result.children = [dock(visualChildren(node), ctx)];
      break;
  }
  return result;
}

/** Filhos de um contêiner de posição livre. */
function children(node: DesignNode, layout: "free", ctx: BuildContext): CanvasBox[] {
  const visual = visualChildren(node);
  const fills = visual.length === 1 && LAYOUTS.has(KINDS[visual[0].tag] ?? "unknown");
  return visual.map((child) => element(child, fills ? "free-fill" : layout, ctx));
}

const DOCK_DIRECTION: Record<string, string> = {
  Cima: "column",
  Baixo: "column-reverse",
  Esquerda: "row",
  Direita: "row-reverse",
};

/**
 * O `Encaixe` vira uma cadeia de caixas flexíveis: cada filho ocupa a borda
 * do seu `Encaixar` e deixa o resto para os seguintes. O último filho sem
 * `Encaixar` preenche o que sobra; um filho sem `Encaixar` que não é o último
 * fica à esquerda, como no WPF.
 */
function dock(nodes: DesignNode[], ctx: BuildContext): CanvasBox {
  const rest: CanvasBox = {
    path: null,
    tag: "",
    name: null,
    kind: "dock-rest",
    style: { display: "flex", flex: "1 1 auto", "min-width": "0", "min-height": "0" },
    text: null,
    placeholder: null,
    items: [],
    checked: false,
    disabled: false,
    hidden: false,
    selected: -1,
    value: 0,
    range: [0, 100],
    multiline: false,
    busy: false,
    pages: [],
    columns: [],
    content: null,
    stamp: null,
    children: [],
  };
  const [first, ...others] = nodes;
  if (!first) return rest;
  const declared = attributes(first).get("Encaixar");
  const child = element(first, "dock", ctx);
  if (!declared && others.length === 0) {
    child.style.flex = "1 1 auto";
    rest.children = [child];
    return rest;
  }
  child.style.flex = "0 0 auto";
  rest.style["flex-direction"] = DOCK_DIRECTION[declared ?? "Esquerda"] ?? "row";
  rest.children = [child, dock(others, ctx)];
  return rest;
}

/** Monta o modelo do canvas a partir da raiz `<Janela>`. */
export function buildCanvasModel(
  root: DesignNode,
  sizes: DefaultSizes = {},
  useSample = true,
  selected: string | null = null,
  imageSources: ReadonlyMap<string, string> = new Map(),
): CanvasModel {
  const ctx: BuildContext = {
    sizes,
    sample: useSample ? sampleData(root) : new Map(),
    selected,
    imageSources,
  };
  const attrs = attributes(root);
  const style: CanvasStyle = {
    position: "relative",
    width: `${integer(attrs.get("Largura")) ?? 400}px`,
    height: `${integer(attrs.get("Altura")) ?? 300}px`,
  };
  const padding = thicknessCss(attrs.get("Preenchimento"));
  if (padding) style.padding = padding;
  const window = box(root, "window", style);
  window.children = children(root, "free", ctx);
  const components = root.children
    .filter((child) => COMPONENTS.has(child.tag))
    .map((child) => ({
      path: pathKey(child.path),
      tag: child.tag,
      name: attributes(child).get("Nome") ?? null,
    }));
  const bar = root.children.find((child) => child.tag === "Menu");
  const contextMenus = root.children
    .filter((child) => child.tag === "MenuContexto")
    .map((menu) => ({ target: attributeOf(menu, "Alvo") ?? "", items: menuEntries(menu) }));
  return {
    window,
    title: textRuns(attrs.get("Titulo") ?? "", false, ctx.sample),
    components,
    menuBar: bar ? menuEntries(bar) : null,
    contextMenus,
  };
}

/** Palco 2D de um `.cena`, com objetos absolutamente posicionados. */
export function buildSceneCanvasModel(root: DesignNode): CanvasModel {
  const attrs = attributes(root);
  const width = integer(attrs.get("Largura")) ?? 800;
  const height = integer(attrs.get("Altura")) ?? 600;
  const window = box(root, "window", {
    position: "relative",
    width: `${width}px`,
    height: `${height}px`,
  });
  window.tag = "Cena";
  window.kind = "window";
  window.path = "";
  window.name = attrs.get("Nome") ?? null;
  window.children = root.children
    .filter((child) => child.tag === "Objeto")
    .map((child) => {
      const values = attributes(child);
      const x = Number(values.get("X")) || 0;
      const y = Number(values.get("Y")) || 0;
      const w = Number(values.get("Largura")) || 32;
      const h = Number(values.get("Altura")) || 32;
      const style: CanvasStyle = {
        position: "absolute",
        left: `${x}px`,
        top: `${y}px`,
        width: `${w}px`,
        height: `${h}px`,
        transform: `rotate(${Number(values.get("Rotacao")) || 0}deg)`,
        opacity: values.get("Opacidade") ?? "1",
        zIndex: values.get("Camada") ?? "0",
        display: values.get("Visivel") === "falso" ? "none" : "grid",
        placeItems: "center",
        border: "1px dashed var(--design-selection)",
        background: "#486a9c",
        color: "white",
      };
      if (values.get("Tipo") === "Imagem" && values.get("Recurso")) {
        style.background = "repeating-conic-gradient(#777 0% 25%, #aaa 0% 50%) 50% / 16px 16px";
      } else if (values.get("Tipo") === "Elipse") style.borderRadius = "50%";
      else if (values.get("Tipo") === "Texto") style.background = "transparent";
      const color = child.children.find((property) => attributeOf(property, "Nome") === "cor");
      const colorValue = color && attributeOf(color, "Valor");
      if (colorValue && /^\d+$/.test(colorValue))
        style.background = `#${(Number(colorValue) & 0xffffff).toString(16).padStart(6, "0")}`;
      const objectBox = box(child, "unknown", style);
      objectBox.name = values.get("Nome") ?? null;
      objectBox.text =
        values.get("Tipo") === "Texto"
          ? textRuns(values.get("Texto") ?? values.get("Nome") ?? "", false)
          : null;
      return { ...objectBox, tag: child.tag };
    });
  const components: CanvasModel["components"] = [];
  const contextMenus: CanvasModel["contextMenus"] = [];
  return { window, title: [], components, menuBar: null, contextMenus };
}

/** Caminho do elemento mais interno cuja tag contém `offset` (UTF-16), para seguir o cursor do editor. */
export function pathAtOffset(root: DesignNode, offset: number): number[] | null {
  if (offset < root.from || offset > root.to) return null;
  for (const child of root.children) {
    const inner = pathAtOffset(child, offset);
    if (inner) return inner;
  }
  return root.path;
}

/** Elemento no caminho. */
export function nodeAt(root: DesignNode, path: readonly number[]): DesignNode | null {
  let node: DesignNode | undefined = root;
  for (const index of path) {
    node = node?.children[index];
    if (!node) return null;
  }
  return node;
}

/** Se a tela tem `<Abas>`: aí mudar a seleção pode trocar a aba mostrada no designer. */
export function hasTabs(root: DesignNode): boolean {
  return root.tag === "Abas" || root.children.some(hasTabs);
}

/** Células de uma linha da `Tabela` (`"Ana;30"` → `["Ana", "30"]`). */
export function tableCells(row: string): string[] {
  return row.split(";").map((cell) => cell.trim());
}

/** Texto de menu sem o `_` da tecla de acesso (`_Arquivo` → `Arquivo`). */
export function withoutAccessKey(text: string): string {
  return textRuns(text)
    .map((run) => run.text)
    .join("");
}

/** Os itens de um `<Menu>`, `<MenuContexto>` ou submenu. */
export function menuEntries(menu: DesignNode): MenuEntry[] {
  return menu.children
    .filter((child) => child.tag === "ItemMenu" || child.tag === "Separador")
    .map((child) => ({
      path: pathKey(child.path),
      name: attributeOf(child, "Nome") ?? null,
      title: withoutAccessKey(attributeOf(child, "Texto") ?? ""),
      enabled: attributeOf(child, "Habilitado") !== "falso",
      separator: child.tag === "Separador",
      children: menuEntries(child),
    }));
}
