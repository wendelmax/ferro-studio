import test from "node:test";
import assert from "node:assert/strict";
import { EditorState } from "@codemirror/state";
import { createFileIO } from "../src/files/io.ts";
import { createAutoSave } from "../src/editor/auto-save.ts";

const deferred = () => {
  let resolve;
  const ready = new Promise((done) => { resolve = done; });
  return { ready, resolve };
};

test("a referência aguarda um save em andamento e bloqueia edições e autosave até atualizar a aba", async () => {
  const initial = "<Projeto />";
  const committed = '<Projeto><Referencia Projeto="Lib" /></Projeto>';
  // A aba veio dos arquivos recentes, sem os metadados do Explorador.
  const tab = { id: 1, path: "/a/app.projeto", saved: initial };
  const target = { workspaceId: "A", workspacePath: "app.projeto", path: "/a/app.projeto" };
  const pendingSave = deferred(), pendingMutation = deferred(), enteredMutation = deferred();
  const pendingReply = deferred(), committedMutation = deferred();
  let disk = initial;
  const io = createFileIO({
    tabs: () => [tab], activeTab: () => tab, currentText: () => tab.state.doc.toString(),
    writeFile: async (_path, source) => { await pendingSave.ready; disk = source; },
    rememberRecent() {}, renderTabs() {}, setStatus() {},
  });
  const autosave = createAutoSave({ saveTab: io.saveTab, delayMs: 1000 });
  tab.state = EditorState.create({ doc: initial, extensions: EditorState.transactionFilter.of((tr) =>
    tr.docChanged && io.fileEdits.isLocked(tab) ? [] : tr) });
  const edit = (insert) => { tab.state = tab.state.update({ changes: { from: 0, insert } }).state; };
  edit("<!-- antes -->");
  const saving = io.saveTab(1);
  const editing = io.fileEdits.editManifest(target, {
    tabs: () => [tab],
    isDirty: (tab) => tab.state.doc.toString() !== tab.saved,
    mutate: async () => {
      enteredMutation.resolve();
      await pendingMutation.ready;
      assert.equal(disk, `<!-- antes -->${initial}`);
      disk = `<!-- antes -->${committed}`;
      committedMutation.resolve();
      await pendingReply.ready;
      return { info: "updated", source: disk };
    },
    refresh: (tab, source) => {
      tab.state = tab.state.update({ changes: { from: 0, to: tab.state.doc.length, insert: source }, filter: false }).state;
      tab.saved = source;
    },
    resumeAutoSave: () => autosave.schedule(1),
  });
  edit("<!-- bloqueado durante gravação anterior -->");
  assert.equal(tab.state.doc.toString(), `<!-- antes -->${initial}`);
  pendingSave.resolve();
  await saving;
  await enteredMutation.ready;
  edit("<!-- bloqueado durante IPC -->");
  assert.equal(await autosave.flush(1), false);
  assert.equal(tab.state.doc.toString(), `<!-- antes -->${initial}`);
  pendingMutation.resolve();
  await committedMutation.ready;
  edit("<!-- bloqueado até receber a revisão gravada -->");
  assert.equal(await autosave.flush(1), false);
  assert.equal(tab.state.doc.toString(), `<!-- antes -->${initial}`);
  pendingReply.resolve();
  assert.equal(await editing, "updated");
  edit("<!-- depois -->");
  await autosave.flush(1);
  assert.equal(disk, `<!-- depois --><!-- antes -->${committed}`);
});
