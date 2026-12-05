import type { RecentWorkspaceEntry } from "./recent-workspaces.ts";

export interface RecentWorkspacesViewDependencies {
  recent: Pick<HTMLElement, "hidden">;
  empty?: Pick<HTMLElement, "hidden">;
  list: Pick<HTMLElement, "replaceChildren">;
  document: Pick<Document, "createElement">;
  icon: (name: string) => HTMLElement;
  openRecent: (entry: RecentWorkspaceEntry) => Promise<unknown>;
  setStatus: (message: string, kind?: "error" | "ok") => void;
}

/** Renderiza as pastas e os projetos recentes sem incluir os arquivos internos. */
export function createRecentWorkspacesView(dependencies: RecentWorkspacesViewDependencies) {
  function render(entries: readonly RecentWorkspaceEntry[]) {
    dependencies.recent.hidden = entries.length === 0;
    if (dependencies.empty) dependencies.empty.hidden = entries.length > 0;
    dependencies.list.replaceChildren(
      ...entries.map((entry) => {
        const button = dependencies.document.createElement("button");
        button.type = "button";
        const name = dependencies.document.createElement("span");
        name.className = "recent-name";
        const itemName =
          entry.path
            .replace(/[\\/]+$/, "")
            .split(/[\\/]/)
            .pop() ?? entry.path;
        name.textContent = itemName;
        const location = dependencies.document.createElement("small");
        location.className = "recent-path";
        location.textContent = `${entry.kind === "project" ? "Projeto" : "Pasta de trabalho"} · ${entry.path}`;
        const text = dependencies.document.createElement("span");
        text.className = "recent-text";
        text.append(name, location);
        button.append(dependencies.icon(entry.kind === "project" ? "package" : "folder"), text);
        button.title = entry.path;
        button.setAttribute(
          "aria-label",
          `${entry.kind === "project" ? "Abrir projeto" : "Abrir pasta de trabalho"} ${itemName}`,
        );
        button.onclick = () => {
          void dependencies
            .openRecent(entry)
            .catch((error) => dependencies.setStatus(String(error), "error"));
        };
        return button;
      }),
    );
  }

  return { render };
}
