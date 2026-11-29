import test from "node:test";
import assert from "node:assert/strict";
import { compileMenuEntries, programFileName, programLocation } from "../src/run/build-action.ts";

test("o executável vai para dist/ do projeto ou ao lado do arquivo", () => {
  assert.deepEqual(programLocation({ workspaceId: "w1", path: "/x/a.fer" }), { workspaceId: "w1" });
  assert.deepEqual(programLocation({ path: "/aula/calc.fer" }), { filePath: "/aula/calc.fer" });
  assert.deepEqual(programLocation({}), {}, "sem arquivo, a IDE pergunta a pasta");
  assert.equal(programFileName({ workspacePath: "src/principal.fer" }), "principal.fer");
  assert.equal(programFileName({ path: "C:\\aula\\calc.fer" }), "calc.fer");
  assert.equal(programFileName({ exampleName: "01-ola.fer" }), "01-ola.fer");
  assert.equal(programFileName({}), "programa.fer");
});

test("o menu Compilar segue o que está aberto", () => {
  const noop = () => {};
  const labels = (entries) => entries.filter((entry) => entry !== "separator")
    .map((entry) => [entry.label, Boolean(entry.disabled)]);
  const actions = { build: noop, release: noop, installers: noop, exportCargo: noop };
  assert.deepEqual(labels(compileMenuEntries("program", false, actions)), [
    ["Gerar executável", false], ["Lançar release…", false], ["Criar instalador…", false], ["Exportar para Rust (Cargo)", false],
  ]);
  assert.deepEqual(labels(compileMenuEntries("screen", false, actions)), [
    ["Gerar executável (abra a pasta do projeto da tela)", true],
    ["Lançar release… (abra a pasta do projeto da tela)", true],
    ["Criar instalador… (abra a pasta do projeto da tela)", true],
    ["Exportar para Rust (Cargo)", false],
  ], "uma tela solta não vira app, e o menu diz por quê");
  assert.ok(labels(compileMenuEntries("program", true, actions)).every(([, disabled]) => disabled), "durante a execução, nada");
});
