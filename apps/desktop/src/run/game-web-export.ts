import type { GameExport } from "../api/index.ts";
import type { ProgramaInfo } from "../workspace/workspace-explorer.ts";

/** Exporta um jogo para WebAssembly. O fluxo não gera ou entrega código Rust. */
export function createGameWebExportAction(dependencies: {
  currentWorkspace: () => string | undefined;
  load: (workspaceId: string) => Promise<ProgramaInfo | null>;
  save: (workspaceId: string) => Promise<boolean>;
  exportWeb: (id: string, path: string) => Promise<GameExport>;
  setStatus: (message: string, kind?: "error" | "ok") => void;
}) {
  return async function exportGameWeb(): Promise<void> {
    const id = dependencies.currentWorkspace();
    if (!id) return;
    try {
      if (!(await dependencies.save(id))) return;
      const programa = await dependencies.load(id);
      if (
        !programa ||
        !programa.projects.some((project) => project.isInitial && project.kind === "game")
      )
        return;
      const result = await dependencies.exportWeb(id, programa.manifestPath);
      if (result.kind === "exportado") {
        dependencies.setStatus(
          `Jogo "${result.packageName}" exportado para WebAssembly em ${result.projectDir}. Sirva a pasta dist/ por HTTP para jogar.`,
          "ok",
        );
      }
    } catch (error) {
      dependencies.setStatus(String(error), "error");
    }
  };
}
