// Factories dos diálogos do Explorador de workspace e projetos.

import {
  createButton,
  createDialogElement,
  createInput,
  createLabeledControl,
  createMessageParagraph,
  createOption,
  el,
} from "../shell/dialog-dom.ts";

function createRichParagraph(
  parts: (string | { tag: "code" | "b"; text: string })[],
  options?: { id?: string; className?: string },
): HTMLParagraphElement {
  const nodes = parts.map((part) => (typeof part === "string" ? part : el(part.tag, { text: part.text })));
  return el("p", { id: options?.id, className: options?.className }, ...nodes);
}

export function createWorkspaceCreateDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("workspace-create-dialog");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({
    id: "workspace-create-dialog",
    labelledBy: "workspace-create-title",
  });
  const title = el("h2", { id: "workspace-create-title", text: "Novo arquivo" });
  const form = el("form", { id: "workspace-create-form" });

  const nameLabel = createLabeledControl("Nome do arquivo", undefined, { htmlFor: "workspace-create-name" });
  const nameInput = createInput({
    id: "workspace-create-name",
    required: true,
    maxLength: 120,
    autocomplete: "off",
    spellcheck: false,
    describedBy: "workspace-create-error",
  });

  const folderLabel = createLabeledControl("Subpasta (opcional)", undefined, { htmlFor: "workspace-create-folder" });
  const folderInput = createInput({
    id: "workspace-create-folder",
    maxLength: 180,
    autocomplete: "off",
    spellcheck: false,
    placeholder: "ex.: aulas/modulo1",
    describedBy: "workspace-create-error",
  });

  const languageLabel = createLabeledControl("Tipo de arquivo", undefined, { htmlFor: "workspace-create-language" });
  const languageSelect = el(
    "select",
    { id: "workspace-create-language" },
    createOption("source", "Ferro (.fer)", true),
    createOption("scene", "Cena 2D (.cena)"),
  );

  const error = createMessageParagraph("workspace-create-error", "alert", { live: "assertive", hidden: true });
  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Criar e abrir", { id: "workspace-create-submit", type: "submit" }),
    createButton("Cancelar", { id: "workspace-create-cancel" }),
  );

  form.append(nameLabel, nameInput, folderLabel, folderInput, languageLabel, languageSelect, error, actions);
  dialog.append(title, form);
  parent.append(dialog);
  return dialog;
}

export function createScreenCreateDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("screen-create-dialog");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({
    id: "screen-create-dialog",
    labelledBy: "screen-create-title",
    describedBy: "screen-create-description",
  });
  const title = el("h2", { id: "screen-create-title", text: "Nova tela" });
  const description = createRichParagraph(
    [
      "Cria a pasta ",
      { tag: "code", text: "Nome.tela" },
      " com o desenho (",
      { tag: "code", text: ".design" },
      ") e o código (",
      { tag: "code", text: ".fer" },
      ") da janela.",
    ],
    { id: "screen-create-description" },
  );

  const form = el("form", { id: "screen-create-form" });
  const nameLabel = createLabeledControl("Nome da tela", undefined, { htmlFor: "screen-create-name" });
  const nameInput = createInput({
    id: "screen-create-name",
    required: true,
    maxLength: 64,
    autocomplete: "off",
    spellcheck: false,
    placeholder: "ex.: TelaCadastro",
    describedBy: "screen-create-error",
  });
  const folder = el("p", { id: "screen-create-folder", className: "screen-create-folder" });
  const error = createMessageParagraph("screen-create-error", "alert", {
    live: "assertive",
    tabindex: "-1",
    hidden: true,
  });
  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Criar e abrir", { id: "screen-create-submit", type: "submit" }),
    createButton("Cancelar", { id: "screen-create-cancel" }),
  );

  form.append(nameLabel, nameInput, folder, error, actions);
  dialog.append(title, description, form);
  parent.append(dialog);
  return dialog;
}

