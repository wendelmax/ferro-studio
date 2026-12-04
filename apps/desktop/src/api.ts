// Comandos e eventos do backend (apps/desktop/src-tauri/src/lib.rs).

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { ProgramaInfo, WorkspaceEntry } from "./workspace-explorer";

export interface Position {
  /** Offset em unidades UTF-16, o mesmo do CodeMirror. */
  offset: number;
  line: number;
  column: number;
}

export interface DiagnosticInfo {
  severity: "error" | "warning";
  code: string;
  message: string;
  help: string | null;
  start: Position;
  end: Position;
  file?: string;
  help_topic?: string;
  /** Correção que Ctrl+. aplica (ou o botão no aviso). */
  fix?: QuickFix;
}

/** Correção rápida de um diagnóstico. */
export type QuickFix = { kind: "add-permission"; module: string };

export interface TraceFrame {
  function: string;
  line: number;
  column: number;
}

export type RunOutcome =
  | { status: "finished" }
  | { status: "stopped" }
  | { status: "runtime_limit"; reason: "time" | "output" | "string_memory" }
  | { status: "error"; message: string; start: Position; end: Position; trace: TraceFrame[] };

export interface DebugVar {
  name: string;
  ty: string;
  value: string;
  scope: "global" | "local";
}

export interface DebugFrame {
  function: string;
  position: Position;
}

export interface DebugMapping {
  hirNode: string;
  hirStart: Position;
  hirEnd: Position;
  bytecodeOffset: number;
}

export interface DebugInfo {
  position: Position;
  stack: DebugFrame[];
  variables: DebugVar[];
  /** Ausente em eventos antigos; opcional para compatibilidade. */
  mapping?: DebugMapping | null;
}

export type SymbolKind = "library" | "function" | "constant" | "variable" | "parameter" | "array" | "matrix";

export interface SymbolInfo {
  name: string;
  kind: SymbolKind;
  ty: string;
  position: Position;
  children: SymbolInfo[];
}

export interface SymbolLocation {
  start: Position;
  end: Position;
}

export interface Inspection {
  diagnostics: DiagnosticInfo[];
  symbols: SymbolInfo[];
}

export const formatFerroRust = (source: string) =>
  invoke<{ from: number; to: number; insert: string }[] | null>("format_ferro_rs", { source });
/** Formata o code-behind de uma tela com os tipos do `.design` dela. */
export const formatCodeBehind = (source: string, designSource: string) =>
  invoke<{ from: number; to: number; insert: string }[] | null>("format_code_behind", { source, designSource });

export interface Exercise {
  id: number;
  statement: string;
  cases: number;
}

export interface ExerciseCheckResult {
  total: number;
  passed: number;
  failures: string[];
  hints: string[];
}

export const renameTargetFerroRust = (source: string, offset: number) =>
  invoke<{ name: string; occurrences: number }>("rename_target_ferro_rs", { source, offset });

export const renameSymbolFerroRust = (source: string, offset: number, name: string) =>
  invoke<{ from: number; to: number; insert: string }[]>("rename_symbol_ferro_rs", { source, offset, name });

export const resolveSymbolFerroRust = (source: string, offset: number) =>
  invoke<SymbolLocation>("resolve_symbol_ferro_rs", { source, offset });

export const openProjectPage = (page: "bug_report" | "releases" | "contribute") =>
  invoke<void>("open_project_page", { page });

type UpdateInfo =
  | { status: "available"; current: string; latest: string; notes: string }
  | { status: "current"; current: string; latest: string }
  | { status: "unpublished"; current: string };

export const projectAlerts = () =>
  invoke<{ title: string; message: string }[]>("project_alerts");

export const checkUpdates = () => invoke<UpdateInfo>("check_updates");

export interface SourceMapInfo {
  generatedStart: Position;
  generatedEnd: Position;
  sourceStart: Position | null;
  sourceEnd: Position | null;
  quality: "exact" | "approximate" | "generated_only";
}

export interface RustExport {
  code: string | null;
  diagnostic: DiagnosticInfo | null;
  sourceMap: SourceMapInfo[];
}

export const inspectFerroRust = (source: string) => invoke<Inspection>("inspect_ferro_rs", { source });
/** Elemento de um `.design` como o designer visual o recebe (ADR 0018). */
export type DesignNode = {
  tag: string;
  /** Posições entre os elementos filhos, a partir da `<Janela>`. */
  path: number[];
  attributes: { name: string; value: string }[];
  text: string | null;
  /** Início e fim da tag no texto, em UTF-16. */
  from: number;
  to: number;
  children: DesignNode[];
};

