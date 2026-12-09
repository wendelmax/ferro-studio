import type { ScreenEventReference } from "../api/types.ts";

export type ScreenEventNavigationResult = "not-screen-event" | "stale" | "navigated";

/** Resolves a code symbol to markup event references, ignoring stale snapshots. */
export function createScreenEventNavigator(dependencies: {
  resolveName: (source: string, designSource: string, offset: number) => Promise<string>;
  references: (designSource: string, handler: string) => Promise<ScreenEventReference[]>;
  openDesign: (workspaceId: string, designPath: string) => Promise<boolean>;
  select: (path: number[], expectedDesignSource: string, range: { from: number; to: number }) => Promise<boolean>;
  choose: (references: ScreenEventReference[]) => Promise<ScreenEventReference | null>;
}) {
  let generation = 0;
  return async (
    codeSource: string,
    offset: number,
    designSource: string,
    isCurrent: () => boolean,
    workspaceId: string,
    designPath: string,
  ): Promise<ScreenEventNavigationResult> => {
    const request = ++generation;
    const current = () => request === generation && isCurrent();
    try {
      const handler = await dependencies.resolveName(codeSource, designSource, offset);
      if (!current()) return "stale";
      const matches = await dependencies.references(designSource, handler);
      if (!current()) return "stale";
      if (!matches.length) return "not-screen-event";
      const match = matches.length === 1 ? matches[0] : await dependencies.choose(matches);
      if (!current()) return "stale";
      if (!match || !current() || !(await dependencies.openDesign(workspaceId, designPath))) return "stale";
      if (request !== generation) return "stale";
      return (await dependencies.select(match.path, designSource, { from: match.from, to: match.to }))
        ? "navigated"
        : "stale";
    } catch {
      return current() ? "not-screen-event" : "stale";
    }
  };
}
