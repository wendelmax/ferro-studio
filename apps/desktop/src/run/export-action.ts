import type { Tab } from "../state/tab";
import type { GameExport } from "../api";
import type { ProgramaInfo } from "../workspace-explorer";
import type { ContextMenuEntry } from "../shell/context-menu";

export type ProgramaExportOrigin = { kind: "tab"; workspaceId?: string } | { kind: "explorer" };

export function createProgramaExportAction(deps: {
  currentWorkspace: () => string | undefined;
  load: (workspaceId: string) => Promise<ProgramaInfo | null>;
  save: (workspaceId: string) => Promise<boolean>;
  exportNative: (id: string, path: string, name: string) => Promise<GameExport>;
  exportWeb: (id: string, path: string) => Promise<GameExport>;
  exportWorkspace: (id: string, path: string) => Promise<unknown>;
  chooseGameTarget: (entries: ContextMenuEntry[]) => void;
  setStatus: (message: string, kind?: "error" | "ok") => void;
}) {
  return async function exportPrograma(origin: ProgramaExportOrigin) {
    const id = origin.kind === "tab" ? origin.workspaceId : deps.currentWorkspace();
    if (!id) return;
    try {
      if (!await deps.save(id)) return;
      const programa = await deps.load(id);
      if (!programa) throw new Error("O programa da aba não está mais disponível.");
      if (origin.kind === "tab" && programa.projects.some((project) => project.isInitial && project.kind === "game")) {
        deps.chooseGameTarget([
          { label: "Exportar jogo para Rust (Macroquad)", action: async () => {
            const game = await deps.exportNative(id, programa.manifestPath, programa.name);
            if (game.kind === "exportado") deps.setStatus(`Jogo "${game.packageName}" exportado para Rust (Macroquad) em ${game.projectDir}.`, "ok");
          } },
          { label: "Exportar jogo para WebAssembly", action: async () => {
            const game = await deps.exportWeb(id, programa.manifestPath);
            if (game.kind === "exportado") deps.setStatus(`Jogo "${game.packageName}" exportado para WebAssembly em ${game.projectDir}. Execute construir-web.sh para gerar o site.`, "ok");
          } },
        ]);
      } else if (await deps.exportWorkspace(id, programa.manifestPath)) {
        deps.setStatus("Workspace Cargo exportado.", "ok");
      }
    } catch (error) {
      deps.setStatus(String(error), "error");
    }
  };
}

export interface ExportActionDependencies {
  activeTab: () => Tab | undefined;
  /** O código do editor da aba ativa. */
  currentSource: () => string;
  screen: { handles: (tab: Tab) => boolean; exportCargo: (tab: Tab) => Promise<void> };
  exportFerroRust: (source: string) => Promise<{ code: string | null; diagnostic: { message: string } | null }>;
  exportCargoProject: (packageName: string, rustCode: string) => Promise<{ packageName: string; projectDir: string } | null>;
  /** Jogo (`.programa` de jogo ou `.fer` com Graficos): vira projeto Rust com Macroquad. */
  exportGame: (
    path: string | null,
    source: string,
    packageName: string,
  ) => Promise<{ kind: "naoJogo" } | { kind: "cancelado" } | { kind: "exportado"; packageName: string; projectDir: string }>;
  setStatus: (message: string, kind?: "error" | "ok") => void;
}

/** Nome do pacote Cargo: o nome do arquivo sem extensão, ou um nome padrão. */
export function packageNameFor(tab: Pick<Tab, "path" | "exampleName">): string {
  const file = tab.path?.split(/[\\/]/).pop() ?? tab.exampleName ?? "programa_ferro";
  return file.replace(/\.[^.]+$/, "") || "programa_ferro";
}

/**
 * O único "Exportar" da IDE (barra de título e Ctrl+Shift+B): uma tela vira
 * um projeto Cargo com Slint; um jogo vira um projeto Rust com Macroquad; um
 * programa Ferro vira um projeto Cargo com o Rust gerado.
 */
export function createExportAction(dependencies: ExportActionDependencies) {
  return async function exportActive(): Promise<void> {
    const tab = dependencies.activeTab();
    if (!tab) return;
    if (dependencies.screen.handles(tab)) {
      await dependencies.screen.exportCargo(tab);
      return;
    }
    if (tab.language !== "ferro-rust") return;
    try {
      const game = await dependencies.exportGame(tab.path ?? null, dependencies.currentSource(), packageNameFor(tab));
      if (game.kind === "exportado") {
        dependencies.setStatus(`Jogo "${game.packageName}" exportado para Rust (Macroquad) em ${game.projectDir}.`, "ok");
        return;
      }
      if (game.kind === "cancelado") return;
      const generated = await dependencies.exportFerroRust(dependencies.currentSource());
      if (generated.code === null) {
        const reason = generated.diagnostic?.message ?? "o programa tem erros";
        dependencies.setStatus(`Corrija o programa antes de exportar: ${reason}`, "error");
        return;
      }
      const exported = await dependencies.exportCargoProject(packageNameFor(tab), generated.code);
      if (exported) dependencies.setStatus(`Projeto Cargo "${exported.packageName}" exportado em ${exported.projectDir}.`, "ok");
    } catch (error) {
      dependencies.setStatus(`Não foi possível exportar: ${String(error).replace(/^Error: /, "")}`, "error");
    }
  };
}
