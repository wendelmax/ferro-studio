import { createButton, createDialogElement, el } from "../shell/dialog-dom.ts";

/** Monta o diálogo acessível de comparação antes/depois da refatoração. */
export function createRefactorDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("refactor-preview");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({ id: "refactor-preview", labelledBy: "refactor-preview-title" });
  const title = el("h2", { id: "refactor-preview-title", text: "Prévia da refatoração" });
  const summary = el("p", { id: "refactor-preview-summary" });
  const before = el("pre", { id: "refactor-preview-before", attrs: { "aria-label": "Antes da alteração" } });
  const after = el("pre", { id: "refactor-preview-after", attrs: { "aria-label": "Depois da alteração" } });
  const beforeBlock = el("section", undefined, el("h3", { text: "Antes" }), before);
  const afterBlock = el("section", undefined, el("h3", { text: "Depois" }), after);
  const comparison = el("div", { className: "refactor-preview-comparison" }, beforeBlock, afterBlock);
  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Aplicar alteração", { id: "refactor-preview-apply", className: "primary" }),
    createButton("Cancelar", { id: "refactor-preview-cancel" }),
  );
  dialog.append(title, summary, comparison, actions);
  parent.append(dialog);
  return dialog;
}