export type DesignEdit =
  | { kind: "setAttribute"; path: number[]; name: string; value: string }
  | { kind: "removeAttribute"; path: number[]; name: string }
  | { kind: "insert"; parent: number[]; index: number; tag: string; attributes?: [string, string][] }
  | { kind: "remove"; path: number[] }
  | { kind: "move"; path: number[]; parent: number[]; index: number };

export type DesignAttributeInfo = {
  name: string;
  description: string;
  type: "integer" | "text" | "bool" | "event" | "type" | "name" | "choice" | "anchors" | "thickness" | "tracks" | "path" | "names";
  min: number | null;
  max: number | null;
  choices: string[];
  required: boolean;
  binding: "none" | "oneWay" | "twoWay";
  placement: "any" | "free" | "grid" | "dock" | "layout";
};

export type DesignElementInfo = {
  name: string;
  label: string;
  description: string;
  category: "control" | "container" | "component" | "menuItem";
  layout: "none" | "free" | "stack" | "grid" | "dock" | "items" | "tabs" | "menu";
  defaultEvent: string | null;
  defaultWidth: number;
  defaultHeight: number;
  attributes: DesignAttributeInfo[];
};

export type DesignSchema = { window: DesignElementInfo; elements: DesignElementInfo[] };

export const designTree = (source: string) => invoke<DesignNode | null>("design_tree", { source });
/** Novo texto do `.design`; rejeita com a mensagem quando a edição não vale. */
export const editDesign = (source: string, edits: DesignEdit[]) => invoke<string>("edit_design", { source, edits });
export const editScene = (source: string, edits: DesignEdit[]) => invoke<string>("edit_scene", { source, edits });
export const designSchema = () => invoke<DesignSchema>("design_schema");
/** Campo do registro de `Dados` de uma tela, para os dados de exemplo. */
export type DataField = { name: string; type: string; editable: boolean };
export const screenDataFields = (designSource: string, codeSource: string) =>
  invoke<DataField[]>("screen_data_fields", { designSource, codeSource });
/** Executa uma tela numa janela própria; devolve o rótulo da janela. */
/** Num workspace, `workspaceId` e `designPath` deixam valer as permissões do `.projeto`. */
export const startScreenRun = (designSource: string, codeSource: string, workspaceId: string | null = null, designPath: string | null = null) =>
  invoke<string>("screen_run_start", { designSource, codeSource, workspaceId, designPath });
/** Saída de `escreva` e erros das telas em execução, para o console. */
export const listenScreenOutput = (handler: (output: { label: string; text: string; error: boolean }) => void) =>
  listen<{ label: string; text: string; error: boolean }>("screen-run:output", (event) => handler(event.payload));
/** Diagnósticos e estrutura de um `.design` ou `.projeto`; o tipo vem da extensão de `path`. */
/**
 * Com `checkCode`, um `.design` também confere as ligações de eventos com o
 * code-behind (`codeSource`; `null` quando a tela ainda não tem código).
 */
export const inspectMarkup = (source: string, path: string, checkCode = false, codeSource: string | null = null) =>
  invoke<Inspection>("inspect_markup", { source, path, checkCode, codeSource });
/** Code-behind de uma tela, analisado com os tipos do `.design` dela (ADR 0018). */
/** Com o `.projeto` da pasta, o uso de um serviço sem permissão vira aviso. */
export const inspectCodeBehind = (source: string, designSource: string, manifestSource: string | null = null) =>
  invoke<Inspection>("inspect_code_behind", { source, designSource, manifestSource });
/** Formata um `.design` ou `.projeto`; `null` quando há erro de sintaxe. */
export const formatMarkup = (source: string) =>
  invoke<{ from: number; to: number; insert: string }[] | null>("format_markup", { source });
export const exportFerroRust = (source: string) => invoke<RustExport>("export_ferro_rs", { source });
/** Prévia Rust do código de uma tela, com os tipos da janela do `.design`. */
export const exportCodeBehind = (source: string, designSource: string) =>
  invoke<RustExport>("export_code_behind", { source, designSource });
