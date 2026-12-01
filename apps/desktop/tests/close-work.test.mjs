import test from "node:test";
import assert from "node:assert/strict";
import { workspaceCloseScope, workspaceTabsToClose, explorerTree, programaProjectForPath } from "../src/workspace-explorer.ts";

test("Fechar projeto fecha apenas as abas do projeto na raiz atual", () => {
  const tabs = [
    { id: 1, workspaceId: "a", projectKey: "App" },
    { id: 2, workspaceId: "a", projectKey: "Lib" },
    { id: 3, workspaceId: "b", projectKey: "App" },
    { id: 4, workspaceId: "a" },
    { id: 5 },
  ];
  assert.equal(workspaceCloseScope(true, "App"), "Fechar projeto");
  assert.deepEqual(workspaceTabsToClose(tabs, "a", "App").map(({ id }) => id), [1]);
  assert.equal(workspaceCloseScope(true), "Fechar programa");
  assert.deepEqual(workspaceTabsToClose(tabs, "a").map(({ id }) => id), [1, 2, 4]);
});

test("dois jogos na mesma pasta mantêm entradas individuais e não fecham arquivos compartilhados", () => {
  const paths = ["a.projeto", "b.projeto", "a.fer", "b.fer", "comum.fer"];
  const file = (path) => ({ kind: "file", name: path.split("/").pop(), path });
  const entries = [file("arcade.programa"), { kind: "folder", name: "Jogos", path: "Jogos",
    entries: paths.map((path) => file(`Jogos/${path}`)) }];
  const projects = ["a", "b"].map((key) => ({
    key, displayName: key, kind: "game", folder: "Jogos", references: [],
    manifestPath: `Jogos/${key}.projeto`, startPath: `Jogos/${key}.fer`,
  }));
  const programa = { name: "Arcade", manifestPath: "arcade.programa", initial: "a", projects };
  const tabs = paths.map((name) => ({
    name, workspaceId: "arcade", projectKey: programaProjectForPath(programa, `Jogos/${name}`)?.key,
  }));
  assert.deepEqual(tabs.map(({ projectKey }) => projectKey), ["a", "b", "a", "b", undefined]);
  assert.deepEqual(workspaceTabsToClose(tabs, "arcade", "a").map(({ name }) => name), ["a.projeto", "a.fer"]);
  const tree = () => explorerTree("Arcade", entries, programa)[0].entries;
  assert.deepEqual(tree().map((entry) => [entry.name, entry.entries.filter(({ kind }) => kind === "file").map(({ name }) => name)]),
    [["a", ["a.fer"]], ["b", ["b.fer"]], ["Jogos", ["comum.fer"]]]);
  projects[0].closed = true;
  assert.deepEqual(tree().map(({ name }) => name), ["b", "Jogos"]);
});
