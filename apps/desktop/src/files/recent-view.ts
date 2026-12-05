export interface RecentFilesViewDependencies {
  recent: Pick<HTMLElement, "hidden">;
  /** Aviso mostrado enquanto não há recentes. */
  empty?: Pick<HTMLElement, "hidden">;
  list: Pick<HTMLElement, "replaceChildren">;
  document: Pick<Document, "createElement">;
  icon: (name: string) => HTMLElement;
  openFile: (path: string) => Promise<unknown>;
  setStatus: (message: string, kind?: "error" | "ok") => void;
}

/** Renders and wires the recent-files list without owning its persisted state. */
export function createRecentFilesView(dependencies: RecentFilesViewDependencies) {
  function render(paths: readonly string[]) {
    dependencies.recent.hidden = paths.length === 0;
    if (dependencies.empty) dependencies.empty.hidden = paths.length > 0;
    dependencies.list.replaceChildren(
      ...paths.map((path) => {
        const button = dependencies.document.createElement("button");
        const name = dependencies.document.createElement("span");
        name.className = "recent-name";
        name.textContent = path.split(/[\\/]/).pop() ?? path;
        const folder = dependencies.document.createElement("small");
        folder.className = "recent-path";
        folder.textContent = path.replace(/[\\/][^\\/]*$/, "") || path;
        const text = dependencies.document.createElement("span");
        text.className = "recent-text";
        text.append(name, folder);
        button.append(dependencies.icon("grande/file"), text);
        button.title = path;
        button.onclick = () => {
          void dependencies
            .openFile(path)
            .catch((error) => dependencies.setStatus(String(error), "error"));
        };
        return button;
      }),
    );
  }

  return { render };
}
