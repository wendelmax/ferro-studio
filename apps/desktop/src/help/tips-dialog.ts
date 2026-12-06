// Factory do diálogo de Dicas da IDE.

import { createButton, createCloseDialogForm, createDialogElement, createInput, el } from "../shell/dialog-dom.ts";

export function createTipsDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("tips");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({ id: "tips", labelledBy: "tips-title" });
  const tabs = el(
    "div",
    { className: "tips-tabs", attrs: { role: "tablist", "aria-label": "Categoria das dicas" } },
    createButton("Sintaxe", {
      id: "tips-tab-syntax",
      attrs: { role: "tab", "aria-selected": "true", "data-tips-category": "syntax" },
    }),
    createButton("IDE", {
      id: "tips-tab-ide",
      attrs: { role: "tab", "aria-selected": "false", "data-tips-category": "ide" },
    }),
  );
  const meta = el(
    "div",
    { className: "tips-meta" },
    el("span", { id: "tips-badge" }),
    el("span", { id: "tips-shortcut" }),
  );
  const title = el("h2", { id: "tips-title", text: "Dicas da IDE", attrs: { "aria-live": "polite" } });
  const visual = el("div", { id: "tips-visual" });
  const description = el("p", { id: "tips-description" });

  const prev = createButton("", {
    id: "tips-previous",
    attrs: { "aria-label": "Dica anterior", title: "Dica anterior" },
  });
  prev.append(el("span", { attrs: { "data-icon": "chevron-left" } }));
  const next = createButton("", {
    id: "tips-next",
    attrs: { "aria-label": "Próxima dica", title: "Próxima dica" },
  });
  next.append(el("span", { attrs: { "data-icon": "chevron-right" } }));
  const random = createButton("Sortear outra", {
    id: "tips-random",
    attrs: { "aria-label": "Sortear outra dica" },
  });
  const help = createButton("Abrir ajuda", { id: "tips-help" });
  help.hidden = true;
  const startup = el(
    "label",
    undefined,
    createInput({ id: "tips-startup", type: "checkbox" }),
    " Mostrar dicas ao iniciar",
  );
  const theme = createButton("Trocar tema", { id: "tips-theme" });
  const actions = el(
    "div",
    { className: "tips-actions" },
    prev,
    next,
    random,
    help,
    startup,
    theme,
    createCloseDialogForm("Fechar"),
  );

  dialog.append(tabs, meta, title, visual, description, actions);
  parent.append(dialog);
  return dialog;
}
