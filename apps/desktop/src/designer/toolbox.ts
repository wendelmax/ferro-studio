/**
 * Caixa de ferramentas do designer (ADR 0018), no estilo do Windows Forms e
 * do WPF: os controles do esquema `.design` em grupos recolhíveis, cada um
 * com o seu ícone, e uma busca no topo. Arraste para o canvas; clicar ou
 * apertar Enter num item insere o controle no contêiner selecionado, para
 * quem usa teclado.
 */
import type { DesignElementInfo, DesignSchema } from "../api.ts";
import { icon } from "../icons.ts";
import { TOOL_MIME } from "./interactions.ts";

/**
 * Grupos da caixa, como "Controles comuns" e "Contêineres" do Visual Studio.
 * Um elemento novo do esquema que não esteja aqui entra no grupo da categoria
 * dele, para nunca sumir da caixa.
 */
const GROUPS: {
  id: string;
  title: string;
  tags: string[];
  category: DesignElementInfo["category"];
}[] = [
  {
    id: "comuns",
    title: "Controles comuns",
    category: "control",
    tags: [
      "BarraProgresso",
      "Botao",
      "BotaoOpcao",
      "CaixaNumero",
      "CaixaSelecao",
      "CaixaTexto",
      "Combo",
      "Deslizante",
      "Imagem",
      "IndicadorOcupado",
      "Interruptor",
      "Lista",
      "Rotulo",
      "SeletorData",
      "SeletorHora",
      "Tabela",
    ],
  },
  {
    id: "conteineres",
    title: "Contêineres",
    category: "container",
    tags: ["Abas", "Encaixe", "Grade", "Grupo", "Painel", "Pilha", "Rolagem"],
  },
  { id: "menus", title: "Menus", category: "component", tags: ["Menu", "MenuContexto"] },
  { id: "componentes", title: "Componentes", category: "component", tags: ["Temporizador"] },
  { id: "dialogos", title: "Diálogos", category: "component", tags: ["DialogoArquivo"] },
];

/** Ícone de cada controle na caixa (desenhados em `icons.ts`). */
export const TOOL_ICONS: Record<string, string> = {
  Rotulo: "tool-rotulo",
  Botao: "tool-botao",
  CaixaTexto: "tool-caixa-texto",
  CaixaSelecao: "tool-caixa-selecao",
  BotaoOpcao: "tool-botao-opcao",
  Combo: "tool-combo",
  Lista: "tool-lista",
  Imagem: "tool-imagem",
  Deslizante: "tool-deslizante",
  CaixaNumero: "tool-caixa-numero",
  Interruptor: "tool-interruptor",
  BarraProgresso: "tool-barra-progresso",
  IndicadorOcupado: "tool-indicador-ocupado",
  Grupo: "tool-grupo",
  Abas: "tool-abas",
  Rolagem: "tool-rolagem",
  Tabela: "tool-tabela",
  SeletorData: "tool-seletor-data",
  SeletorHora: "tool-seletor-hora",
  Menu: "tool-menu",
  MenuContexto: "tool-menu-contexto",
  Painel: "tool-painel",
  Pilha: "tool-pilha",
  Grade: "tool-grade",
  Encaixe: "tool-encaixe",
  Temporizador: "tool-temporizador",
  DialogoArquivo: "tool-dialogo-arquivo",
};

export type ToolboxGroup = { id: string; title: string; tools: DesignElementInfo[] };

/** Elementos que só existem dentro de outro e chegam com ele: a `Aba` vem com as `Abas`. */
const NOT_IN_TOOLBOX = new Set(["Aba"]);

/** Grupos da caixa com os controles em ordem alfabética; a `Janela` não entra, porque é a raiz. */
export function toolboxGroups(schema: DesignSchema): ToolboxGroup[] {
  const placed = new Set(GROUPS.flatMap((group) => group.tags));
  const byLabel = (a: DesignElementInfo, b: DesignElementInfo) =>
    a.label.localeCompare(b.label, "pt-BR");
  return GROUPS.map((group) => {
    const firstOfCategory = GROUPS.find((other) => other.category === group.category) === group;
    const tools = schema.elements.filter(
      (element) =>
        !NOT_IN_TOOLBOX.has(element.name) &&
        (group.tags.includes(element.name) ||
          (firstOfCategory && element.category === group.category && !placed.has(element.name))),
    );
    return { id: group.id, title: group.title, tools: tools.sort(byLabel) };
  }).filter((group) => group.tools.length > 0);
}

/** Texto sem acento e em minúsculas, para a busca achar "botao" em "Botão". */
function normalize(text: string): string {
  return text
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase();
}

/** Se o controle aparece para a busca (pelo nome mostrado ou pela tag). */
export function toolMatches(tool: DesignElementInfo, query: string): boolean {
  const wanted = normalize(query.trim());
  return !wanted || normalize(tool.label).includes(wanted) || normalize(tool.name).includes(wanted);
}

const COLLAPSED_KEY = "ferro.designer.toolbox.recolhidos";

