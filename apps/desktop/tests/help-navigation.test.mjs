import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import test from "node:test";
import * as helpCatalog from "../src/help/ferro-help.ts";
import {
  buildSyntaxTopicTree,
  createHelpHistory,
  parseInlineCodeRuns,
  resolveHelpTopicForEditor,
  tokenizeFerroCode,
} from "../src/help/help-navigation.ts";

test("help history supports back, forward, deduplication, and truncating forward stack on new visit", () => {
  const history = createHelpHistory("ferro:visao-geral");
  assert.equal(history.current(), "ferro:visao-geral");
  assert.equal(history.canBack(), false);
  assert.equal(history.canForward(), false);

  history.visit("ferro:visao-geral");
  assert.equal(history.canBack(), false);

  history.visit("ferro-lib:Texto");
  history.visit("ferro-lib:Texto.dividir");
  assert.equal(history.canBack(), true);
  assert.equal(history.canForward(), false);

  assert.equal(history.back(), "ferro-lib:Texto");
  assert.equal(history.canForward(), true);
  assert.equal(history.forward(), "ferro-lib:Texto.dividir");
  assert.equal(history.canForward(), false);

  assert.equal(history.back(), "ferro-lib:Texto");
  history.visit("ferro:telas");
  assert.equal(history.canForward(), false);
  assert.equal(history.current(), "ferro:telas");
});

test("buildSyntaxTopicTree orders language sections pedagogically with nested directories", () => {
  const tree = buildSyntaxTopicTree([
    { id: "topicos/linguagem_ferro/bibliotecas/index.html", title: "Bibliotecas" },
    { id: "topicos/linguagem_ferro/index.html", title: "Linguagem Ferro" },
    { id: "topicos/linguagem_ferro/tipos/index.html", title: "Tipos de Dados" },
    { id: "topicos/linguagem_ferro/tipos/real.html", title: "Tipo Real" },
    { id: "topicos/linguagem_ferro/tipos/inteiro.html", title: "Tipo Inteiro" },
    { id: "topicos/linguagem_ferro/declaracoes/index.html", title: "Declarações" },
    { id: "topicos/linguagem_ferro/declaracoes/variavel.html", title: "Declaração de Variáveis" },
    { id: "topicos/linguagem_ferro/declaracoes/constante.html", title: "Declaração de Constante" },
  ]);

  assert.deepEqual(
    tree.map((node) => node.title),
    ["Linguagem Ferro", "Tipos de Dados", "Declarações", "Bibliotecas"],
  );
  assert.deepEqual(
    tree[1].children.map((node) => node.title),
    ["Tipo Inteiro", "Tipo Real"],
  );
  assert.deepEqual(
    tree[2].children.map((node) => node.title),
    ["Declaração de Variáveis", "Declaração de Constante"],
  );
});

test("resolveHelpTopicForEditor resolves modules, members, enums, keywords, and builtins under cursor", () => {
  const doc = `funcao inicio() {\n    seja texto: cadeia = Texto.dividir("a,b", ",")[0];\n    seja r: Opcao<inteiro> = Opcao::Algum(1);\n    escreva(texto, r);\n}`;

  assert.equal(
    resolveHelpTopicForEditor(doc, doc.indexOf("dividir") + 2),
    "ferro-lib:Texto.dividir",
  );
  assert.equal(resolveHelpTopicForEditor(doc, doc.indexOf("Texto.") + 2), "ferro-lib:Texto");
  assert.equal(resolveHelpTopicForEditor(doc, doc.indexOf("Algum") + 2), "ferro:opcao-resultado");
  assert.equal(
    resolveHelpTopicForEditor(doc, doc.indexOf("seja") + 1),
    "topicos/linguagem_ferro/declaracoes/variavel.html",
  );
  assert.equal(
    resolveHelpTopicForEditor(doc, doc.indexOf("escreva") + 2),
    "topicos/linguagem_ferro/entrada_saida/escreva.html",
  );
  assert.equal(resolveHelpTopicForEditor(doc, doc.indexOf("funcao") + 2), "ferro:funcoes");
});

