import test from "node:test";
import assert from "node:assert/strict";
import { createExportAction, packageNameFor } from "../src/run/export-action.ts";
import * as exports from "../src/run/export-action.ts";

function fixture(tab, generated = { code: "fn main() {}", diagnostic: null }, game = { kind: "naoJogo" }) {
  const calls = [];
  const status = [];
  const run = createExportAction({
    activeTab: () => tab,
    currentSource: () => "programa {}",
    screen: {
      handles: (t) => t.screen === true,
      exportCargo: async (t) => { calls.push(["screen", t.path]); },
    },
    exportFerroRust: async (source) => { calls.push(["ferro", source]); return generated; },
    exportCargoProject: async (name, code) => { calls.push(["cargo", name, code]); return { packageName: name, projectDir: "/x" }; },
    exportGame: async (path, source, name) => { calls.push(["jogo", path, name]); return game; },
    setStatus: (message, kind) => status.push([message, kind]),
  });
  return { run, calls, status };
}

test("a screen exports through the screen exporter", async () => {
  const f = fixture({ language: "markup", path: "/p/Tela.tela/Tela.design", screen: true });
  await f.run();
  assert.deepEqual(f.calls, [["screen", "/p/Tela.tela/Tela.design"]]);
});

test("a Ferro program exports the generated Rust as a Cargo project", async () => {
  const f = fixture({ language: "ferro-rust", path: "/p/ola.fer" });
  await f.run();
  assert.deepEqual(f.calls, [["jogo", "/p/ola.fer", "ola"], ["ferro", "programa {}"], ["cargo", "ola", "fn main() {}"]]);
  assert.equal(f.status[0][1], "ok");
});

test("a program with errors is not exported", async () => {
  const f = fixture({ language: "ferro-rust", path: "/p/ola.fer" }, { code: null, diagnostic: { message: "falta }" } });
  await f.run();
  assert.equal(f.calls.length, 2);
  assert.match(f.status[0][0], /falta \}/);
  assert.equal(f.status[0][1], "error");
});

test("Rust files are not exported", async () => {
  const f = fixture({ language: "rust", path: "/p/main.rs" });
  await f.run();
  assert.deepEqual(f.calls, []);
});

test("package names drop the extension", () => {
  assert.equal(packageNameFor({ path: "C:\\\\a\\\\soma.fer" }), "soma");
  assert.equal(packageNameFor({ path: null, exampleName: "Contador" }), "Contador");
  assert.equal(packageNameFor({ path: null }), "programa_ferro");
});

test("a game exports as a Rust project with Macroquad", async () => {
  const f = fixture(
    { language: "ferro-rust", path: "/p/Jogo/principal.fer" },
    undefined,
    { kind: "exportado", packageName: "coletor", projectDir: "/saida/coletor" },
  );
  await f.run();
  assert.deepEqual(f.calls, [["jogo", "/p/Jogo/principal.fer", "principal"]]);
  assert.match(f.status[0][0], /Macroquad/);
  assert.equal(f.status[0][1], "ok");
});

test("cancelling the game export does nothing else", async () => {
  const f = fixture({ language: "ferro-rust", path: "/p/jogo.fer" }, undefined, { kind: "cancelado" });
  await f.run();
  assert.deepEqual(f.calls, [["jogo", "/p/jogo.fer", "jogo"]]);
  assert.deepEqual(f.status, []);
});

test("uma aba de A exporta A; o comando explícito do Explorador exporta B", async () => {
  const calls = [];
  let menu;
  let explorer = "B";
  const run = exports.createProgramaExportAction({
    currentWorkspace: () => explorer,
    load: async (id) => {
      calls.push(["load", id]);
      return { name: id, manifestPath: `${id}.programa`, projects: [{ isInitial: true, kind: id === "A" ? "game" : "desktop" }] };
    },
    save: async (id) => { calls.push(["save", id]); explorer = "C"; return true; },
    exportNative: async (id, path) => { calls.push(["native", id, path]); return {kind: "cancelado"}; },
    exportWeb: async () => ({kind: "cancelado"}),
    exportWorkspace: async (id, path) => { calls.push(["workspace", id, path]); return true; },
    chooseGameTarget: (entries) => { menu = entries; },
    setStatus: () => {},
  });
  await run({ kind: "tab", workspaceId: "A" });
  await menu[0].action();
  explorer = "B";
  await run({ kind: "explorer" });
  await run({ kind: "tab", workspaceId: "A" }); // nunca cai no Explorador
  assert.deepEqual(calls, [
    ["save", "A"], ["load", "A"], ["native", "A", "A.programa"],
    ["save", "B"], ["load", "B"], ["workspace", "B", "B.programa"],
    ["save", "A"], ["load", "A"],
  ]);
});

test("programa de jogo oferece exportação nativa e Web separadas", async () => {
  const calls = [];
  let menu;
  const action = exports.createProgramaExportAction({
    currentWorkspace: () => "workspace-1",
    load: async () => ({ name: "Coletor", manifestPath: "coletor.programa", projects: [{ isInitial: true, kind: "game" }] }),
    save: async () => true,
    exportNative: async (...args) => { calls.push(["native", ...args]); return { kind: "cancelado" }; },
    exportWeb: async (...args) => { calls.push(["web", ...args]); return { kind: "cancelado" }; },
    exportWorkspace: async () => true,
    chooseGameTarget: (entries) => { menu = entries; },
    setStatus: () => {},
  });
  await action({ kind: "tab", workspaceId: "workspace-1" });
  assert.deepEqual(menu.map((entry) => entry.label), [
    "Exportar jogo para Rust (Macroquad)",
    "Exportar jogo para WebAssembly",
  ]);
  await menu[1].action();
  assert.deepEqual(calls, [["web", "workspace-1", "coletor.programa"]]);
});
