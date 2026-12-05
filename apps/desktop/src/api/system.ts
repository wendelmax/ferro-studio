// Comandos e eventos IPC de sistema, arquivos avulsos, exemplos, exercícios e aprendizado.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  DesktopExampleInfo,
  FerroExampleInfo,
  FerroExerciseEvaluation,
  FerroExerciseSummary,
  UpdateInfo,
} from "./types.ts";

export const openProjectPage = (page: "bug_report" | "releases" | "contribute") =>
  invoke<void>("open_project_page", { page });

export const projectAlerts = () =>
  invoke<{ title: string; message: string }[]>("project_alerts");

export const checkUpdates = () => invoke<UpdateInfo>("check_updates");

export const pendingFiles = () => invoke<string[]>("pending_files");
export const onSystemFiles = (handler: () => void) => listen("project-files-opened", handler);

export const readFile = (path: string) => invoke<string>("read_file", { path });
export const writeFile = (path: string, text: string) => invoke<void>("write_file", { path, text });
export const revealFolder = (path: string) => invoke<void>("reveal_folder", { path });

export const listDesktopExamples = () => invoke<DesktopExampleInfo[]>("desktop_example_projects");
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

/** Progresso de aprendizado em `aprendizado.json` (pasta de configuração da IDE). */
export const loadLearningProgress = () => invoke<string | null>("learning_progress_load");
export const saveLearningProgress = (contents: string) => invoke<void>("learning_progress_save", { contents });