export interface FerroRustCompileDiagnostic {
  severity: string;
  code: string | null;
  message: string;
  rendered: string | null;
  generatedStart: Position | null;
  generatedEnd: Position | null;
  sourceStart: Position | null;
  sourceEnd: Position | null;
  quality: SourceMapInfo["quality"];
}

export type FerroRustRunResult =
  | {
      status: "executed";
      stdout: string;
      stderr: string;
      exitCode: number | null;
    }
  | {
      status: "compile_error";
      diagnostics: FerroRustCompileDiagnostic[];
      stderr: string;
    }
  | { status: "compile_limit"; stderr: string; reason: "time" | "output" }
  | {
      status: "runtime_limit";
      stdout: string;
      stderr: string;
      reason: "time" | "output" | "string_memory";
    }
  | { status: "cancelled"; phase: "compilation" | "runtime"; stdout: string; stderr: string };
export const rustToolchainAvailable = () => invoke<boolean>("rust_toolchain_available");
export const cargoToolchainAvailable = () => invoke<boolean>("cargo_toolchain_available");
export interface CargoProjectRunResult {
  status: "executed" | "build_error" | "build_limit" | "run_error" | "runtime_limit" | "cancelled";
  stdout: string;
  stderr: string;
  exitCode: number | null;
  phase: "compilation" | "runtime" | null;
  reason: "time" | "output" | "memory" | "cancelled" | null;
}
export interface CargoRunTarget {
  packageName: string;
  targetName: string;
}
export interface CargoRunTargets {
  targets: CargoRunTarget[];
  defaultTarget: CargoRunTarget | null;
}
export const workspaceCargoProjectAvailable = (workspaceId: string, relativeSource: string) =>
  invoke<boolean>("workspace_cargo_project_available", { workspaceId, relativeSource });
export const cargoProjectRunTargets = (id: number, workspaceId: string, relativeSource: string) =>
  invoke<CargoRunTargets>("cargo_project_run_targets", { id, workspaceId, relativeSource });
export const runCargoProject = (
  id: number,
  workspaceId: string,
  relativeSource: string,
  target: CargoRunTarget | null,
  args: string[],
) => invoke<CargoProjectRunResult>("run_cargo_project", { id, workspaceId, relativeSource, target, args });
export interface CargoProjectDiagnostic extends Omit<DiagnosticInfo, "severity"> {
  severity: string;
  rendered: string | null;
}
export interface CargoProjectCheckResult {
  status: "checked" | "check_error" | "check_limit" | "cancelled";
  diagnostics: CargoProjectDiagnostic[];
  stderr: string;
  reason: "time" | "output" | "memory" | "cancelled" | null;
}
export const checkCargoProject = (id: number, workspaceId: string, relativeSource: string) =>
  invoke<CargoProjectCheckResult>("check_cargo_project", { id, workspaceId, relativeSource });
export interface CargoProjectTestResult {
  status: "passed" | "failed" | "build_error" | "test_limit" | "cancelled";
  passed: number;
  failed: number;
  ignored: number;
  failures: string[];
  stdout: string;
  stderr: string;
  exitCode: number | null;
  reason: "time" | "output" | "memory" | "cancelled" | null;
}
export const testCargoProject = (id: number, workspaceId: string, relativeSource: string) =>
  invoke<CargoProjectTestResult>("test_cargo_project", { id, workspaceId, relativeSource });
export const rustfmtAvailable = () => invoke<boolean>("rustfmt_available");
export const formatRustSource = (source: string) => invoke<string>("format_rust_source", { source });
export const checkRustSource = (source: string) =>
  invoke<RustSourceCompileDiagnostic[]>("check_rust_source", { source });
export const registerFerroRustRun = () => invoke<number>("register_ferro_rs_run");
export const runFerroRust = (id: number, source: string, workspaceId?: string, relativeSource?: string) =>
  invoke<FerroRustRunResult>("run_ferro_rs", { id, source, workspaceId, relativeSource });

export interface RustSourceCompileDiagnostic {
  severity: string;
  code: string | null;
  message: string;
  rendered: string | null;
  start: Position;
  end: Position;
}

export type RustSourceRunResult =
  | { status: "executed"; stdout: string; stderr: string; exitCode: number | null }
  | { status: "compile_error"; diagnostics: RustSourceCompileDiagnostic[]; stderr: string }
  | { status: "compile_limit"; stderr: string; reason: "time" | "output" }
  | { status: "runtime_limit"; stdout: string; stderr: string; reason: "time" | "output" }
  | { status: "cancelled"; phase: "compilation" | "runtime"; stdout: string; stderr: string };

