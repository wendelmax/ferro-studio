import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  FERRO_HELP_DEFAULT_TOPIC,
  FERRO_HELP_LIBRARIES,
  FERRO_HELP_TOPICS,
  filterFerroHelp,
} from "../src/help/ferro-help.ts";

test("FERRO help starts on a FERRO topic and covers all 16 FERRO libraries grouped into standard and visual", () => {
  assert.ok(FERRO_HELP_TOPICS.some((topic) => topic.id === FERRO_HELP_DEFAULT_TOPIC));
  const libNames = FERRO_HELP_LIBRARIES.map((lib) => lib.name);
  for (const expected of [
    "Matematica",
    "Texto",
    "Tipos",
    "Util",
    "Calendario",
    "Arquivos",
    "Json",
    "Internet",
    "Graficos",
    "Teclado",
    "Mouse",
    "Sons",
    "Dialogo",
    "Telas",
  ]) {
    assert.ok(libNames.includes(expected), `esperava biblioteca ${expected} na ajuda FERRO`);
  }

  const standardLibs = FERRO_HELP_LIBRARIES.filter((lib) => lib.group === "standard");
  const visualLibs = FERRO_HELP_LIBRARIES.filter((lib) => lib.group === "visual");
  assert.equal(standardLibs.length, 8);
  assert.equal(visualLibs.length, 8);
  assert.ok(!libNames.includes("UI"), "UI.* saiu da linguagem");
});

test("FERRO help covers loops and typed functions alongside core topics", () => {
  const topicIds = FERRO_HELP_TOPICS.map((topic) => topic.id);
  for (const id of [
    "ferro:visao-geral",
    "ferro:condicionais",
    "ferro:lacos",
    "ferro:funcoes",
    "ferro:opcao-resultado",
    "ferro:colecoes-tipos-compostos",
    "ferro:objetos-funcoes-estados",
    "ferro:ui-mvu",
    "ferro:telas",
  ]) {
    assert.ok(topicIds.includes(id), `esperava tópico ${id} na ajuda FERRO`);
  }
});

test("tela help documents accessibility labels and the inspector audit", () => {
  const topic = FERRO_HELP_TOPICS.find((item) => item.id === "ferro:telas");
  assert.ok(topic);
  const text = topic.paragraphs.join(" ");
  assert.match(text, /Rotulo.*Para/);
  assert.match(text, /Descricao/);
  assert.match(text, /acessibilidade/i);
});

test("a trilha explica dados, funções, resultados entre telas, estilo funcional e contratos sem prometer recursos ausentes", () => {
  const topic = FERRO_HELP_TOPICS.find((item) => item.id === "ferro:objetos-funcoes-estados");
  assert.ok(topic);
  const explanation = topic.paragraphs.join(" ");
  for (const term of [
    "registro",
    "funcao",
    "enum",
    "Telas.abrir",
    "Telas.concluir",
    "Opcao::Algum",
    "Telas.fechar",
    "map",
    "closures",
    "Java",
    "Go",
    "implementa",
  ]) {
    assert.ok(explanation.includes(term), `esperava que a trilha explicasse ${term}`);
  }
  assert.match(explanation, /não.*pureza|não garante.*pur[oa]|não impõe.*pureza/i);
  assert.ok(topic.example?.source.includes("contrato Medivel"));
  assert.ok(topic.example?.source.includes("calcular(quadrado)"));

  const exampleOnDisk = readFileSync(
    new URL("../../../crates/ferro-service/assets/exemplos-ferro/15-contratos-generics.fer", import.meta.url),
    "utf8",
  );
  assert.equal(topic.example.source.trimEnd(), exampleOnDisk.trimEnd());

  const languageIndex = readFileSync(
    new URL("../src/help-assets/topicos/linguagem_ferro/index.html", import.meta.url),
    "utf8",
  );
  assert.ok(languageIndex.includes('href="ferro:objetos-funcoes-estados"'));
  const helpRenderer = readFileSync(new URL("../src/help/help.ts", import.meta.url), "utf8");
  assert.ok(helpRenderer.includes("FERRO_HELP_TOPICS.some(({ id }) => id === href)"));
});

test("help.ts organizes navigation around FERRO without classic library menu", () => {
  const helpSource = readFileSync(new URL("../src/help/help.ts", import.meta.url), "utf8");
  assert.ok(!helpSource.includes("help-assets/bibliotecas.json"));
  assert.ok(!helpSource.includes("Bibliotecas clássicas"));
  assert.ok(helpSource.includes("Primeiros passos com Ferro"));
  assert.ok(helpSource.includes("Bibliotecas padrão"));
  assert.ok(helpSource.includes("Telas e multimídia"));
  assert.ok(helpSource.includes("Referência da sintaxe (.fer)"));
});

test("Ferro help examples use .fer syntax without classic Ferro keywords", () => {
  for (const topic of FERRO_HELP_TOPICS) {
    if (!topic.example) continue;
    assert.ok(topic.example.fileName.endsWith(".fer"));
    assert.ok(!topic.example.source.includes("programa {"));
    assert.ok(!topic.example.source.includes("inclua biblioteca"));
  }
});

test("FERRO help explains chained senao se conditionals with an example", () => {
  const topic = FERRO_HELP_TOPICS.find((item) => item.id === "ferro:condicionais");
  assert.ok(topic);
  assert.ok(topic.paragraphs.some((paragraph) => paragraph.includes("senao se")));
  assert.ok(topic.example?.source.includes("senao se"));
});

