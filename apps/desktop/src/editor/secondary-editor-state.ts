import { type ChangeSet, EditorState, type Extension } from "@codemirror/state";
import type { Tab } from "../state/tab.ts";

type SecondaryUpdate = {
  docChanged: boolean;
  selectionSet: boolean;
  changes: ChangeSet;
  state: Pick<EditorState, "selection">;
};

/** Aplica mudanças do editor secundário ao estado original da aba, preservando suas extensões. */
export function persistSecondaryEditorUpdate<T extends Pick<Tab, "state">>(
  tab: T,
  update: SecondaryUpdate,
  documentChanged?: (tab: T) => void,
): boolean {
  if (!update.docChanged && !update.selectionSet) return false;
  tab.state = tab.state.update({
    changes: update.docChanged ? update.changes : undefined,
    selection: update.state.selection,
  }).state;
  if (update.docChanged) documentChanged?.(tab);
  return update.docChanged;
}

/** Bloqueia alterações no painel secundário enquanto a aba estiver protegida. */
export function protectSecondaryTab(isLocked: () => boolean): Extension {
  return EditorState.transactionFilter.of((transaction) =>
    transaction.docChanged && isLocked() ? [] : transaction,
  );
}
