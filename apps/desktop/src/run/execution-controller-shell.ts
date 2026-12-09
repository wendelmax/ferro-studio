import { setDiagnostics as applyDiagnostics } from "@codemirror/lint";
import type { EditorView } from "@codemirror/view";
import * as api from "../api/index.ts";
import { $ } from "../dom.ts";
import {
  breakpointLines,
  conditionalBreakpointConfigs,
  setDebugLine,
  setRuntimeError,
  toCodeMirror,
} from "../editor/decorations.ts";
import { sourceDiagnostic } from "../language/source-map-ui.ts";
import type { Tab } from "../state/tab.ts";
import { createRunDispatcher } from "./dispatcher.ts";
import type { createExecutionPresentationShell } from "./execution-presentation.ts";
import type { ExecutionState } from "./execution-state.ts";
import { isExecutionBusy } from "./execution-state.ts";
import { createFerroRustExecutionController } from "./ferro-execution.ts";
import { replayRunEvents } from "./run-event-router.ts";

type ExecutionPresentation = ReturnType<typeof createExecutionPresentationShell>;

export interface ExecutionControllerShellDependencies {
  runState: ExecutionState;
  runPresentation: ExecutionPresentation;
  view: EditorView;
  tabs: () => Tab[];
  activeTab: () => Tab | undefined;
  rustcAvailable: () => boolean | null;
  cargoAvailable: () => boolean | null;
  isDirty: (tab: Tab) => boolean;
  save: () => Promise<boolean>;
  runListeners: () => ReturnType<typeof api.listenRun>;
  syncLanguageControls: (tab: Tab) => void;
  showPanel: (panel: "console" | "messages" | "debug" | "tests") => void;
  setStatus: (message: string, kind?: "error" | "ok") => void;
  clearConsole: () => void;
  appendConsole: (text: string) => void;
  /** Execução das telas desktop numa janela própria (ADR 0018). */
  screenExecution?: import("./dispatcher").RunDispatcherDependencies["screenExecution"];
  programaExecution?: import("./dispatcher").RunDispatcherDependencies["programaExecution"];
  sceneExecution?: import("./dispatcher").RunDispatcherDependencies["sceneExecution"];
  appendProcessOutput: (result: api.FerroRustRunResult | api.CargoProjectRunResult | api.RustSourceRunResult) => void;
  renderMessages: () => void;
  renderExerciseTests: () => void;
}

/** Compõe execução, despacho de linguagens e operações de projetos Cargo. */
export function createExecutionControllerShell(dependencies: ExecutionControllerShellDependencies) {
  const { runState, runPresentation } = dependencies;
  const currentDocument = () => dependencies.view.state.doc;
  const isCurrent = (tab: Tab, documentState: object) =>
    dependencies.activeTab() === tab && dependencies.view.state.doc === documentState;

  const runFerroRustExecution = createFerroRustExecutionController({
    rustcAvailable: dependencies.rustcAvailable,
    isCurrent,
    runId: () => runState.runId,
    setRunId: (id) => {
      runState.runId = id;
    },
    setPending: (pending) => {
      runState.ferroRunPending = pending;
    },
    setRunTabId: (id) => {
      runState.runTabId = id;
    },
    setPendingEvents: (events) => {
      runState.pendingEvents = events;
    },
    setRunning: runPresentation.setRunning,
    clearRuntimeError: () => dependencies.view.dispatch({ effects: setRuntimeError.of(null) }),
    clearDebugLine: () => dependencies.view.dispatch({ effects: setDebugLine.of(null) }),
    clearPaused: () => {
      runState.paused = null;
    },
    showConsole: () => dependencies.showPanel("console"),
    clearConsole: dependencies.clearConsole,
    hideInput: () => {
      $<HTMLFormElement>("console-form").hidden = true;
    },
    runListeners: dependencies.runListeners,
    startVm: api.startFerroRustVm,
    stopVm: api.stop,
    editorProgramaVm: dependencies.programaExecution?.editorVm,
    registerRun: api.registerFerroRustRun,
    runGeneratedRust: api.runFerroRust,
    setStatus: dependencies.setStatus,
    appendProcessOutput: dependencies.appendProcessOutput,
    appendConsole: dependencies.appendConsole,
    renderMessages: dependencies.renderMessages,
    setDiagnostics: (tab, diagnostics) => {
      tab.runtimeCompileDiagnostics = diagnostics;
      dependencies.view.dispatch(
        applyDiagnostics(
          dependencies.view.state,
          diagnostics.map((item) => toCodeMirror(item, dependencies.view.state.doc.length)),
        ),
      );
    },
    setVmDiagnostics: (tab, diagnostics) => {
      const items = diagnostics as api.DiagnosticInfo[];
      tab.diagnostics = items;
      if (dependencies.activeTab() === tab) {
        dependencies.view.dispatch(
          applyDiagnostics(
            dependencies.view.state,
            items.map((item) => toCodeMirror(item, dependencies.view.state.doc.length)),
          ),
        );
      }
    },
    showMessages: () => dependencies.showPanel("messages"),
    sourceDiagnostic,
    toCodeMirror,
    replayEvents: replayRunEvents,
  });

  const runDispatcher = createRunDispatcher({
    isBusy: () => isExecutionBusy(runState),
    activeTab: dependencies.activeTab,
    currentDocument,
    editorState: () => dependencies.view.state,
    argumentsText: () => $<HTMLInputElement>("args").value,
    breakpointLines: (state) => breakpointLines(state),
    conditionalBreakpoints: (state) => conditionalBreakpointConfigs(state),
    setStatus: dependencies.setStatus,
    ferroRustExecution: runFerroRustExecution,
    isPaused: () => runState.paused !== null,
    debugContinue: () => runPresentation.debugCommand(api.debugContinue),
    debugStepOver: () => runPresentation.debugCommand(api.debugStepOver),
    stop: () => runPresentation.debuggerCommands.stopProgram(),
    screenExecution: dependencies.screenExecution,
    sceneExecution: dependencies.sceneExecution,
    programaExecution: dependencies.programaExecution,
  });

  return runDispatcher;
}
