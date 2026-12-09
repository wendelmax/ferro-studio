// Tipos compartilhados entre o frontend e os comandos/eventos do backend (src-tauri/src/lib.rs).
// Os DTOs de `ferro-service` são gerados automaticamente em `service-types.generated.ts`.

export type {
  AccessibilityFinding,
  CargoProjectCheckResult,
  CargoProjectDiagnostic,
  CargoProjectRunResult,
  CargoProjectTestResult,
  CargoRunTarget,
  CargoRunTargets,
  ConditionalBreakpoint,
  DataField,
  DebugFrame,
  DebugInfo,
  DebugMapping,
  DebugVar,
  DesignAccessibilityFinding,
  DesignAttributeInfo,
  DesignEdit,
  DesignElementInfo,
  DesignNode,
  DesignSchema,
  DiagnosticInfo,
  FerroExampleInfo,
  FerroExerciseCaseOutcome,
  FerroExerciseEvaluation,
  FerroExerciseStatus,
  FerroExerciseSummary,
  FerroRustCompileDiagnostic,
  FerroRustRunResult,
  Inspection,
  Position,
  QuickFix,
  RefactorPreview,
  RenameEdit,
  RenameTarget,
  RunLimitReason,
  RunOutcome,
  RustExport,
  RustSourceCompileDiagnostic,
  RustSourceRunResult,
  ScreenEventReference,
  SourceMapInfo,
  SourceMapQuality,
  SymbolInfo,
  SymbolKind,
  SymbolLocation,
  TextEdit,
  TraceFrame,
} from "./service-types.generated.ts";

import type { DebugInfo, RunOutcome } from "./service-types.generated.ts";

export interface ProgramaNamespace {
  name: string;
  functions: readonly string[];
  functionSignatures?: Readonly<Record<string, { signature: string; description: string }>>;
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

export type ProgramaVmSourceOverride = { relativeSource: string; source: string };
export type ProgramaVmContext = {
  workspaceId: string;
  manifestPath: string;
  relativeSource: string;
  sourceOverrides?: ProgramaVmSourceOverride[];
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