export const registerRustSourceRun = () => invoke<number>("register_rust_source_run");
export const runRustSource = (id: number, source: string, args: string[] = []) =>
  invoke<RustSourceRunResult>("run_rust_source", { id, source, args });

/** Executa Ferro na VM educacional; não depende de `rustc`. */
export type ProgramaVmContext = { workspaceId: string; manifestPath: string; relativeSource: string };
export const startFerroRustVm = (
  source: string,
  breakpoints: number[] = [],
  pauseOnStart = false,
  path: string | null = null,
  programa?: ProgramaVmContext,
) => invoke<number>("debug_ferro_rs", { source, breakpoints, pauseOnStart, path, programa });

export const sendInput = (id: number, line: string) => invoke<void>("send_input", { id, line });

export const stop = (id: number) => invoke<boolean>("stop", { id });

export const debugPause = (id: number) => invoke<void>("debug_pause", { id });
export const debugContinue = (id: number) => invoke<void>("debug_continue", { id });
export const debugStepOver = (id: number) => invoke<void>("debug_step_over", { id });
export const debugStepInto = (id: number) => invoke<void>("debug_step_into", { id });
export const debugStepOut = (id: number) => invoke<void>("debug_step_out", { id });
export const debugSetBreakpoints = (id: number, source: string, lines: number[]) =>
  invoke<void>("debug_set_breakpoints", { id, source, lines });

export const pendingFiles = () => invoke<string[]>("pending_files");
export const onSystemFiles = (handler: () => void) => listen("project-files-opened", handler);

export const readFile = (path: string) => invoke<string>("read_file", { path });

export const writeFile = (path: string, text: string) => invoke<void>("write_file", { path, text });

export interface WorkspaceListing {
  id: string;
  name: string;
  preferenceKey: string;
  entries: WorkspaceEntry[];
}

export interface WorkspaceFile {
  path: string;
  relativePath: string;
  source: string;
}

export interface WorkspaceRenameResult {
  listing: WorkspaceListing;
  file: { path: string; relativePath: string };
}

export interface WorkspaceDeleteResult {
  listing: WorkspaceListing;
  file: { path: string; relativePath: string };
}

export interface WorkspaceExportResult {
  projectName: string;
  fileCount: number;
}

export interface CargoScaffoldExportResult {
  projectDir: string;
  manifestPath: string;
  mainPath: string;
  packageName: string;
}

export const openWorkspace = () => invoke<WorkspaceListing | null>("workspace_open");
export const workspaceRootPath = (workspaceId: string) =>
  invoke<string>("workspace_root_path", { workspaceId });
export type OpenRecentWorkspaceResult =
  | { status: "opened"; workspace: WorkspaceListing; manifestPath: string | null }
  | { status: "unavailable"; message: string };
export const openRecentWorkspace = (path: string, project: boolean) =>
  invoke<OpenRecentWorkspaceResult>("workspace_open_recent", { path, project });
/** Abre o projeto pelo `.projeto`: a pasta dele vira o workspace. */
export const openProject = () =>
  invoke<{ workspace: WorkspaceListing; manifestPath: string } | null>("workspace_open_project");
export const openPrograma = () =>
  invoke<{ workspace: WorkspaceListing; manifestPath: string } | null>("workspace_open_programa");
export const workspaceProgramaInfo = (workspaceId: string) =>
  invoke<ProgramaInfo | null>("workspace_programa_info", { workspaceId });
export const addProgramaReference = (workspaceId: string, projectKey: string, reference: string, manifestPath: string) =>
  invoke<{ info: ProgramaInfo; source: string }>("workspace_add_reference", { workspaceId, projectKey, reference, manifestPath });
export const removeProgramaReference = (workspaceId: string, projectKey: string, reference: string, manifestPath: string) =>
  invoke<{ info: ProgramaInfo; source: string }>("workspace_remove_reference", { workspaceId, projectKey, reference, manifestPath });
export const setProgramaInitial = (workspaceId: string, projectKey: string) =>
  invoke<ProgramaInfo>("workspace_set_initial", { workspaceId, projectKey });
export const closeProgramaProject = (workspaceId: string, projectKey: string) =>
  invoke<ProgramaInfo>("workspace_close_project", { workspaceId, projectKey });
