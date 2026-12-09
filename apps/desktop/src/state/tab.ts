// Uma aba aberta no editor.

import type { EditorState } from "@codemirror/state";
import type { CargoRunTarget, DiagnosticInfo, SymbolInfo } from "../api/index.ts";
import type { SourceLanguage } from "../files/document-language.ts";
import type { CargoTestRun, ExerciseTestRun } from "../learning/exercise-test-panel.ts";
import type { ExerciseDocument } from "../learning/exercises.ts";
import type { LearningPins } from "../learning/learning-pins.ts";

export interface Tab {
  id: number;
  path: string | null;
  language: SourceLanguage;
  exampleName?: string;
  examplePath?: string;
  exercise?: ExerciseDocument;
  exerciseTestRun?: ExerciseTestRun;
  exerciseTestGeneration?: number;
  cargoTestRun?: CargoTestRun;
  cargoTestGeneration?: number;
  workspaceId?: string;
  projectKey?: string;
  workspacePath?: string;
  workspacePreferenceKey?: string;
  cargoProject?: boolean;
  cargoTarget?: CargoRunTarget;
  workspaceExercisePath?: string;
  state: EditorState;
  learningPins?: LearningPins;
  /** Texto da última gravação, para saber se há alterações. */
  saved: string;
  diagnostics: DiagnosticInfo[];
  /** Revisão exata para a qual os diagnósticos foram calculados. */
  diagnosticsAnalysis?: { source: string; status: "complete" | "unavailable" };
  runtimeCompileDiagnostics?: DiagnosticInfo[];
  symbols: SymbolInfo[];
  /** Fixada: fica à esquerda e não fecha com "Fechar outras/todas". */
  pinned?: boolean;
  /**
   * Aba de visualização (clique simples no Explorador): o próximo arquivo
   * aberto assim a substitui; editar ou dar dois cliques a mantém.
   */
  preview?: boolean;
}

/** Arquivo de um workspace aberto, associado a uma aba. */
export interface WorkspaceFileRef {
  id: string;
  path: string;
  preferenceKey: string;
  projectKey?: string;
}
