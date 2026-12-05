import assert from "node:assert/strict";
import test from "node:test";
import * as workspace from "../src/workspace/workspace-explorer.ts";
import {
  explorerTree,
  programaProjectForPath,
  workspaceCloseScope,
  workspaceTabsToClose,
} from "../src/workspace/workspace-explorer.ts";

test("salvar uma nova Entrada durante Fechar projeto não fecha a aba compartilhada suja", async () => {
  const projects = [
    { key: "A", folder: "Jogos", manifestPath: "Jogos/a.projeto", startPath: "Jogos/a.fer" },
    { key: "B", folder: "Jogos", manifestPath: "Jogos/b.projeto", startPath: "Jogos/b.fer" },
  ];
  const programa = { manifestPath: "arcade.programa", projects };
  const tabs = [
    { id: 1, workspaceId: "arcade", path: "Jogos/a.projeto", dirty: true },
    { id: 2, workspaceId: "arcade", path: "Jogos/a.fer", dirty: false },
    { id: 3, workspaceId: "arcade", path: "Jogos/comum.fer", dirty: true },
  ];
  const refreshOwners = () => {
    for (const tab of tabs) tab.projectKey = programaProjectForPath(programa, tab.path)?.key;
  };
  refreshOwners();
  const saved = [];
  let savedEntry;
  const result = await workspace.closeWorkspaceTabs({
    tabs: () => tabs,
    workspaceId: "arcade",
    projectKey: "A",
    isDirty: (tab) => tab.dirty,
    save: async (tab) => {
      saved.push(tab.id);
      if (tab.id === 1) savedEntry = "Jogos/comum.fer";
      tab.dirty = false;
      return true;
    },
    commit: async () => {
      projects[0].startPath = savedEntry;
      refreshOwners();
    },
  });
  assert.deepEqual(saved, [1, 2]);
  assert.deepEqual(
    result.closing.map(({ id }) => id),
    [1, 2],
  );
  assert.deepEqual(result.remaining, [tabs[2]]);
  assert.equal(tabs[2].projectKey, "A");
  assert.equal(tabs[2].dirty, true);
});

test("Fechar programa salva e fecha a raiz inteira, incluindo arquivos sem projeto", async () => {
  const tabs = [
    { id: 1, workspaceId: "arcade", projectKey: "A", dirty: false },
    { id: 2, workspaceId: "arcade", dirty: true },
    { id: 3, workspaceId: "outro", dirty: true },
  ];
  const saved = [];
  const result = await workspace.closeWorkspaceTabs({
    tabs: () => tabs,
    workspaceId: "arcade",
    isDirty: (tab) => tab.dirty,
    save: async (tab) => {
      saved.push(tab.id);
      tab.dirty = false;
      return true;
    },
    commit: async () => {
      assert.deepEqual(saved, [1, 2]);
    },
  });
  assert.deepEqual(result.closing, tabs.slice(0, 2));
  assert.deepEqual(result.remaining, [tabs[2]]);
  assert.equal(tabs[2].dirty, true);
});

test("Fechar projeto fecha apenas as abas do projeto na raiz atual", () => {
  const tabs = [
    { id: 1, workspaceId: "a", projectKey: "App" },
    { id: 2, workspaceId: "a", projectKey: "Lib" },
    { id: 3, workspaceId: "b", projectKey: "App" },
    { id: 4, workspaceId: "a" },
    { id: 5 },
  ];
  assert.equal(workspaceCloseScope(true, "App"), "Fechar projeto");
  assert.deepEqual(
    workspaceTabsToClose(tabs, "a", "App").map(({ id }) => id),
    [1],
  );
  assert.equal(workspaceCloseScope(true), "Fechar programa");
  assert.deepEqual(
    workspaceTabsToClose(tabs, "a").map(({ id }) => id),
    [1, 2, 4],
  );
});

test("dois jogos na mesma pasta mantêm entradas individuais e não fecham arquivos compartilhados", () => {
  const paths = ["a.projeto", "b.projeto", "a.fer", "b.fer", "comum.fer"];
  const file = (path) => ({ kind: "file", name: path.split("/").pop(), path });
  const entries = [
    file("arcade.programa"),
    {
      kind: "folder",
      name: "Jogos",
      path: "Jogos",
      entries: paths.map((path) => file(`Jogos/${path}`)),
    },
  ];
  const projects = ["a", "b"].map((key) => ({
    key,
    displayName: key,
    kind: "game",
    folder: "Jogos",
    references: [],
    manifestPath: `Jogos/${key}.projeto`,
    startPath: `Jogos/${key}.fer`,
  }));
  const programa = { name: "Arcade", manifestPath: "arcade.programa", initial: "a", projects };
  const tabs = paths.map((name) => ({
    name,
    workspaceId: "arcade",
    projectKey: programaProjectForPath(programa, `Jogos/${name}`)?.key,
  }));
  assert.deepEqual(
    tabs.map(({ projectKey }) => projectKey),
    ["a", "b", "a", "b", undefined],
  );
  assert.deepEqual(
    workspaceTabsToClose(tabs, "arcade", "a").map(({ name }) => name),
    ["a.projeto", "a.fer"],
  );
  const tree = () => explorerTree("Arcade", entries, programa)[0].entries;
  assert.deepEqual(
    tree().map((entry) => [
      entry.name,
      entry.entries.filter(({ kind }) => kind === "file").map(({ name }) => name),
    ]),
    [
      ["a", ["a.fer"]],
      ["b", ["b.fer"]],
      ["Jogos", ["comum.fer"]],
    ],
  );
  projects[0].closed = true;
  assert.deepEqual(
    tree().map(({ name }) => name),
    ["b", "Jogos"],
  );
});
