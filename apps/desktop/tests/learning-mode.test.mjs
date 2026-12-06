import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { ideSource } from "./support/ide-source.mjs";

const moduleUrl = new URL("../src/learning/learning-mode.ts", import.meta.url);

test("a visão vem do tipo de arquivo e não oferece comparação Rust", async () => {
  const { learningModeFor } = await import(moduleUrl.href);
  assert.equal(learningModeFor("ferro-rust"), "ferro");
  assert.equal(learningModeFor("rust"), "rust");
  assert.equal(learningModeFor(undefined), "ferro");
});

test("a IDE não oferece comparação Rust", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createSettingsDialog } = await import("../src/shell/settings-dialog.ts");
  createSettingsDialog(body);
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const modeShell = readFileSync(new URL("../src/learning/mode-shell.ts", import.meta.url), "utf8");
  const main = ideSource();
  assert.doesNotMatch(html, /id="titlebar-learning-mode"|id="learning-mode"|value="bridge"/);
  assert.ok(byId.get("settings-rust-status"));
  assert.doesNotMatch(html, /id="btn-rust"/);
  assert.doesNotMatch(modeShell, /btn-rust|rust-close|setRustPreview|rustPreviewOpen/);
  assert.match(main, /applyForTab: \(tab\) => learningView\.refresh\(tab\.language\)/);
  assert.match(main, /restoreLearningMode: \(\) => \{[\s\S]*learningView\.refresh\(\);[\s\S]*renderStatusBar\(\)/);
});

test("a visão vem do tipo de arquivo sem reescrever a fonte", () => {
  const main = ideSource();
  const modeController = readFileSync(new URL("../src/learning/mode-controller.ts", import.meta.url), "utf8");
  assert.match(main, /checkRust: api\.rustToolchainAvailable/);
  const applyMode = modeController.match(/return \(mode: LearningMode,[\s\S]*?\n {2}\};/)?.[0];
  assert.ok(applyMode, "a atualização da visão precisa ter implementação identificável");
  assert.doesNotMatch(applyMode, /view\.dispatch|newTab\(/, "mudar a visão não edita nem troca de documento");
});
