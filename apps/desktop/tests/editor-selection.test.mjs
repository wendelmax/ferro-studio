import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const editorStyles = readFileSync(new URL("../src/styles/editor.css", import.meta.url), "utf8");

test("a seleção no editor tem uma borda visível além da cor de fundo", () => {
  const selectionRule = editorStyles.match(/\.editor \.cm-editor \.cm-selectionBackground,[\s\S]*?\{([^}]+)\}/)?.[1];

  assert.ok(selectionRule, "o editor deve definir o estilo da seleção do CodeMirror");
  assert.match(selectionRule, /background:\s*var\(--editor-selection\)/);
  assert.match(selectionRule, /box-shadow:\s*inset 0 0 0 1px var\(--accent\)/);
});

test("a seleção continua com o mesmo destaque de borda quando o editor perde foco", () => {
  const selector = editorStyles.match(/([^{}]+\.cm-selectionBackground[^{}]+)\s*\{[^}]+box-shadow:[^}]+\}/)?.[1];

  assert.ok(selector, "a regra de seleção deve incluir uma borda visível");
  assert.match(selector, /\.editor \.cm-editor \.cm-selectionBackground,/);
  assert.match(selector, /\.editor \.cm-editor\.cm-focused \.cm-selectionBackground/);
});
