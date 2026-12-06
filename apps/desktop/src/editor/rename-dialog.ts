// Factory do diálogo de renomeação de símbolo no editor.

import { createButton, createDialogElement, createInput, createMessageParagraph, el } from "../shell/dialog-dom.ts";

/** Cria o diálogo de renomeação de símbolo fora do HTML estático. */
export function createRenameDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("rename");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({ id: "rename", labelledBy: "rename-title" });
  const title = el("h2", { id: "rename-title", text: "Renomear símbolo" });
  const description = el("p", { id: "rename-description" });
  const form = el("form", { id: "rename-form" });
  const input = createInput({
    id: "rename-input",
    required: true,
    autocomplete: "off",
    spellcheck: false,
  });
  const label = el("label", undefined, "Novo nome ", input);
  const error = createMessageParagraph("rename-error", "status", { hidden: true });
  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Renomear", { id: "rename-submit", type: "submit" }),
    createButton("Cancelar", { id: "rename-cancel" }),
  );

  form.append(label, error, actions);
  dialog.append(title, description, form);
  parent.append(dialog);
  return dialog;
}
