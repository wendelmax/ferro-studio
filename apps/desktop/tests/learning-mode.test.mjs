import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { ideSource } from "./support/ide-source.mjs";

const moduleUrl = new URL("../src/learning-mode.ts", import.meta.url);

test("a visão vem do arquivo e da prévia Rust, sem seletor de modos", async () => {
  const { learningModeFor } = await import(moduleUrl.href);
  assert.equal(learningModeFor(false, "ferro-rust"), "beginner");
  assert.equal(learningModeFor(true, "ferro-rust"), "bridge");
  assert.equal(learningModeFor(false, "rust"), "rust");
  assert.equal(learningModeFor(true, "rust"), "rust", "um .rs não tem prévia Rust");
  assert.equal(learningModeFor(false, undefined), "beginner");
});

test("a prévia Rust aberta é lembrada, e quem usava a Ponte começa com ela aberta", async () => {
  const { loadRustPreviewOpen, saveRustPreviewOpen } = await import(moduleUrl.href);
  const values = new Map();
  const storage = {
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => values.set(key, value),
  };
  assert.equal(loadRustPreviewOpen(storage), false);
  values.set("ferro.learningMode", "bridge");
  assert.equal(loadRustPreviewOpen(storage), true, "migra do seletor antigo");
  assert.equal(saveRustPreviewOpen(false, storage), true);
  assert.equal(loadRustPreviewOpen(storage), false, "a escolha nova vale sobre a antiga");
  assert.equal(loadRustPreviewOpen({ getItem: () => { throw new Error("bloqueado"); } }), false);
  assert.equal(saveRustPreviewOpen(true, { setItem: () => { throw new Error("bloqueado"); } }), false);
});

test("o botão Rust abre e fecha a prévia; não há seletor na barra nem nas configurações", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const modeShell = readFileSync(new URL("../src/learning/mode-shell.ts", import.meta.url), "utf8");
  const main = ideSource();
  assert.doesNotMatch(html, /id="titlebar-learning-mode"|id="learning-mode"|value="bridge"/);
  assert.match(html, /id="settings-rust-status"/);
  assert.match(modeShell, /\$<HTMLButtonElement>\("btn-rust"\)\.onclick = \(\) => setRustPreview\(!dependencies\.rustPreviewOpen\(\)\);/);
  assert.match(main, /applyForTab: \(tab\) => learningView\.refresh\(tab\.language\)/);
  assert.match(main, /restoreLearningMode: \(\) => \{[\s\S]*learningView\.refresh\(\);[\s\S]*renderStatusBar\(\)/);
});

test("arquivos .rs usam o editor e o executor Rust sem reescrever a fonte", () => {
  const main = ideSource();
  const modeController = readFileSync(new URL("../src/learning/mode-controller.ts", import.meta.url), "utf8");
  const rustExecution = readFileSync(new URL("../src/run/rust-execution.ts", import.meta.url), "utf8");
  assert.match(main, /checkRust: api\.rustToolchainAvailable/);
  assert.match(main, /runRustSource: api\.runRustSource/);
  assert.match(rustExecution, /dependencies\.runRustSource\(id, source, rustArgs\)/);
  const applyMode = modeController.match(/return \(mode: LearningMode,[\s\S]*?\n  \};/)?.[0];
  assert.ok(applyMode, "a atualização da visão precisa ter implementação identificável");
  assert.doesNotMatch(applyMode, /view\.dispatch|newTab\(/, "mudar a visão não edita nem troca de documento");
});
