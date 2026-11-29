import type { LearningMode } from "../learning-mode";
import { learningModeFor, saveRustPreviewOpen } from "../learning-mode";
import { $ } from "../dom";
import { createLearningModeController } from "./mode-controller";

export interface LearningModeShellDependencies {
  rustPreviewOpen: () => boolean;
  setRustPreviewOpen: (open: boolean) => void;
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
  focusEditor: () => void;
}

/**
 * A visão do painel Aprender e da prévia Rust, sem seletor de modos: ela vem
 * do arquivo aberto e do botão Rust, que abre e fecha a prévia. Devolve
 * `refresh(language?)`, chamado ao trocar de aba ou quando a toolchain responde,
 * e `setRustPreview(open)`.
 */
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
    apply(learningModeFor(dependencies.rustPreviewOpen(), language), false);

  const setRustPreview = (open: boolean) => {
    dependencies.setRustPreviewOpen(open);
    saveRustPreviewOpen(open);
    refresh();
  };

  $<HTMLButtonElement>("btn-rust").onclick = () => setRustPreview(!dependencies.rustPreviewOpen());
  $<HTMLButtonElement>("rust-close").onclick = () => {
    setRustPreview(false);
    dependencies.focusEditor();
  };
  refresh();

  return { refresh, setRustPreview };
}
