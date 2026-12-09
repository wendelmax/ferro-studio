import type { EditorState } from "@codemirror/state";
import type { DebugInfo } from "../api/index.ts";
import type { SourceLanguage } from "../files/document-language.ts";

export interface DebuggerCommandDependencies {
  runId: () => number | null;
  runTabId: () => number | null;
  activeTabId: () => number;
  breakpointLines: (state: EditorState) => number[];
  conditionalBreakpoints?: (state: EditorState) => { line: number; condition: string }[];
  setBreakpoints: (
    id: number,
    source: string,
    lines: number[],
    conditionalBreakpoints: { line: number; condition: string }[],
  ) => Promise<void>;
  setDebugLine: (line: number | null) => void;
  paused: () => DebugInfo | null;
  setPaused: (info: DebugInfo | null) => void;
  setRunning: (running: boolean) => void;
  runLanguage: () => SourceLanguage | undefined;
  setStatus: (message: string, kind?: "error" | "ok") => void;
  stop: (id: number) => Promise<boolean>;
}

/** Encaminha breakpoints e ações do depurador para a execução ainda ativa. */
export function createDebuggerCommands(dependencies: DebuggerCommandDependencies) {
  let pendingBreakpointSync = Promise.resolve();

  function queueBreakpoints(id: number, state: EditorState) {
    const update = pendingBreakpointSync.then(() =>
      dependencies.setBreakpoints(
        id,
        state.doc.toString(),
        dependencies.breakpointLines(state),
        dependencies.conditionalBreakpoints?.(state) ?? [],
      ),
    );
    pendingBreakpointSync = update.catch((error) => {
      dependencies.setStatus(`Não foi possível sincronizar os breakpoints: ${String(error)}`, "error");
    });
    return update;
  }

  function syncBreakpoints(state: EditorState) {
    const id = dependencies.runId();
    if (id === null || dependencies.activeTabId() !== dependencies.runTabId()) return Promise.resolve();
    return queueBreakpoints(id, state).catch(() => {});
  }

  /** Atualiza pontos de parada do run pausado mesmo que outra aba esteja ativa. */
  function syncBreakpointsForRun(state: EditorState) {
    const id = dependencies.runId();
    if (id === null) return Promise.resolve();
    return queueBreakpoints(id, state).catch(() => {});
  }

  async function debugCommand(command: (id: number) => Promise<void>) {
    const id = dependencies.runId();
    if (id === null || dependencies.paused() === null) return;
    await pendingBreakpointSync;
    if (dependencies.runId() !== id || dependencies.paused() === null) return;
    dependencies.setDebugLine(null);
    dependencies.setPaused(null);
    dependencies.setRunning(true);
    dependencies.setStatus(dependencies.runLanguage() === "ferro-rust" ? "VM Ferro executando…" : "Executando…");
    try {
      await command(id);
    } catch {
      // A execução pode ter terminado enquanto o comando era enviado.
    }
  }

  async function stopProgram() {
    const id = dependencies.runId();
    if (id === null) return;
    try {
      const accepted = await dependencies.stop(id);
      if (accepted && dependencies.runId() === id && dependencies.activeTabId() === dependencies.runTabId()) {
        dependencies.setStatus("Interrupção solicitada…");
      }
    } catch (error) {
      if (dependencies.runId() === id && dependencies.activeTabId() === dependencies.runTabId()) {
        dependencies.setStatus(`Não foi possível interromper: ${String(error)}`, "error");
      }
    }
  }

  return { syncBreakpoints, syncBreakpointsForRun, debugCommand, stopProgram };
}
