import assert from "node:assert/strict";
import test from "node:test";

const moduleUrl = new URL("../src/run/process-arguments.ts", import.meta.url);

test("separa argumentos por espaços preservando aspas, espaços e acentos", async () => {
  const { parseProcessArguments } = await import(moduleUrl.href);
  assert.deepEqual(parseProcessArguments('olá "João Silva" 19'), ["olá", "João Silva", "19"]);
});

test("preserva argumento vazio e interpreta aspas e barras escapadas", async () => {
  const { parseProcessArguments } = await import(moduleUrl.href);
  assert.deepEqual(parseProcessArguments('"" "com \\"aspas\\"" "c:\\\\aula"'), [
    "",
    'com "aspas"',
    "c:\\aula",
  ]);
});

test("rejeita aspas não fechadas com mensagem legível", async () => {
  const { parseProcessArguments } = await import(moduleUrl.href);
  assert.throws(() => parseProcessArguments('"João Silva'), /aspas duplas não foram fechadas/i);
});

test("execution parameters are unavailable in the IDE", async () => {
  const { isPaletteCommandAvailable } = await import("../src/commands/command-palette.ts");
  const context = {
    language: "ferro-rust",
    cargoProject: false,
    cargoAvailable: false,
    canRunAsRust: false,
    runActive: false,
    paused: false,
    ferroRunPending: false,
  };
  assert.equal(isPaletteCommandAvailable("Parâmetros de execução", context), false);
  assert.equal(
    isPaletteCommandAvailable("Parâmetros de execução", { ...context, language: "rust" }),
    false,
  );
  assert.equal(
    isPaletteCommandAvailable("Parâmetros de execução", { ...context, language: null }),
    false,
  );
});
