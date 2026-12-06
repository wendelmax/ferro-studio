import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { setDiagnostics } from "@codemirror/lint";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { actionsAt, quickFixActions, quickFixTitle, setQuickFixHandler } from "../src/editor/quick-fix.ts";
import { applyWorkspaceReferenceFix, createFileEdits, reloadManifestDocument } from "../src/files/file-edits.ts";

test("a correção da permissão vira um botão no aviso e chama a IDE", () => {
  const fix = { kind: "add-permission", module: "Dialogo" };
  assert.equal(quickFixTitle(fix), "Adicionar a permissão Dialogo ao projeto");
  assert.equal(quickFixActions(undefined), undefined);
  const applied = [];
  setQuickFixHandler((received) => {
    applied.push(received);
  });
  const [action] = quickFixActions(fix);
  action.apply();
  assert.deepEqual(applied, [fix]);
  setQuickFixHandler(null);
});

test("Ctrl+. acha a correção sob o cursor ou na linha do cursor", () => {
  const doc = 'funcao f() {\n    Dialogo.mensagem("oi");\n}\n';
  const from = doc.indexOf("Dialogo");
  const view = { state: EditorState.create({ doc, selection: { anchor: from + 2 } }) };
  const state = view.state.update(
    setDiagnostics(view.state, [
      {
        from,
        to: from + 7,
        severity: "warning",
        message: "falta",
        actions: quickFixActions({ kind: "add-permission", module: "Dialogo" }),
      },
    ]),
  ).state;
  assert.equal(actionsAt({ state }).length, 1);
  const endOfLine = state.update({ selection: { anchor: doc.indexOf(";") } }).state;
  assert.equal(actionsAt({ state: endOfLine }).length, 1, "na mesma linha");
  const otherLine = state.update({ selection: { anchor: 0 } }).state;
  assert.equal(actionsAt({ state: otherLine }).length, 0);
  void EditorView;
});

