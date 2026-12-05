import * as api from "../api/index.ts";
import { $ } from "../dom.ts";
import type { ToolchainStatusDependencies } from "./toolchain-status.ts";
import { createToolchainStatusController } from "./toolchain-status.ts";

export interface ToolchainStatusShellDependencies
  extends Pick<
    ToolchainStatusDependencies,
    "activeTab" | "syncLanguageControls" | "restoreLearningMode" | "forceRustLint"
  > {
  state: Pick<
    ToolchainStatusDependencies,
    "setRustcAvailable" | "setCargoAvailable" | "setRustfmtAvailable"
  >;
}

/** Liga as verificações de toolchain aos adaptadores de API e interface. */
export function mountToolchainStatusShell(dependencies: ToolchainStatusShellDependencies): void {
  const controller = createToolchainStatusController({
    checkRust: api.rustToolchainAvailable,
    checkCargo: api.cargoToolchainAvailable,
    checkRustfmt: api.rustfmtAvailable,
    setRustcAvailable: dependencies.state.setRustcAvailable,
    setCargoAvailable: dependencies.state.setCargoAvailable,
    setRustfmtAvailable: dependencies.state.setRustfmtAvailable,
    // A toolchain só decide se arquivos .rs rodam; o texto fica nas Configurações.
    setRustHelpText: (text) => {
      $("settings-rust-status").textContent = text;
    },
    restoreLearningMode: dependencies.restoreLearningMode,
    activeTab: dependencies.activeTab,
    syncLanguageControls: dependencies.syncLanguageControls,
    forceRustLint: dependencies.forceRustLint,
  });
  void controller.initialize();
}
