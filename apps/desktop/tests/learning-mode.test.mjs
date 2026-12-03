import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { ideSource } from "./support/ide-source.mjs";

const moduleUrl = new URL("../src/learning-mode.ts", import.meta.url);

test("a visão vem do tipo de arquivo e não oferece comparação Rust", async () => {
  const { learningModeFor } = await import(moduleUrl.href);
  assert.equal(learningModeFor("ferro-rust"), "beginner");
  assert.equal(learningModeFor("rust"), "rust");
  assert.equal(learningModeFor(undefined), "beginner");
});

test("a IDE não oferece comparação Rust", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const modeShell = readFileSync(new URL("../src/learning/mode-shell.ts", import.meta.url), "utf8");
  const main = ideSource();
  assert.doesNotMatch(html, /id="titlebar-learning-mode"|id="learning-mode"|value="bridge"/);
  assert.match(html, /id="settings-rust-status"/);
  assert.doesNotMatch(html, /id="btn-rust"/);
  assert.doesNotMatch(modeShell, /btn-rust|rust-close|setRustPreview|rustPreviewOpen/);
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
