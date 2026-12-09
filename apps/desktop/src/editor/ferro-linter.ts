import type { Diagnostic as CodeMirrorDiagnostic } from "@codemirror/lint";
import type { EditorView } from "@codemirror/view";
import type { DiagnosticInfo, Inspection, SymbolInfo } from "../api/index.ts";
import type { Tab } from "../state/tab.ts";

export interface FerroLintDependencies {
  activeTab: () => Tab | undefined;
  /** Inspeção do documento; recebe a aba para quem precisa do caminho (marcação). */
  inspectFerroRust: (source: string, tab: Tab | undefined) => Promise<Inspection>;
  /** Linguagem atendida por este linter; abas de outra linguagem ficam sem diagnósticos dele. */
  language?: "ferro-rust" | "markup";
  renderMessages: () => void;
  showOutline: (symbols: SymbolInfo[]) => void;
  updateLibraryButtons: (symbols: SymbolInfo[]) => void;
  toCodeMirror: (
    diagnostic: DiagnosticInfo,
    length: number,
    context: { source: string; tabId?: number; workspaceId?: string; workspacePath?: string },
  ) => CodeMirrorDiagnostic;
}

/** Inspects Ferro (or desktop markup) source and synchronizes its diagnostics and symbols. */
export function createFerroLintSourceCheck(dependencies: FerroLintDependencies) {
  return async (view: EditorView): Promise<CodeMirrorDiagnostic[]> => {
    const doc = view.state.doc;
    const tab = dependencies.activeTab();
    if (tab && tab.language !== (dependencies.language ?? "ferro-rust")) {
      tab.diagnostics = [];
      tab.diagnosticsAnalysis = { source: doc.toString(), status: "unavailable" };
      tab.symbols = [];
      dependencies.renderMessages();
      dependencies.showOutline([]);
      dependencies.updateLibraryButtons([]);
      return [];
    }

    let inspection: Inspection;
    try {
      inspection = await dependencies.inspectFerroRust(doc.toString(), tab);
    } catch {
      if (tab && tab === dependencies.activeTab() && view.state.doc === doc) {
        tab.diagnosticsAnalysis = { source: doc.toString(), status: "unavailable" };
        dependencies.renderMessages();
      }
      return [];
    }
    const { diagnostics, symbols } = inspection;
    if (tab && tab === dependencies.activeTab() && view.state.doc === doc) {
      tab.diagnostics = diagnostics;
      tab.diagnosticsAnalysis = { source: doc.toString(), status: "complete" };
      tab.symbols = symbols;
      dependencies.renderMessages();
      dependencies.showOutline(symbols);
      dependencies.updateLibraryButtons(symbols);
    }
    return [...diagnostics, ...(tab?.runtimeCompileDiagnostics ?? [])]
      .filter(
        (diagnostic) => !diagnostic.file || diagnostic.file === tab?.workspacePath || diagnostic.file === tab?.path,
      )
      .map((diagnostic) =>
        dependencies.toCodeMirror(diagnostic, doc.length, {
          source: doc.toString(),
          tabId: tab?.id,
          workspaceId: tab?.workspaceId,
          workspacePath: tab?.workspacePath ?? tab?.path ?? undefined,
        }),
      );
  };
}