test("contrato e implemente levam à trilha de dados, funções, estados e comportamentos", () => {
  for (const word of ["contrato", "implemente"]) {
    const source = `${word} Medivel {}`;
    assert.equal(
      resolveHelpTopicForEditor(source, source.indexOf(word) + 2),
      "ferro:objetos-funcoes-estados",
    );
  }
});

test("parseInlineCodeRuns formats backtick spans safely without losing text", () => {
  assert.deepEqual(parseInlineCodeRuns("Use `seja mutavel` e `Opcao<T>`."), [
    { code: false, text: "Use " },
    { code: true, text: "seja mutavel" },
    { code: false, text: " e " },
    { code: true, text: "Opcao<T>" },
    { code: false, text: "." },
  ]);
  assert.deepEqual(parseInlineCodeRuns("Texto sem crase"), [
    { code: false, text: "Texto sem crase" },
  ]);
});

test("F1 abre ajuda de manifestos e distingue recursos do programa de bibliotecas padrão", () => {
  for (const [source, token, topic] of [
    ["<Programa>", "Programa", "ferro:programa"],
    ["<Projeto>", "Projeto", "ferro:projeto"],
    ["<Referencia>", "Referencia", "ferro:referencia"],
    ['Tipo="Biblioteca"', "Biblioteca", "ferro:bibliotecas"],
    ["Sprites.jogador", "jogador", "ferro:constante-recurso"],
    ["Arte.retrato", "Arte", "ferro:constante-recurso"],
    ["Regras.pontos", "pontos", "ferro:bibliotecas"],
    ["Texto.dividir", "dividir", "ferro-lib:Texto.dividir"],
    ["objeto.campo", "campo", null],
  ]) {
    const namespaces = [
      { name: "Sprites", functions: [], constants: ["jogador"] },
      { name: "Arte", functions: [], constants: ["retrato"] },
      { name: "Regras", functions: ["pontos"], constants: [] },
      { name: "Texto", functions: [], constants: ["dividir"] },
    ];
    assert.equal(
      resolveHelpTopicForEditor(source, source.indexOf(token) + 1, namespaces),
      topic,
      source,
    );
  }
});

test("todos os IDs da ajuda de projetos e programas resolvem para artigos HTML", () => {
  const ids = [
    "arquivo-ferro-avulso",
    "programa",
    "projeto",
    "referencia",
    "bibliotecas",
    "constante-recurso",
    "jogos-e-cli",
    "telas-referencia",
    "cenas",
  ];
  const assets = helpCatalog.FERRO_HELP_PROGRAM_ASSETS;
  assert.ok(assets, "catálogo de artigos de projetos ausente");
  assert.deepEqual(Object.keys(assets).sort(), ids.map((id) => `ferro:${id}`).sort());
  for (const asset of Object.values(assets)) {
    assert.ok(existsSync(new URL(`../src/help-assets/${asset}`, import.meta.url)), asset);
  }
});

test("tokenizeFerroCode classifies FERRO keywords, types, strings, numbers, comments, and functions", () => {
  const tokens = tokenizeFerroCode('// oi\nseja x: inteiro = 10;\nescreva("ok");');
  assert.ok(tokens.some((t) => t.kind === "comment" && t.text === "// oi"));
  assert.ok(tokens.some((t) => t.kind === "keyword" && t.text === "seja"));
  assert.ok(tokens.some((t) => t.kind === "type" && t.text === "inteiro"));
  assert.ok(tokens.some((t) => t.kind === "number" && t.text === "10"));
  assert.ok(tokens.some((t) => t.kind === "function" && t.text === "escreva"));
  assert.ok(tokens.some((t) => t.kind === "string" && t.text === '"ok"'));
});
