import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import test from "node:test";
import { FERRO_HELP_TOPICS } from "../src/help/ferro-help.ts";
import { SYNTAX_CONSTRUCT_IDS } from "../src/help/tips-catalog.ts";
import { FERRO_STDLIB_MODULES } from "../src/language/ferro-stdlib-catalog.ts";

const EXPECTED = [
  "literal.inteiro",
  "literal.real",
  "literal.cadeia",
  "literal.caracter",
  "literal.logico",
  "comentario.linha",
  "comentario.bloco",
  "vinculo.imutavel",
  "vinculo.mutavel",
  "tipo.inteiro",
  "tipo.real",
  "tipo.logico",
  "tipo.cadeia",
  "tipo.caracter",
  "tipo.vazio",
  "tipo.vetor",
  "tipo.registro",
  "tipo.enum",
  "tipo.opcao",
  "tipo.resultado",
  "io.escreva",
  "io.escreval",
  "io.leia",
  "operador.adicao",
  "operador.subtracao",
  "operador.multiplicacao",
  "operador.divisao",
  "operador.modulo",
  "operador.negacao",
  "operador.positivo",
  "operador.logico.e",
  "operador.logico.ou",
  "operador.logico.nao",
  "operador.bitwise.and",
  "operador.bitwise.or",
  "operador.bitwise.xor",
  "operador.bitwise.not",
  "operador.bitwise.shift",
  "operador.relacional.igualdade",
  "operador.relacional.desigualdade",
  "operador.relacional.ordem",
  "atribuicao.simples",
  "atribuicao.composta",
  "precedencia",
  "interpolacao",
  "operador.tentativa",
  "acesso.campo",
  "acesso.indice",
  "condicional.se",
  "condicional.senao",
  "condicional.senao_se",
  "escolha.caso",
  "escolha.coringa",
  "laco.enquanto",
  "laco.faca_enquanto",
  "laco.para",
  "laco.pare",
  "laco.continue",
  "retorno",
  "expressao_final",
  "funcao",
  "inicio",
  "parametro.tipado",
  "parametro.mutavel",
  "registro",
  "enum",
  "contrato",
  "implemente",
  "generico",
  "chamada.modulo",
  "tela.codigo",
  "vetor.literal",
  "vetor.vazio",
  "vetor.adicionar",
  "vetor.remover",
  "vetor.obter",
  "vetor.tamanho",
  "atribuicao.indice",
  "stdlib.Matematica",
  "stdlib.Texto",
  "stdlib.Tipos",
  "stdlib.Util",
  "stdlib.Calendario",
  "stdlib.Arquivos",
  "stdlib.Dialogo",
  "stdlib.AreaTransferencia",
  "stdlib.Notificacao",
  "stdlib.Telas",
  "stdlib.Json",
  "stdlib.Internet",
  "stdlib.Graficos",
  "stdlib.Teclado",
  "stdlib.Mouse",
  "stdlib.Sons",
];

test("SYNTAX_CONSTRUCT_IDS has exactly 94 ids", () => {
  assert.strictEqual(SYNTAX_CONSTRUCT_IDS.length, 94);
});

test("SYNTAX_CONSTRUCT_IDS ids are unique", () => {
  assert.strictEqual(new Set(SYNTAX_CONSTRUCT_IDS).size, SYNTAX_CONSTRUCT_IDS.length);
});

test("every EXPECTED id is in SYNTAX_CONSTRUCT_IDS", () => {
  for (const id of EXPECTED) {
    assert.strictEqual(SYNTAX_CONSTRUCT_IDS.includes(id), true, `Missing id: ${id}`);
  }
});

test("SYNTAX_CONSTRUCT_IDS has no extra ids beyond EXPECTED", () => {
  assert.strictEqual(
    SYNTAX_CONSTRUCT_IDS.every((id) => EXPECTED.includes(id)),
    true,
    "Extra ids found in SYNTAX_CONSTRUCT_IDS",
  );
});

// --- Task 2: syntax.json e snippets .fer ---

// 60 ids canônicos dos quatro primeiros grupos do spec (Fundamentos e tipos,
// Entrada e saída, Expressões e operadores, Controle de fluxo).
const FUNDAMENTAL_CONSTRUCT_IDS = [
  // Fundamentos e tipos
  "literal.inteiro",
  "literal.real",
  "literal.cadeia",
  "literal.caracter",
  "literal.logico",
  "comentario.linha",
  "comentario.bloco",
  "vinculo.imutavel",
  "vinculo.mutavel",
  "tipo.inteiro",
  "tipo.real",
  "tipo.logico",
  "tipo.cadeia",
  "tipo.caracter",
  "tipo.vazio",
  "tipo.vetor",
  "tipo.registro",
  "tipo.enum",
  "tipo.opcao",
  "tipo.resultado",
  // Entrada e saída
  "io.escreva",
  "io.escreval",
  "io.leia",
  // Expressões e operadores
  "operador.adicao",
  "operador.subtracao",
  "operador.multiplicacao",
  "operador.divisao",
  "operador.modulo",
  "operador.negacao",
  "operador.positivo",
  "operador.logico.e",
  "operador.logico.ou",
  "operador.logico.nao",
  "operador.bitwise.and",
  "operador.bitwise.or",
  "operador.bitwise.xor",
  "operador.bitwise.not",
  "operador.bitwise.shift",
  "operador.relacional.igualdade",
  "operador.relacional.desigualdade",
  "operador.relacional.ordem",
  "atribuicao.simples",
  "atribuicao.composta",
  "precedencia",
  "interpolacao",
  "operador.tentativa",
  "acesso.campo",
  "acesso.indice",
  // Controle de fluxo
  "condicional.se",
  "condicional.senao",
  "condicional.senao_se",
  "escolha.caso",
  "escolha.coringa",
  "laco.enquanto",
  "laco.faca_enquanto",
  "laco.para",
  "laco.pare",
  "laco.continue",
  "retorno",
  "expressao_final",
];

