import type { EditorView } from "@codemirror/view";
import type { Tab } from "../state/tab.ts";

export interface RefactorEdit {
  from: number;
  to: number;
  insert: string;
}

export interface RefactorPreviewResult {
  title: string;
  summary: string;
  before: string;
  after: string;
  edits: RefactorEdit[];
}

export interface RefactorPreviewUI {
  dialog: Pick<HTMLDialogElement, "open" | "showModal" | "close">;
  title: Pick<HTMLElement, "textContent">;
  summary: Pick<HTMLElement, "textContent">;
  before: Pick<HTMLElement, "textContent">;
  after: Pick<HTMLElement, "textContent">;
  apply: Pick<HTMLButtonElement, "onclick" | "disabled">;
  cancel: Pick<HTMLButtonElement, "onclick">;
}

export interface RefactorPreviewDependencies {
  activeTab: () => Tab | undefined;
  view: Pick<EditorView, "state" | "dispatch" | "focus">;
  isRunning: (tab: Tab) => boolean;
  hasOpenDialog: () => boolean;
  preview: (source: string, from: number, to: number) => Promise<RefactorPreviewResult | null>;
  applyChanges: (edits: RefactorEdit[]) => void;
  setStatus: (message: string, kind?: "error" | "ok") => void;
  ui: RefactorPreviewUI;
}

/** Solicita, mostra e aplica uma prévia tipada sem usar resultados obsoletos. */
export function createRefactorPreview(dependencies: RefactorPreviewDependencies) {
  let pending: { tab: Tab; doc: EditorView["state"]["doc"]; result: RefactorPreviewResult } | null = null;

  const isCurrent = (tab: Tab, doc: EditorView["state"]["doc"]) =>
    dependencies.activeTab() === tab && dependencies.view.state.doc === doc;

  dependencies.ui.cancel.onclick = () => {
    pending = null;
    dependencies.ui.dialog.close();
    dependencies.view.focus();
  };

  dependencies.ui.apply.onclick = async () => {
    const preview = pending;
    if (!preview || !dependencies.ui.dialog.open) return;
    if (!isCurrent(preview.tab, preview.doc)) {
      pending = null;
      dependencies.ui.dialog.close();
      dependencies.setStatus("A prévia ficou desatualizada. Gere a refatoração novamente.", "error");
      return;
    }
    dependencies.applyChanges(preview.result.edits);
    pending = null;
    dependencies.ui.dialog.close();
    dependencies.setStatus("Refatoração aplicada.", "ok");
    dependencies.view.focus();
  };

  async function open(): Promise<void> {
    const tab = dependencies.activeTab();
    if (tab?.language !== "ferro-rust") return;
    if (dependencies.isRunning(tab) || dependencies.hasOpenDialog()) {
      return;
    }
    const state = dependencies.view.state;
    const doc = state.doc;
    const source = doc.toString();
    const { from, to } = state.selection.main;
    try {
      const result = await dependencies.preview(source, from, to);
      if (!isCurrent(tab, doc) || dependencies.hasOpenDialog()) return;
      if (!result) {
        dependencies.setStatus("Nenhuma refatoração segura está disponível nesta seleção.", "error");
        return;
      }
      pending = { tab, doc, result };
      dependencies.ui.title.textContent = result.title;
      dependencies.ui.summary.textContent = result.summary;
      dependencies.ui.before.textContent = result.before;
      dependencies.ui.after.textContent = result.after;
      dependencies.ui.apply.disabled = false;
      dependencies.ui.dialog.showModal();
    } catch (error) {
      if (isCurrent(tab, doc)) {
        dependencies.setStatus(error instanceof Error ? error.message : String(error), "error");
      }
    }
  }

  return { open };
}
