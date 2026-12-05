/**
 * Menu de contexto da IDE (botão direito nas abas, e onde mais for preciso).
 * Um só menu aberto por vez; fecha com Esc, clique fora, rolagem ou ao escolher.
 */

export type ContextMenuEntry =
  | { label: string; action: () => unknown; disabled?: boolean; shortcut?: string }
  | "separator";

let open: { element: HTMLElement; restore: HTMLElement | null; dispose: () => void } | null = null;

const EDITABLE_CONTEXT_TARGETS =
  "input, textarea, select, [contenteditable]:not([contenteditable='false'])";

/** Preserva copiar/colar e ações nativas de campos editáveis. */
export function isEditableContextTarget(target: EventTarget | null): boolean {
  if (!target || !("closest" in target) || typeof target.closest !== "function") return false;
  return Boolean(target.closest(EDITABLE_CONTEXT_TARGETS));
}

/** Remove o menu genérico do navegador no app; campos editáveis mantêm suas ações nativas. */
export function installDesktopContextMenuPolicy(root: Document = document): void {
  root.addEventListener("contextmenu", (event) => {
    if (!isEditableContextTarget(event.target)) event.preventDefault();
  });
}

export function closeContextMenu(): void {
  if (!open) return;
  const { element, restore, dispose } = open;
  open = null;
  dispose();
  element.remove();
  restore?.focus();
}

export function showContextMenu(
  entries: readonly ContextMenuEntry[],
  x: number,
  y: number,
  label = "Menu de contexto",
): void {
  closeContextMenu();
  const restore = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  const menu = document.createElement("div");
  menu.className = "ide-context-menu";
  menu.setAttribute("role", "menu");
  menu.setAttribute("aria-label", label);
  const items: HTMLButtonElement[] = [];
  for (const entry of entries) {
    if (entry === "separator") {
      const line = document.createElement("div");
      line.className = "ide-context-menu-separator";
      line.setAttribute("role", "separator");
      menu.append(line);
      continue;
    }
    const item = document.createElement("button");
    item.type = "button";
    item.setAttribute("role", "menuitem");
    item.disabled = Boolean(entry.disabled);
    const text = document.createElement("span");
    text.textContent = entry.label;
    item.append(text);
    if (entry.shortcut) {
      const shortcut = document.createElement("kbd");
      shortcut.textContent = entry.shortcut;
      item.append(shortcut);
    }
    item.onclick = () => {
      closeContextMenu();
      void entry.action();
    };
    menu.append(item);
    items.push(item);
  }

  menu.addEventListener("keydown", (event) => {
    const enabled = items.filter((item) => !item.disabled);
    const index = enabled.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === "Escape") {
      event.preventDefault();
      closeContextMenu();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      enabled[(index + step + enabled.length) % enabled.length]?.focus();
    } else if (event.key === "Home" || event.key === "End") {
      event.preventDefault();
      (event.key === "Home" ? enabled[0] : enabled[enabled.length - 1])?.focus();
    } else if (event.key === "Tab") {
      event.preventDefault();
      closeContextMenu();
    }
  });

  document.body.append(menu);
  // Mantém o menu dentro da janela.
  const { width, height } = menu.getBoundingClientRect();
  menu.style.left = `${Math.max(4, Math.min(x, window.innerWidth - width - 4))}px`;
  menu.style.top = `${Math.max(4, Math.min(y, window.innerHeight - height - 4))}px`;

  const outside = (event: Event) => {
    if (!menu.contains(event.target as Node)) closeContextMenu();
  };
  const dismiss = () => closeContextMenu();
  // No próximo ciclo, para o clique que abriu o menu não o fechar.
  const timer = window.setTimeout(() => {
    document.addEventListener("pointerdown", outside, true);
    document.addEventListener("contextmenu", outside, true);
  });
  window.addEventListener("blur", dismiss);
  window.addEventListener("resize", dismiss);
  document.addEventListener("scroll", dismiss, true);
  open = {
    element: menu,
    restore,
    dispose: () => {
      window.clearTimeout(timer);
      document.removeEventListener("pointerdown", outside, true);
      document.removeEventListener("contextmenu", outside, true);
      window.removeEventListener("blur", dismiss);
      window.removeEventListener("resize", dismiss);
      document.removeEventListener("scroll", dismiss, true);
    },
  };
  items.find((item) => !item.disabled)?.focus();
}
