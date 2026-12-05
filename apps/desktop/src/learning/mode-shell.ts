import type { LearningMode } from "./learning-mode.ts";
import { learningModeFor } from "./learning-mode.ts";
import { createLearningModeController } from "./mode-controller.ts";

export interface LearningModeShellDependencies {
  rustcAvailable: () => boolean | null;
  activeTab: () => { language: string; workspacePreferenceKey?: string } | undefined;
  setMode: (mode: LearningMode) => void;
  panelVisible: () => boolean;
  renderPanel: () => void;
  setBridgePressed: (pressed: boolean) => void;
}

/** Atualiza o painel Aprender conforme o arquivo ativo. */
export function mountLearningModeShell(dependencies: LearningModeShellDependencies) {
  const apply = createLearningModeController({
    rustcAvailable: dependencies.rustcAvailable,
    activeTab: dependencies.activeTab,
    setMode: dependencies.setMode,
    setSelectorValue: () => {},
    persist: () => {},
    panelVisible: dependencies.panelVisible,
    renderPanel: dependencies.renderPanel,
    setBridgePressed: dependencies.setBridgePressed,
  });

  const refresh = (language = dependencies.activeTab()?.language): LearningMode =>
    apply(learningModeFor(language), false);

  refresh();

  return { refresh };
}
