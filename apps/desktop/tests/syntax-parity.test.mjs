import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { FERRO_STDLIB_CATALOG } from "../src/language/ferro-stdlib-catalog.ts";

const ferroLanguageTs = readFileSync(
  new URL("../src/language/ferro-language.ts", import.meta.url),
  "utf8",
);
const playgroundAppMjs = readFileSync(
  new URL("../../web-playground/app.mjs", import.meta.url),
  "utf8",
);
const constantsRs = readFileSync(
  new URL("../../../crates/ferro-frontend/src/parser/constants.rs", import.meta.url),
  "utf8",
);
const itemsRs = readFileSync(
  new URL("../../../crates/ferro-frontend/src/parser/items.rs", import.meta.url),
  "utf8",
);
const stmtRs = readFileSync(
  new URL("../../../crates/ferro-frontend/src/parser/stmt.rs", import.meta.url),
  "utf8",
);
const schemaRs = readFileSync(
  new URL("../../../crates/ferro-tela/src/schema.rs", import.meta.url),
  "utf8",
);
const telasRefHtml = readFileSync(
  new URL("../src/help-assets/topicos/programas/telas-referencia.html", import.meta.url),
  "utf8",
);

function extractStringArray(source, constName) {
  const match = source.match(
    new RegExp(`const\\s+${constName}\\s*=\\s*\\[([\\s\\S]*?)\\]\\s*as\\s+const`, "m"),
  );
  assert.ok(match, `Não foi possível localizar ${constName} em ferro-language.ts`);
  return [...match[1].matchAll(/"([a-zA-Z0-9_]+)"/g)].map((m) => m[1]);
}

function extractParserKeywords() {
  const supported = new Set();

  const topLevelMatch = constantsRs.match(/fn is_top_level_start[\s\S]*?\n\}/);
  assert.ok(topLevelMatch, "is_top_level_start não encontrado em constants.rs");
  for (const [, kw] of topLevelMatch[0].matchAll(/"([a-z_]+)"/g)) {
    supported.add(kw);
  }

  const reservedMatch = constantsRs.match(/fn is_reserved[\s\S]*?\n\}/);
  assert.ok(reservedMatch, "is_reserved não encontrado em constants.rs");
  for (const [, kw] of reservedMatch[0].matchAll(/"([a-zA-Z_]+)"/g)) {
    supported.add(kw);
  }

  for (const src of [itemsRs, stmtRs]) {
    for (const [, kw] of src.matchAll(/(?:eat_keyword|is_keyword|keyword)\("([a-z_]+)"\)/g)) {
      supported.add(kw);
    }
    for (const [, kw] of src.matchAll(/keyword\s*==\s*"([a-z_]+)"|word\s*==\s*"([a-z_]+)"/g)) {
      if (kw) supported.add(kw);
    }
    for (const [, kw1, kw2] of src.matchAll(/(?:keyword|word)\s*==\s*"([a-z_]+)"/g)) {
      if (kw1) supported.add(kw1);
      if (kw2) supported.add(kw2);
    }
  }

  if (itemsRs.includes('name == "inicio"')) {
    supported.add("inicio");
  }

  return supported;
}

function extractPlaygroundKeywordGroup() {
  const tokenReMatch = playgroundAppMjs.match(/const\s+FERRO_TOKEN_RE\s*=[\s\S]*?;/);
  assert.ok(tokenReMatch, "FERRO_TOKEN_RE não encontrado em app.mjs");
  const keywordGroupMatch = tokenReMatch[0].match(/\(\?<keyword>\\b\(\?:([^)]+)\)\\b\)/);
  assert.ok(keywordGroupMatch, "Grupo (?<keyword>...) não encontrado em FERRO_TOKEN_RE");
  return {
    tokenReSource: tokenReMatch[0],
    keywords: keywordGroupMatch[1].split("|"),
  };
}

