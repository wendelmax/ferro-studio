import assert from "node:assert/strict";
import test from "node:test";
import { structureContextMenuEntries } from "../src/designer/side-panel.ts";

test("component context menu edits properties and removes the selected component", () => {
  const actions = [];
  const row = { path: "0.1", depth: 2, tag: "Imagem", label: "imagem1 (Imagem)" };
  const entries = structureContextMenuEntries(row, () => actions.push("edit"), () => actions.push("remove"));
  assert.deepEqual(entries.filter((entry) => entry !== "separator").map((entry) => entry.label), [
    "Editar propriedades de imagem1 (Imagem)", "Excluir imagem1 (Imagem)",
  ]);
  entries[0].action();
  entries.at(-1).action();
  assert.deepEqual(actions, ["edit", "remove"]);
});

test("root container can be edited but cannot be deleted", () => {
  const row = { path: "", depth: 0, tag: "Janela", label: "JanelaPrincipal (Janela)" };
  const entries = structureContextMenuEntries(row, () => {}, () => {});
  assert.deepEqual(entries.map((entry) => entry === "separator" ? entry : entry.label), [
    "Editar propriedades de JanelaPrincipal (Janela)",
  ]);
});
