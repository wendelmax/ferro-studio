// Pastas de trabalho e projetos recentes da página inicial.

export const RECENT_WORKSPACES_KEY = "ferro.recent-workspaces";
export const RECENT_WORKSPACES_LIMIT = 6;

type RecentStorage = Pick<Storage, "getItem" | "setItem">;
export type RecentWorkspaceKind = "folder" | "project";
export interface RecentWorkspaceEntry {
  path: string;
  kind: RecentWorkspaceKind;
}

export function loadRecentWorkspaces(storage: RecentStorage | null): RecentWorkspaceEntry[] {
  try {
    const saved: unknown = JSON.parse(storage?.getItem(RECENT_WORKSPACES_KEY) ?? "[]");
    if (Array.isArray(saved)) {
      const entries = saved.flatMap((entry): RecentWorkspaceEntry[] => {
        if (!entry || typeof entry !== "object") return [];
        const candidate = entry as Partial<RecentWorkspaceEntry>;
        return typeof candidate.path === "string" &&
          (candidate.kind === "folder" || candidate.kind === "project")
          ? [{ path: candidate.path, kind: candidate.kind }]
          : [];
      });
      const unique = entries.filter(
        (entry, index) => entries.findIndex((candidate) => candidate.path === entry.path) === index,
      );
      return unique.slice(0, RECENT_WORKSPACES_LIMIT);
    }
  } catch {
    // O histórico permanece vazio quando a preferência está indisponível.
  }
  return [];
}

export function withRecentWorkspace(
  list: readonly RecentWorkspaceEntry[],
  path: string,
  kind: RecentWorkspaceKind,
): RecentWorkspaceEntry[] {
  return [{ path, kind }, ...list.filter((entry) => entry.path !== path)].slice(
    0,
    RECENT_WORKSPACES_LIMIT,
  );
}

export function createRecentWorkspaces(
  storage: RecentStorage | null,
  onChange: (list: readonly RecentWorkspaceEntry[]) => void,
) {
  let list = loadRecentWorkspaces(storage);
  const update = (next: RecentWorkspaceEntry[]) => {
    list = next;
    try {
      storage?.setItem(RECENT_WORKSPACES_KEY, JSON.stringify(list));
    } catch {
      // A lista em memória permanece disponível.
    }
    onChange(list);
  };
  return {
    list: (): readonly RecentWorkspaceEntry[] => list,
    remember: (path: string, kind: RecentWorkspaceKind) =>
      update(withRecentWorkspace(list, path, kind)),
    forget: (path: string) => update(list.filter((entry) => entry.path !== path)),
  };
}
