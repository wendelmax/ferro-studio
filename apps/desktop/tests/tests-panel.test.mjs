import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { panelContentId, panelNameForKey } from "../src/layout/panel-tabs.ts";
import { ideSource } from "./support/ide-source.mjs";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const main = ideSource();
const toolbar = readFileSync(new URL("../src/run/toolbar.ts", import.meta.url), "utf8");
const runShell = readFileSync(new URL("../src/run/run-shell.ts", import.meta.url), "utf8");
const exercises = readFileSync(new URL("../src/learning/exercises.ts", import.meta.url), "utf8");

test("Tests tab keeps an honest empty state and exposes real cases only for exercises", () => {
  assert.equal(panelContentId("tests"), "tests");
  assert.match(
    html,
    /<button id="tab-tests"[^>]*role="tab"[^>]*aria-controls="tests"[^>]*><span data-icon="check-square"><\/span>Testes<\/button>/,
  );
  assert.match(html, /<section id="tests"[^>]*role="tabpanel"[^>]*aria-labelledby="tab-tests"/);
  assert.match(html, /id="tests-status"[^>]*role="status"[^>]*>Nenhum teste configurado\.<\/p>/);
  assert.match(html, /<button id="tests-run"[^>]*hidden[^>]*>Executar casos<\/button>/);
  assert.match(html, /<ul id="tests-results"[^>]*aria-label="Falhas dos casos de teste"/);
  assert.doesNotMatch(html, /runner de testes ainda não está integrado/i);
  assert.doesNotMatch(html, /\b\d+\s+(?:testes?\s+)?(?:aprovados?|falhos?|passaram?)\b/i);
  assert.match(
    toolbar,
    /button\("tab-tests"\)\.onclick\s*=\s*\(\)\s*=>\s*dependencies\.showPanel\("tests"\)/,
  );
  assert.match(main, /function renderExerciseTests\(/);
  assert.match(main, /void exercises\.grade\(exercise, documentState\.toString\(\), isCurrent\)/);
  assert.match(exercises, /\(\) => id === modalAttempt && isCurrent\(\)/);
  assert.match(main, /createRunShell\(\{[\s\S]*showPanel,/);
  assert.match(runShell, /mountRunToolbar\(\{[\s\S]*showPanel: dependencies\.showPanel/);
  assert.match(toolbar, /button\("tab-console"\)[\s\S]*button\("tab-debug"\)/);
});

test("bottom tabs support arrow, Home, and End keyboard navigation", () => {
  const names = ["console", "tests", "messages", "debug", "learning"];
  assert.equal(panelNameForKey(names, "console", "ArrowRight"), "tests");
  assert.equal(panelNameForKey(names, "tests", "ArrowLeft"), "console");
  assert.equal(panelNameForKey(names, "learning", "ArrowRight"), "console");
  assert.equal(panelNameForKey(names, "console", "ArrowLeft"), "learning");
  assert.equal(panelNameForKey(names, "debug", "Home"), "console");
  assert.equal(panelNameForKey(names, "console", "End"), "learning");
  assert.equal(panelNameForKey(names, "console", "Enter"), null);
  assert.match(main, /panelNameForKey\(bottomPanelNames, current, event\.key\)/);
});
