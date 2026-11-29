import type { Tab } from "../state/tab";

export interface ExportActionDependencies {
  activeTab: () => Tab | undefined;
  /** O código do editor da aba ativa. */
  currentSource: () => string;
  screen: { handles: (tab: Tab) => boolean; exportCargo: (tab: Tab) => Promise<void> };
  exportFerroRust: (source: string) => Promise<{ code: string | null; diagnostic: { message: string } | null }>;
  exportCargoProject: (packageName: string, rustCode: string) => Promise<{ packageName: string; projectDir: string } | null>;
  setStatus: (message: string, kind?: "error" | "ok") => void;
}

/** Nome do pacote Cargo: o nome do arquivo sem extensão, ou um nome padrão. */
export function packageNameFor(tab: Pick<Tab, "path" | "exampleName">): string {
  const file = tab.path?.split(/[\\/]/).pop() ?? tab.exampleName ?? "programa_ferro";
  return file.replace(/\.[^.]+$/, "") || "programa_ferro";
}

/**
 * O único "Exportar" da IDE (barra de título e Ctrl+Shift+B): uma tela vira
 * um projeto Cargo com Slint; um programa Ferro vira um projeto Cargo com o
 * Rust gerado.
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
