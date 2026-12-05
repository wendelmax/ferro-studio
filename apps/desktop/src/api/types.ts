// Tipos compartilhados entre o frontend e os comandos/eventos do backend (src-tauri/src/lib.rs).

export interface ProgramaNamespace {
  name: string;
  functions: readonly string[];
  constants: readonly string[];
  members?: Readonly<Record<string, readonly string[]>>;
  purpose?: "logic" | "resources" | "game";
}

export interface ProgramaInfoProject {
  key: string;
  displayName: string;
  kind: "desktop" | "game" | "library" | "console";
  purpose: "logic" | "resources" | "game" | null;
  references: string[];
  isInitial: boolean;
  closed: boolean;
  folder: string;
  manifestPath: string;
  startPath: string | null;
  ownedPaths?: string[];
  namespace?: ProgramaNamespace;
  sceneNamespaces?: ProgramaNamespace[];
}

export interface ProgramaInfo {
  name: string;
  manifestPath: string;
  initial: string;
  projects: ProgramaInfoProject[];
}

export type WorkspaceEntry =
  | { kind: "folder"; name: string; path: string; entries: WorkspaceEntry[] }
  | { kind: "file"; name: string; path: string };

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

export type SymbolKind =
  | "library"
  | "function"
  | "constant"
  | "variable"
  | "parameter"
  | "array"
  | "matrix";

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

export type UpdateInfo =
  | { status: "available"; current: string; latest: string; notes: string }
  | { status: "current"; current: string; latest: string }
  | { status: "unpublished"; current: string };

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
  | {
      kind: "insert";
      parent: number[];
      index: number;
      tag: string;
      attributes?: [string, string][];
    }
  | { kind: "remove"; path: number[] }
  | { kind: "move"; path: number[]; parent: number[]; index: number };

export type DesignAttributeInfo = {
  name: string;
  description: string;
  type:
    | "integer"
    | "text"
    | "bool"
    | "event"
    | "type"
    | "name"
    | "choice"
    | "anchors"
    | "thickness"
    | "tracks"
    | "path"
    | "names";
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

/** Campo do registro de `Dados` de uma tela, para os dados de exemplo. */
export type DataField = { name: string; type: string; editable: boolean };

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

export type ProgramaVmContext = {
  workspaceId: string;
  manifestPath: string;
  relativeSource: string;
};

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

export type OpenRecentWorkspaceResult =
  | { status: "opened"; workspace: WorkspaceListing; manifestPath: string | null }
  | { status: "unavailable"; message: string };

/** Projeto Ferro criado pelo modelo e já aberto como workspace (ADR 0018). */
export interface DesktopProjectCreated {
  listing: WorkspaceListing;
  /** Arquivo para abrir, relativo à pasta do projeto: a tela inicial ou o programa. */
  openPath: string;
}

/** `programa`: console, com `principal.fer`; `janelas`: projeto desktop com designer. */
export type ProjectKind = "programa" | "console" | "janelas" | "jogo" | "biblioteca";

/** Programa do aplicativo ou do jogo: as bibliotecas e o nome (vazio usa o do projeto). */
export type ProgramaTemplateOptions = {
  game: boolean;
  console?: boolean;
  logic: boolean;
  resources: boolean;
  programaName?: string;
};

export type ExampleDifficulty = "Iniciante" | "Intermediário" | "Avançado";

export type DesktopExampleInfo = {
  id: string;
  name: string;
  description: string;
  difficulty?: ExampleDifficulty;
  kind?: ProjectKind;
};

/** Tela criada ou convertida (ADR 0018, Emenda 6); `moved` diz que arquivos mudaram de lugar. */
export interface WorkspaceScreenResult {
  listing: WorkspaceListing;
  designPath: string;
  moved: { from: string; to: { path: string; relativePath: string } }[];
}

/** Exportação de um jogo para Rust com Macroquad: o `.programa` de jogo ou um `.fer` com Graficos. */
export type GameExport =
  | { kind: "naoJogo" }
  | { kind: "cancelado" }
  | { kind: "exportado"; packageName: string; projectDir: string };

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

export interface RunEvents {
  output(id: number, text: string): void;
  clear(id: number): void;
  input(id: number, expected: string): void;
  paused(id: number, info: DebugInfo): void;
  finished(id: number, outcome: RunOutcome): void;
}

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

/** Sprite ou som da biblioteca de recursos, com a prévia em `data:`. */
export type LibraryItem = {
  path: string;
  kind: "sprite" | "som";
  name: string;
  description: string;
  projectPath: string;
  dataUrl: string;
};

/** Itens cadastrados numa biblioteca de recursos de um `.programa`. */
export type LibraryProgramaAdded = {
  /** Constantes para usar no código (`Sprites.moeda`), na ordem dos itens. */
  constants: string[];
  copied: number;
  referenceAdded: boolean;
  info: ProgramaInfo;
};
