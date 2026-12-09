import type { EditorView } from "@codemirror/view";
import type * as api from "../api/index.ts";
import { $ } from "../dom.ts";
import { clearTemporaryBreakpointLine, consumeTemporaryBreakpoint } from "../editor/decorations.ts";
import type { Tab } from "../state/tab.ts";
import { createExecutionControllerShell } from "./execution-controller-shell.ts";
import { createExecutionPresentationShell } from "./execution-presentation.ts";
import { createExecutionState } from "./execution-state.ts";
import { mountRunEventsShell } from "./run-events-shell.ts";
import { mountRunToolbar } from "./toolbar.ts";

export interface RunShellDependencies {
  activeTab: () => Tab | undefined;
  tabs: () => Tab[];
  activeTabId: () => number;
  view: EditorView;
  rustSourceMap?: () => api.SourceMapInfo[];
  activate: (id: number) => void;
  goTo: (offset: number) => void;
  rustcAvailable: () => boolean | null;
  cargoAvailable: () => boolean | null;
  isDirty: (tab: Tab) => boolean;
  save: () => Promise<boolean>;
  syncLanguageControls: (tab: Tab) => void;
  showPanel: (panel: "console" | "tests" | "messages" | "debug") => void;
  showUtilities: (visible: boolean) => void;
  setStatus: (message: string, kind?: "error" | "ok") => void;
  consoleBox: HTMLElement;
  inputForm: HTMLFormElement;
  inputField: HTMLInputElement;
  clearConsole: () => void;
  appendConsole: (text: string, kind?: string) => void;
  /** Execução das telas desktop numa janela própria (ADR 0018). */
  screenExecution?: import("./dispatcher").RunDispatcherDependencies["screenExecution"];
  programaExecution?: import("./dispatcher").RunDispatcherDependencies["programaExecution"];
  sceneExecution?: import("./dispatcher").RunDispatcherDependencies["sceneExecution"];
  appendProcessOutput: (result: api.FerroRustRunResult | api.CargoProjectRunResult | api.RustSourceRunResult) => void;
  consoleText: () => string;
  copyText: (text: string) => Promise<void>;
  sendInput: (runId: number, value: string) => Promise<void>;
  pause: (runId: number) => unknown;
  debugContinue: typeof api.debugContinue;
  debugStepOver: typeof api.debugStepOver;
  debugStepInto: typeof api.debugStepInto;
  debugStepOut: typeof api.debugStepOut;
  renderMessages: () => void;
  renderExerciseTests: () => void;
  renderDebugGuidance: (sessionActive: boolean) => void;
}

/** Compõe estado, eventos, controles e comandos do subsistema de execução. */
export function createRunShell(dependencies: RunShellDependencies) {
  const runState = createExecutionState();
  const presentation = createExecutionPresentationShell({
    activeTab: dependencies.activeTab,
    tabs: dependencies.tabs,
    activeTabId: dependencies.activeTabId,
    runState,
    rustcAvailable: dependencies.rustcAvailable,
    cargoAvailable: dependencies.cargoAvailable,
    view: dependencies.view,
    rustSourceMap: dependencies.rustSourceMap,
    screenExecution: {
      handles: (tab) =>
        Boolean(
          dependencies.programaExecution?.handles(tab)
            ? !dependencies.programaExecution.editorVm?.(tab)
            : dependencies.screenExecution?.handles(tab),
        ),
    },
    activate: dependencies.activate,
    goTo: dependencies.goTo,
    setStatus: dependencies.setStatus,
    showUtilities: dependencies.showUtilities,
    showDebugPanel: () => dependencies.showPanel("debug"),
    renderDebugGuidance: dependencies.renderDebugGuidance,
  });
  let runListeners!: ReturnType<typeof api.listenRun>;
  const controllers = createExecutionControllerShell({
    runState,
    runPresentation: presentation,
    view: dependencies.view,
    tabs: dependencies.tabs,
    activeTab: dependencies.activeTab,
    rustcAvailable: dependencies.rustcAvailable,
    cargoAvailable: dependencies.cargoAvailable,
    isDirty: dependencies.isDirty,
    save: dependencies.save,
    runListeners: () => runListeners,
    syncLanguageControls: dependencies.syncLanguageControls,
    showPanel: dependencies.showPanel,
    setStatus: dependencies.setStatus,
    clearConsole: dependencies.clearConsole,
    appendConsole: dependencies.appendConsole,
    appendProcessOutput: dependencies.appendProcessOutput,
    screenExecution: dependencies.screenExecution,
    programaExecution: dependencies.programaExecution,
    sceneExecution: dependencies.sceneExecution,
    renderMessages: dependencies.renderMessages,
    renderExerciseTests: dependencies.renderExerciseTests,
  });
  runListeners = mountRunEventsShell({
    state: runState,
    activeTabId: dependencies.activeTabId,
    setPausedInfo: (info) => {
      const runId = runState.runId;
      const runTabId = runState.runTabId;
      const runTab = runTabId === null ? undefined : dependencies.tabs().find(({ id }) => id === runTabId);
      if (runId !== null && runTab) {
        const isRunTabActive = dependencies.activeTabId() === runTabId;
        const state = isRunTabActive ? dependencies.view.state : runTab.state;
        const consumed = info?.breakpointHit ? consumeTemporaryBreakpoint(state, info.position.line) : null;
        if (consumed) {
          if (isRunTabActive) {
            dependencies.view.dispatch({ effects: clearTemporaryBreakpointLine.of(info.position.line) });
            runTab.state = dependencies.view.state;
          } else {
            runTab.state = consumed;
          }
          void presentation.syncBreakpointsForRun(isRunTabActive ? dependencies.view.state : runTab.state);
        }
      }
      presentation.setPaused(info);
    },
    setRunning: presentation.setRunning,
    view: dependencies.view,
    consoleBox: dependencies.consoleBox,
    inputForm: dependencies.inputForm,
    inputField: dependencies.inputField,
    appendConsole: dependencies.appendConsole,
    clearConsole: dependencies.clearConsole,
    setStatus: dependencies.setStatus,
    goTo: dependencies.goTo,
    activeTab: dependencies.activeTab,
  });

  mountRunToolbar({
    button: (id) => $<HTMLButtonElement>(id),
    form: dependencies.inputForm,
    input: dependencies.inputField,
    runId: () => runState.runId,
    activeLanguage: () => dependencies.activeTab()?.language ?? null,
    runOrContinue: controllers.runOrContinue,
    stepDebugOrStart: controllers.stepDebugOrStart,
    stop: controllers.stopProgram,
    pause: dependencies.pause,
    continueDebug: () => presentation.debugCommand(dependencies.debugContinue),
    stepOver: () => presentation.debugCommand(dependencies.debugStepOver),
    stepInto: () => presentation.debugCommand(dependencies.debugStepInto),
    stepOut: () => presentation.debugCommand(dependencies.debugStepOut),
    clearConsole: dependencies.clearConsole,
    consoleText: dependencies.consoleText,
    copyText: dependencies.copyText,
    setStatus: dependencies.setStatus,
    showPanel: dependencies.showPanel,
    appendConsole: dependencies.appendConsole,
    sendInput: dependencies.sendInput,
  });

  void runListeners.catch((error) => dependencies.setStatus(String(error), "error"));
  return {
    runState,
    syncBreakpoints: presentation.syncBreakpoints,
    debugCommand: presentation.debugCommand,
    ...controllers,
  };
}
