import type { Tab } from "./tab.ts";

type Ordered = Pick<Tab, "id" | "pinned">;

/** Abas fixadas ficam à esquerda, como no VS Code; a ordem dentro de cada grupo se mantém. */
export function withPinnedFirst<T extends Ordered>(tabs: readonly T[]): T[] {
  return [...tabs.filter((tab) => tab.pinned), ...tabs.filter((tab) => !tab.pinned)];
}

/**
 * Move a aba `id` para antes (ou depois) de `targetId`. Uma aba não atravessa
 * a fronteira entre fixadas e não fixadas: ela para na ponta do próprio grupo.
 */
export function moveTab<T extends Ordered>(
  tabs: readonly T[],
  id: number,
  targetId: number,
  after: boolean,
): T[] {
  const moving = tabs.find((tab) => tab.id === id);
  if (!moving || id === targetId || !tabs.some((tab) => tab.id === targetId)) return [...tabs];
  const rest = tabs.filter((tab) => tab.id !== id);
  const index = rest.findIndex((tab) => tab.id === targetId) + (after ? 1 : 0);
  rest.splice(index, 0, moving);
  return withPinnedFirst(rest);
}

export type CloseScope = "others" | "right" | "saved" | "all";

/** Abas que um "Fechar …" do menu da aba `id` fecha; fixadas ficam, como no VS Code. */
export function tabsToClose<T extends Ordered>(
  tabs: readonly T[],
  id: number,
  scope: CloseScope,
  isDirty: (tab: T) => boolean,
): number[] {
  const index = tabs.findIndex((tab) => tab.id === id);
  const candidates =
    scope === "others"
      ? tabs.filter((tab) => tab.id !== id)
      : scope === "right"
        ? tabs.slice(index + 1)
        : scope === "saved"
          ? tabs.filter((tab) => !isDirty(tab))
          : [...tabs];
  return candidates.filter((tab) => !tab.pinned).map((tab) => tab.id);
}
