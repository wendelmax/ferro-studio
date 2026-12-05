import assert from "node:assert/strict";
import test from "node:test";
import { diagnosticGuidance } from "../src/help/diagnostic-guidance.ts";

test("orientação usa o tópico enviado pelo diagnóstico de programa ou de ligação", () => {
  for (const [code, help_topic] of [
    ["programa.cycle", "ferro:programa"],
    ["programa.missing-reference", "ferro:referencia"],
    ["programa.invalid-resource-path", "ferro:constante-recurso"],
    ["ferro.link-missing-symbol", "ferro:bibliotecas"],
  ]) {
    assert.equal(diagnosticGuidance({ code, help_topic }, "complete")?.help_topic, help_topic);
    assert.equal(diagnosticGuidance({ code, help_topic }, "off"), null);
  }
  assert.equal(
    diagnosticGuidance({ code: "ferro.unknown-name" }, "complete")?.help_topic,
    undefined,
  );
});