test("Ctrl+. está no editor e a IDE grava a permissão no .projeto", () => {
  const extensions = readFileSync(new URL("../src/editor/extensions.ts", import.meta.url), "utf8");
  assert.match(extensions, /\{ key: "Mod-\.", run: \(view\) => runQuickFix\(view,/);
  const decorations = readFileSync(new URL("../src/editor/decorations.ts", import.meta.url), "utf8");
  assert.match(decorations, /\{ actions: quickFixActions\(info\.fix\) \}/);
  const main = readFileSync(new URL("../src/main.ts", import.meta.url), "utf8");
  assert.match(main, /applyWorkspacePermissionFix\(fileIO\.fileEdits, tab\.workspaceId, design, fix\.module,/);
  assert.match(main, /add: api\.addWorkspacePermission,/);
  const tauri = readFileSync(new URL("../src-tauri/src/lib.rs", import.meta.url), "utf8");
  assert.match(tauri, /workspace::workspace_add_permission,/);
});

test("quick-fix add-reference gera ação, título e está ligado ao fluxo do workspace", () => {
  const fix = { kind: "add-reference", project: "Sprites" };
  assert.equal(quickFixTitle(fix), "Adicionar referência ao projeto Sprites");
  const applied = [];
  setQuickFixHandler((received) => {
    applied.push(received);
  });
  const [action] = quickFixActions(fix);
  action.apply();
  assert.deepEqual(applied, [fix]);
  setQuickFixHandler(null);

  const doc = "Sprites.Desenhar();\n";
  const view = { state: EditorState.create({ doc, selection: { anchor: 2 } }) };
  const state = view.state.update(
    setDiagnostics(view.state, [
      {
        from: 0,
        to: 7,
        severity: "error",
        message: "referência ausente",
        actions: quickFixActions(fix),
      },
    ]),
  ).state;
  assert.equal(actionsAt({ state }).length, 1);

  const main = readFileSync(new URL("../src/main.ts", import.meta.url), "utf8");
  assert.match(main, /if \(fix\.kind === "add-reference"\)/);
  assert.match(main, /workspaceExplorer\.addReferenceForTab\(tab, fix\.project\)/);
  assert.match(main, /forceLinting\(view\)/);
  const explorer = readFileSync(new URL("../src/workspace/explorer.ts", import.meta.url), "utf8");
  assert.match(explorer, /applyWorkspaceReferenceFix\(/);
  assert.match(explorer, /add: api\.addProgramaReference,/);
});

test("applyWorkspaceReferenceFix adiciona referência com .projeto aberto e limpo e recarrega a aba", async () => {
  const fileEdits = createFileEdits();
  const initial = "<Projeto />";
  const updated = '<Projeto><Referencia Projeto="Sprites" /></Projeto>';
  const extensions = () => [
    EditorState.transactionFilter.of((tr) => (tr.docChanged && fileEdits.isLocked(manifestTab) ? [] : tr)),
  ];
  const manifestTab = {
    id: 1,
    workspaceId: "ws-1",
    workspacePath: "App/App.projeto",
    path: "/workspace/App/App.projeto",
    language: "xml",
    saved: initial,
    state: EditorState.create({ doc: initial }),
  };
  manifestTab.state = EditorState.create({ doc: initial, extensions: extensions() });

  const calls = [];
  const programaInfo = { manifestPath: "App.programa", projects: [] };
  const result = await applyWorkspaceReferenceFix(fileEdits, "ws-1", "App", "Sprites", "App/App.projeto", {
    rootPath: async (id) => {
      calls.push(["rootPath", id]);
      return "/workspace/";
    },
    add: async (id, projectKey, reference, manifestPath) => {
      calls.push(["add", id, projectKey, reference, manifestPath]);
      return { info: programaInfo, source: updated };
    },
    tabs: () => [manifestTab],
    isDirty: (tab) => tab.state.doc.toString() !== tab.saved,
    refresh: (tab, source) => {
      calls.push(["refresh", tab.id, source]);
      reloadManifestDocument(tab, source, tab.state.selection.main.head, extensions);
    },
    resumeAutoSave: (tab) => calls.push(["resumeAutoSave", tab.id]),
  });

  assert.deepEqual(result, { info: programaInfo, manifestPath: "App/App.projeto" });
  assert.equal(manifestTab.state.doc.toString(), updated);
  assert.equal(manifestTab.saved, updated);
  assert.deepEqual(calls, [
    ["rootPath", "ws-1"],
    ["add", "ws-1", "App", "Sprites", "App/App.projeto"],
    ["refresh", 1, updated],
  ]);
});

test("applyWorkspaceReferenceFix funciona quando o .projeto não está aberto em aba", async () => {
  const fileEdits = createFileEdits();
  const sourceTab = {
    id: 2,
    workspaceId: "ws-1",
    workspacePath: "App/Main.fer",
    path: "/workspace/App/Main.fer",
    saved: "",
  };
  let refreshed = false;
  const info = { manifestPath: "App.programa", projects: [] };

  const result = await applyWorkspaceReferenceFix(fileEdits, "ws-1", "App", "Sprites", "App/App.projeto", {
    rootPath: async () => "/workspace",
    add: async () => ({ info, source: '<Projeto><Referencia Projeto="Sprites" /></Projeto>' }),
    tabs: () => [sourceTab],
    isDirty: () => false,
    refresh: () => {
      refreshed = true;
    },
    resumeAutoSave: () => {},
  });

  assert.deepEqual(result, { info, manifestPath: "App/App.projeto" });
  assert.equal(refreshed, false);
});

test("applyWorkspaceReferenceFix rejeita aba suja do .projeto e retoma autosave sem mutar", async () => {
  const fileEdits = createFileEdits();
  const manifestTab = {
    id: 3,
    workspaceId: "ws-1",
    workspacePath: "App/App.projeto",
    path: "/workspace/App/App.projeto",
    saved: "<Projeto />",
    state: EditorState.create({ doc: "<Projeto><!-- editado --></Projeto>" }),
  };
  let addCalled = false;
  const resumed = [];

  await assert.rejects(
    applyWorkspaceReferenceFix(fileEdits, "ws-1", "App", "Sprites", "App/App.projeto", {
      rootPath: async () => "/workspace",
      add: async () => {
        addCalled = true;
        return { info: null, source: "" };
      },
      tabs: () => [manifestTab],
      isDirty: (tab) => tab.state.doc.toString() !== tab.saved,
      refresh: () => assert.fail("não deve recarregar aba suja"),
      resumeAutoSave: (tab) => resumed.push(tab.id),
    }),
    /Salve ou descarte as edições do \.projeto antes de alterá-lo\./,
  );

  assert.equal(addCalled, false);
  assert.deepEqual(resumed, [3]);
});

test("applyWorkspaceReferenceFix propaga erro do backend sem recarregar a aba", async () => {
  const fileEdits = createFileEdits();
  const manifestTab = {
    id: 4,
    workspaceId: "ws-1",
    workspacePath: "App/App.projeto",
    path: "/workspace/App/App.projeto",
    saved: "<Projeto />",
    state: EditorState.create({ doc: "<Projeto />" }),
  };
  let refreshed = false;

  await assert.rejects(
    applyWorkspaceReferenceFix(fileEdits, "ws-1", "App", "Sprites", "App/App.projeto", {
      rootPath: async () => "/workspace",
      add: async () => {
        throw new Error("Referência inválida");
      },
      tabs: () => [manifestTab],
      isDirty: (tab) => tab.state.doc.toString() !== tab.saved,
      refresh: () => {
        refreshed = true;
      },
      resumeAutoSave: () => {},
    }),
    /Referência inválida/,
  );

  assert.equal(refreshed, false);
});
