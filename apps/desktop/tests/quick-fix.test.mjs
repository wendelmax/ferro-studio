import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { setDiagnostics } from "@codemirror/lint";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import {
  actionsAt,
  applyTextQuickFix,
  quickFixActions,
  quickFixContextIsCurrent,
  quickFixTitle,
  setQuickFixHandler,
} from "../src/editor/quick-fix.ts";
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
  assert.match(decorations, /actions: quickFixActions\(info\.fix, context\)/);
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

test("quick-fix de handler nomeia a função e encaminha a aba e o documento diagnosticados", () => {
  const fix = { kind: "create-handler", path: [0, 2], event: "AoClicar", handler: "btnSalvar_clicar" };
  assert.equal(quickFixTitle(fix), "Criar a função btnSalvar_clicar no código da tela");
  const applied = [];
  setQuickFixHandler((received, context, currentSource) => applied.push([received, context, currentSource]));
  const context = {
    source: "<Janela />",
    workspaceId: "ws-1",
    workspacePath: "App/Tela.design",
  };
  const [action] = quickFixActions(fix, context);
  action.apply({ state: { doc: { toString: () => "<Janela />" } } });
  assert.deepEqual(applied, [[fix, context, "<Janela />"]]);
  setQuickFixHandler(null);

  const main = readFileSync(new URL("../src/main.ts", import.meta.url), "utf8");
  assert.match(main, /quickFixContextIsCurrent\(context, currentSource, tab\)/);
  const quickFix = readFileSync(new URL("../src/editor/quick-fix.ts", import.meta.url), "utf8");
  assert.match(quickFix, /context\.tabId === tab\?\.id/);
  assert.match(quickFix, /context\.workspacePath === \(tab\?\.workspacePath \?\? tab\?\.path\)/);
  assert.match(main, /designer\.createHandler\(fix\.path\.join\("\."\), fix\.event\)/);
  assert.match(main, /if \(created\) forceLinting\(view\)/);
});

test("quick-fix encaminha o texto atual para que a IDE rejeite diagnóstico obsoleto", () => {
  const fix = { kind: "create-handler", path: [], event: "AoClicar", handler: "ok_clicar" };
  const applied = [];
  setQuickFixHandler((_received, _context, currentSource) => applied.push(currentSource));
  const [action] = quickFixActions(fix, { source: "antigo", workspaceId: "ws-1", workspacePath: "Tela.design" });
  action.apply({ state: { doc: { toString: () => "atualizado" } } });
  assert.deepEqual(applied, ["atualizado"]);
  setQuickFixHandler(null);
});

test("quick-fix rejeita texto, aba e arquivo diferentes da análise", () => {
  const context = { source: "conteúdo analisado", tabId: 8, workspaceId: "ws-1", workspacePath: "App/Tela.design" };
  const tab = { id: 8, workspaceId: "ws-1", workspacePath: "App/Tela.design" };
  assert.equal(quickFixContextIsCurrent(context, "conteúdo analisado", tab), true);
  assert.equal(quickFixContextIsCurrent(context, "conteúdo alterado", tab), false);
  assert.equal(quickFixContextIsCurrent(context, "conteúdo analisado", { ...tab, id: 9 }), false);
  assert.equal(
    quickFixContextIsCurrent(context, "conteúdo analisado", { ...tab, workspacePath: "App/Outra.design" }),
    false,
  );
});

test("quick-fix de substituição preserva título e aplica os offsets validados", () => {
  const fix = {
    kind: "replace-text",
    from: 4,
    to: 13,
    insert: "dados.nome",
    title: "Corrigir vínculo para {dados.nome}",
  };
  assert.equal(quickFixTitle(fix), fix.title);
  const transactions = [];
  applyTextQuickFix({ dispatch: (transaction) => transactions.push(transaction) }, fix);
  assert.deepEqual(transactions, [{ changes: { from: 4, to: 13, insert: "dados.nome" } }]);
  const main = readFileSync(new URL("../src/main.ts", import.meta.url), "utf8");
  assert.match(main, /applyTextQuickFix\(view, fix\)/);
  assert.match(main, /setStatus\(fix\.title, "ok"\)/);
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
