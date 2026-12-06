import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { ideSource } from "./support/ide-source.mjs";

const moduleUrl = new URL("../src/learning/learning-content.ts", import.meta.url);

test("Beginner, Ferro, Bridge e Rust mantêm o catálogo didático em Ferro", async () => {
  const { conceptsForMode } = await import(moduleUrl.href);
  const beginner = conceptsForMode("beginner");
  const ferro = conceptsForMode("ferro");
  const bridge = conceptsForMode("bridge");
  const rust = conceptsForMode("rust");

  assert.deepEqual(
    beginner.map(({ id }) => id),
    ["variables", "conditionals", "loops"],
  );
  assert.deepEqual(
    ferro.map(({ id }) => id),
    [
      "variables",
      "conditionals",
      "loops",
      "mutability",
      "ownership",
      "borrowing",
      "functions",
      "option-result",
      "collections",
      "records-enums",
    ],
  );
  assert.deepEqual(
    bridge.map(({ id }) => id),
    [
      "variables",
      "conditionals",
      "loops",
      "mutability",
      "ownership",
      "borrowing",
      "functions",
      "option-result",
      "collections",
      "records-enums",
    ],
  );
  assert.deepEqual(
    rust.map(({ id }) => id),
    ferro.map(({ id }) => id),
  );
});

test("conceitos apontam para exercícios .fer existentes", async () => {
  const { conceptsForMode } = await import(moduleUrl.href);
  const concepts = new Map(
    conceptsForMode("bridge").map(({ id, practiceFerroExerciseId }) => [id, practiceFerroExerciseId]),
  );

  assert.equal(concepts.get("variables"), "ferro-12-saudacao-cadeia");
  assert.equal(concepts.get("conditionals"), "ferro-11-par-ou-impar");
  assert.equal(concepts.get("loops"), "ferro-03-soma-ate-n");
  assert.equal(concepts.get("ownership"), "ferro-16-copiar-cadeia");
  assert.equal(concepts.get("functions"), "ferro-04-funcao-fatorial");
  assert.equal(concepts.get("option-result"), "ferro-05-divisao-segura");
  assert.equal(concepts.get("collections"), "ferro-06-filtrar-positivos");
  assert.equal(concepts.get("records-enums"), "ferro-13-registro-ponto");
});

test("cada prompt de prática combina com o enunciado real do exercício .fer associado", async () => {
  const { conceptsForMode } = await import(moduleUrl.href);
  const exercisesDir = new URL("../../../crates/ferro-service/assets/exercicios/", import.meta.url);
  const expectedTerms = new Map([
    ["variables", /nome/i],
    ["conditionals", /par|ímpar/i],
    ["loops", /1 até N/i],
    ["ownership", /cadeia|cópia/i],
    ["functions", /função/i],
    ["option-result", /divi/i],
    ["collections", /positivos/i],
    ["records-enums", /Retangulo/i],
  ]);

  for (const concept of conceptsForMode("bridge")) {
    if (!concept.practiceFerroExerciseId) continue;
    const file = `${concept.practiceFerroExerciseId.slice("ferro-".length)}.licao`;
    const definition = JSON.parse(readFileSync(new URL(file, exercisesDir), "utf8"));
    assert.equal(definition.id, concept.practiceFerroExerciseId);
    const term = expectedTerms.get(concept.id);
    assert.ok(term?.test(concept.practice), `${concept.id}: o prompt de prática trata do mesmo conceito`);
    assert.ok(term?.test(definition.statement), `${concept.id}: o exercício .fer real trata do mesmo conceito`);
  }

  const exercisesTs = readFileSync(new URL("../src/learning/exercises.ts", import.meta.url), "utf8");
  assert.ok(
    !exercisesTs.includes("pseudocódigo clássico (.por)"),
    "diálogo de exercícios não deve listar grupo legado .por",
  );
});

test("cada conceito em todos os modos tem explicação e exemplo exclusivamente em Ferro", async () => {
  const { conceptsForMode } = await import(moduleUrl.href);
  for (const mode of ["beginner", "bridge", "rust"]) {
    for (const concept of conceptsForMode(mode)) {
      assert.ok(concept.title.trim(), `${mode}/${concept.id}: título`);
      assert.ok(concept.definition.trim(), `${mode}/${concept.id}: definição`);
      assert.ok(concept.whatChanged.trim(), `${mode}/${concept.id}: o que mudou`);
      assert.ok(concept.whyItMatters.trim(), `${mode}/${concept.id}: por que importa`);
      assert.ok(concept.practice.trim(), `${mode}/${concept.id}: praticar`);
      assert.equal(concept.provenance, "manual-selection");
      assert.ok(concept.ferroExample.code.trim(), `${mode}/${concept.id}: exemplo Ferro`);
      assert.equal("rustExample" in concept, false, `${mode}/${concept.id}: sem exemplo Rust`);
      const text = [
        concept.title,
        concept.definition,
        concept.whatChanged,
        concept.whyItMatters,
        concept.practice,
      ].join(" ");
      assert.doesNotMatch(text, /\bRust\b|\blet mut\b|\bVec</i, `${mode}/${concept.id}: sem comparação com Rust`);
    }
  }
});

