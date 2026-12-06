// Factory do diálogo de criação de exercícios (.licao).

import {
  createButton,
  createCloseDialogForm,
  createDialogElement,
  createInput,
  createLabeledControl,
  createMessageParagraph,
  el,
} from "../shell/dialog-dom.ts";

function createAuthorSection(
  titleId: string,
  titleText: string,
  addButtonId: string,
  addButtonLabel: string,
  listId: string,
): HTMLElement {
  return el(
    "section",
    { className: "lesson-author-section", attrs: { "aria-labelledby": titleId } },
    el(
      "div",
      { className: "lesson-author-section-header" },
      el("h3", { id: titleId, text: titleText }),
      createButton(addButtonLabel, { id: addButtonId }),
    ),
    el("div", { id: listId, className: "lesson-author-list" }),
  );
}

export function createLessonAuthorDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("lesson-author");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({ id: "lesson-author", labelledBy: "lesson-author-title" });
  const title = el("h2", { id: "lesson-author-title", text: "Criar exercício (.licao)" });
  const subtitle = el("p", {
    className: "settings-subtitle",
    text: "Monte o enunciado, código inicial, dicas progressivas e casos de teste no formato oficial .licao.",
  });

  const titleInput = createInput({
    id: "lesson-author-title-input",
    placeholder: "Ex.: Média de três notas",
    required: true,
  });
  const idInput = createInput({
    id: "lesson-author-id-input",
    placeholder: "ferro-media-de-tres-notas",
  });
  const statement = el("textarea", {
    id: "lesson-author-statement",
    attrs: {
      rows: "3",
      placeholder: "Descreva o que o programa deve ler e escrever.",
      required: "",
    },
  });
  statement.required = true;
  const starter = el("textarea", {
    id: "lesson-author-starter",
    attrs: {
      rows: "5",
      spellcheck: "false",
      required: "",
    },
  });
  starter.required = true;

  const form = el(
    "div",
    { className: "lesson-author-form" },
    createLabeledControl("Título da lição", titleInput, { htmlFor: "lesson-author-title-input" }),
    createLabeledControl("Identificador (opcional)", idInput, { htmlFor: "lesson-author-id-input" }),
    createLabeledControl("Enunciado", statement, { htmlFor: "lesson-author-statement" }),
    createLabeledControl("Código inicial (.fer)", starter, { htmlFor: "lesson-author-starter" }),
    createAuthorSection(
      "lesson-author-hints-title",
      "Dicas progressivas",
      "lesson-author-add-hint",
      "+ Adicionar dica",
      "lesson-author-hints",
    ),
    createAuthorSection(
      "lesson-author-cases-title",
      "Casos de teste",
      "lesson-author-add-case",
      "+ Adicionar caso",
      "lesson-author-cases",
    ),
  );

  const error = createMessageParagraph("lesson-author-error", "alert", {
    className: "home-link-error",
    hidden: true,
  });
  const status = createMessageParagraph("lesson-author-status", "status", { live: "polite" });
  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Validar", { id: "lesson-author-validate" }),
    createButton("Testar na IDE", { id: "lesson-author-open" }),
    createButton("Salvar .licao", { id: "lesson-author-save", className: "primary" }),
    createCloseDialogForm("Fechar"),
  );

  dialog.append(title, subtitle, form, error, status, actions);
  parent.append(dialog);
  return dialog;
}
