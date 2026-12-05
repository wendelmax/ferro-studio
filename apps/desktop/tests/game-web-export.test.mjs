import assert from "node:assert/strict";
import test from "node:test";
import { createGameWebExportAction } from "../src/run/game-web-export.ts";

function fixture(
  initialKind = "game",
  result = { kind: "exportado", packageName: "jogo", projectDir: "/out" },
) {
  const calls = [];
  const action = createGameWebExportAction({
    currentWorkspace: () => "workspace",
    load: async (id) => {
      calls.push(["load", id]);
      return { manifestPath: "jogo.programa", projects: [{ isInitial: true, kind: initialKind }] };
    },
    save: async (id) => {
      calls.push(["save", id]);
      return true;
    },
    exportWeb: async (id, path) => {
      calls.push(["web", id, path]);
      return result;
    },
    setStatus: (message, kind) => calls.push(["status", message, kind]),
  });
  return { action, calls };
}

test("exporta jogo para WebAssembly sem acessar geradores Rust/Cargo", async () => {
  const f = fixture();
  await f.action();
  assert.deepEqual(f.calls, [
    ["save", "workspace"],
    ["load", "workspace"],
    ["web", "workspace", "jogo.programa"],
    [
      "status",
      'Jogo "jogo" exportado para WebAssembly em /out. Sirva a pasta dist/ por HTTP para jogar.',
      "ok",
    ],
  ]);
});

test("não exporta projetos que não sejam jogos", async () => {
  const f = fixture("desktop");
  await f.action();
  assert.deepEqual(f.calls, [
    ["save", "workspace"],
    ["load", "workspace"],
  ]);
});