test("filterFerroHelp matches accents, library functions and topics case-insensitively", () => {
  const byOpcao = filterFerroHelp("opcao");
  assert.ok(byOpcao.topics.some((t) => t.id === "ferro:opcao-resultado"));

  const byDividir = filterFerroHelp("dividir");
  assert.ok(byDividir.libraries.some((l) => l.id === "ferro-lib:Texto"));

  const byBissexto = filterFerroHelp("bissexto");
  assert.ok(byBissexto.libraries.some((l) => l.id === "ferro-lib:Calendario"));

  const byJson = filterFerroHelp("minificar");
  assert.ok(byJson.libraries.some((l) => l.id === "ferro-lib:Json"));

  const byArquivos = filterFerroHelp("ler_linhas");
  assert.ok(byArquivos.libraries.some((l) => l.id === "ferro-lib:Arquivos"));

  const byInternet = filterFerroHelp("enviar_json");
  assert.ok(byInternet.libraries.some((l) => l.id === "ferro-lib:Internet"));

  const byGraficos = filterFerroHelp("desenhar_poligono");
  assert.ok(byGraficos.libraries.some((l) => l.id === "ferro-lib:Graficos"));

  const byTeclado = filterFerroHelp("ler_tecla");
  assert.ok(byTeclado.libraries.some((l) => l.id === "ferro-lib:Teclado"));

  const byMouse = filterFerroHelp("posicao_x");
  assert.ok(byMouse.libraries.some((l) => l.id === "ferro-lib:Mouse"));

  const bySons = filterFerroHelp("reproduzir_som");
  assert.ok(bySons.libraries.some((l) => l.id === "ferro-lib:Sons"));

  const empty = filterFerroHelp("nao-existe-xyz-123");
  assert.equal(empty.topics.length, 0);
  assert.equal(empty.libraries.length, 0);
});

test("Ajuda Ferro não oferece comparação com Rust nem referencia o botão Rust removido", () => {
  assert.equal(
    FERRO_HELP_TOPICS.some((topic) => topic.id === "ferro:ponte-rust"),
    false,
  );
  for (const topic of FERRO_HELP_TOPICS) {
    assert.equal("comparisonRows" in topic, false, `${topic.id}: não deve conter comparisonRows`);
    const text = [topic.title, topic.summary, ...topic.paragraphs, topic.example?.title ?? ""].join(" ");
    assert.doesNotMatch(
      text,
      /botão `Rust`|Rust gerado|\.rs\b|Option` e `Result` em Rust/i,
      `${topic.id}: referência obsoleta a Rust`,
    );
  }

  const helpRenderer = readFileSync(new URL("../src/help/help.ts", import.meta.url), "utf8");
  assert.doesNotMatch(helpRenderer, /comparisonRows|Rust \(\.rs\)/);

  const languageIndex = readFileSync(
    new URL("../src/help-assets/topicos/linguagem_ferro/index.html", import.meta.url),
    "utf8",
  );
  assert.doesNotMatch(languageIndex, /mostra uma tradução do seu programa para Rust/i);
});

test("telas-referencia.html cobre os 31 componentes do schema.rs e cenas.html documenta <Cena>, <Objeto> e <Propriedade>", () => {
  const schemaSource = readFileSync(new URL("../../../crates/ferro-tela/src/schema.rs", import.meta.url), "utf8");
  const componentNames = [...schemaSource.matchAll(/^\s*name:\s*"([^"]+)"/gm)].map((match) => match[1]);
  assert.equal(componentNames.length, 31, "esperava 31 componentes em schema.rs");

  const telasRefHtml = readFileSync(
    new URL("../src/help-assets/topicos/programas/telas-referencia.html", import.meta.url),
    "utf8",
  );
  for (const component of componentNames) {
    assert.ok(
      telasRefHtml.includes(`<code>${component}</code>`),
      `esperava componente ${component} documentado em telas-referencia.html`,
    );
  }
  for (const term of ["DadosExemplo", "Thickness", "Tracks", "Anchors", "Choice", "Names", "OneWay", "TwoWay"]) {
    assert.ok(telasRefHtml.includes(term), `esperava ${term} em telas-referencia.html`);
  }

  const cenasHtml = readFileSync(new URL("../src/help-assets/topicos/programas/cenas.html", import.meta.url), "utf8");
  for (const tag of ["&lt;Cena&gt;", "&lt;Objeto&gt;", "&lt;Propriedade&gt;"]) {
    assert.ok(cenasHtml.includes(tag), `esperava ${tag} em cenas.html`);
  }
  for (const attr of ["Imagem", "Retangulo", "Elipse", "Texto", "Lista", "Camada", "Rotacao", "Opacidade", "Visivel"]) {
    assert.ok(cenasHtml.includes(attr), `esperava ${attr} em cenas.html`);
  }

  const telasTopic = FERRO_HELP_TOPICS.find((item) => item.id === "ferro:telas");
  assert.ok(telasTopic);
  const telasText = telasTopic.paragraphs.join(" ");
  for (const fn of ["Telas.abrir", "Telas.concluir", "Telas.fechar"]) {
    assert.ok(telasText.includes(fn), `esperava referência cruzada a ${fn} em ferro:telas`);
  }
});