export const showProgramaProject = (workspaceId: string, projectKey: string) =>
  invoke<ProgramaInfo>("workspace_show_project", { workspaceId, projectKey });
export const startProgramaRun = (workspaceId: string, programaPath: string) =>
  invoke<string>("programa_run_start", { workspaceId, programaPath });
export const runProgramaCargo = (id: number, workspaceId: string, programaPath: string, confirmed: boolean) =>
  invoke<CargoProjectRunResult>("programa_run_cargo", { id, workspaceId, programaPath, confirmed });
export const exportProgramaCargo = (workspaceId: string, programaPath: string) =>
  invoke<{ files: [string, string][] } | null>("programa_export_cargo", { workspaceId, programaPath });
export const inspectPrograma = (workspaceId: string, relativePath: string, source: string) =>
  invoke<Inspection | null>("workspace_inspect_programa", { workspaceId, relativePath, source });
/** Projeto Ferro criado pelo modelo e já aberto como workspace (ADR 0018). */
export interface DesktopProjectCreated {
  listing: WorkspaceListing;
  /** Arquivo para abrir, relativo à pasta do projeto: a tela inicial ou o programa. */
  openPath: string;
}
/** `programa`: console, com `principal.fer`; `janelas`: projeto desktop com designer. */
export type ProjectKind = "programa" | "console" | "janelas" | "jogo" | "biblioteca";
/** Programa do aplicativo ou do jogo: as bibliotecas e o nome (vazio usa o do projeto). */
export type ProgramaTemplateOptions = { game: boolean; console?: boolean; logic: boolean; resources: boolean; programaName?: string };
/**
 * Pede o local ao usuário e cria o projeto; `null` se a escolha for cancelada.
 * Com `example`, cria a partir de um projeto de exemplo (sempre com janelas).
 */
export const createDesktopProject = (name: string, example: string | null = null, kind: ProjectKind = "janelas", programa?: ProgramaTemplateOptions) =>
  invoke<DesktopProjectCreated | null>("workspace_create_desktop_project", { name, example, kind, programa });
export type ExampleDifficulty = "Iniciante" | "Intermediário" | "Avançado";
export type DesktopExampleInfo = {
  id: string;
  name: string;
  description: string;
  difficulty?: ExampleDifficulty;
  kind?: ProjectKind;
};
export const listDesktopExamples = () => invoke<DesktopExampleInfo[]>("desktop_example_projects");
export const refreshWorkspace = (workspaceId: string) =>
  invoke<WorkspaceListing>("workspace_refresh", { workspaceId });
export const restoreWorkspace = () => invoke<WorkspaceListing | null>("workspace_restore");
/** Fecha a raiz de trabalho e impede sua restauração automática na próxima inicialização. */
export const closeWorkspace = (workspaceId: string) => invoke<void>("workspace_close", { workspaceId });
export const readWorkspaceFile = (workspaceId: string, relativePath: string) =>
  invoke<WorkspaceFile>("workspace_read_file", { workspaceId, relativePath });
/** Prévia de imagem relativa ao workspace, validada contra caminhos externos. */
export const workspaceImageDataUrl = (workspaceId: string, relativePath: string) =>
  invoke<string>("workspace_image_data_url", { workspaceId, relativePath });
export const writeWorkspaceFile = (workspaceId: string, relativePath: string, source: string) =>
  invoke<void>("workspace_write_file", { workspaceId, relativePath, source });
export const createWorkspaceFile = (workspaceId: string, fileName: string, folder?: string) =>
  invoke<WorkspaceListing>("workspace_create_file", {
    workspaceId,
    fileName,
    folder: folder || null,
  });
/** Tela criada ou convertida (ADR 0018, Emenda 6); `moved` diz que arquivos mudaram de lugar. */
export interface WorkspaceScreenResult {
  listing: WorkspaceListing;
  designPath: string;
  moved: { from: string; to: { path: string; relativePath: string } }[];
}
/** *Nova tela*: cria `Nome.tela/` com o `.design` e o `.fer` na pasta `folder`. */
export const createWorkspaceScreen = (workspaceId: string, name: string, folder: string | null) =>
  invoke<WorkspaceScreenResult>("workspace_create_screen", { workspaceId, name, folder });
/** Renomeia uma tela; `changed` são arquivos que só mudaram de texto (outras telas, `.projeto`). */
export const renameWorkspaceScreen = (workspaceId: string, designPath: string, newName: string) =>
  invoke<WorkspaceScreenResult & { changed: string[] }>("workspace_rename_screen", { workspaceId, designPath, newName });