export function createLibraryDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("library-dialog");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({
    id: "library-dialog",
    labelledBy: "library-title",
    describedBy: "library-description",
  });
  const title = el("h2", { id: "library-title", text: "Biblioteca de recursos" });
  const description = createRichParagraph(
    [
      "Sprites e sons feitos para o Ferro Studio. Marque os que quiser: eles são copiados para ",
      { tag: "code", text: "recursos/" },
      " do projeto.",
    ],
    { id: "library-description" },
  );

  const form = el("form", { id: "library-form" });
  const targetSelect = el("select", { id: "library-target" });
  const targetLabel = createLabeledControl("Cadastrar em ", targetSelect, {
    id: "library-target-label",
    hidden: true,
  });
  const hint = createRichParagraph(
    [
      "No código: ",
      { tag: "code", text: 'Graficos.carregar_imagem("recursos/sprites/nave_azul.png")' },
      " e ",
      { tag: "code", text: 'Sons.carregar_som("recursos/sons/moeda.wav")' },
      ".",
    ],
    { id: "library-hint", className: "library-hint" },
  );
  const error = createMessageParagraph("library-error", "alert", {
    live: "assertive",
    tabindex: "-1",
    hidden: true,
  });
  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Importar arquivos do computador", { id: "library-import-local" }),
    createButton("Adicionar ao projeto", { id: "library-submit", type: "submit" }),
    createButton("Cancelar", { id: "library-cancel" }),
  );

  form.append(
    el("h3", { text: "Sprites" }),
    el("div", { id: "library-sprites", className: "library-grid" }),
    el("h3", { text: "Sons" }),
    el("div", { id: "library-sounds", className: "library-sounds" }),
    targetLabel,
    hint,
    error,
    actions,
  );
  dialog.append(title, description, form);
  parent.append(dialog);
  return dialog;
}

export function createScreenRenameDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("screen-rename-dialog");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({
    id: "screen-rename-dialog",
    labelledBy: "screen-rename-title",
    describedBy: "screen-rename-description",
  });
  const title = el("h2", { id: "screen-rename-title", text: "Renomear tela" });
  const description = createRichParagraph(
    [
      "Troca o nome da pasta, dos dois arquivos, da janela no código, dos ",
      { tag: "code", text: "Telas.abrir" },
      " das outras telas e da janela inicial do projeto.",
    ],
    { id: "screen-rename-description" },
  );

  const form = el("form", { id: "screen-rename-form" });
  const nameLabel = createLabeledControl("Novo nome", undefined, { htmlFor: "screen-rename-name" });
  const nameInput = createInput({
    id: "screen-rename-name",
    required: true,
    maxLength: 64,
    autocomplete: "off",
    spellcheck: false,
    describedBy: "screen-rename-error",
  });
  const error = createMessageParagraph("screen-rename-error", "status", { live: "polite", hidden: true });
  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Renomear", { id: "screen-rename-submit", type: "submit" }),
    createButton("Cancelar", { id: "screen-rename-cancel" }),
  );

  form.append(nameLabel, nameInput, error, actions);
  dialog.append(title, description, form);
  parent.append(dialog);
  return dialog;
}

export function createProgramaReferenceDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("programa-reference-dialog");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({
    id: "programa-reference-dialog",
    labelledBy: "programa-reference-title",
  });
  const title = el("h2", { id: "programa-reference-title", text: "Adicionar referência" });
  const form = el("form", { id: "programa-reference-form" });
  const targetLabel = createLabeledControl("Biblioteca", undefined, { htmlFor: "programa-reference-target" });
  const targetSelect = el("select", { id: "programa-reference-target", attrs: { required: "" } });
  targetSelect.required = true;
  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Adicionar", { type: "submit" }),
    createButton("Cancelar", { id: "programa-reference-cancel" }),
  );

  form.append(targetLabel, targetSelect, actions);
  dialog.append(title, form);
  parent.append(dialog);
  return dialog;
}

function createProjectKindRadio(
  value: string,
  heading: string,
  parts: (string | { tag: "code"; text: string })[],
  checked = false,
): HTMLLabelElement {
  const input = createInput({ type: "radio", name: "project-kind", value, checked });
  const span = el(
    "span",
    undefined,
    el("b", { text: heading }),
    ...parts.map((part) => (typeof part === "string" ? part : el(part.tag, { text: part.text }))),
  );
  return el("label", undefined, input, span);
}

