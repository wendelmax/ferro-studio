import type { EditorView } from "@codemirror/view";
import { setDiagnostics as applyDiagnostics } from "@codemirror/lint";
import * as api from "../api";
import { sourceDiagnostic } from "../language/source-map-ui";
import { toCodeMirror, setDebugLine, setRuntimeError } from "../editor/decorations";
import { replayRunEvents } from "./run-event-router";
import { createFerroRustExecutionController } from "./ferro-execution";
import { createRunDispatcher } from "./dispatcher";
import type { ExecutionState } from "./execution-state";
import { isExecutionBusy } from "./execution-state";
import type { Tab } from "../state/tab";
import type { createExecutionPresentationShell } from "./execution-presentation";
import { breakpointLines } from "../editor/decorations";
import { $ } from "../dom";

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
    setStatus: dependencies.setStatus,
    ferroRustExecution: runFerroRustExecution,
    isPaused: () => runState.paused !== null,
    debugContinue: () => runPresentation.debugCommand(api.debugContinue),
    debugStepOver: () => runPresentation.debugCommand(api.debugStepOver),
    stop: () => runPresentation.debuggerCommands.stopProgram(),
    screenExecution: dependencies.screenExecution,
    programaExecution: dependencies.programaExecution,
  });

  return runDispatcher;
}
