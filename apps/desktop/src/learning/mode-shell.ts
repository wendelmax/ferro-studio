import type { LearningMode } from "../learning-mode";
import { learningModeFor } from "../learning-mode";
import { createLearningModeController } from "./mode-controller";

export interface LearningModeShellDependencies {
  rustcAvailable: () => boolean | null;
  activeTab: () => { language: string; workspacePreferenceKey?: string } | undefined;
  setMode: (mode: LearningMode) => void;
  panelVisible: () => boolean;
  renderPanel: () => void;
  setPreviewHidden: (hidden: boolean) => void;
  renderMappingGutter: () => void;
  setBridgePressed: (pressed: boolean) => void;
  schedulePreview: () => void;
  cancelPreview: () => void;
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
    setPreviewHidden: dependencies.setPreviewHidden,
    renderMappingGutter: dependencies.renderMappingGutter,
    setBridgePressed: dependencies.setBridgePressed,
    schedulePreview: dependencies.schedulePreview,
    cancelPreview: dependencies.cancelPreview,
  });

  const refresh = (language = dependencies.activeTab()?.language): LearningMode =>
    apply(learningModeFor(language), false);

  dependencies.setPreviewHidden(true);
  refresh();

  return { refresh };
}