/** Correção rápida: acrescenta o serviço em `Permissoes` no `.projeto` do projeto da tela. */
export const workspacePermissionTarget = (workspaceId: string, designPath: string) =>
  invoke<{ path: string; relativePath: string }>("workspace_permission_target", { workspaceId, designPath });
export const addWorkspacePermission = (workspaceId: string, designPath: string, module: string, manifestPath: string) =>
  invoke<{ manifestPath: string; source: string }>("workspace_add_permission", { workspaceId, designPath, module, manifestPath });
/** Põe uma tela solta na pasta `Nome.tela`. */
export const convertWorkspaceScreen = (workspaceId: string, designPath: string) =>
  invoke<WorkspaceScreenResult>("workspace_convert_screen", { workspaceId, designPath });
export const renameWorkspaceFile = (workspaceId: string, relativePath: string, newName: string) =>
  invoke<WorkspaceRenameResult>("workspace_rename_file", { workspaceId, relativePath, newName });
export const deleteWorkspaceFile = (workspaceId: string, relativePath: string) =>
  invoke<WorkspaceDeleteResult>("workspace_delete_file", { workspaceId, relativePath });
export const exportWorkspaceFiles = (workspaceId: string, relativePaths: string[]) =>
  invoke<WorkspaceExportResult | null>("workspace_export", { workspaceId, relativePaths });
/** Exporta uma tela como projeto Cargo com Slint; `null` se a pasta não foi escolhida. */
export const exportScreenCargo = (designSource: string, codeSource: string, workspaceId: string, designPath: string) =>
  invoke<{ packageName: string; projectDir: string } | null>("screen_export_cargo", { designSource, codeSource, workspaceId, designPath });

export const exportCargoProject = (packageName: string, rustCode: string) =>
  invoke<CargoScaffoldExportResult | null>("export_cargo_project", { packageName, rustCode });

/** Exportação de um jogo para Rust com Macroquad: o `.programa` de jogo ou um `.fer` com Graficos. */
export type GameExport =
  | { kind: "naoJogo" }
  | { kind: "cancelado" }
  | { kind: "exportado"; packageName: string; projectDir: string };

export const exportGameCargo = (path: string | null, source: string, packageName: string, workspaceId?: string, programaPath?: string) =>
  invoke<GameExport>("export_game_cargo", { path, source, packageName, workspaceId, programaPath });

/** Exporta o jogo inicial de um programa como site WebAssembly estático. */
export const exportGameWeb = (workspaceId: string, programaPath: string) =>
  invoke<GameExport>("export_game_web", { workspaceId, programaPath });

export type CatalogEntry =
  | { kind: "folder"; name: string; entries: CatalogEntry[] }
  | { kind: "file"; name: string; file: string; description: string; preview: string | null };

export interface FerroExampleInfo {
  id: string;
  category: string;
  title: string;
  file_name: string;
  description: string;
  is_visual: boolean;
  license: string;
  source: string;
}

export interface FerroExerciseSummary {
  schema_version: number;
  id: string;
  title: string;
  statement: string;
  starter_code: string;
  hints: string[];
  cases: number;
}

export type FerroExerciseStatus =
  | "passed"
  | "failed"
  | "compile_error"
  | "runtime_error"
  | "limit_exceeded";

export interface FerroExerciseCaseOutcome {
  name: string;
  passed: boolean;
  expected_output: string;
  actual_output: string;
  error: string | null;
}

export interface FerroExerciseEvaluation {
  schema_version: number;
  exercise_id: string;
  status: FerroExerciseStatus;
  total: number;
  passed: number;
  cases: FerroExerciseCaseOutcome[];
  diagnostics: string[];
  hints: string[];
}

export const listFerroExamples = () => invoke<FerroExampleInfo[]>("ferro_example_catalog");
export const listFerroExercises = () => invoke<FerroExerciseSummary[]>("ferro_exercise_catalog");
export const checkFerroExercise = (id: string | null, source: string, exerciseJson?: string) =>
  invoke<FerroExerciseEvaluation>("check_ferro_exercise", {
    id,
    source,
    exerciseJson: exerciseJson ?? null,
  });
export const inspectFerroExercise = (rawJson: string) =>
  invoke<FerroExerciseSummary>("inspect_ferro_exercise", { rawJson });

