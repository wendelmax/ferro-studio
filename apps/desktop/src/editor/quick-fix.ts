// Correções rápidas: o diagnóstico traz a correção, o aviso mostra um botão
// e Ctrl+. aplica a correção do diagnóstico sob o cursor (ou da linha dele),
// como no Visual Studio e no IntelliJ.

import { type Action, type Diagnostic, forEachDiagnostic } from "@codemirror/lint";
import type { EditorView } from "@codemirror/view";
import type { QuickFix } from "../api/index.ts";

export interface QuickFixContext {
  source: string;
  tabId?: number;
  workspaceId?: string;
  workspacePath?: string;
}

export interface QuickFixTabIdentity {
  id: number;
  workspaceId?: string;
  workspacePath?: string;
  path?: string | null;
}

/** A análise só pode agir sobre a mesma aba e o mesmo texto que a gerou. */
export function quickFixContextIsCurrent(
  context: QuickFixContext | undefined,
  currentSource: string | undefined,
  tab: QuickFixTabIdentity | undefined,
): boolean {
  return (
    !context ||
    (context.source === currentSource &&
      context.tabId === tab?.id &&
      context.workspaceId === tab?.workspaceId &&
      context.workspacePath === (tab?.workspacePath ?? tab?.path))
  );
}

type QuickFixHandler = (fix: QuickFix, context?: QuickFixContext, currentSource?: string) => void | Promise<void>;

let handler: QuickFixHandler | null = null;

/** Quem sabe aplicar as correções (a IDE, que tem o projeto aberto). */
export function setQuickFixHandler(next: QuickFixHandler | null) {
  handler = next;
}

export function applyTextQuickFix(
  view: Pick<EditorView, "dispatch">,
  fix: Extract<QuickFix, { kind: "replace-text" }>,
): void {
  view.dispatch({ changes: { from: fix.from, to: fix.to, insert: fix.insert } });
}

export function quickFixTitle(fix: QuickFix): string {
  switch (fix.kind) {
    case "add-permission":
      return `Adicionar a permissão ${fix.module} ao projeto`;
    case "add-reference":
      return `Adicionar referência ao projeto ${fix.project}`;
    case "create-handler":
      return `Criar a função ${fix.handler} no código da tela`;
    case "replace-text":
      return fix.title;
  }
}

/** Ações do CodeMirror para a correção de um diagnóstico. */
export function quickFixActions(fix: QuickFix | undefined, context?: QuickFixContext): Action[] | undefined {
  if (!fix) return undefined;
  return [
    {
      name: quickFixTitle(fix),
      apply: (view) => {
        void handler?.(fix, context, view?.state.doc.toString());
      },
    },
  ];
}

/** As ações dos diagnósticos sob o cursor; sem nenhuma ali, as da linha do cursor. */
export function actionsAt(view: EditorView): { action: Action; diagnostic: Diagnostic }[] {
  const head = view.state.selection.main.head;
  const line = view.state.doc.lineAt(head);
  const here: { action: Action; diagnostic: Diagnostic }[] = [];
  const onLine: { action: Action; diagnostic: Diagnostic }[] = [];
  forEachDiagnostic(view.state, (diagnostic, from, to) => {
    for (const action of diagnostic.actions ?? []) {
      if (head >= from && head <= to) here.push({ action, diagnostic: { ...diagnostic, from, to } });
      else if (from <= line.to && to >= line.from) onLine.push({ action, diagnostic: { ...diagnostic, from, to } });
    }
  });
  return here.length ? here : onLine;
}

let openMenu: HTMLElement | null = null;

function closeMenu(view: EditorView) {
  openMenu?.remove();
  openMenu = null;
  view.focus();
}

/** Ctrl+.: aplica a única correção ou mostra a lista para escolher. */
export function runQuickFix(view: EditorView, report: (message: string) => void = () => {}): boolean {
  const actions = actionsAt(view);
  if (actions.length === 0) {
    report("Nenhuma correção rápida aqui.");
    return true;
  }
  if (actions.length === 1) {
    const [{ action, diagnostic }] = actions;
    action.apply(view, diagnostic.from, diagnostic.to);
    return true;
  }
  closeMenu(view);
  const coords = view.coordsAtPos(view.state.selection.main.head);
  const menu = document.createElement("div");
  menu.className = "quick-fix-menu";
  menu.setAttribute("role", "menu");
  menu.setAttribute("aria-label", "Correções rápidas");
  menu.style.left = `${coords?.left ?? 0}px`;
  menu.style.top = `${coords?.bottom ?? 0}px`;
  for (const { action, diagnostic } of actions) {
    const item = document.createElement("button");
    item.type = "button";
    item.setAttribute("role", "menuitem");
    item.textContent = action.name;
    item.onclick = () => {
      closeMenu(view);
      action.apply(view, diagnostic.from, diagnostic.to);
    };
    menu.append(item);
  }
  menu.addEventListener("keydown", (event) => {
    const items = [...menu.querySelectorAll<HTMLButtonElement>("button")];
    const index = items.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === "Escape") closeMenu(view);
    else if (event.key === "ArrowDown") items[(index + 1) % items.length]?.focus();
    else if (event.key === "ArrowUp") items[(index - 1 + items.length) % items.length]?.focus();
    else return;
    event.preventDefault();
  });
  menu.addEventListener("focusout", (event) => {
    if (!menu.contains(event.relatedTarget as Node | null)) closeMenu(view);
  });
  document.body.append(menu);
  openMenu = menu;
  menu.querySelector<HTMLButtonElement>("button")?.focus();
  return true;
}
