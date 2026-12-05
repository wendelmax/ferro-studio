import type { Tab } from "../state/tab.ts";

export interface ToolchainStatusDependencies {
  checkRust: () => Promise<boolean>;
  checkCargo: () => Promise<boolean>;
  checkRustfmt: () => Promise<boolean>;
  setRustcAvailable: (available: boolean) => void;
  setCargoAvailable: (available: boolean) => void;
  setRustfmtAvailable: (available: boolean) => void;
  setRustHelpText: (text: string) => void;
  restoreLearningMode: () => void;
  activeTab: () => Tab | undefined;
  syncLanguageControls: (tab: Tab) => void;
  forceRustLint: () => void;
}

/** Runs independent toolchain checks and updates capability-dependent shell state. */
export function createToolchainStatusController(dependencies: ToolchainStatusDependencies) {
  async function checkRust() {
    try {
      const available = await dependencies.checkRust();
      dependencies.setRustcAvailable(available);
      dependencies.setRustHelpText(
        available
          ? "Toolchain Rust (rustc) instalada (opcional): programas Ferro executam normalmente na VM nativa."
          : "Toolchain Rust (rustc) não encontrada: opcional — programas Ferro executam normalmente na VM nativa.",
      );
    } catch {
      dependencies.setRustcAvailable(false);
      dependencies.setRustHelpText(
        "Não foi possível verificar a toolchain Rust (rustc). Ela é opcional: programas Ferro executam normalmente na VM nativa.",
      );
    }
    dependencies.restoreLearningMode();
    const tab = dependencies.activeTab();
    if (!tab) return;
    dependencies.syncLanguageControls(tab);
    if (tab.language === "rust") dependencies.forceRustLint();
  }

  async function checkCargo() {
    let available = false;
    try {
      available = await dependencies.checkCargo();
    } catch {
      // A IDE continua disponível quando Cargo não pode ser detectado.
    }
    dependencies.setCargoAvailable(available);
    const tab = dependencies.activeTab();
    if (tab) dependencies.syncLanguageControls(tab);
  }

  async function checkRustfmt() {
    let available = false;
    try {
      available = await dependencies.checkRustfmt();
    } catch {
      // A IDE continua disponível quando rustfmt não pode ser detectado.
    }
    dependencies.setRustfmtAvailable(available);
    const tab = dependencies.activeTab();
    if (tab) dependencies.syncLanguageControls(tab);
  }

  async function initialize() {
    await Promise.all([checkRust(), checkCargo(), checkRustfmt()]);
  }

  return { initialize };
}
