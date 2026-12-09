import type { EditorState, Text } from "@codemirror/state";
import type { ConditionalBreakpointConfig } from "../api/index.ts";
import type { Tab } from "../state/tab.ts";

export interface RunDispatcherDependencies {
  isBusy: () => boolean;
  activeTab: () => Tab | undefined;
  currentDocument: () => Text;
  editorState: () => EditorState;
  argumentsText: () => string;
  breakpointLines: (state: EditorState) => number[];
  conditionalBreakpoints?: (state: EditorState) => ConditionalBreakpointConfig[];
  rustExecution?: { run: (pauseOnStart: boolean) => Promise<void> };
  setStatus: (message: string, kind?: "error" | "ok") => void;
  ferroRustExecution: {
    run: (
      tab: Tab,
      document: Text,
      breakpoints: number[],
      pauseOnStart: boolean,
      asRust: boolean,
      conditionalBreakpoints?: ConditionalBreakpointConfig[],
    ) => Promise<void>;
  };
  isPaused: () => boolean;
  debugContinue: () => Promise<void>;
  debugStepOver: () => Promise<void>;
  stop: () => Promise<void>;
  programaExecution?: {
    handles: (tab: Tab) => boolean;
    editorVm?: (tab: Tab, debug?: boolean) => import("../api").ProgramaVmContext | undefined;
    run: (tab: Tab, asRust: boolean, debug: boolean) => Promise<void>;
  };
  /** Telas desktop (ADR 0018): o `.design` ou o code-behind dele rodam numa janela própria. */
  screenExecution?: { handles: (tab: Tab) => boolean; run: (tab: Tab) => Promise<void> };
  /** Uma cena de jogo executa pela VM do programa, usando o buffer atual. */
  sceneExecution?: { handles: (tab: Tab) => boolean };
}

/** Routes IDE run commands to the controller for the active source language. */
export function createRunDispatcher(dependencies: RunDispatcherDependencies) {
  async function runProgram(pauseOnStart = false, asRust = false) {
    if (dependencies.isBusy()) return;
    const tab = dependencies.activeTab();
    if (!tab) return;
    if (dependencies.programaExecution?.handles(tab)) {
      if (!asRust && dependencies.programaExecution.editorVm?.(tab, pauseOnStart)) {
        await dependencies.ferroRustExecution.run(
          tab,
          dependencies.currentDocument(),
          dependencies.breakpointLines(dependencies.editorState()),
          pauseOnStart,
          false,
          dependencies.conditionalBreakpoints?.(dependencies.editorState()) ?? [],
        );
        return;
      }
      await dependencies.programaExecution.run(tab, asRust, pauseOnStart);
      return;
    }
    // Uma tela roda numa janela própria, a partir do .design ou do código dela.
    if (dependencies.screenExecution?.handles(tab)) {
      await dependencies.screenExecution.run(tab);
      return;
    }
    if (!asRust && !pauseOnStart && dependencies.sceneExecution?.handles(tab)) {
      await runSceneGame(tab, false);
      return;
    }
    // Outra marcação (.projeto, .design fora de um workspace) não executa.
    if (tab.language === "markup") return;
    if (tab.language === "rust") {
      dependencies.setStatus("Arquivos .rs não são suportados. Abra um arquivo .fer ou uma lição .licao.", "error");
      return;
    }
    const document = dependencies.currentDocument();
    const breakpoints = dependencies.breakpointLines(dependencies.editorState());
    await dependencies.ferroRustExecution.run(
      tab,
      document,
      breakpoints,
      pauseOnStart,
      asRust,
      dependencies.conditionalBreakpoints?.(dependencies.editorState()) ?? [],
    );
  }

  async function runSceneGame(tab: Tab, restart: boolean) {
    if (dependencies.activeTab() !== tab || !dependencies.sceneExecution?.handles(tab)) return;
    if (!restart && dependencies.isBusy()) return;
    await dependencies.ferroRustExecution.run(tab, dependencies.currentDocument(), [], false, false);
  }

  return {
    runProgram,
    runSceneGame,
    runOrContinue: () => (dependencies.isPaused() ? dependencies.debugContinue() : runProgram()),
    stepDebugOrStart: () => (dependencies.isPaused() ? dependencies.debugStepOver() : runProgram(true)),
    stopProgram: () => dependencies.stop(),
  };
}
