// Comandos e eventos IPC de execução, depuração, exportação e empacotamento.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  CargoProjectRunResult,
  CargoProjectTestResult,
  CargoScaffoldExportResult,
  DebugInfo,
  ExecutableTarget,
  FerroRustRunResult,
  GameExport,
  ProgramaVmContext,
  ProgramLocation,
  RunEvents,
  RunOutcome,
} from "./types.ts";

export const rustToolchainAvailable = () => invoke<boolean>("rust_toolchain_available");
export const cargoToolchainAvailable = () => invoke<boolean>("cargo_toolchain_available");
export const registerFerroRustRun = () => invoke<number>("register_ferro_rs_run");
export const runFerroRust = (id: number, source: string, workspaceId?: string, relativeSource?: string) =>
  invoke<FerroRustRunResult>("run_ferro_rs", { id, source, workspaceId, relativeSource });

export const registerRustSourceRun = () => invoke<number>("register_rust_source_run");
export const testCargoProject = (id: number, workspaceId: string, relativeSource: string, confirmed: boolean) =>
  invoke<CargoProjectTestResult>("cargo_test_project", { id, workspaceId, relativeSource, confirmed });

export interface ConditionalBreakpointConfig {
  line: number;
  condition: string;
}

export function debugSourceRevision(source: string): number {
  let hash = 0x811c9dc5;
  for (const byte of new TextEncoder().encode(source)) {
    hash = Math.imul(hash ^ byte, 0x01000193) >>> 0;
  }
  return hash;
}

/** Executa Ferro na VM educacional; não depende de `rustc`. */
export const startFerroRustVm = (
  source: string,
  breakpoints: number[] = [],
  pauseOnStart = false,
  path: string | null = null,
  programa?: ProgramaVmContext,
  conditionalBreakpoints: ConditionalBreakpointConfig[] = [],
) =>
  invoke<number>("debug_ferro_rs", {
    source,
    breakpoints,
    pauseOnStart,
    path,
    programa,
    conditionalBreakpoints,
    sourceRevision: debugSourceRevision(source),
  });

export const sendInput = (id: number, line: string) => invoke<void>("send_input", { id, line });

export const stop = (id: number) => invoke<boolean>("stop", { id });

export const debugPause = (id: number) => invoke<void>("debug_pause", { id });
export const debugContinue = (id: number) => invoke<void>("debug_continue", { id });
export const debugStepOver = (id: number) => invoke<void>("debug_step_over", { id });
export const debugStepInto = (id: number) => invoke<void>("debug_step_into", { id });
export const debugStepOut = (id: number) => invoke<void>("debug_step_out", { id });
export const debugSetBreakpoints = (
  id: number,
  source: string,
  lines: number[],
  conditionalBreakpoints: ConditionalBreakpointConfig[] = [],
) =>
  invoke<void>("debug_set_breakpoints", {
    id,
    source,
    lines,
    conditionalBreakpoints,
    sourceRevision: debugSourceRevision(source),
  });

export const startProgramaRun = (workspaceId: string, programaPath: string) =>
  invoke<string>("programa_run_start", { workspaceId, programaPath });
export const runProgramaCargo = (id: number, workspaceId: string, programaPath: string, confirmed: boolean) =>
  invoke<CargoProjectRunResult>("programa_run_cargo", { id, workspaceId, programaPath, confirmed });
export const exportProgramaCargo = (workspaceId: string, programaPath: string) =>
  invoke<{ files: [string, string][] } | null>("programa_export_cargo", { workspaceId, programaPath });

/** Exporta uma tela como projeto Cargo com Slint; `null` se a pasta não foi escolhida. */
export const exportScreenCargo = (designSource: string, codeSource: string, workspaceId: string, designPath: string) =>
  invoke<{ packageName: string; projectDir: string } | null>("screen_export_cargo", {
    designSource,
    codeSource,
    workspaceId,
    designPath,
  });

export const exportCargoProject = (packageName: string, rustCode: string) =>
  invoke<CargoScaffoldExportResult | null>("export_cargo_project", { packageName, rustCode });

export const exportGameCargo = (
  path: string | null,
  source: string,
  packageName: string,
  workspaceId?: string,
  programaPath?: string,
) => invoke<GameExport>("export_game_cargo", { path, source, packageName, workspaceId, programaPath });

/** Exporta o jogo inicial de um programa como site WebAssembly estático. */
export const exportGameWeb = (workspaceId: string, programaPath: string) =>
  invoke<GameExport>("export_game_web", { workspaceId, programaPath });

export async function listenRun(handlers: RunEvents): Promise<UnlistenFn> {
  const unlisten = await Promise.all([
    listen<{ id: number; text: string }>("run:output", (e) => handlers.output(e.payload.id, e.payload.text)),
    listen<{ id: number }>("run:clear", (e) => handlers.clear(e.payload.id)),
    listen<{ id: number; expected: string }>("run:input", (e) => handlers.input(e.payload.id, e.payload.expected)),
    listen<{ id: number; info: DebugInfo }>("run:paused", (e) => handlers.paused(e.payload.id, e.payload.info)),
    listen<{ id: number; outcome: RunOutcome }>("run:finished", (e) =>
      handlers.finished(e.payload.id, e.payload.outcome),
    ),
  ]);
  return () => {
    for (const u of unlisten) u();
  };
}

export const executableTargets = () => invoke<ExecutableTarget[]>("executable_targets");
export const buildExecutable = (source: string, name: string, location: ProgramLocation) =>
  invoke<{ path: string; folder: string; target: string } | null>("build_executable", { source, name, location });
export const releaseProgram = (
  source: string,
  name: string,
  version: string,
  targets: string[],
  location: ProgramLocation,
) =>
  invoke<{ folder: string; archives: string[] } | null>("release_program", {
    source,
    name,
    version,
    targets,
    location,
  });
export const executableProjectInfo = (workspaceId: string) =>
  invoke<{ name: string; version: string } | null>("executable_project_info", { workspaceId });
/** Um instalador por sistema (Linux .deb/.tar.gz, macOS .app), com conferência de requisitos. */
export const createInstallers = (
  source: string,
  name: string,
  version: string,
  targets: string[],
  location: ProgramLocation,
) =>
  invoke<{ folder: string; files: string[]; skipped: string[] } | null>("create_installers", {
    source,
    name,
    version,
    targets,
    location,
  });
