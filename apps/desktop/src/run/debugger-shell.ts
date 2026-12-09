import type { DebugFrame, DebugInfo, SourceMapInfo } from "../api/index.ts";
import type { Tab } from "../state/tab.ts";
import { createDebuggerCommands, type DebuggerCommandDependencies } from "./debugger-commands.ts";
import { createPausePresentation } from "./pause-presentation.ts";

export interface DebuggerShellDependencies extends DebuggerCommandDependencies {
  runTab: () => Tab | undefined;
  setInlineDebugValues: (info: DebugInfo | null) => void;
  renderDebugInfo: (info: DebugInfo, onSelectFrame: (frame: DebugFrame) => void, links: SourceMapInfo[]) => void;
  clearDebugInfo: () => void;
  rustSourceMap?: () => SourceMapInfo[];
  activate: (id: number) => void;
  goTo: (offset: number) => void;
  showUtilities: (visible: boolean) => void;
  showDebugPanel: () => void;
}

/** Compõe os comandos do depurador com a apresentação de uma pausa. */
export function createDebuggerShell(dependencies: DebuggerShellDependencies) {
  const debuggerCommands = createDebuggerCommands(dependencies);
  const pausePresentation = createPausePresentation({
    setPausedState: dependencies.setPaused,
    activeTabId: dependencies.activeTabId,
    runTabId: dependencies.runTabId,
    runId: dependencies.runId,
    runTab: dependencies.runTab,
    setDebugLine: dependencies.setDebugLine,
    setInlineDebugValues: dependencies.setInlineDebugValues,
    setRunning: dependencies.setRunning,
    renderDebugInfo: dependencies.renderDebugInfo,
    clearDebugInfo: dependencies.clearDebugInfo,
    rustSourceMap: dependencies.rustSourceMap,
    activate: dependencies.activate,
    goTo: dependencies.goTo,
    showUtilities: dependencies.showUtilities,
    showDebugPanel: dependencies.showDebugPanel,
    setStatus: (message) => dependencies.setStatus(message),
  });

  return {
    debuggerCommands,
    pausePresentation,
    syncBreakpoints: debuggerCommands.syncBreakpoints,
    syncBreakpointsForRun: debuggerCommands.syncBreakpointsForRun,
    setPaused: pausePresentation.setPaused,
    debugCommand: debuggerCommands.debugCommand,
  };
}