export function createDesktopProjectDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("desktop-project-dialog");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({
    id: "desktop-project-dialog",
    labelledBy: "desktop-project-title",
    describedBy: "desktop-project-description",
  });
  const title = el("h2", { id: "desktop-project-title", text: "Novo projeto" });
  const description = el("p", {
    id: "desktop-project-description",
    text: "Cria uma pasta para o projeto e abre no Explorador. Depois de dar o nome, escolha onde a pasta será criada.",
  });

  const form = el("form", { id: "desktop-project-form" });
  const fieldset = el(
    "fieldset",
    { id: "desktop-project-kind", className: "project-kind" },
    el("legend", { text: "Tipo de projeto" }),
    createProjectKindRadio(
      "programa",
      "Programa simples (um arquivo)",
      ["Escreve e lê no Console, a partir da função ", { tag: "code", text: "inicio" }, "."],
      true,
    ),
    createProjectKindRadio("console", "Aplicativo de console", [
      "Um programa de terminal organizado em projetos: a entrada lê e escreve no Console, as regras ficam numa biblioteca.",
    ]),
    createProjectKindRadio("janelas", "Aplicativo com janelas", [
      "Uma tela montada no designer, arrastando botões e campos, dentro de um programa.",
    ]),
    createProjectKindRadio("jogo", "Jogo 2D", [
      "Janela gráfica com teclado, mouse e sons, no ciclo ",
      { tag: "code", text: "iniciar" },
      ", ",
      { tag: "code", text: "atualizar" },
      " e ",
      { tag: "code", text: "desenhar" },
      ", dentro de um programa.",
    ]),
  );

  const nameLabel = createLabeledControl("Nome do projeto", undefined, { htmlFor: "desktop-project-name" });
  const nameInput = createInput({
    id: "desktop-project-name",
    required: true,
    maxLength: 64,
    autocomplete: "off",
    spellcheck: false,
    placeholder: "ex.: Calculadora",
    describedBy: "desktop-project-error",
  });

  const programaOptions = el("div", { id: "desktop-programa-options", hidden: true });
  const programaNameLabel = createLabeledControl("Nome do programa", undefined, { htmlFor: "desktop-programa-name" });
  const programaNameInput = createInput({
    id: "desktop-programa-name",
    maxLength: 64,
    autocomplete: "off",
    spellcheck: false,
    describedBy: "desktop-programa-hint desktop-project-error",
  });
  const programaHint = el("p", {
    id: "desktop-programa-hint",
    className: "dialog-hint",
    text: "O programa reúne o projeto e as bibliotecas, como a solução no Visual Studio. Acompanha o nome do projeto até você mudá-lo.",
  });

  const logicCheck = createInput({ id: "desktop-programa-logic", type: "checkbox" });
  const logicLabel = el(
    "label",
    { id: "desktop-programa-logic-label" },
    logicCheck,
    " Lógica (",
    el("code", { text: "Regras" }),
    ")",
  );
  const resourcesCheck = createInput({ id: "desktop-programa-resources", type: "checkbox" });
  const resourcesDetail = el(
    "span",
    { id: "desktop-programa-resources-detail" },
    "(",
    el("code", { text: "Sprites" }),
    ")",
  );
  const resourcesLabel = el(
    "label",
    { id: "desktop-programa-resources-label" },
    resourcesCheck,
    " Recursos ",
    resourcesDetail,
  );
  const librariesFieldset = el(
    "fieldset",
    { className: "project-libraries" },
    el("legend", { text: "Bibliotecas" }),
    logicLabel,
    resourcesLabel,
  );

  programaOptions.append(programaNameLabel, programaNameInput, programaHint, librariesFieldset);

  const error = createMessageParagraph("desktop-project-error", "alert", {
    live: "assertive",
    tabindex: "-1",
    hidden: true,
  });
  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Escolher local e criar", { id: "desktop-project-submit", type: "submit" }),
    createButton("Cancelar", { id: "desktop-project-cancel" }),
  );

  form.append(fieldset, nameLabel, nameInput, programaOptions, error, actions);
  dialog.append(title, description, form);
  parent.append(dialog);
  return dialog;
}

