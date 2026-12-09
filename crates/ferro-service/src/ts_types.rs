//! Geração e verificação de paridade dos DTOs TypeScript de `ferro-service`
//! em `apps/desktop/src/api/service-types.generated.ts`, no mesmo molde de
//! `crates/ferro-formatos` (`file-formats.generated.ts`).

/// Conteúdo canônico de `apps/desktop/src/api/service-types.generated.ts`.
pub fn typescript_service_types() -> String {
    let mut out = String::from(
        "// Gerado por crates/ferro-service (src/ts_types.rs). Não edite à mão: rode\n\
         // `UPDATE_SERVICE_TYPES=1 cargo test -p ferro-service ts_types`.\n\n",
    );

    out.push_str(
        r#"export interface Position {
  /** Offset em unidades UTF-16, o mesmo do CodeMirror. */
  offset: number;
  line: number;
  column: number;
}

export interface TextEdit {
  from: number;
  to: number;
  insert: string;
}

export interface RefactorPreview {
  title: string;
  summary: string;
  before: string;
  after: string;
  edits: TextEdit[];
}

/** Correção rápida de um diagnóstico. */
export type QuickFix =
  | { kind: "add-permission"; module: string }
  | { kind: "add-reference"; project: string }
  | { kind: "create-handler"; path: number[]; event: string; handler: string }
  | { kind: "replace-text"; from: number; to: number; insert: string; title: string };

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

export interface TraceFrame {
  function: string;
  line: number;
  column: number;
}

export type RunLimitReason = "time" | "output" | "string_memory";

export type RunOutcome =
  | { status: "finished" }
  | { status: "stopped" }
  | { status: "runtime_limit"; reason: RunLimitReason }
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
  file?: string;
}

export interface ConditionalBreakpoint {
  line: number;
  condition: string;
}

export interface DebugMapping {
  hirNode: string;
  hirStart: Position;
  hirEnd: Position;
  bytecodeOffset: number;
}

export interface DebugInfo {
  position: Position;
  breakpointHit: boolean;
  breakpointConditionError?: string;
  file?: string;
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

export interface RenameTarget {
  name: string;
  occurrences: number;
}

export interface RenameEdit {
  from: number;
  to: number;
  insert: string;
}

export interface Inspection {
  diagnostics: DiagnosticInfo[];
  symbols: SymbolInfo[];
}

export type SourceMapQuality = "exact" | "approximate" | "generated_only";

export interface SourceMapInfo {
  generatedStart: Position;
  generatedEnd: Position;
  sourceStart: Position | null;
  sourceEnd: Position | null;
  quality: SourceMapQuality;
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

export type DesignAccessibilityFinding = {
  severity: "warning";
  rule: string;
  message: string;
  path: number[];
  property: string;
};

// Alias público consumido pelo comando Tauri.
export type AccessibilityFinding = DesignAccessibilityFinding;

export type DesignEdit =
  | { kind: "setAttribute"; path: number[]; name: string; value: string }
  | { kind: "removeAttribute"; path: number[]; name: string }
  | { kind: "insert"; parent: number[]; index: number; tag: string; attributes?: [string, string][] }
  | { kind: "remove"; path: number[] }
  | { kind: "move"; path: number[]; parent: number[]; index: number };

export type DesignAttributeInfo = {
  name: string;
  description: string;
  type: "integer" | "text" | "bool" | "event" | "type" | "name" | "controlReference" | "choice" | "anchors" | "thickness" | "tracks" | "path" | "names";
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

export type ScreenEventReference = { handler: string; event: string; path: number[]; from: number; to: number };

export interface FerroRustCompileDiagnostic {
  severity: string;
  code: string | null;
  message: string;
  rendered: string | null;
  generatedStart: Position | null;
  generatedEnd: Position | null;
  sourceStart: Position | null;
  sourceEnd: Position | null;
  quality: SourceMapQuality;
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
      reason: RunLimitReason;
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
"#,
    );

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ts_types_are_current() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../apps/desktop/src/api/service-types.generated.ts"
        );
        let expected = typescript_service_types();
        if std::env::var_os("UPDATE_SERVICE_TYPES").is_some() {
            std::fs::write(path, &expected).unwrap();
            return;
        }
        let current = std::fs::read_to_string(path).unwrap_or_default();
        assert!(
            current == expected,
            "{path} está desatualizado; rode `UPDATE_SERVICE_TYPES=1 cargo test -p ferro-service ts_types`"
        );
    }

    #[test]
    fn ts_types_cover_expected_service_dtos() {
        let generated = typescript_service_types();
        for symbol in [
            "Position",
            "TextEdit",
            "QuickFix",
            "DiagnosticInfo",
            "TraceFrame",
            "RunOutcome",
            "DebugVar",
            "DebugFrame",
            "DebugMapping",
            "DebugInfo",
            "SymbolKind",
            "SymbolInfo",
            "SymbolLocation",
            "RenameTarget",
            "RenameEdit",
            "Inspection",
            "SourceMapQuality",
            "SourceMapInfo",
            "RustExport",
            "DesignNode",
            "DesignAccessibilityFinding",
            "AccessibilityFinding",
            "DesignEdit",
            "DesignAttributeInfo",
            "DesignElementInfo",
            "DesignSchema",
            "DataField",
            "ScreenEventReference",
            "FerroRustCompileDiagnostic",
            "FerroRustRunResult",
            "CargoProjectRunResult",
            "CargoRunTarget",
            "CargoRunTargets",
            "CargoProjectDiagnostic",
            "CargoProjectCheckResult",
            "CargoProjectTestResult",
            "RustSourceCompileDiagnostic",
            "RustSourceRunResult",
            "FerroExampleInfo",
            "FerroExerciseSummary",
            "FerroExerciseStatus",
            "FerroExerciseCaseOutcome",
            "FerroExerciseEvaluation",
        ] {
            assert!(
                generated.contains(&format!("export interface {symbol}"))
                    || generated.contains(&format!("export type {symbol}")),
                "DTO `{symbol}` ausente de service-types.generated.ts"
            );
        }
    }
}
