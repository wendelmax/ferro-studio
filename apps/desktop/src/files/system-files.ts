import type { ExerciseDocument } from "../learning/exercises.ts";
import { describeExtensions, fileKind, isProgramKind, isRetiredFile } from "./file-formats.ts";

export interface IncomingFileDependencies {
  readExercise: (path: string) => Promise<ExerciseDocument>;
  openExercise: (exercise: ExerciseDocument) => void;
  openFile: (path: string) => Promise<void>;
  setStatus: (message: string, kind?: "error" | "ok") => void;
}

const OPENABLE = describeExtensions(["source", "lesson"], "ou");
const UNSUPPORTED_RUST_MESSAGE =
  "Arquivos .rs não são suportados. Abra um arquivo .fer ou uma lição .licao.";

/** Abre arquivos recebidos pelo sistema ou por arrastar e soltar. */
export function createIncomingFileOpener(dependencies: IncomingFileDependencies) {
  return async function openIncomingFiles(paths: string[], warnUnsupported = false) {
    let supported = false;
    let sawLegacy = false;
    let sawRust = false;
    for (const path of paths) {
      try {
        const kind = fileKind(path);
        if (kind === "lesson") {
          supported = true;
          dependencies.openExercise(await dependencies.readExercise(path));
        } else if (kind === "rust") {
          sawRust = true;
        } else if (isProgramKind(kind)) {
          supported = true;
          await dependencies.openFile(path);
        } else if (isRetiredFile(path)) {
          sawLegacy = true;
        }
      } catch (error) {
        dependencies.setStatus(
          typeof error === "string" ? error : "Não foi possível abrir o arquivo.",
          "error",
        );
      }
    }
    if (sawRust) dependencies.setStatus(UNSUPPORTED_RUST_MESSAGE, "error");
    if (warnUnsupported && !supported && paths.length) {
      dependencies.setStatus(
        sawRust
          ? UNSUPPORTED_RUST_MESSAGE
          : sawLegacy
            ? `Arquivos legados .por e .pex não são suportados no Ferro Studio. Escolha um arquivo ${OPENABLE}.`
            : `Escolha um arquivo ${OPENABLE}.`,
        "error",
      );
    }
  };
}
