// Factory do diálogo de localizar e substituir no editor.

import { createButton, createDialogElement, createInput, el } from "../shell/dialog-dom.ts";

function createFindSetting(label: string, inputOptions: Parameters<typeof createInput>[0]): HTMLLabelElement {
  return el("label", undefined, createInput(inputOptions), ` ${label}`);
}

/** Constrói o `<dialog>` de localizar e substituir sem depender de `<template>` no HTML. */
export function createFindDialogElement(): HTMLDialogElement {
  const dialog = createDialogElement({
    className: "find-dialog",
    labelledBy: "find-title",
  });
  const title = el("h2", { id: "find-title", text: "Localizar e substituir" });
  const form = el("form");

  const searchInput = createInput({
    type: "text",
    spellcheck: false,
    autocomplete: "off",
    attrs: { "main-field": "true" },
  });
  const searchField = el("label", { className: "find-field" }, "Procurar ", searchInput);

  const replaceInput = createInput({
    type: "text",
    name: "replace",
    spellcheck: false,
    autocomplete: "off",
  });
  const replaceField = el("label", { className: "find-field" }, "Substituir ", replaceInput);

  const settings = el(
    "div",
    { className: "find-settings" },
    createFindSetting("Diferenciar maiúsculas/minúsculas", { type: "checkbox", name: "case" }),
    createFindSetting("Avançar", { type: "radio", name: "direction", value: "forward", checked: true }),
    createFindSetting("Marcar todas", { type: "checkbox", name: "mark", checked: true }),
    createFindSetting("Voltar", { type: "radio", name: "direction", value: "back" }),
    createFindSetting("Expressão regular", { type: "checkbox", name: "regex" }),
    createFindSetting("Palavra inteira", { type: "checkbox", name: "whole" }),
  );

  const actions = el(
    "div",
    { className: "dialog-actions" },
    createButton("Procurar", { type: "submit" }),
    createButton("Substituir", { attrs: { name: "replace-one" } }),
    createButton("Substituir todas", { attrs: { name: "replace-all" } }),
    createButton("Cancelar", { attrs: { name: "cancel" } }),
  );
  const status = el("p", { attrs: { role: "status" } });

  form.append(searchField, replaceField, settings, actions, status);
  dialog.append(title, form);
  return dialog;
}
