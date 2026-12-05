import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { test } from "node:test";

test("the ownership concept routes learners to its Ferro exercise instead of a Rust simulator", () => {
  const learningContent = readFileSync(
    new URL("../src/learning/learning-content.ts", import.meta.url),
    "utf8",
  );
  const learningPanel = readFileSync(new URL("../src/learning/panel.ts", import.meta.url), "utf8");
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");

  assert.match(
    learningContent,
    /id: "ownership"[\s\S]*?practiceFerroExerciseId: "ferro-16-copiar-cadeia"/,
  );
  assert.match(learningPanel, /learning-practice-open/);
  assert.doesNotMatch(learningPanel, /mountOwnershipLab|OwnershipLabHost|ownership-lab/);
  assert.doesNotMatch(html, /id="ownership-lab"|ownership-rustc|ownership-check-rustc/);
});

test("the Rust-only simulator, verifier, and fixtures are removed", () => {
  const root = new URL("../src/", import.meta.url);
  const testRoot = new URL("./fixtures/ownership/", import.meta.url);
  const integratedFiles = [
    "learning/panel.ts",
    "learning/start-page.ts",
    "commands/ide-shortcuts.ts",
    "help/help.ts",
    "shell/help-loader.ts",
    "main.ts",
    "help/ferro-help.ts",
  ];
  const integration = integratedFiles
    .map((file) => readFileSync(new URL(file, root), "utf8"))
    .join("\n");

  assert.doesNotMatch(integration, /openOwnershipLab|mountOwnershipLab|Laboratório de Ownership/);
  assert.equal(existsSync(new URL("ownership-lab.ts", root)), false);
  assert.equal(existsSync(new URL("learning/ownership-view.ts", root)), false);
  assert.equal(existsSync(new URL("learning/ownership-rustc.ts", root)), false);
  assert.equal(existsSync(testRoot), false);
});
