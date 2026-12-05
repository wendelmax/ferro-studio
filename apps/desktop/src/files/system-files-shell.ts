import { getCurrentWindow } from "@tauri-apps/api/window";
import * as api from "../api/index.ts";
import { mountSystemFileEvents } from "./system-file-events.ts";
import { createIncomingFileOpener, type IncomingFileDependencies } from "./system-files.ts";

export type SystemFilesShellDependencies = Pick<
  IncomingFileDependencies,
  "readExercise" | "openExercise" | "openFile" | "setStatus"
>;

/** Compõe abertura recebida do sistema, eventos da plataforma e drag-and-drop. */
export function mountSystemFilesShell(dependencies: SystemFilesShellDependencies): void {
  const openFiles = createIncomingFileOpener(dependencies);
  mountSystemFileEvents({
    pendingFiles: api.pendingFiles,
    listenForFiles: api.onSystemFiles,
    listenForDrop: (listener) =>
      getCurrentWindow().onDragDropEvent(({ payload }) => listener(payload)),
    openFiles,
    setStatus: (message) => dependencies.setStatus(message, "error"),
  });
}