test("cartão Aprender apresenta seções nomeadas e renderiza o conteúdo do catálogo como texto", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const main = ideSource();
  for (const id of ["learning-what-changed", "learning-why-it-matters", "learning-practice"]) {
    assert.match(html, new RegExp(`id="${id}"`));
    assert.match(main, new RegExp(`\\$\\("${id}"\\)\\.textContent = concept\\.`));
  }
  assert.match(html, /<article class="learning-card">/);
  assert.match(html, /<h4>Código Ferro<\/h4>/);
  assert.match(html, /<h3 id="learning-title" aria-live="polite" aria-atomic="true">/);
  assert.match(html, /id="learning-practice-open"[^>]*hidden/);
  assert.match(html, /id="learning-practice-status"[^>]*role="status"/);
  assert.match(main, /exercises\.openFerroById\(exerciseId\)/);
});

test("o conceito de cadeia explica cópia de valor em Ferro", async () => {
  const { findLearningConcept } = await import(moduleUrl.href);
  const concept = findLearningConcept("ownership");
  assert.ok(concept);
  assert.match(concept.definition, /Ferro|cadeia|cópia/i);
  assert.match(concept.ferroExample.code, /seja origem/);
  assert.equal("rustExample" in concept, false);
});

test("conceitos sobre funções usam exemplos e práticas Ferro", async () => {
  const { conceptsForMode } = await import(moduleUrl.href);
  const concept = conceptsForMode("ferro").find(({ id }) => id === "borrowing");
  assert.ok(concept);
  assert.match(concept.ferroExample.code, /funcao mostrarTamanho/);
  assert.match(concept.practice, /\.fer/);
});

test("mudança de modo mantém o conceito compatível ou volta ao primeiro disponível", async () => {
  const { resolveConceptForMode } = await import(moduleUrl.href);
  assert.equal(resolveConceptForMode("bridge", "ownership").id, "ownership");
  assert.equal(resolveConceptForMode("beginner", "ownership").id, "variables");
  assert.equal(resolveConceptForMode("rust", "borrowing").id, "borrowing");
});

test("inspector Aprender oferece exemplos somente em Ferro e não sugere comparação Rust", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const main = ideSource();
  assert.match(html, /id="learning-inspector-slot"/);
  // `<section>` com nome acessível já é uma região: o `role="region"` explícito seria redundante.
  assert.match(html, /<section id="learning-panel"[^>]*aria-labelledby="learning-heading"/);
  assert.doesNotMatch(html, /id="learning-panel"[^>]*role="region"/);
  assert.match(main, /\$\("learning-inspector-slot"\)\.append\(\$\("learning-panel"\)\)/);
  assert.match(html, /Conceito selecionado manualmente/);
  assert.doesNotMatch(html, /id="learning-rust-example"|id="learning-rust-peek"|Ver em Rust/);
  assert.doesNotMatch(
    main,
    /learningContextAtSelection|rustSnippet|Rust aparece como próximo passo|Compare os conceitos.*Rust/,
  );
  assert.match(html, /Estudar um conceito não registra progresso/);
});

test("inspetor oferece pin acessível por aba sem confundir escolha manual com contexto detectado", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const main = ideSource();
  assert.match(html, /id="learning-pin"[^>]*aria-pressed="false"[^>]*disabled>Fixar tópico/);
  assert.match(main, /learningPins\?: LearningPins/);
  assert.match(main, /learningPinForMode\(\s*tab\?\.learningPins,\s*learningMode/);
  assert.match(main, /Tópico fixado — escolha manual nesta aba/);
  assert.match(main, /\$<HTMLButtonElement>\("learning-pin"\)\.onclick/);
  assert.match(main, /if \(tab && learningPinForMode\(tab\.learningPins, learningMode/);
});

test("todas as abas resolvem para o ID real de seu painel", async () => {
  const { panelContentId } = await import(new URL("../src/layout/panel-tabs.ts", import.meta.url).href);
  assert.deepEqual(["console", "messages", "debug", "learning"].map(panelContentId), [
    "console",
    "messages",
    "debug",
    "learning-panel",
  ]);
});

test("botão de exercício no painel Aprender funciona mesmo sem aba de código aberta", () => {
  const panel = readFileSync(new URL("../src/learning/panel.ts", import.meta.url), "utf8");
  assert.match(panel, /practiceButton\.disabled = learningPracticeBusy;/);
  assert.doesNotMatch(panel, /if \(!exerciseId \|\| !host\.activeTab\(\)\) return;/);
});
