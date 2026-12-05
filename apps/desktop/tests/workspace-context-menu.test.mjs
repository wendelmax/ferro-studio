import assert from "node:assert/strict";
import test from "node:test";
import { workspaceContextMenuEntries } from "../src/workspace/context-menu.ts";

function callbacks(actions = [], omit = []) {
  return Object.fromEntries(
    [
      "open",
      "properties",
      "createProject",
      "createFile",
      "createScreen",
      "rename",
      "delete",
      "close",
      "addReference",
      "removeReference",
      "toggle",
      "convert",
      "setInitial",
    ]
      .filter((key) => !omit.includes(key))
      .map((key) => [key, () => actions.push(key)]),
  );
}

test("file context menu offers open, rename, and delete", () => {
  const actions = [];
  const entries = workspaceContextMenuEntries(
    { kind: "file", name: "main.fer", path: "main.fer" },
    callbacks(actions),
  );
  assert.deepEqual(
    entries.filter((entry) => entry !== "separator").map((entry) => entry.label),
    ["Abrir", "Renomear", "Excluir"],
  );
  entries.at(-1).action();
  assert.deepEqual(actions, ["delete"]);
});

test("folder context menu offers file and screen creation and expansion", () => {
  const entries = workspaceContextMenuEntries(
    { kind: "folder", name: "Aulas", path: "Aulas", entries: [] },
    callbacks([], ["close"]),
  );
  assert.deepEqual(
    entries.filter((entry) => entry !== "separator").map((entry) => entry.label),
    ["Novo arquivo", "Nova tela", "Expandir/recolher"],
  );
});

test("project context menu includes project properties and close", () => {
  const entry = {
    kind: "project",
    name: "App",
    path: "#programa/App",
    project: { kind: "file", name: "app.projeto", path: "App/app.projeto" },
    info: { key: "App", kind: "desktop", isInitial: true },
    entries: [],
  };
  const entries = workspaceContextMenuEntries(entry, callbacks());
  assert.deepEqual(
    entries.filter((item) => item !== "separator").map((item) => item.label),
    ["Propriedades do projeto", "Novo arquivo", "Nova tela", "Fechar projeto"],
  );
});

test("eligible project context menu can set the project as the startup project", () => {
  const actions = [];
  const entry = {
    kind: "project",
    name: "App",
    path: "#programa/App",
    project: { kind: "file", name: "app.projeto", path: "App/app.projeto" },
    info: { key: "App", kind: "desktop", isInitial: false },
    entries: [],
  };
  const entries = workspaceContextMenuEntries(entry, callbacks(actions));
  const setInitial = entries.find(
    (item) => item !== "separator" && item.label === "Definir como projeto de partida",
  );
  assert.ok(setInitial);
  setInitial.action();
  assert.deepEqual(actions, ["setInitial"]);
});

test("libraries, the current startup project, and projects without the action cannot become startup", () => {
  const project = (kind, isInitial) => ({
    kind: "project",
    name: "App",
    path: "#programa/App",
    project: { kind: "file", name: "app.projeto", path: "App/app.projeto" },
    info: { key: "App", kind, isInitial },
    entries: [],
  });
  const labels = (entry, actions = callbacks()) =>
    workspaceContextMenuEntries(entry, actions)
      .filter((item) => item !== "separator")
      .map((item) => item.label);
  assert.ok(!labels(project("library", false)).includes("Definir como projeto de partida"));
  assert.ok(!labels(project("desktop", true)).includes("Definir como projeto de partida"));
  assert.ok(
    !labels(project("desktop", false), callbacks([], ["setInitial"])).includes(
      "Definir como projeto de partida",
    ),
  );
});

test("screen and reference entries offer only their relevant actions", () => {
  const screen = {
    kind: "screen",
    name: "Inicio",
    path: "Inicio.tela",
    design: { kind: "file", name: "Inicio.design", path: "Inicio.design" },
    code: null,
    duplicateCode: false,
    folder: null,
    entries: [],
  };
  const references = {
    kind: "references",
    name: "Referências",
    path: "refs",
    projectKey: "App",
    entries: [],
  };
  const reference = { kind: "reference", name: "Logica", path: "ref/Logica", projectKey: "App" };
  assert.deepEqual(
    workspaceContextMenuEntries(screen, callbacks())
      .filter((item) => item !== "separator")
      .map((item) => item.label),
    ["Abrir tela", "Renomear tela", "Pôr tela em uma pasta"],
  );
  assert.deepEqual(
    workspaceContextMenuEntries(references, callbacks()).map((item) => item.label),
    ["Adicionar referência"],
  );
  assert.deepEqual(
    workspaceContextMenuEntries(reference, callbacks()).map((item) =>
      item === "separator" ? item : item.label,
    ),
    ["Abrir projeto", "separator", "Remover referência"],
  );
});

test("entries without relevant callbacks produce no context menu", () => {
  assert.deepEqual(
    workspaceContextMenuEntries({ kind: "file", name: "main.fer", path: "main.fer" }, {}),
    [],
  );
});