function readCollapsed(): Set<string> {
  try {
    return new Set(JSON.parse(localStorage.getItem(COLLAPSED_KEY) ?? "[]") as string[]);
  } catch {
    return new Set();
  }
}

function saveCollapsed(collapsed: Set<string>) {
  try {
    localStorage.setItem(COLLAPSED_KEY, JSON.stringify([...collapsed]));
  } catch {
    // Sem armazenamento, os grupos só voltam abertos na próxima vez.
  }
}

export function renderToolbox(
  host: HTMLElement,
  schema: DesignSchema,
  activate: (tag: string) => void,
): void {
  const heading = document.createElement("h2");
  heading.className = "design-toolbox-title";
  heading.textContent = "Caixa de ferramentas";
  const search = document.createElement("input");
  search.type = "search";
  search.className = "design-toolbox-search";
  search.placeholder = "Buscar controle";
  search.setAttribute("aria-label", "Buscar na caixa de ferramentas");
  const empty = document.createElement("p");
  empty.className = "design-toolbox-empty";
  empty.textContent = "Nenhum controle com esse nome.";
  empty.hidden = true;

  const collapsed = readCollapsed();
  const sections = toolboxGroups(schema).map((group) => {
    const section = document.createElement("details");
    section.className = "design-toolbox-group";
    section.dataset.group = group.id;
    section.open = !collapsed.has(group.id);
    section.addEventListener("toggle", () => {
      if (search.value.trim()) return;
      if (section.open) collapsed.delete(group.id);
      else collapsed.add(group.id);
      saveCollapsed(collapsed);
    });
    const title = document.createElement("summary");
    title.textContent = group.title;
    const list = document.createElement("div");
    list.className = "design-toolbox-items";
    list.setAttribute("role", "list");
    const buttons = group.tools.map((tool) => {
      const item = document.createElement("div");
      item.setAttribute("role", "listitem");
      const button = document.createElement("button");
      button.type = "button";
      button.className = "design-tool";
      button.draggable = true;
      button.dataset.tag = tool.name;
      const label = document.createElement("span");
      label.textContent = tool.label;
      button.append(icon(TOOL_ICONS[tool.name] ?? "tool-generico"), label);
      button.title = `${tool.description}. Arraste para a tela ou aperte Enter para inserir.`;
      button.addEventListener("dragstart", (event) => {
        event.dataTransfer?.setData(TOOL_MIME, tool.name);
        event.dataTransfer?.setData("text/plain", `<${tool.name} />`);
        if (event.dataTransfer) event.dataTransfer.effectAllowed = "copy";
      });
      button.addEventListener("click", () => activate(tool.name));
      item.append(button);
      list.append(item);
      return { tool, item, button };
    });
    section.append(title, list);
    return { group, section, buttons };
  });

  search.addEventListener("input", () => {
    const query = search.value;
    let shown = 0;
    for (const { group, section, buttons } of sections) {
      let visible = 0;
      for (const { tool, item, button } of buttons) {
        const match = toolMatches(tool, query);
        item.hidden = !match;
        button.hidden = !match;
        if (match) visible += 1;
      }
      section.hidden = visible === 0;
      // Na busca, os grupos com resultado abrem; sem busca, voltam ao que o usuário deixou.
      section.open = query.trim() ? visible > 0 : !collapsed.has(group.id);
      shown += visible;
    }
    empty.hidden = shown > 0;
  });
  search.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && search.value) {
      search.value = "";
      search.dispatchEvent(new Event("input"));
      event.preventDefault();
    } else if (event.key === "Enter") {
      const first = sections.flatMap(({ buttons }) => buttons).find(({ button }) => !button.hidden);
      if (first) activate(first.tool.name);
      event.preventDefault();
    }
  });
  host.replaceChildren(heading, search, ...sections.map(({ section }) => section), empty);
}

export function renderSceneToolbox(
  host: HTMLElement,
  activate: (tag: string) => void,
  resources: readonly string[] = [],
): void {
  const heading = document.createElement("h2");
  heading.className = "design-toolbox-title";
  heading.textContent = "Objetos 2D";
  const list = document.createElement("div");
  list.className = "design-toolbox-items";
  const tools: [string, string][] = [
    ...resources.map((resource): [string, string] => [`Imagem|${resource}`, `Imagem: ${resource}`]),
    ["Retangulo", "Retângulo"],
    ["Elipse", "Elipse"],
    ["Texto", "Texto"],
  ];
  for (const [tag, label] of tools) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "design-tool";
    button.draggable = tag.startsWith("Imagem|");
    button.textContent = label;
    button.title = `Adicionar ${label} ao palco`;
    button.addEventListener("dragstart", (event) => {
      event.dataTransfer?.setData(TOOL_MIME, tag);
      if (event.dataTransfer) event.dataTransfer.effectAllowed = "copy";
    });
    button.addEventListener("click", () => activate(tag));
    list.append(button);
  }
  host.replaceChildren(heading, list);
}