test("FERRO_KEYWORDS e FERRO_TOKEN_RE batem com as keywords suportadas pelo parser Rust e não contêm tokens legados", () => {
  const parserKeywords = extractParserKeywords();
  const ferroKeywords = extractStringArray(ferroLanguageTs, "FERRO_KEYWORDS");
  const { tokenReSource, keywords: playgroundKeywords } = extractPlaygroundKeywordGroup();

  assert.ok(ferroKeywords.length > 0, "FERRO_KEYWORDS não pode ser vazio");
  for (const kw of ferroKeywords) {
    assert.ok(
      parserKeywords.has(kw),
      `Keyword '${kw}' em FERRO_KEYWORDS não é suportada pelo parser (constants.rs/items.rs/stmt.rs)`,
    );
    assert.ok(
      playgroundKeywords.includes(kw),
      `Keyword '${kw}' em FERRO_KEYWORDS falta em FERRO_TOKEN_RE (app.mjs)`,
    );
  }

  for (const kw of playgroundKeywords) {
    assert.ok(
      parserKeywords.has(kw),
      `Keyword '${kw}' em FERRO_TOKEN_RE (app.mjs) não é suportada pelo parser`,
    );
    assert.ok(
      ferroKeywords.includes(kw) || kw === "verdadeiro" || kw === "falso",
      `Keyword '${kw}' em FERRO_TOKEN_RE (app.mjs) não está em FERRO_KEYWORDS`,
    );
  }

  const allPlaygroundTokens = new Set(
    [...tokenReSource.matchAll(/\(\?:([^)]+)\)/g)].flatMap((m) => m[1].split("|")),
  );
  for (const legacy of ["senao_se", "faca_enquanto", "nulo", "e", "ou", "nao"]) {
    assert.equal(
      allPlaygroundTokens.has(legacy),
      false,
      `app.mjs FERRO_TOKEN_RE não deve conter token legado '${legacy}'`,
    );
  }
});

test("nenhuma assinatura em ferro-stdlib-catalog.ts usa -> vazio", () => {
  for (const mod of FERRO_STDLIB_CATALOG) {
    for (const item of mod.items) {
      assert.equal(
        item.signature.includes("-> vazio"),
        false,
        `Assinatura de ${mod.module}.${item.name} não deve conter '-> vazio': ${item.signature}`,
      );
    }
  }
});

test("todos os 31 componentes de schema.rs aparecem em telas-referencia.html", () => {
  const componentNames = [...schemaRs.matchAll(/^\s*name:\s*"([^"]+)"/gm)].map((m) => m[1]);
  assert.equal(
    componentNames.length,
    31,
    `Esperava 31 componentes em schema.rs, encontrou ${componentNames.length}`,
  );

  for (const component of componentNames) {
    assert.ok(
      telasRefHtml.includes(`<code>${component}</code>`),
      `Componente '${component}' de schema.rs falta em telas-referencia.html`,
    );
  }
});

test("os 5 tipos escalares e palavras-chave de controle têm entrada em FERRO_TOP_LEVEL_DOCS", () => {
  const docsMatch = ferroLanguageTs.match(
    /const\s+FERRO_TOP_LEVEL_DOCS:\s*Record<string,\s*FerroDocEntry>\s*=\s*\{([\s\S]*?)\n\};/,
  );
  assert.ok(docsMatch, "FERRO_TOP_LEVEL_DOCS não encontrado em ferro-language.ts");
  const docKeys = new Set(
    [...docsMatch[1].matchAll(/^\s{2}([A-Za-z0-9_]+):\s*\{/gm)].map((m) => m[1]),
  );

  const scalarTypes = ["inteiro", "real", "logico", "cadeia", "caracter"];
  const controlKeywords = [
    "funcao",
    "se",
    "senao",
    "enquanto",
    "faca",
    "para",
    "pare",
    "continue",
    "retorne",
    "caso",
    "seja",
    "mutavel",
    "registro",
    "enum",
    "contrato",
    "implemente",
    "escolha",
  ];

  for (const scalar of scalarTypes) {
    assert.ok(
      docKeys.has(scalar),
      `Tipo escalar '${scalar}' deve ter entrada em FERRO_TOP_LEVEL_DOCS`,
    );
  }
  for (const kw of controlKeywords) {
    assert.ok(docKeys.has(kw), `Palavra-chave '${kw}' deve ter entrada em FERRO_TOP_LEVEL_DOCS`);
  }
});
