import assert from "node:assert/strict";
import test from "node:test";
import { EditorState } from "@codemirror/state";
import {
  persistSecondaryEditorUpdate,
  protectSecondaryTab,
} from "../src/editor/secondary-editor-state.ts";

test("secondary changes and selection update the tab state while preserving its extensions", () => {
  const marker = EditorState.transactionExtender.of(() => null);
  const tab = { state: EditorState.create({ doc: "abc", extensions: marker }) };
  const savedTabs = [];
  const transaction = tab.state.update({
    changes: { from: 1, to: 2, insert: "XY" },
    selection: { anchor: 3 },
  });
  persistSecondaryEditorUpdate(
    tab,
    {
      docChanged: transaction.docChanged,
      selectionSet: true,
      changes: transaction.changes,
      state: transaction.state,
    },
    (changedTab) => savedTabs.push(changedTab),
  );
  assert.equal(tab.state.doc.toString(), "aXYc");
  assert.equal(tab.state.selection.main.head, 3);
  assert.equal(tab.state.facet(EditorState.transactionExtender).length, 1);
  assert.deepEqual(savedTabs, [tab]);
});

test("selection-only movement is persisted without changing document text", () => {
  const tab = { state: EditorState.create({ doc: "abc" }) };
  const transaction = tab.state.update({ selection: { anchor: 2 } });
  persistSecondaryEditorUpdate(tab, {
    docChanged: transaction.docChanged,
    selectionSet: true,
    changes: transaction.changes,
    state: transaction.state,
  });
  assert.equal(tab.state.doc.toString(), "abc");
  assert.equal(tab.state.selection.main.head, 2);
});

test("a locked secondary tab rejects document edits", () => {
  const tab = {
    state: EditorState.create({ doc: "abc", extensions: protectSecondaryTab(() => true) }),
  };
  const next = tab.state.update({ changes: { from: 1, to: 2, insert: "X" } });
  assert.equal(next.state.doc.toString(), "abc");
});