export function createWorkspaceExportDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("workspace-export-dialog");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({
    id: "workspace-export-dialog",
    labelledBy: "workspace-export-title",
    describedBy: "workspace-export-description",
  });
  const title = el("h2", { id: "workspace-export-title", text: "Copiar arquivos do projeto" });
  const description = el("p", {
    id: "workspace-export-description",
    text: "Cópia local: escolha os arquivos que deseja copiar para uma nova pasta. O projeto original não será alterado.",
  });
  const selectionActions = el(
    "div",
    { className: "workspace-export-selection-actions" },
    createButton("Selecionar todos", { id: "workspace-export-select-all" }),
    createButton("Limpar seleção", { id: "workspace-export-select-none" }),
  );
  const files = el("div", {
    id: "workspace-export-files",
    attrs: { role: "group", "aria-label": "Arquivos para copiar" },
  });
  const empty = createMessageParagraph("workspace-export-empty", "status", {
    hidden: true,
    text: "Nenhum arquivo compatível neste projeto.",
  });
  const status = createMessageParagraph("workspace-export-status", "status", { live: "polite" });
  const error = createMessageParagraph("workspace-export-error", "alert", { live: "assertive", hidden: true });
  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Copiar selecionados", { id: "workspace-export-submit", disabled: true }),
    createButton("Cancelar", { id: "workspace-export-cancel" }),
  );

  dialog.append(title, description, selectionActions, files, empty, status, error, actions);
  parent.append(dialog);
  return dialog;
}

export function createWorkspaceRenameDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("workspace-rename-dialog");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({
    id: "workspace-rename-dialog",
    labelledBy: "workspace-rename-title",
  });
  const title = el("h2", { id: "workspace-rename-title", text: "Renomear arquivo" });
  const form = el("form", { id: "workspace-rename-form" });
  const nameLabel = createLabeledControl("Novo nome", undefined, { htmlFor: "workspace-rename-name" });
  const nameInput = createInput({
    id: "workspace-rename-name",
    required: true,
    maxLength: 120,
    autocomplete: "off",
    spellcheck: false,
    describedBy: "workspace-rename-error",
  });
  const error = createMessageParagraph("workspace-rename-error", "status", { live: "polite", hidden: true });
  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Renomear", { id: "workspace-rename-submit", type: "submit" }),
    createButton("Cancelar", { id: "workspace-rename-cancel" }),
  );

  form.append(nameLabel, nameInput, error, actions);
  dialog.append(title, form);
  parent.append(dialog);
  return dialog;
}

export function createWorkspaceDeleteDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("workspace-delete-dialog");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({
    id: "workspace-delete-dialog",
    labelledBy: "workspace-delete-title",
    describedBy: "workspace-delete-description",
  });
  const title = el("h2", { id: "workspace-delete-title", text: "Excluir arquivo?" });
  const description = el("p", {
    id: "workspace-delete-description",
    text: "Esta exclusão é permanente e não pode ser desfeita.",
  });
  const warning = createMessageParagraph("workspace-delete-warning", "status", { live: "polite", hidden: true });
  const error = createMessageParagraph("workspace-delete-error", "alert", { live: "assertive", hidden: true });
  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Salvar alterações e manter arquivo", { id: "workspace-delete-save" }),
    createButton("Excluir arquivo", { id: "workspace-delete-submit", className: "danger-action" }),
    createButton("Cancelar", { id: "workspace-delete-cancel" }),
  );

  dialog.append(title, description, warning, error, actions);
  parent.append(dialog);
  return dialog;
}

/** Garante que todos os diálogos do Explorador existam no DOM antes de consultá-los. */
export function mountWorkspaceDialogElements(parent: HTMLElement = document.body): void {
  createWorkspaceCreateDialog(parent);
  createScreenCreateDialog(parent);
  createLibraryDialog(parent);
  createScreenRenameDialog(parent);
  createProgramaReferenceDialog(parent);
  createDesktopProjectDialog(parent);
  createWorkspaceExportDialog(parent);
  createWorkspaceRenameDialog(parent);
  createWorkspaceDeleteDialog(parent);
}
