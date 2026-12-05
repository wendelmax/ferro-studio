import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { setDiagnostics } from "@codemirror/lint";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import {
  actionsAt,
  quickFixActions,
  quickFixTitle,
  setQuickFixHandler,
} from "../src/editor/quick-fix.ts";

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
  const decorations = readFileSync(
    new URL("../src/editor/decorations.ts", import.meta.url),
    "utf8",
  );
  assert.match(decorations, /\{ actions: quickFixActions\(info\.fix\) \}/);
  const main = readFileSync(new URL("../src/main.ts", import.meta.url), "utf8");
  assert.match(
    main,
    /applyWorkspacePermissionFix\(\s*fileIO\.fileEdits,\s*tab\.workspaceId,\s*design,\s*fix\.module,/,
  );
  assert.match(main, /add: api\.addWorkspacePermission,/);
  const tauri = readFileSync(new URL("../src-tauri/src/lib.rs", import.meta.url), "utf8");
  assert.match(tauri, /workspace::workspace_add_permission,/);
});
