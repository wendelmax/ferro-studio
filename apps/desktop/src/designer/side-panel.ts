/**
 * Painel lateral do designer (ADR 0018, Fase 2): a árvore de elementos, com
 * "Envolver em", e o painel de propriedades com as abas *Propriedades* e
 * *Eventos*. Cada mudança vira edição estrutural, como no canvas.
 */

import { type DefaultSizes, nodeAt, pathFromKey, pathKey } from "../../../shared/designer/canvas-model.ts";
import type { DataField, DesignAccessibilityFinding, DesignEdit, DesignNode, DesignSchema } from "../api.ts";
import { type ContextMenuEntry, showContextMenu } from "../shell/context-menu.ts";
import { chooseImageResource, imageChoiceOptions } from "./image-resource.ts";
import {
  anchorsValue,
  type EventRow,
  elementTreeRows,
  eventRows,
  type GridTrack,
  gridTracks,
  gridTracksValue,
  moveGridTrack,
  moveTableColumn,
  type PropertyRow,
  planWrap,
  propertyEdit,
  propertyRows,
  sampleEdit,
  sampleRows,
  schemaFor,
  type TreeRow,
  tableColumnNames,
  tableColumnNamesValue,
  thicknessInputValue,
  thicknessSides,
  WRAPPERS,
} from "./properties-model.ts";

export interface SidePanelHost {
  schema: () => DesignSchema | null;
  sizes: () => DefaultSizes;
  tree: () => DesignNode | null;
  selected: () => string | null;
  select: (path: string | null, moveCursor: boolean) => void;
  apply: (plan: { edits: DesignEdit[]; select: number[] | null }) => Promise<boolean>;
  createHandler?: (path: string, event: string) => Promise<boolean>;
  /** Campos do registro de `Dados`, lidos do code-behind; `null` enquanto carregam ou sem código. */
  dataFields?: () => DataField[] | null;
  imageFiles?: () => string[];
  browseImage?: () => Promise<string | null>;
  accessibilityFindings?: () => DesignAccessibilityFinding[];
}

type Tab = "properties" | "events";

export function structureContextMenuEntries(
  row: TreeRow,
  edit: () => unknown,
  remove: () => unknown,
  events: string[] = [],
  createHandler: (event: string) => unknown = () => {},
): ContextMenuEntry[] {
  const entries: ContextMenuEntry[] = [{ label: `Editar propriedades de ${row.label}`, action: edit }];
  for (const event of events) {
    entries.push({ label: `Criar evento ${event} para ${row.label}`, action: () => createHandler(event) });
  }
  if (row.depth > 0) entries.push("separator", { label: `Excluir ${row.label}`, action: remove });
  return entries;
}

function element<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const created = document.createElement(tag);
  if (className) created.className = className;
  if (text !== undefined) created.textContent = text;
  return created;
}

export function createAccessibilityAuditSection(
  findings: DesignAccessibilityFinding[],
  select: (finding: DesignAccessibilityFinding) => void,
): HTMLElement {
  const section = element("section", "design-accessibility");
  section.setAttribute("role", "region");
  section.setAttribute("aria-label", "Auditoria de acessibilidade");
  section.append(element("h3", undefined, "Acessibilidade"));
  if (findings.length === 0) {
    section.append(element("p", "design-accessibility-empty", "Nenhum aviso de acessibilidade nesta tela."));
    return section;
  }

  const list = element("ul", "design-accessibility-findings");
  list.setAttribute("aria-label", "Avisos de acessibilidade");
  for (const finding of findings) {
    const row = element("li");
    const button = element("button", "design-accessibility-finding");
    button.type = "button";
    button.setAttribute("data-accessibility-path", pathKey(finding.path));
    button.setAttribute(
      "aria-label",
      `Selecionar componente. Aviso: ${finding.message} Propriedade: ${finding.property}.`,
    );
    button.textContent = `Aviso: ${finding.message} (${finding.property})`;
    button.onclick = () => select(finding);
    row.append(button);
    list.append(row);
  }
  section.append(list);
  return section;
}

