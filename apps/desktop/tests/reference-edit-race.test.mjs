import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { EditorState } from "@codemirror/state";
import { createAutoSave } from "../src/editor/auto-save.ts";
import * as fileEdits from "../src/files/file-edits.ts";
import { createFileIO } from "../src/files/io.ts";
import { apiSource } from "./support/ide-source.mjs";

const deferred = () => {
  let resolve;
  const ready = new Promise((done) => {
    resolve = done;
  });
  return { ready, resolve };
};

test("adicionar e remover enviam ao backend o caminho bloqueado pelo Explorador", () => {
  const explorer = readFileSync(new URL("../src/workspace/explorer.ts", import.meta.url), "utf8");
  const api = apiSource();
  for (const [wrapper, command] of [
    ["addProgramaReference", "workspace_add_reference"],
    ["removeProgramaReference", "workspace_remove_reference"],
  ]) {
    assert.match(
      explorer,
      new RegExp(`${wrapper}\\(id, projectKey, reference, target\\.workspacePath\\)`),
    );
    assert.match(
      api,
      new RegExp(
        `"${command}",\\s*\\{\\s*workspaceId,\\s*projectKey,\\s*reference,\\s*manifestPath,?\\s*\\}`,
      ),
    );
  }
});

test("permissão bloqueia a referência no manifesto certo e o reload conserva a proteção", async () => {
  const coordinator = fileEdits.createFileEdits();
  const unrelated = { path: "/a/b.outro.projeto", saved: "antes", dirty: true };
  const target = {
    workspaceId: "A",
    path: "/a/tela/app.projeto",
    workspacePath: "tela/app.projeto",
    saved: "<Projeto />",
  };
  const extensions = () => [
    EditorState.transactionFilter.of((tr) =>
      tr.docChanged && coordinator.isLocked(target) ? [] : tr,
    ),
  ];
  target.state = EditorState.create({ doc: target.saved, extensions: extensions() });
  const deps = {
    tabs: () => [unrelated, target],
    isDirty: (tab) => !!tab.dirty,
    refresh: (tab, source) =>
      fileEdits.reloadManifestDocument(tab, source, tab.state.selection.main.head, extensions),
    resumeAutoSave: () => {},
  };
  const change = (text) => {
    target.state = target.state.update({ changes: { from: 0, insert: text } }).state;
  };
  const entered = deferred(),
    reply = deferred();
  const permission = fileEdits.applyWorkspacePermissionFix(
    coordinator,
    "A",
    "tela/Inicio.design",
    "Dialogo",
    {
      ...deps,
      resolve: async () => ({ path: target.path, relativePath: target.workspacePath }),
      add: async (_id, _design, _module, expected) => {
        assert.equal(expected, target.workspacePath);
        entered.resolve();
        return reply.ready;
      },
    },
  );
  await entered.ready;
  change("<!-- bloqueado -->");
  assert.equal(target.state.doc.toString(), "<Projeto />");
  await assert.rejects(
    coordinator.editManifest(target, { ...deps, mutate: () => assert.fail("mutação concorrente") }),
    /atualizado/,
  );
  const permitted = '<Projeto Permissoes="Dialogo" />';
  reply.resolve({ manifestPath: target.workspacePath, source: permitted });
  assert.equal(await permission, target.workspacePath);
  assert.equal(target.state.doc.toString(), permitted);
  const referenceEntered = deferred(),
    referenceReply = deferred();
  const ref = coordinator.editManifest(target, {
    ...deps,
    mutate: async () => {
      change("<!-- continua bloqueado -->");
      assert.equal(target.state.doc.toString(), permitted);
      referenceEntered.resolve();
      await referenceReply.ready;
      return { info: true, source: permitted };
    },
  });
  await referenceEntered.ready;
  await assert.rejects(
    fileEdits.applyWorkspacePermissionFix(coordinator, "A", "tela/Inicio.design", "Dialogo", {
      ...deps,
      resolve: async () => ({ path: target.path, relativePath: target.workspacePath }),
      add: () => assert.fail("correção concorrente"),
    }),
    /atualizado/,
  );
  referenceReply.resolve();
  await ref;
});

test("a referência aguarda um save em andamento e bloqueia edições e autosave até atualizar a aba", async () => {
  const initial = "<Projeto />";
  const committed = '<Projeto><Referencia Projeto="Lib" /></Projeto>';
  // A aba veio dos arquivos recentes, sem os metadados do Explorador.
  const tab = { id: 1, path: "/a/app.projeto", saved: initial };
  const target = { workspaceId: "A", workspacePath: "app.projeto", path: "/a/app.projeto" };
  const pendingSave = deferred(),
    pendingMutation = deferred(),
    enteredMutation = deferred();
  const pendingReply = deferred(),
    committedMutation = deferred();
  let disk = initial;
  const io = createFileIO({
    tabs: () => [tab],
    activeTab: () => tab,
    currentText: () => tab.state.doc.toString(),
    writeFile: async (_path, source) => {
      await pendingSave.ready;
      disk = source;
    },
    rememberRecent() {},
    renderTabs() {},
    setStatus() {},
  });
  const autosave = createAutoSave({ saveTab: io.saveTab, delayMs: 1000 });
  tab.state = EditorState.create({
    doc: initial,
    extensions: EditorState.transactionFilter.of((tr) =>
      tr.docChanged && io.fileEdits.isLocked(tab) ? [] : tr,
    ),
  });
  const edit = (insert) => {
    tab.state = tab.state.update({ changes: { from: 0, insert } }).state;
  };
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
      tab.state = tab.state.update({
        changes: { from: 0, to: tab.state.doc.length, insert: source },
        filter: false,
      }).state;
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
