import assert from "node:assert/strict";
import test from "node:test";
import { CompletionContext } from "@codemirror/autocomplete";
import { EditorState } from "@codemirror/state";
import {
  completeFerro,
  FERRO_SYNTAX_ENTRIES,
  wordRangeAt,
} from "../../web-playground/ferro-language.mjs";
import { ferroRust } from "../src/language/ferro-language.ts";
import * as workspace from "../src/workspace/workspace-explorer.ts";

test("nomes para completar vêm das bibliotecas alcançáveis pelo projeto da aba", () => {
  const library = (name, references = [], constants = []) => ({
    key: name,
    kind: "library",
    references,
    namespace: { name, functions: [], constants },
  });
  const projects = [
    { key: "Jogo", kind: "game", references: ["Componentes"] },
    library("Componentes", ["Sprites"]),
    library("Sprites", [], ["jogador"]),
    library("NaoReferenciada"),
  ];
  assert.deepEqual(
    workspace.programaNamespaces({ projects }, "Jogo").map(({ name }) => name),
    ["Componentes", "Sprites"],
  );
  assert.deepEqual(workspace.programaNamespaces({ projects }, "Nenhum"), []);
});

test("CodeMirror completa membros das bibliotecas do programa aberto sem sobrepor builtins", () => {
  let namespaces = [
    { name: "Sprites", functions: [], constants: ["jogador"] },
    { name: "Regras", functions: ["calcular"], constants: [] },
    { name: "Texto", functions: [], constants: ["nao_existe"] },
  ];
  const language = ferroRust(() => namespaces);
  const complete = (doc) => {
    const state = EditorState.create({ doc, extensions: [language] });
    const [source] = state.languageDataAt("autocomplete", doc.length);
    return source(new CompletionContext(state, doc.length, false));
  };
  assert.deepEqual(
    complete("Sprites.")?.options.map(({ label, type }) => [label, type]),
    [["jogador", "constant"]],
  );
  assert.equal(complete("Regras.ca").from, "Regras.".length);
  assert.equal(complete("Regras.ca").options[0].apply, "calcular(");
  assert.ok(complete("Texto.").options.some(({ label }) => label === "dividir"));
  assert.ok(!complete("Texto.").options.some(({ label }) => label === "nao_existe"));
  namespaces = [{ name: "Arte", functions: [], constants: ["retrato"] }];
  assert.equal(complete("Sprites."), null);
  assert.ok(complete("Arte.").options.some(({ label }) => label === "retrato"));
});

test("CodeMirror completa os campos tipados dos objetos de uma cena", () => {
  const language = ferroRust(() => [
    {
      name: "Fase1",
      functions: [],
      constants: ["jogador"],
      members: { jogador: ["x", "y", "largura", "imagem", "vida"] },
    },
  ]);
  const doc = "Fase1.jogador.";
  const state = EditorState.create({ doc, extensions: [language] });
  const [source] = state.languageDataAt("autocomplete", doc.length);

  assert.deepEqual(
    source(new CompletionContext(state, doc.length, true))?.options.map(({ label }) => label),
    ["x", "y", "largura", "imagem", "vida"],
  );
});

const labels = (source) => completeFerro(source, source.length).map((entry) => entry.label);

test("complete Ferro keywords, types and builtins by prefix", () => {
  assert.ok(labels("escr").includes("escreval"));
  assert.ok(labels("inte").includes("inteiro"));
  assert.ok(completeFerro("escr", 4).every((entry) => entry.insertText === entry.label));
});

test("wordRangeAt keeps Resultado:: as part of the same token", () => {
  const source = "Resultado::O";
  assert.deepEqual(wordRangeAt(source, source.length), {
    start: 0,
    end: 12,
    prefix: "Resultado::O",
  });
  assert.ok(labels(source).includes("Resultado::Ok"));
});

test("completions are suppressed inside comments and strings", () => {
  assert.deepEqual(labels("// escr"), []);
  const quoted = 'escreval("escr";';
  assert.deepEqual(completeFerro(quoted, quoted.indexOf('";')), []);
});

test("completions stay suppressed inside strings that span lines", () => {
  assert.deepEqual(labels('seja s = "abc\nescr'), []);
  assert.ok(labels('seja s = "a//b"; escr').includes("escreval"));
});

test("syntax reference only advertises syntax Ferro accepts", () => {
  const entriesByLabel = new Map(FERRO_SYNTAX_ENTRIES.map((entry) => [entry.label, entry]));
  for (const invalid of ["senao_se", "faca_enquanto", "nulo", "??", "??=", "?."]) {
    assert.equal(entriesByLabel.has(invalid), false, `${invalid} não é sintaxe Ferro`);
  }
  assert.ok(entriesByLabel.has("faca"));
  assert.match(entriesByLabel.get("senao").example, /senao se/);
  assert.match(entriesByLabel.get("Opcao::Nenhum").description, /ausência/);
});

test("syntax entries cover every reference group and carry examples", () => {
  const groups = new Set(FERRO_SYNTAX_ENTRIES.map((entry) => entry.group));
  for (const group of [
    "Estrutura",
    "Declarações",
    "Tipos",
    "Controle",
    "Dados",
    "Entrada e saída",
    "Valores",
    "Operadores",
  ]) {
    assert.ok(groups.has(group), `grupo ${group} ausente`);
  }
  assert.ok(FERRO_SYNTAX_ENTRIES.some((e) => e.group === "Estrutura" && e.label === "funcao"));
  assert.ok(FERRO_SYNTAX_ENTRIES.some((e) => e.group === "Controle" && e.label === "enquanto"));
  assert.ok(
    FERRO_SYNTAX_ENTRIES.some((e) => e.group === "Entrada e saída" && e.label === "escreval"),
  );
  assert.ok(FERRO_SYNTAX_ENTRIES.some((e) => e.group === "Operadores" && e.label === "?"));
  for (const entry of FERRO_SYNTAX_ENTRIES) {
    assert.ok(entry.signature.length > 0, entry.label);
    assert.ok(entry.description.length > 0, entry.label);
    assert.ok(entry.example.length > 0, entry.label);
    assert.equal(entry.insertText, entry.label);
  }
  assert.ok(completeFerro("T", 1).length <= 12);
});
