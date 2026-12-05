export interface AutoSaveDependencies {
  saveTab: (tabId: number) => Promise<boolean>;
  delayMs: number;
}

/** Agenda gravações sem bloquear a edição e permite descarregar o timer antes do fechamento. */
export function createAutoSave(dependencies: AutoSaveDependencies) {
  const timers = new Map<number, ReturnType<typeof setTimeout>>();
  const revisions = new Map<number, number>();
  const inFlight = new Map<number, Promise<boolean>>();
  const cancelled = new Set<number>();

  function schedule(tabId: number) {
    cancelled.delete(tabId);
    revisions.set(tabId, (revisions.get(tabId) ?? 0) + 1);
    const previous = timers.get(tabId);
    if (previous) clearTimeout(previous);
    timers.set(
      tabId,
      setTimeout(() => {
        timers.delete(tabId);
        void save(tabId);
      }, dependencies.delayMs),
    );
  }

  async function save(tabId: number): Promise<boolean> {
    const existing = inFlight.get(tabId);
    if (existing) {
      const result = await existing;
      if (!cancelled.has(tabId) && !timers.has(tabId) && revisions.get(tabId)) schedule(tabId);
      cancelled.delete(tabId);
      return result;
    }

    const revision = revisions.get(tabId) ?? 0;
    const pending = dependencies.saveTab(tabId);
    inFlight.set(tabId, pending);
    const result = await pending;
    if (inFlight.get(tabId) === pending) inFlight.delete(tabId);
    if (!cancelled.has(tabId) && revision !== (revisions.get(tabId) ?? 0) && !timers.has(tabId))
      schedule(tabId);
    cancelled.delete(tabId);
    return result;
  }

  async function flush(tabId: number): Promise<boolean> {
    for (;;) {
      const timer = timers.get(tabId);
      if (timer) {
        clearTimeout(timer);
        timers.delete(tabId);
      }
      const result = await save(tabId);
      if (!timers.has(tabId) && !inFlight.has(tabId)) return result;
    }
  }

  function cancel(tabId: number) {
    if (inFlight.has(tabId)) cancelled.add(tabId);
    else cancelled.delete(tabId);
    const timer = timers.get(tabId);
    if (timer) clearTimeout(timer);
    timers.delete(tabId);
    revisions.delete(tabId);
  }

  return { schedule, flush, cancel };
}