const SYNTAX_JSON_URL = new URL("../src/assets/tips/syntax.json", import.meta.url);
const SNIPPETS_DIR_URL = new URL("../src/assets/tips/snippets/", import.meta.url);
const HELP_TOPOS_DIR_URL = new URL("../src/help-assets/topicos/", import.meta.url);

const VALID_HELP_TOPICS = new Set([
  ...readdirSync(HELP_TOPOS_DIR_URL, { recursive: true })
    .filter((name) => name.endsWith(".html"))
    .map((name) => `topicos/${name.replaceAll("\\", "/")}`),
  ...FERRO_HELP_TOPICS.map((topic) => topic.id),
  ...FERRO_STDLIB_MODULES.map((module) => `ferro-lib:${module}`),
]);

function loadSyntaxTips() {
  return JSON.parse(readFileSync(SYNTAX_JSON_URL, "utf8"));
}

test("FUNDAMENTAL_CONSTRUCT_IDS lista exatamente os 60 ids dos quatro grupos", () => {
  assert.strictEqual(FUNDAMENTAL_CONSTRUCT_IDS.length, 60);
  assert.deepStrictEqual(
    [...FUNDAMENTAL_CONSTRUCT_IDS].sort(),
    [...SYNTAX_CONSTRUCT_IDS.slice(0, 60)].sort(),
  );
});

test("syntax.json contém pelo menos 91 dicas", () => {
  const tips = loadSyntaxTips();
  assert.ok(Array.isArray(tips), "syntax.json deve ser um array");
  assert.ok(tips.length >= 91, `esperava ao menos 91 dicas, encontrado ${tips.length}`);
});

test("syntax.json tem um item por construto com campos válidos", () => {
  const tips = loadSyntaxTips();
  for (const tip of tips) {
    assert.ok(
      typeof tip.id === "string" && tip.id.length > 0,
      `id inválido: ${JSON.stringify(tip)}`,
    );
    assert.ok(typeof tip.badge === "string" && tip.badge.length > 0, `badge inválido em ${tip.id}`);
    assert.ok(typeof tip.title === "string" && tip.title.length > 0, `title inválido em ${tip.id}`);
    assert.strictEqual(tip.visual, "ferro", `visual inválido em ${tip.id}`);
    assert.ok(
      typeof tip.description === "string" && tip.description.length > 0,
      `description inválida em ${tip.id}`,
    );
    assert.ok(
      typeof tip.snippet === "string" && tip.snippet.length > 0,
      `snippet inválido em ${tip.id}`,
    );
    assert.ok(Array.isArray(tip.covers) && tip.covers.length > 0, `covers inválido em ${tip.id}`);
    assert.strictEqual(tip.category, "syntax", `category inválida em ${tip.id}`);
    assert.ok(tip.snippet.endsWith(".fer"), `snippet deve terminar em .fer em ${tip.id}`);
    assert.ok(
      existsSync(new URL(tip.snippet, SNIPPETS_DIR_URL)),
      `snippet ausente: snippets/${tip.snippet} (tip ${tip.id})`,
    );
    for (const covered of tip.covers) {
      assert.ok(
        SYNTAX_CONSTRUCT_IDS.includes(covered),
        `id canônico desconhecido em ${tip.id}: ${covered}`,
      );
    }
  }
});

test("ids de dica são únicos", () => {
  const tips = loadSyntaxTips();
  const ids = tips.map((tip) => tip.id);
  assert.strictEqual(new Set(ids).size, ids.length, "ids de dica duplicados");
});

test("união de covers é exatamente a lista canônica de 91 construtos", () => {
  const tips = loadSyntaxTips();
  const covered = [...new Set(tips.flatMap((tip) => tip.covers))];
  assert.deepEqual(covered.sort(), [...SYNTAX_CONSTRUCT_IDS].sort());
});

test("nenhum covers usa id fora de SYNTAX_CONSTRUCT_IDS", () => {
  const tips = loadSyntaxTips();
  for (const tip of tips) {
    for (const covered of tip.covers) {
      assert.ok(
        SYNTAX_CONSTRUCT_IDS.includes(covered),
        `id canônico desconhecido em ${tip.id}: ${covered}`,
      );
    }
  }
});

test("todo helpTopic aponta para um tópico existente", () => {
  const tips = loadSyntaxTips();
  for (const tip of tips) {
    if (tip.helpTopic === undefined) {
      continue;
    }
    assert.ok(
      VALID_HELP_TOPICS.has(tip.helpTopic),
      `helpTopic inválido em ${tip.id}: ${tip.helpTopic}`,
    );
  }
});

test("cada módulo da biblioteca padrão tem uma dica stdlib com helpTopic próprio", () => {
  const tips = loadSyntaxTips();
  const stdlibTips = tips.filter((tip) => tip.id.startsWith("stdlib."));
  assert.strictEqual(stdlibTips.length, FERRO_STDLIB_MODULES.length);
  for (const module of FERRO_STDLIB_MODULES) {
    const matches = stdlibTips.filter((tip) => tip.id === `stdlib.${module}`);
    assert.strictEqual(matches.length, 1, `dica ausente ou duplicada: stdlib.${module}`);
    assert.strictEqual(
      matches[0].helpTopic,
      `ferro-lib:${module}`,
      `helpTopic errado em stdlib.${module}`,
    );
    assert.deepEqual(matches[0].covers, [`stdlib.${module}`]);
  }
});
