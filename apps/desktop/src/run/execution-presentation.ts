import type { EditorView } from "@codemirror/view";
import * as api from "../api/index.ts";
import { $ } from "../dom.ts";
import {
  breakpointLines,
  clearTemporaryBreakpoints,
  conditionalBreakpointConfigs,
  inlineDebugValues,
  setDebugLine,
  setInlineDebugValues,
} from "../editor/decorations.ts";
import type { Tab } from "../state/tab.ts";
import { createRunControls } from "./controls.ts";
import { formatInlineDebugValues } from "./debug-inline-values.ts";
import { clearDebugInfo, renderDebugInfo } from "./debug-view.ts";
import { createDebuggerShell } from "./debugger-shell.ts";
import type { ExecutionState } from "./execution-state.ts";
import { canDebugSource, canRunSource } from "./runtime-capabilities.ts";

export interface ExecutionPresentationDependencies {
  activeTab: () => Tab | undefined;
  tabs: () => Tab[];
  activeTabId: () => number;
  runState: ExecutionState;
  rustcAvailable: () => boolean | null;
  cargoAvailable?: () => boolean | null;
  view: Pick<EditorView, "dispatch" | "state">;
  rustSourceMap?: () => api.SourceMapInfo[];
  activate: (id: number) => void;
  goTo: (offset: number) => void;
  setStatus: (message: string, kind?: "error" | "ok") => void;
  showUtilities: (visible: boolean) => void;
  showDebugPanel: () => void;
  renderDebugGuidance: (sessionActive: boolean) => void;
  screenExecution?: { handles: (tab: Tab) => boolean };
}

/** Liga os controles visuais da execução aos comandos e à apresentação do depurador. */
export function createExecutionPresentationShell(dependencies: ExecutionPresentationDependencies) {
  const { runState } = dependencies;
  const inputForm = $<HTMLFormElement>("console-form");
  const runControls = createRunControls({
    activeLanguage: () => dependencies.activeTab()?.language,
    canRun: (language, rustcAvailable) => {
      if (!canRunSource(language, rustcAvailable)) return false;
      const tab = dependencies.activeTab();
      if (language === "rust" && tab) {
        const cargoDetectionPending = Boolean(tab.workspaceId && tab.workspacePath) && tab.cargoProject === undefined;
        if (cargoDetectionPending) return false;
        if (tab.cargoProject === true && dependencies.cargoAvailable?.() === false) return false;
      }
      return true;
    },
    canDebug: canDebugSource,
    isScreen: () => {
      const tab = dependencies.activeTab();
      return Boolean(tab && dependencies.screenExecution?.handles(tab));
    },
    canPause: () => !runState.ferroRunPending,
    rustcAvailable: dependencies.rustcAvailable,
    runId: () => runState.runId,
    paused: () => runState.paused,
    setButtonDisabled: (id, disabled) => {
      $<HTMLButtonElement>(id).disabled = disabled;
    },
    setInputHidden: (hidden) => {
      inputForm.hidden = hidden;
    },
    setDebugVarsHidden: (hidden) => {
      $("debug-vars").hidden = hidden;
    },
    setInspectorEmptyHidden: (hidden) => {
      $("inspector-empty").hidden = hidden;
    },
    setInspectorText: (text) => {
      $("inspector-empty").textContent = text;
    },
  });
  const setRunning = (running: boolean) => {
    runControls.setRunning(running);
    dependencies.renderDebugGuidance(running);
  };
  const runTab = () => dependencies.tabs().find(({ id }) => id === runState.runTabId);
  const debuggerShell = createDebuggerShell({
    runId: () => runState.runId,
    runTabId: () => runState.runTabId,
    activeTabId: dependencies.activeTabId,
    breakpointLines,
    conditionalBreakpoints: conditionalBreakpointConfigs,
    setBreakpoints: api.debugSetBreakpoints,
    setDebugLine: (line) => dependencies.view.dispatch({ effects: setDebugLine.of(line) }),
    setInlineDebugValues: (info) => {
      const tab = runTab();
      if (!tab?.state.field(inlineDebugValues, false)) return;
      const text = info ? formatInlineDebugValues(info.variables) : "";
      const effects = [setInlineDebugValues.of(info && text ? { line: info.position.line, text } : null)];
      if (!info && runState.runId === null) effects.push(clearTemporaryBreakpoints.of(null));
      if (dependencies.activeTabId() === tab.id) {
        dependencies.view.dispatch({ effects });
      } else {
        tab.state = tab.state.update({ effects }).state;
      }
    },
    paused: () => runState.paused,
    setPaused: (info) => {
      runState.paused = info;
    },
    setRunning,
    runLanguage: () => runTab()?.language ?? dependencies.activeTab()?.language,
    setStatus: dependencies.setStatus,
    stop: api.stop,
    runTab,
    renderDebugInfo,
    clearDebugInfo,
    rustSourceMap: dependencies.rustSourceMap,
    activate: dependencies.activate,
    goTo: dependencies.goTo,
    showUtilities: dependencies.showUtilities,
    showDebugPanel: dependencies.showDebugPanel,
  });

  return { setRunning, ...debuggerShell };
}
