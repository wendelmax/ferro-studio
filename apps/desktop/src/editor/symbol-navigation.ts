import type { EditorView as EditorViewType } from "@codemirror/view";
import { EditorView } from "@codemirror/view";
import type { SymbolLocation } from "../api/index.ts";
import type { Tab } from "../state/tab.ts";

export interface SymbolNavigationDependencies {
  activeTab: () => Tab | undefined;
  view: Pick<EditorViewType, "state" | "dispatch" | "focus">;
  resolveFerroRust: (source: string, offset: number) => Promise<SymbolLocation>;
  setStatus: (message: string, kind?: "error" | "ok") => void;
}

/** Resolve uma declaração e navega até ela somente se o documento ainda for atual. */
export function createSymbolNavigator(dependencies: SymbolNavigationDependencies) {
  let generation = 0;

  async function goToDeclarationAt(offset: number, quiet = false): Promise<void> {
    const tab = dependencies.activeTab();
    if (!tab) return;
    if (tab.language !== "ferro-rust") {
      if (!quiet) {
        dependencies.setStatus(
          tab.language === "rust"
            ? "Navegação de símbolos Rust ainda não está configurada."
            : "Ir à declaração não se aplica a arquivos de marcação.",
        );
      }
      return;
    }
    const doc = dependencies.view.state.doc;
    const request = ++generation;
    try {
      const location = await dependencies.resolveFerroRust(doc.toString(), offset);
      if (
        request !== generation ||
        dependencies.activeTab() !== tab ||
        dependencies.view.state.doc !== doc
      )
        return;
      dependencies.view.dispatch({
        selection: { anchor: location.start.offset, head: location.end.offset },
        effects: EditorView.scrollIntoView(location.start.offset, { y: "center" }),
      });
      dependencies.view.focus();
    } catch (error) {
      if (
        !quiet &&
        request === generation &&
        dependencies.activeTab() === tab &&
        dependencies.view.state.doc === doc
      ) {
        dependencies.setStatus(
          typeof error === "string" ? error : "Não foi possível ir à declaração.",
          "error",
        );
      }
    }
  }

  return { goToDeclarationAt };
}
