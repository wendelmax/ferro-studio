// Factories dos diálogos de exercícios e resultados de correção.

import {
  createButton,
  createCloseDialogForm,
  createDialogElement,
  createLabeledControl,
  createMessageParagraph,
  el,
} from "../shell/dialog-dom.ts";

export function createExercisesDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("exercises");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({ id: "exercises", labelledBy: "exercises-title" });
  const title = el("h2", { id: "exercises-title", text: "Exercícios" });
  const select = el("select", { id: "exercise-list" });
  const label = createLabeledControl("Exercício ", select);
  const statement = createMessageParagraph("exercise-statement", "status");
  const error = createMessageParagraph("exercise-error", "status", { hidden: true });
  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Resolver", { id: "exercise-solve", disabled: true }),
    createButton("Importar exercício", { id: "exercise-import" }),
    createButton("Criar .licao", { id: "exercise-author" }),
    createCloseDialogForm("Fechar"),
  );

  dialog.append(title, label, statement, error, actions);
  parent.append(dialog);
  return dialog;
}

export function createExerciseResultsDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("exercise-results");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({ id: "exercise-results", labelledBy: "exercise-results-title" });
  const title = el("h2", { id: "exercise-results-title", text: "Correção do exercício" });
  const summary = createMessageParagraph("exercise-summary", "status");
  const revision = createMessageParagraph("exercise-revision", "status", {
    text: "A conclusão se refere ao código avaliado.",
  });
  const failures = el("ul", { id: "exercise-failures" });
  const hints = el(
    "section",
    { id: "exercise-hints", hidden: true, attrs: { "aria-labelledby": "exercise-hints-title" } },
    el("h3", { id: "exercise-hints-title", text: "Dicas do corretor" }),
    el("ul"),
  );

  dialog.append(title, summary, revision, failures, hints, createCloseDialogForm("Fechar"));
  parent.append(dialog);
  return dialog;
}