export interface RunEvents {
  output(id: number, text: string): void;
  clear(id: number): void;
  input(id: number, expected: string): void;
  paused(id: number, info: DebugInfo): void;
  finished(id: number, outcome: RunOutcome): void;
}

export async function listenRun(handlers: RunEvents): Promise<UnlistenFn> {
  const unlisten = await Promise.all([
    listen<{ id: number; text: string }>("run:output", (e) => handlers.output(e.payload.id, e.payload.text)),
    listen<{ id: number }>("run:clear", (e) => handlers.clear(e.payload.id)),
    listen<{ id: number; expected: string }>("run:input", (e) => handlers.input(e.payload.id, e.payload.expected)),
    listen<{ id: number; info: DebugInfo }>("run:paused", (e) => handlers.paused(e.payload.id, e.payload.info)),
    listen<{ id: number; outcome: RunOutcome }>("run:finished", (e) => handlers.finished(e.payload.id, e.payload.outcome)),
  ]);
  return () => unlisten.forEach((u) => u());
}

/** Progresso de aprendizado em `aprendizado.json` (pasta de configuração da IDE). */
export const loadLearningProgress = () => invoke<string | null>("learning_progress_load");
export const saveLearningProgress = (contents: string) => invoke<void>("learning_progress_save", { contents });

/** Onde o programa está, para gravar o executável em `dist/`. */
export interface ProgramLocation {
  workspaceId?: string;
  filePath?: string;
}
export interface ExecutableTarget {
  id: string;
  label: string;
  available: boolean;
  host: boolean;
}
export const executableTargets = () => invoke<ExecutableTarget[]>("executable_targets");
export const buildExecutable = (source: string, name: string, location: ProgramLocation) =>
  invoke<{ path: string; folder: string; target: string } | null>("build_executable", { source, name, location });
export const releaseProgram = (source: string, name: string, version: string, targets: string[], location: ProgramLocation) =>
  invoke<{ folder: string; archives: string[] } | null>("release_program", { source, name, version, targets, location });
export const executableProjectInfo = (workspaceId: string) =>
  invoke<{ name: string; version: string } | null>("executable_project_info", { workspaceId });
export const revealFolder = (path: string) => invoke<void>("reveal_folder", { path });
/** Um instalador por sistema (Linux .deb/.tar.gz, macOS .app), com conferência de requisitos. */
export const createInstallers = (source: string, name: string, version: string, targets: string[], location: ProgramLocation) =>
  invoke<{ folder: string; files: string[]; skipped: string[] } | null>("create_installers", { source, name, version, targets, location });

/** Sprite ou som da biblioteca de recursos, com a prévia em `data:`. */
export type LibraryItem = {
  path: string;
  kind: "sprite" | "som";
  name: string;
  description: string;
  projectPath: string;
  dataUrl: string;
};
export const listLibrary = () => invoke<LibraryItem[]>("library_items");
/** Copia itens da biblioteca para `recursos/` do projeto; devolve os caminhos copiados. */
export const addLibraryItems = (workspaceId: string, paths: string[]) =>
  invoke<string[]>("library_add", { workspaceId, paths });
/** Importa arquivos PNG/WAV escolhidos no computador para recursos/ do projeto. */
export const importLocalResources = (workspaceId: string, paths: string[]) =>
  invoke<string[]>("library_import_files", { workspaceId, paths });
/** Itens cadastrados numa biblioteca de recursos de um `.programa`. */
export type LibraryProgramaAdded = {
  /** Constantes para usar no código (`Sprites.moeda`), na ordem dos itens. */
  constants: string[];
  copied: number;
  referenceAdded: boolean;
  info: ProgramaInfo;
};
/** Copia os itens para `recursos/` da biblioteca de recursos e cadastra um `<Recurso>` para cada um. */
export const addLibraryItemsToPrograma = (workspaceId: string, libraryKey: string, paths: string[], usedBy: string | null) =>
  invoke<LibraryProgramaAdded>("library_add_to_programa", { workspaceId, libraryKey, paths, usedBy });
/** Importa arquivos locais e cadastra recursos numa Biblioteca de Recursos do programa. */
export const importLocalResourcesToPrograma = (workspaceId: string, libraryKey: string, paths: string[], usedBy: string | null) =>
  invoke<LibraryProgramaAdded>("library_import_files_to_programa", { workspaceId, libraryKey, paths, usedBy });
