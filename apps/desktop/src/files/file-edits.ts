export interface FileTarget {
  path?: string | null;
  workspaceId?: string;
  workspacePath?: string;
}

function pathKey(path: string) {
  const normalized = path.replaceAll("\\", "/");
  return /^[a-z]:\/|^\/\//i.test(normalized) ? normalized.toLowerCase() : path;
}

export function sameFile(a: FileTarget, b: FileTarget) {
  return Boolean(
    (a.workspaceId && a.workspacePath && a.workspaceId === b.workspaceId && a.workspacePath === b.workspacePath)
    || (a.path && b.path && pathKey(a.path) === pathKey(b.path)),
  );
}

/** Serializa uma edição do manifesto com as operações iniciadas no editor. */
export function createFileEdits() {
  const locked = new Set<FileTarget>();
  const inFlight = new Set<{ target: FileTarget; done: Promise<void> }>();
  const isLocked = (target: FileTarget) => [...locked].some((other) => sameFile(target, other));

  async function run<T>(target: FileTarget, work: () => Promise<T>): Promise<T | undefined> {
    if (isLocked(target)) return;
    let finish!: () => void;
    const done = new Promise<void>((resolve) => { finish = resolve; });
    const { path, workspaceId, workspacePath } = target;
    const activity = { target: { path, workspaceId, workspacePath }, done };
    inFlight.add(activity);
    try {
      return await work();
    } finally {
      inFlight.delete(activity);
      finish();
    }
  }

  async function exclusive<T>(target: FileTarget, work: () => Promise<T>): Promise<T> {
    if (isLocked(target)) throw new Error("O arquivo já está sendo atualizado.");
    locked.add(target);
    try {
      await Promise.all([...inFlight].filter((activity) => sameFile(activity.target, target)).map(({ done }) => done));
      return await work();
    } finally {
      locked.delete(target);
    }
  }

  async function editManifest<TTab extends FileTarget, TResult>(target: FileTarget, options: {
    tabs: () => TTab[];
    isDirty: (tab: TTab) => boolean;
    mutate: () => Promise<{ info: TResult; source: string }>;
    refresh: (tab: TTab, source: string) => void;
    resumeAutoSave: (tab: TTab) => void;
  }): Promise<TResult> {
    const tabs = () => options.tabs().filter((tab) => sameFile(tab, target));
    try {
      return await exclusive(target, async () => {
        if (tabs().some(options.isDirty)) {
          throw new Error("Salve ou descarte as edições do .projeto antes de alterar suas referências.");
        }
        const edit = await options.mutate();
        for (const tab of tabs()) options.refresh(tab, edit.source);
        return edit.info;
      });
    } finally {
      // Um timer de autosave pode ter disparado durante o bloqueio.
      for (const tab of tabs().filter(options.isDirty)) options.resumeAutoSave(tab);
    }
  }

  return { isLocked, run, editManifest };
}
