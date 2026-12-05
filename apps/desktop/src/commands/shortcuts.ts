// Atalhos de teclado. Também alimentam a paleta de comandos e a lista exibida
// em "Atalhos de teclado" (F11).

import { $ } from "../dom.ts";

export interface Shortcut {
  /** Texto do atalho exibido ao usuário, como "Ctrl+S". */
  label: string;
  command: string;
  matches: (event: KeyboardEvent) => boolean;
  action: () => unknown;
}

/** Atalho Ctrl+tecla (ou Ctrl+Shift+tecla), como os do menu Arquivo. */
export function ctrlShortcut(key: string, shift: boolean, command: string, action: () => unknown): Shortcut {
  return {
    label: shift ? `Ctrl+Shift+${key}` : `Ctrl+${key}`,
    command,
    matches: (e) => (e.ctrlKey || e.metaKey) && !e.altKey && e.shiftKey === shift && e.key.toUpperCase() === key,
    action,
  };
}

const HIDDEN_SHORTCUT_COMMANDS = new Set([
  "Executar como Rust",
  "Analisar projeto Cargo",
  "Testar projeto Cargo",
]);

/** Filtra apenas comandos com atalho de teclado real e sem itens residuais de Rust/Cargo. */
export function visibleDialogShortcuts(shortcuts: readonly Shortcut[]): Shortcut[] {
  return shortcuts.filter(({ label, command }) =>
    label !== "via paleta de comandos" && !HIDDEN_SHORTCUT_COMMANDS.has(command),
  );
}

/** Preenche a lista do diálogo "Atalhos de teclado". */
export function renderShortcutList(
  shortcuts: readonly Shortcut[],
  list: HTMLElement = $("shortcut-list"),
) {
  list.replaceChildren();
  for (const { label, command } of visibleDialogShortcuts(shortcuts)) {
    const term = document.createElement("dt");
    const shortcut = document.createElement("kbd");
    const description = document.createElement("dd");
    shortcut.textContent = label;
    description.textContent = command;
    term.append(shortcut);
    list.append(term, description);
  }
}

/** Cria o diálogo "Atalhos de teclado" fora do HTML estático. */
export function createShortcutsDialog(
  parent: HTMLElement = document.body,
): { dialog: HTMLDialogElement; list: HTMLDListElement } {
  const existing = document.getElementById("shortcuts");
  if (existing instanceof HTMLDialogElement) {
    const list = existing.querySelector("dl");
    if (list) return { dialog: existing, list };
  }

  const dialog = document.createElement("dialog");
  dialog.id = "shortcuts";
  dialog.className = "shortcuts-dialog";
  dialog.setAttribute("aria-labelledby", "shortcuts-title");

  const title = document.createElement("h2");
  title.id = "shortcuts-title";
  title.textContent = "Atalhos de teclado";

  const list = document.createElement("dl");
  list.id = "shortcut-list";
  list.className = "shortcut-list";

  const form = document.createElement("form");
  form.method = "dialog";
  const closeButton = document.createElement("button");
  closeButton.textContent = "Fechar";
  form.append(closeButton);

  dialog.append(title, list, form);
  parent.append(dialog);
  return { dialog, list };
}
