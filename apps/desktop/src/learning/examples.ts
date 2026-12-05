import * as api from "../api/index.ts";
import { icon } from "../icons.ts";
import {
  buildDesktopExampleFolder,
  buildFerroExampleCatalog,
  buildGameExampleFolder,
  DESKTOP_EXAMPLE_PREFIX,
  EXAMPLE_DIFFICULTIES,
  FERRO_EXAMPLE_PREFIX,
  mergeExampleCatalogs,
} from "../language/ferro-catalog.ts";
import { requiredElement } from "../dom.ts";

const normalize = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLocaleLowerCase("pt-BR");

type Example = Extract<api.CatalogEntry, { kind: "file" }>;

export function mountExamples(
  root: HTMLElement,
  openExample: (source: string, file: string, workPath: string) => void,
  openDesktopExample: (id: string, name: string, kind: api.ProjectKind) => void = () => {},
) {
  const search = requiredElement<HTMLInputElement>(root, "[data-example-search]");
  const container = requiredElement(root, "[data-example-list]");
  const empty = requiredElement<HTMLElement>(root, "[data-examples-empty]");
  const preview = requiredElement<HTMLElement>(root, "[data-example-preview]");
  const emptyPreview = requiredElement<HTMLElement>(root, "[data-example-empty]");
  const title = requiredElement<HTMLElement>(root, "[data-example-title]");
  const difficulty = requiredElement<HTMLElement>(root, "[data-example-difficulty]");
  const description = requiredElement<HTMLElement>(root, "[data-example-description]");
  const image = requiredElement<HTMLImageElement>(root, "[data-example-image]");
  const open = requiredElement<HTMLButtonElement>(root, "[data-example-open]");
  const back = root.querySelector<HTMLButtonElement>("[data-example-back]");
  const error = requiredElement<HTMLElement>(root, "[data-example-error]");
  const expanded = new Set<string>();
  let catalog: api.CatalogEntry[] = [];
  const ferroExamplesById = new Map<string, api.FerroExampleInfo>();
  /** Tipo de cada projeto de exemplo (aplicativo com janelas ou jogo). */
  const projectExampleKinds = new Map<string, api.ProjectKind>();
  let selected: Example | null = null;
  let imageUrl: string | null = null;

  function updateSelection() {
    for (const button of container.querySelectorAll<HTMLButtonElement>("button[data-example]")) {
      button.setAttribute("aria-current", String(button.dataset.example === selected?.file));
    }
  }

  function showExample(example: Example | null, level = "") {
    selected = example;
    const showEmptyPreview = root.id === "home-examples-browser";
    preview.hidden = !example && !showEmptyPreview;
    emptyPreview.hidden = Boolean(example) || !showEmptyPreview;
    title.hidden = !example;
    difficulty.hidden = !example || !level;
    description.hidden = !example?.description;
    open.disabled = !example;
    if (back) back.hidden = !example;
    root.classList.toggle("has-preview", Boolean(example));
    updateSelection();
    if (imageUrl) URL.revokeObjectURL(imageUrl);
    imageUrl = null;
    image.removeAttribute("src");
    image.hidden = true;
    error.hidden = true;
    if (!example) return;
    title.textContent = example.name;
    difficulty.textContent = level;
    description.textContent = example.description;
  }

  function renderEntries(
    entries: api.CatalogEntry[],
    query: string,
    path = "",
    parentMatches = false,
    level = "",
  ): HTMLElement[] {
    return entries.flatMap<HTMLElement>((entry) => {
      const key = `${path}/${entry.name}`;
      const matches = parentMatches || normalize(entry.name).includes(query);
      if (entry.kind === "folder") {
        const currentLevel = path === "" && isExampleDifficulty(entry.name) ? entry.name : level;
        const children = renderEntries(entry.entries, query, key, matches, currentLevel);
        if (!children.length) return [];
        const group = document.createElement("details");
        const summary = document.createElement("summary");
        summary.append(icon("folder"), entry.name);
        group.append(summary, ...children);
        group.open = Boolean(query) || expanded.has(key);
        group.ontoggle = () => {
          if (query) return;
          if (group.open) expanded.add(key);
          else expanded.delete(key);
        };
        return [group];
      }
      if (!matches && !normalize(`${entry.file} ${entry.description}`).includes(query)) return [];
      const button = document.createElement("button");
      button.type = "button";
      button.dataset.example = entry.file;
      button.dataset.difficulty = level;
      button.append(icon("tree-fer"), document.createTextNode(entry.name));
      button.title = entry.description;
      button.onclick = () => showExample(entry, level);
      button.ondblclick = () => open.click();
      return [button];
    });
  }

  function isExampleDifficulty(value: string) {
    return EXAMPLE_DIFFICULTIES.includes(value as (typeof EXAMPLE_DIFFICULTIES)[number]);
  }

  function render() {
    const query = normalize(search.value.trim());
    const entries = renderEntries(catalog, query);
    container.replaceChildren(...entries);
    empty.hidden = Boolean(entries.length);
    empty.textContent = catalog.length ? "Nenhum exemplo encontrado." : "Não há exemplos no catálogo.";
    updateSelection();
  }

  open.onclick = async () => {
    const example = selected;
    if (!example) return;
    open.disabled = true;
    error.hidden = true;
    try {
      if (example.file.startsWith(DESKTOP_EXAMPLE_PREFIX)) {
        const id = example.file.slice(DESKTOP_EXAMPLE_PREFIX.length);
        openDesktopExample(id, example.name, projectExampleKinds.get(id) ?? "janelas");
        return;
      }
      if (!example.file.startsWith(FERRO_EXAMPLE_PREFIX)) {
        throw new Error(`Exemplo fora do catálogo Ferro: ${example.file}`);
      }
      const id = example.file.slice(FERRO_EXAMPLE_PREFIX.length);
      const ferroExample = ferroExamplesById.get(id);
      if (!ferroExample) {
        throw new Error(`Exemplo Ferro não encontrado: ${id}`);
      }
      openExample(ferroExample.source, ferroExample.file_name, "");
    } catch (failure) {
      error.textContent = String(failure);
      error.hidden = false;
    } finally {
      open.disabled = !selected;
    }
  };

  if (back) back.onclick = () => showExample(null);
  showExample(null);
  void api
    .listFerroExamples()
    .then((items) => {
      ferroExamplesById.clear();
      for (const item of items) {
        ferroExamplesById.set(item.id, item);
      }
      catalog = mergeExampleCatalogs(buildFerroExampleCatalog(items));
      void api
        .listDesktopExamples()
        .then((projects) => {
          for (const project of projects) projectExampleKinds.set(project.id, project.kind ?? "janelas");
          const projectCatalog = mergeExampleCatalogs(
            buildGameExampleFolder(projects),
            buildDesktopExampleFolder(projects),
          );
          if (projectCatalog.length === 0) return;
          catalog = mergeExampleCatalogs(projectCatalog, catalog);
          render();
        })
        .catch(() => undefined);
      search.disabled = false;
      search.oninput = render;
      render();
    })
    .catch((reason) => {
      empty.hidden = false;
      empty.textContent = `Não foi possível carregar os exemplos: ${reason}`;
    });
}
