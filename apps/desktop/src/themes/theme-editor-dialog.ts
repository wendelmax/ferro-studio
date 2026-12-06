// Factory do diálogo de edição de temas personalizados.

import {
  createButton,
  createDialogElement,
  createInput,
  createLabeledControl,
  createMessageParagraph,
  createOption,
  el,
} from "../shell/dialog-dom.ts";

export function createThemeEditorDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("theme-editor");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({ id: "theme-editor", labelledBy: "theme-title" });
  const title = el("h2", { id: "theme-title", text: "Editar temas" });
  const form = el("form", { id: "theme-form" });

  const profilesSelect = el("select", { id: "theme-profiles" });
  const nameInput = createInput({ id: "theme-name", required: true, maxLength: 60 });
  const baseSelect = el("select", { id: "theme-base" }, createOption("light", "Claro"), createOption("dark", "Escuro"));
  const profileRow = el(
    "div",
    { className: "theme-profile" },
    createLabeledControl("Tema ", profilesSelect),
    createLabeledControl("Nome ", nameInput),
    createLabeledControl("Base ", baseSelect),
  );

  const previewCode = el(
    "pre",
    undefined,
    el("span", { className: "theme-comment", text: "// Prévia do editor (.fer)" }),
    "\n",
    el("span", { className: "theme-keyword", text: "funcao" }),
    " inicio() {\n  ",
    el("span", { className: "theme-keyword", text: "seja" }),
    " numero ",
    el("span", { className: "theme-operator", text: "=" }),
    " ",
    el("span", { className: "theme-number", text: "42" }),
    ";\n  escreva(",
    el("span", { className: "theme-string", text: '"Olá, Ferro! "' }),
    ", numero);\n}",
  );
  const preview = el(
    "div",
    { id: "theme-preview", className: "theme-palette" },
    previewCode,
    el("div", { className: "theme-preview-console", text: "Olá, Ferro! 42" }),
  );

  const colors = el("div", { id: "theme-colors" });
  const error = createMessageParagraph("theme-error", "status", { hidden: true });
  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Salvar e aplicar", { type: "submit" }),
    createButton("Aplicar tema base", { id: "theme-apply-base" }),
    createButton("Restaurar cores da base", { id: "theme-reset" }),
    createButton("Remover tema", { id: "theme-remove" }),
    createButton("Cancelar", { id: "theme-cancel" }),
  );

  form.append(profileRow, preview, colors, error, actions);
  dialog.append(title, form);
  parent.append(dialog);
  return dialog;
}
