import assert from "node:assert/strict";
import test from "node:test";
import { workspaceContextMenuEntries } from "../src/workspace/context-menu.ts";

function callbacks(actions = [], omit = []) {
  return Object.fromEntries(["open", "properties", "createFile", "createScreen", "rename", "delete", "close", "addReference", "removeReference", "toggle", "convert"]
    .filter((key) => !omit.includes(key)).map((key) => [key, () => actions.push(key)]));
}

test("file context menu offers open, rename, and delete", () => {
  const actions = [];
  const entries = workspaceContextMenuEntries({ kind: "file", name: "main.fer", path: "main.fer" }, callbacks(actions));
  assert.deepEqual(entries.filter((entry) => entry !== "separator").map((entry) => entry.label), ["Abrir", "Renomear", "Excluir"]);
  entries.at(-1).action();
  assert.deepEqual(actions, ["delete"]);
});

test("folder context menu offers file and screen creation and expansion", () => {
  const entries = workspaceContextMenuEntries({ kind: "folder", name: "Aulas", path: "Aulas", entries: [] }, callbacks([], ["close"]));
  assert.deepEqual(entries.filter((entry) => entry !== "separator").map((entry) => entry.label), ["Novo arquivo", "Nova tela", "Expandir/recolher"]);
});

test("project context menu includes project properties and close", () => {
  const entry = { kind: "project", name: "App", path: "#programa/App", project: { kind: "file", name: "app.projeto", path: "App/app.projeto" }, info: { key: "App" }, entries: [] };
  const entries = workspaceContextMenuEntries(entry, callbacks());
  assert.deepEqual(entries.filter((item) => item !== "separator").map((item) => item.label), [
    "Propriedades do projeto", "Novo arquivo", "Nova tela", "Fechar projeto",
  ]);
});

test("screen and reference entries offer only their relevant actions", () => {
  const screen = { kind: "screen", name: "Inicio", path: "Inicio.tela", design: { kind: "file", name: "Inicio.design", path: "Inicio.design" }, code: null, duplicateCode: false, folder: null, entries: [] };
  const references = { kind: "references", name: "Referências", path: "refs", projectKey: "App", entries: [] };
  const reference = { kind: "reference", name: "Logica", path: "ref/Logica", projectKey: "App" };
  assert.deepEqual(workspaceContextMenuEntries(screen, callbacks()).filter((item) => item !== "separator").map((item) => item.label), [
    "Abrir tela", "Renomear tela", "Pôr tela em uma pasta",
  ]);
  assert.deepEqual(workspaceContextMenuEntries(references, callbacks()).map((item) => item.label), ["Adicionar referência"]);
  assert.deepEqual(workspaceContextMenuEntries(reference, callbacks()).map((item) => item === "separator" ? item : item.label), ["Abrir projeto", "separator", "Remover referência"]);
});

test("entries without relevant callbacks produce no context menu", () => {
  assert.deepEqual(workspaceContextMenuEntries({ kind: "file", name: "main.fer", path: "main.fer" }, {}), []);
});
