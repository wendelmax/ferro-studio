export type ToolchainAvailability = boolean | null;

export interface ToolchainSnapshot {
  rustc: ToolchainAvailability;
  cargo: ToolchainAvailability;
}

/** Mantém o resultado independente da detecção de cada ferramenta Rust. */
export function createToolchainState() {
  let rustc: ToolchainAvailability = null;
  let cargo: ToolchainAvailability = null;

  function snapshot(): ToolchainSnapshot {
    return { rustc, cargo };
  }

  return {
    snapshot,
    rustcAvailable: () => rustc,
    cargoAvailable: () => cargo,
    setRustcAvailable: (available: ToolchainAvailability) => {
      rustc = available;
    },
    setCargoAvailable: (available: ToolchainAvailability) => {
      cargo = available;
    },
  };
}
