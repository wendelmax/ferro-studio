import assert from "node:assert/strict";
import test from "node:test";
import { structureContextMenuEntries } from "../src/designer/side-panel.ts";

test("component context menu edits properties and removes the selected component", () => {
  const actions = [];
  const row = { path: "0.1", depth: 2, tag: "Imagem", label: "imagem1 (Imagem)" };
  const entries = structureContextMenuEntries(
    row,
    () => actions.push("edit"),
    () => actions.push("remove"),
  );
  assert.deepEqual(
    entries.filter((entry) => entry !== "separator").map((entry) => entry.label),
    ["Editar propriedades de imagem1 (Imagem)", "Excluir imagem1 (Imagem)"],
  );
  entries[0].action();
  entries.at(-1).action();
  assert.deepEqual(actions, ["edit", "remove"]);
});

test("context menu offers the default event when the component has one", () => {
  const actions = [];
  const row = { path: "0", depth: 1, tag: "Botao", label: "btnSalvar (Botao)" };
  const entries = structureContextMenuEntries(
    row,
    () => actions.push("edit"),
    () => actions.push("remove"),
    ["AoClicar"],
    () => actions.push("event"),
  );
  assert.deepEqual(
    entries.filter((entry) => entry !== "separator").map((entry) => entry.label),
    [
      "Editar propriedades de btnSalvar (Botao)",
      "Criar evento AoClicar para btnSalvar (Botao)",
      "Excluir btnSalvar (Botao)",
    ],
  );
  entries[1].action();
  assert.deepEqual(actions, ["event"]);
});

test("context menu omits event creation when no default event exists", () => {
  const row = { path: "0", depth: 1, tag: "Rotulo", label: "lblStatus (Rotulo)" };
  const entries = structureContextMenuEntries(
    row,
    () => {},
    () => {},
    [],
    () => {},
  );
  assert.equal(
    entries.some((entry) => entry !== "separator" && entry.label.startsWith("Criar evento")),
    false,
  );
});

test("context menu offers every event in schema order", () => {
  const actions = [];
  const row = { path: "0", depth: 1, tag: "CaixaTexto", label: "txtNome (CaixaTexto)" };
  const entries = structureContextMenuEntries(
    row,
    () => {},
    () => {},
    ["AoAlterar", "AoConfirmar"],
    (event) => actions.push(event),
  );
  assert.deepEqual(
    entries.filter((entry) => entry !== "separator").map((entry) => entry.label),
    [
      "Editar propriedades de txtNome (CaixaTexto)",
      "Criar evento AoAlterar para txtNome (CaixaTexto)",
      "Criar evento AoConfirmar para txtNome (CaixaTexto)",
      "Excluir txtNome (CaixaTexto)",
    ],
  );
  entries[2].action();
  assert.deepEqual(actions, ["AoConfirmar"]);
});

test("root container can be edited but cannot be deleted", () => {
  const row = { path: "", depth: 0, tag: "Janela", label: "JanelaPrincipal (Janela)" };
  const entries = structureContextMenuEntries(
    row,
    () => {},
    () => {},
  );
  assert.deepEqual(
    entries.map((entry) => (entry === "separator" ? entry : entry.label)),
    ["Editar propriedades de JanelaPrincipal (Janela)"],
  );
});
