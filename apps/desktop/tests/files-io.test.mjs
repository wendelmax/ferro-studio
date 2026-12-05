import assert from "node:assert/strict";
import test from "node:test";
import { detectSourceLanguage, ensureSourceExtension } from "../src/files/document-language.ts";
import { createFileIO, FILE_FILTERS } from "../src/files/io.ts";

function makeTab(overrides = {}) {
  return {
    id: 1,
    path: null,
    language: "ferro-rust",
    saved: "",
    diagnostics: [],
    symbols: [],
    state: {},
    ...overrides,
  };
}

function fixture(overrides = {}) {
  const events = [];
  let tabs = overrides.initialTabs ?? [];
  let selectedTab = overrides.selectedTab;
  const dependencies = {
    tabs: () => tabs,
    replaceTabs: (next) => {
      tabs = next;
    },
    activeTab: () => selectedTab,
    activate: (id) => events.push(["activate", id]),
    newTab: (text, path) => {
      const tab = makeTab({ id: tabs.length + 1, path, saved: text });
      tabs = [...tabs, tab];
      selectedTab = tab;
      events.push(["newTab", text, path]);
    },
    isDirty: (tab) => tab.saved !== (tab.currentText ?? tab.saved),
    readFile: async (path) => {
      events.push(["readFile", path]);
      return "arquivo";
    },
    openDialog: async () => null,
    saveDialog: async () => null,
    writeFile: async (path, text) => events.push(["writeFile", path, text]),
    writeWorkspaceFile: async (id, path, text) =>
      events.push(["writeWorkspaceFile", id, path, text]),
    currentText: () => "conteúdo atual",
    detectSourceLanguage,
    ensureSourceExtension,
    rememberRecent: (path) => events.push(["recent", path]),
    renderTabs: () => events.push(["renderTabs"]),
    setStatus: (...args) => events.push(["status", ...args]),
    afterSave: (...args) => events.push(["afterSave", ...args]),
    ...overrides.dependencies,
  };
  return { io: createFileIO(dependencies), dependencies, events, getTabs: () => tabs };
}

test("opening an existing path activates its tab without reading it again", async () => {
  const existing = makeTab({ id: 8, path: "/aula.fer" });
  const { io, events } = fixture({ initialTabs: [existing], selectedTab: existing });

  await io.openFile("/aula.fer");

  assert.deepEqual(events, [
    ["activate", 8],
    ["recent", "/aula.fer"],
  ]);
});

test("opening a file replaces the only pristine untitled tab", async () => {
  const blank = makeTab({ id: 2, path: null, saved: "" });
  const { io, events, getTabs } = fixture({ initialTabs: [blank], selectedTab: blank });

  await io.openFile("/aula.fer");

  assert.equal(
    getTabs().some((tab) => tab.id === 2),
    false,
  );
  assert.deepEqual(events, [
    ["readFile", "/aula.fer"],
    ["newTab", "arquivo", "/aula.fer"],
    ["recent", "/aula.fer"],
  ]);
});

test("canceling the open dialog does not change tabs or status", async () => {
  const tab = makeTab({ id: 3 });
  const { io, events, dependencies } = fixture({ initialTabs: [tab], selectedTab: tab });
  dependencies.openDialog = async () => null;

  await io.openFiles();

  assert.deepEqual(events, []);
});

test("refuses to open standalone Rust files and excludes them from the file picker", async () => {
  const { io, events, dependencies } = fixture();
  dependencies.openDialog = async ({ filters }) => {
    assert.ok(filters.every((filter) => !filter.extensions.includes("rs")));
    return null;
  };

  await io.openFile("/tmp/programa.rs");
  await io.openFiles();

  assert.deepEqual(events, [
    [
      "status",
      "Arquivos .rs não são suportados. Abra um arquivo .fer ou uma lição .licao.",
      "error",
    ],
  ]);
  assert.ok(FILE_FILTERS.every((filter) => !filter.extensions.includes("rs")));
});

test("saving as Ferro adds .fer and reports the language change after writing", async () => {
  const tab = makeTab({ id: 4, path: null, language: "ferro-rust", saved: "antigo" });
  const { io, events, dependencies } = fixture({ selectedTab: tab });
  dependencies.saveDialog = async (options) => {
    assert.equal(options.defaultPath, "programa.fer");
    return "/tmp/aula";
  };

  const saved = await io.save();

  assert.equal(saved, true);
  assert.equal(tab.path, "/tmp/aula.fer");
  assert.equal(tab.language, "ferro-rust");
  assert.deepEqual(
    events.map(([name]) => name),
    ["writeFile", "afterSave", "recent", "renderTabs", "status"],
  );
  assert.equal(events[0][2], "conteúdo atual");
  assert.equal(events[1][1], tab);
  assert.equal(events[1][2], "ferro-rust");
  assert.equal(events[1][3], false);
});

test("saving a workspace tab uses its workspace path", async () => {
  const tab = makeTab({
    id: 5,
    path: "src/main.fer",
    workspaceId: "workspace",
    workspacePath: "src/main.fer",
  });
  const { io, events } = fixture({ selectedTab: tab });

  const saved = await io.save();

  assert.equal(saved, true);
  assert.deepEqual(events[0], [
    "writeWorkspaceFile",
    "workspace",
    "src/main.fer",
    "conteúdo atual",
  ]);
  assert.equal(tab.workspaceId, "workspace");
});

test("failed writes keep the tab unchanged and show the error", async () => {
  const tab = makeTab({ id: 6, path: "/old.fer", language: "ferro-rust", saved: "antigo" });
  const { io, events, dependencies } = fixture({ selectedTab: tab });
  dependencies.writeFile = async () => {
    throw new Error("disco cheio");
  };

  const saved = await io.save();

  assert.equal(saved, false);
  assert.equal(tab.path, "/old.fer");
  assert.equal(tab.saved, "antigo");
  assert.deepEqual(events, [["status", "Error: disco cheio", "error"]]);
});