export function mountSidePanel(container: HTMLElement, host: SidePanelHost) {
  let tab: Tab = "properties";
  let uid = 0;

  const commit = (path: number[], name: string, value: string) =>
    void host.apply({ edits: [propertyEdit(path, name, value)], select: path });

  function propertyEditor(row: PropertyRow, path: number[], id: string): HTMLElement {
    switch (row.editor) {
      case "bool": {
        const select = element("select");
        for (const [value, label] of [
          ["", "(padrão)"],
          ["verdadeiro", "verdadeiro"],
          ["falso", "falso"],
        ]) {
          const option = element("option", undefined, label);
          option.value = value;
          select.append(option);
        }
        select.value = row.value;
        select.id = id;
        select.addEventListener("change", () => commit(path, row.name, select.value));
        return select;
      }
      case "choice": {
        const select = element("select");
        for (const value of ["", ...row.choices]) {
          const option = element("option", undefined, value || "(padrão)");
          option.value = value;
          select.append(option);
        }
        select.value = row.choices.includes(row.value) ? row.value : "";
        select.id = id;
        select.addEventListener("change", () => commit(path, row.name, select.value));
        return select;
      }
      case "anchors": {
        const group = element("div", "design-anchors");
        group.id = id;
        group.setAttribute("role", "group");
        const checked = new Set(
          row.value
            .split(",")
            .map((part) => part.trim())
            .filter(Boolean),
        );
        for (const choice of row.choices) {
          const label = element("label");
          const box = element("input");
          box.type = "checkbox";
          box.checked = checked.has(choice);
          box.dataset.focusKey = choice;
          box.addEventListener("change", () => {
            if (box.checked) checked.add(choice);
            else checked.delete(choice);
            commit(path, row.name, anchorsValue(row.choices, checked));
          });
          label.append(box, document.createTextNode(choice));
          group.append(label);
        }
        return group;
      }
      case "thickness": {
        const group = element("div", "design-thickness");
        group.id = id;
        group.setAttribute("role", "group");
        group.setAttribute("aria-label", `${row.name}, em pixels`);
        const parsed = thicknessSides(row.value);
        const values = parsed ?? { left: null, top: null, right: null, bottom: null };
        const fields = new Map<keyof typeof values, HTMLInputElement>();
        const error = element("small", "design-thickness-error");
        error.setAttribute("aria-live", "polite");
        for (const [side, labelText] of [
          ["left", "Esquerda"],
          ["top", "Cima"],
          ["right", "Direita"],
          ["bottom", "Baixo"],
        ] as const) {
          const label = element("label", undefined, labelText);
          const input = element("input");
          input.type = "number";
          input.min = "0";
          input.step = "1";
          input.value = values[side] === null ? "" : String(values[side]);
          input.setAttribute("aria-label", labelText);
          input.dataset.focusKey = side;
          fields.set(side, input);
          label.append(input);
          group.append(label);
          input.addEventListener("change", () => {
            const current = Object.fromEntries([...fields].map(([key, field]) => [key, field.value])) as Record<
              keyof typeof values,
              string
            >;
            const value = thicknessInputValue(current);
            if (value === null) {
              error.textContent = "Informe um número inteiro não negativo em cada lado.";
              return;
            }
            error.textContent = "";
            commit(path, row.name, value);
          });
        }
        if (!parsed && row.value)
          error.textContent =
            "Valor salvo inválido. Corrija os quatro lados ou deixe todos vazios para restaurar o padrão.";
        group.append(error);
        return group;
      }
      case "names": {
        const group = element("div", "design-names-editor");
        group.id = id;
        group.setAttribute("role", "group");
        group.setAttribute("aria-label", `${row.name} da tabela`);
        let names = tableColumnNames(row.value);
        const error = element("small", "design-names-error");
        error.setAttribute("aria-live", "polite");

        const save = (next: string[]) => {
          const value = tableColumnNamesValue(next);
          if (value === null) {
            error.textContent = "Os títulos devem ser preenchidos e únicos.";
            return false;
          }
          error.textContent = "";
          void host.apply({ edits: [propertyEdit(path, row.name, value)], select: path });
          return true;
        };

        const render = () => {
          const activeKey = group.contains?.(document.activeElement)
            ? (document.activeElement as HTMLElement | null)?.dataset?.focusKey
            : undefined;
          const rows = element("div", "design-names-rows");
          names.forEach((name, index) => {
            const line = element("div", "design-names-row");
            const input = element("input");
            input.type = "text";
            input.value = name;
            input.setAttribute("aria-label", `Título da coluna ${index + 1}`);
            input.dataset.focusKey = `name-${index}`;
            input.spellcheck = false;
            input.addEventListener("change", () => {
              const next = [...names];
              next[index] = input.value.trim();
              if (save(next)) names = next.map((title) => title.trim());
            });
            const move = (offset: number, label: string) => {
              const button = element("button", undefined, label);
              button.type = "button";
              button.setAttribute("aria-label", `${label} coluna ${index + 1}`);
              button.dataset.focusKey = `${offset < 0 ? "up" : "down"}-${index}`;
              button.disabled = index + offset < 0 || index + offset >= names.length;
              button.addEventListener("click", () => {
                const next = moveTableColumn(names, index, index + offset);
                if (next && save(next)) {
                  names = next;
                  render();
                }
              });
              return button;
            };
            const remove = element("button", undefined, "Remover");
            remove.type = "button";
            remove.setAttribute("aria-label", `Remover coluna ${index + 1}`);
            remove.dataset.focusKey = `remove-${index}`;
            remove.disabled = names.length <= 1;
            remove.addEventListener("click", () => {
              const next = names.filter((_, current) => current !== index);
              if (save(next)) {
                names = next;
                render();
              }
            });
            line.append(input, move(-1, "↑"), move(1, "↓"), remove);
            rows.append(line);
          });
          group.replaceChildren(rows, error, add);
          if (activeKey) group.querySelector<HTMLElement>(`[data-focus-key="${activeKey}"]`)?.focus();
        };

        const add = element("button", undefined, "Adicionar coluna");
        add.type = "button";
        add.dataset.focusKey = "add";
        add.addEventListener("click", () => {
          const existing = new Set(names.map((name) => name.toLocaleLowerCase("pt-BR")));
          let suffix = names.length + 1;
          while (existing.has(`coluna ${suffix}`)) suffix++;
          const next = [...names, `Coluna ${suffix}`];
          if (save(next)) {
            names = next;
            render();
            group.querySelector<HTMLInputElement>(`input[aria-label="Título da coluna ${names.length}"]`)?.focus();
          }
        });
        render();
        return group;
      }
      case "tracks": {
        const group = element("div", "design-tracks-editor");
        group.id = id;
        group.setAttribute("role", "group");
        group.setAttribute("aria-label", `${row.name} da Grade`);
        let tracks = gridTracks(row.value);
        const error = element("small", "design-tracks-error");
        error.setAttribute("aria-live", "polite");

        const save = (next: GridTrack[]) => {
          const value = gridTracksValue(next);
          if (value === null) {
            error.textContent = "Use Auto, *, um peso de 1 a 100 ou pixels de 1 a 10.000.";
            return false;
          }
          error.textContent = "";
          void host.apply({ edits: [propertyEdit(path, row.name, value)], select: path });
          return true;
        };

        const add = element("button", undefined, "Adicionar trilha");
        add.type = "button";
        add.dataset.focusKey = "add";
        add.addEventListener("click", () => {
          const next = [...tracks, { kind: "star", value: "1" } satisfies GridTrack];
          if (save(next)) {
            tracks = next;
            render();
          }
        });

        const render = () => {
          const activeKey = group.contains?.(document.activeElement)
            ? (document.activeElement as HTMLElement | null)?.dataset?.focusKey
            : undefined;
          const rows = element("div", "design-tracks-rows");
          tracks.forEach((track, index) => {
            const line = element("div", "design-tracks-row");
            const kind = element("select");
            kind.setAttribute("aria-label", `Tipo da trilha ${index + 1}`);
            kind.dataset.focusKey = `kind-${index}`;
            for (const [value, label] of [
              ["auto", "Automática"],
              ["star", "Proporcional"],
              ["pixels", "Pixels"],
            ]) {
              const option = element("option", undefined, label);
              option.value = value;
              kind.append(option);
            }
            kind.value = track.kind;
            kind.addEventListener("change", () => {
              const next = [...tracks];
              const nextKind = kind.value as GridTrack["kind"];
              next[index] = {
                kind: nextKind,
                value:
                  nextKind === "auto" ? "" : nextKind === track.kind ? track.value : nextKind === "star" ? "1" : "120",
              };
              tracks = next;
              save(next);
              render();
            });

            const amount = element("input");
            amount.type = "text";
            amount.inputMode = "numeric";
            amount.value = track.value;
            amount.disabled = track.kind === "auto";
            amount.placeholder = track.kind === "star" ? "1–100" : "1–10.000";
            amount.setAttribute(
              "aria-label",
              `${track.kind === "star" ? "Peso" : "Tamanho em pixels"} da trilha ${index + 1}`,
            );
            amount.dataset.focusKey = `amount-${index}`;
            amount.addEventListener("change", () => {
              const next = [...tracks];
              next[index] = { ...track, value: amount.value.trim() };
              tracks = next;
              save(next);
            });

            const move = (offset: number, label: string) => {
              const button = element("button", undefined, label);
              button.type = "button";
              button.setAttribute("aria-label", `${label} trilha ${index + 1}`);
              button.dataset.focusKey = `${offset < 0 ? "up" : "down"}-${index}`;
              button.disabled = index + offset < 0 || index + offset >= tracks.length;
              button.addEventListener("click", () => {
                const next = moveGridTrack(tracks, index, index + offset);
                if (next && save(next)) {
                  tracks = next;
                  render();
                }
              });
              return button;
            };
            const remove = element("button", undefined, "Remover");
            remove.type = "button";
            remove.setAttribute("aria-label", `Remover trilha ${index + 1}`);
            remove.dataset.focusKey = `remove-${index}`;
            remove.disabled = tracks.length <= 1;
            remove.addEventListener("click", () => {
              const next = tracks.filter((_, current) => current !== index);
              if (save(next)) {
                tracks = next;
                render();
              }
            });
            line.append(kind, amount, move(-1, "↑"), move(1, "↓"), remove);
            rows.append(line);
          });
          group.replaceChildren(rows, error, add);
          if (activeKey) group.querySelector<HTMLElement>(`[data-focus-key="${activeKey}"]`)?.focus();
        };

        if (gridTracksValue(tracks) === null)
          error.textContent =
            "Há trilhas inválidas salvas. Corrija os valores; eles não serão alterados até ficarem válidos.";
        render();
        return group;
      }
      case "image": {
        const group = element("div", "design-image-picker");
        const select = element("select");
        const available = host.imageFiles?.() ?? [];
        select.id = id;
        select.dataset.focusKey = "select";
        select.setAttribute("aria-label", "Arquivo da imagem");
        const placeholder = element("option", undefined, "Escolha uma imagem");
        placeholder.value = "";
        select.append(placeholder);
        for (const pathValue of imageChoiceOptions(row.value, available)) {
          const option = element(
            "option",
            undefined,
            pathValue === row.value && !available.includes(pathValue) ? `Ausente: ${pathValue}` : pathValue,
          );
          option.value = pathValue;
          select.append(option);
        }
        select.value = row.value;
        select.addEventListener("change", () => {
          if (select.value) commit(path, row.name, select.value);
          else select.value = row.value;
        });
        const browse = element("button", undefined, "Procurar no projeto…");
        browse.type = "button";
        browse.dataset.focusKey = "browse";
        browse.addEventListener("click", async () => {
          await chooseImageResource(
            () => host.browseImage?.() ?? Promise.resolve(null),
            (selectedPath) => commit(path, row.name, selectedPath),
          );
        });
        group.append(select, browse);
        if (row.value && !available.includes(row.value)) {
          group.append(
            element(
              "small",
              "design-image-missing",
              "O arquivo não está disponível no projeto; escolha outro para corrigir.",
            ),
          );
        }
        return group;
      }
      default: {
        const input = element("input");
        input.type = row.editor === "number" ? "number" : "text";
        if (row.editor === "number") {
          if (row.min !== null) input.min = String(row.min);
          if (row.max !== null) input.max = String(row.max);
        }
        input.value = row.value;
        input.id = id;
        input.spellcheck = false;
        if (row.bindable && row.editor === "text") input.placeholder = "texto ou {dados.campo}";
        input.addEventListener("change", () => commit(path, row.name, input.value));
        input.addEventListener("keydown", (event) => {
          if (event.key === "Enter") input.blur();
        });
        return input;
      }
    }
  }

  function propertiesList(rows: PropertyRow[], path: number[]): HTMLElement {
    const list = element("div", "design-property-list");
    for (const row of rows) {
      const id = `design-prop-${++uid}`;
      const editor = propertyEditor(row, path, id);
      editor.dataset.property = row.name;
      editor.title = row.description;
      const isGroup = editor.getAttribute("role") === "group";
      const label = element(isGroup ? "span" : "label", "design-property-name", row.name + (row.required ? " *" : ""));
      if (isGroup) {
        const labelId = `${id}-label`;
        label.id = labelId;
        editor.removeAttribute("aria-label");
        editor.setAttribute("aria-labelledby", labelId);
      } else {
        (label as HTMLLabelElement).htmlFor = id;
      }
      label.title = row.description;
      list.append(label, editor);
    }
    return list;
  }

  function eventsList(rows: EventRow[], path: number[]): HTMLElement {
    const list = element("div", "design-property-list");
    if (rows.length === 0) list.append(element("p", "design-side-empty", "Este elemento não tem eventos."));
    for (const row of rows) {
      const id = `design-event-${++uid}`;
      const label = element("label", "design-property-name", row.name);
      label.htmlFor = id;
      label.title = row.description;
      const line = element("div", "design-event-line");
      const input = element("input");
      input.id = id;
      input.dataset.property = row.name;
      input.value = row.value;
      input.placeholder = row.suggestion;
      input.spellcheck = false;
      input.title = `${row.description}. Nome da função no código da tela.`;
      input.addEventListener("change", () => commit(path, row.name, input.value));
      input.addEventListener("keydown", (event) => {
        if (event.key === "Enter") input.blur();
      });
      const suggest = element("button", undefined, "Sugerir");
      suggest.type = "button";
      suggest.title = `Usar ${row.suggestion}`;
      suggest.disabled = row.value === row.suggestion;
      suggest.addEventListener("click", () => commit(path, row.name, row.suggestion));
      line.append(input, suggest);
      if (row.value.trim() && host.createHandler) {
        const navigate = element("button", undefined, "Ir para código");
        navigate.type = "button";
        navigate.title = `Abrir a função ${row.value.trim()} no código da tela`;
        navigate.setAttribute("aria-label", `Ir para código do evento ${row.name}: ${row.value.trim()}`);
        navigate.addEventListener("click", () => void host.createHandler?.(pathKey(path), row.name));
        line.append(navigate);
      }
      list.append(label, line);
    }
    return list;
  }

  /** Valores de exemplo dos campos de `Dados` (`<DadosExemplo>`), só para o designer. */
  function samples(tree: DesignNode): HTMLElement {
    const section = element("section", "design-samples");
    section.append(element("h3", "design-side-subtitle", "Dados de exemplo"));
    const data = tree.attributes.find((attribute) => attribute.name === "Dados")?.value;
    if (!data) {
      section.append(
        element("p", "design-side-empty", "Declare Dados na janela para mostrar valores de exemplo nos vínculos."),
      );
      return section;
    }
    const fields = host.dataFields?.() ?? null;
    if (!fields || fields.length === 0) {
      section.append(
        element("p", "design-side-empty", `Os campos aparecem quando o código da tela declara registro ${data}.`),
      );
      return section;
    }
    const list = element("div", "design-property-list");
    for (const row of sampleRows(tree, fields)) {
      const id = `design-sample-${++uid}`;
      const label = element("label", "design-property-name", row.name);
      label.htmlFor = id;
      label.title = `${row.name}: ${row.type}`;
      let editor: HTMLInputElement | HTMLSelectElement;
      if (row.type === "logico") {
        const select = element("select");
        for (const [value, text] of [
          ["", "(sem exemplo)"],
          ["verdadeiro", "verdadeiro"],
          ["falso", "falso"],
        ]) {
          const option = element("option", undefined, text);
          option.value = value;
          select.append(option);
        }
        select.value = row.value;
        editor = select;
      } else {
        const input = element("input");
        input.type = row.type === "inteiro" || row.type === "real" ? "number" : "text";
        if (row.type === "real") input.step = "any";
        input.value = row.value;
        input.placeholder = row.editable ? row.type : `${row.type} (sem exemplo)`;
        input.disabled = !row.editable;
        input.spellcheck = false;
        input.addEventListener("keydown", (event) => {
          if (event.key === "Enter") input.blur();
        });
        editor = input;
      }
      editor.id = id;
      editor.dataset.property = `sample:${row.name}`;
      editor.addEventListener("change", () => {
        const edits = sampleEdit(tree, row.name, editor.value);
        if (edits) void host.apply({ edits, select: [] });
      });
      list.append(label, editor);
    }
    section.append(list);
    return section;
  }

  function structure(tree: DesignNode, selected: string | null): HTMLElement {
    const section = element("section", "design-structure");
    section.append(element("h2", "design-side-title", "Estrutura"));
    const list = element("div", "design-tree");
    list.setAttribute("aria-label", "Elementos da tela");
    for (const row of elementTreeRows(tree)) {
      const item = element("button", "design-tree-item", row.label);
      item.type = "button";
      item.setAttribute("aria-pressed", String(row.path === selected));
      item.style.paddingInlineStart = `${6 + row.depth * 12}px`;
      item.dataset.path = row.path;
      item.addEventListener("click", () => host.select(row.path, true));
      const openItemContextMenu = (x: number, y: number) => {
        host.select(row.path, true);
        const path = pathFromKey(row.path);
        const schema = host.schema();
        const info = schema && schemaFor(schema, row.tag);
        showContextMenu(
          structureContextMenuEntries(
            row,
            () => {
              host.select(row.path, true);
              tab = "properties";
              refresh();
            },
            () => void host.apply({ edits: [{ kind: "remove", path }], select: path.slice(0, -1) }),
            [
              ...new Set([
                ...(info?.attributes
                  .filter((attribute) => attribute.type === "event")
                  .map((attribute) => attribute.name) ?? []),
                ...(info?.defaultEvent ? [info.defaultEvent] : []),
              ]),
            ],
            (eventName) => host.createHandler?.(row.path, eventName),
          ),
          x,
          y,
          `Ações de ${row.label}`,
        );
      };
      item.addEventListener("contextmenu", (event) => {
        event.preventDefault();
        openItemContextMenu(event.clientX, event.clientY);
      });
      item.addEventListener("keydown", (event) => {
        if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) {
          event.preventDefault();
          const rect = item.getBoundingClientRect();
          openItemContextMenu(rect.left + rect.width / 2, rect.bottom);
        }
      });
      list.append(item);
    }
    section.append(list);

    const path = selected === null ? null : pathFromKey(selected);
    const wrap = element("div", "design-wrap");
    wrap.append(element("span", undefined, "Envolver em"));
    for (const wrapper of WRAPPERS) {
      const button = element("button", undefined, wrapper);
      button.type = "button";
      const plan = path ? planWrap(tree, path, wrapper, host.sizes()) : null;
      button.disabled = plan === null;
      button.title = plan
        ? `Coloca o elemento selecionado dentro de um ${wrapper} novo`
        : "Selecione um controle para envolver";
      button.addEventListener("click", () => {
        if (plan) void host.apply(plan);
      });
      wrap.append(button);
    }
    section.append(wrap);
    return section;
  }

  function properties(schema: DesignSchema, tree: DesignNode, selected: string | null): HTMLElement {
    const section = element("section", "design-properties");
    const path = selected === null ? [] : pathFromKey(selected);
    const node = nodeAt(tree, path);
    const name = node?.attributes.find((attribute) => attribute.name === "Nome")?.value;
    section.append(
      element("h2", "design-side-title", node ? (name ? `${name} (${node.tag})` : node.tag) : "Propriedades"),
    );
    if (!node) return section;

    if (tree.tag === "Cena") {
      const list = element("div", "design-property-list");
      const names =
        node.tag === "Cena"
          ? ["Nome", "Largura", "Altura"]
          : node.tag === "Objeto"
            ? [
                "Nome",
                "Tipo",
                "Recurso",
                "Lista",
                "X",
                "Y",
                "Largura",
                "Altura",
                "Rotacao",
                "Opacidade",
                "Camada",
                "Visivel",
              ]
            : ["Nome", "Tipo", "Valor"];
      for (const property of names) {
        const id = `scene-prop-${++uid}`;
        const label = element("label", "design-property-name", property);
        label.htmlFor = id;
        const input = element("input");
        input.id = id;
        input.dataset.property = property;
        input.value = node.attributes.find((attribute) => attribute.name === property)?.value ?? "";
        input.addEventListener(
          "change",
          () =>
            void host.apply({
              edits: [{ kind: "setAttribute", path, name: property, value: input.value }],
              select: path,
            }),
        );
        list.append(label, input);
      }
      section.append(list);
      return section;
    }

    const tabs = element("div", "design-side-tabs");
    tabs.setAttribute("role", "tablist");
    const body = element("div", "design-side-body");
    body.setAttribute("role", "tabpanel");
    for (const [value, label] of [
      ["properties", "Propriedades"],
      ["events", "Eventos"],
    ] as const) {
      const button = element("button", undefined, label);
      button.type = "button";
      button.dataset.tab = value;
      button.setAttribute("role", "tab");
      button.setAttribute("aria-selected", String(tab === value));
      button.addEventListener("click", () => {
        tab = value;
        refresh();
      });
      tabs.append(button);
    }
    body.append(
      tab === "properties"
        ? propertiesList(propertyRows(schema, tree, path), path)
        : eventsList(eventRows(schema, tree, path), path),
    );
    if (tab === "properties" && path.length === 0) body.append(samples(tree));
    section.append(tabs, body);
    return section;
  }

  function escapeAttr(value: string): string {
    return typeof CSS !== "undefined" && typeof CSS.escape === "function"
      ? CSS.escape(value)
      : value.replace(/["\\]/g, "\\$&");
  }

  function refresh() {
    const schema = host.schema();
    const tree = host.tree();
    if (!schema || !tree) {
      container.replaceChildren();
      return;
    }
    // Mantém o foco no mesmo campo, aba, item da árvore ou controle composto depois de redesenhar.
    const active = document.activeElement as HTMLElement | null;
    const inside =
      active && (typeof container.contains === "function" ? container.contains(active) : true) ? active : null;
    const focusTreePath = inside?.classList?.contains("design-tree-item") ? inside.dataset?.path : undefined;
    const focusTab = inside?.dataset?.tab;
    const focusKey = inside?.dataset?.focusKey;
    const focusAccessibilityPath = inside?.getAttribute?.("data-accessibility-path") ?? undefined;
    const focusProp =
      (inside?.closest?.("[data-property]") as HTMLElement | null)?.dataset?.property ?? inside?.dataset?.property;
    const selected = host.selected() ?? "";
    const accessibility = createAccessibilityAuditSection(host.accessibilityFindings?.() ?? [], (finding) =>
      host.select(pathKey(finding.path), true),
    );
    container.replaceChildren(accessibility, structure(tree, selected), properties(schema, tree, selected));
    if (focusTreePath !== undefined) {
      container.querySelector<HTMLElement>(`.design-tree-item[data-path="${escapeAttr(focusTreePath)}"]`)?.focus();
    } else if (focusTab) {
      container.querySelector<HTMLElement>(`.design-side-tabs [data-tab="${escapeAttr(focusTab)}"]`)?.focus();
    } else if (focusProp && focusKey) {
      container
        .querySelector<HTMLElement>(
          `[data-property="${escapeAttr(focusProp)}"] [data-focus-key="${escapeAttr(focusKey)}"]`,
        )
        ?.focus();
    } else if (focusProp) {
      container.querySelector<HTMLElement>(`[data-property="${escapeAttr(focusProp)}"]`)?.focus();
    } else if (focusAccessibilityPath) {
      container
        .querySelector<HTMLElement>(
          `.design-accessibility-finding[data-accessibility-path="${escapeAttr(focusAccessibilityPath)}"]`,
        )
        ?.focus();
    }
  }

  return { refresh };
}
