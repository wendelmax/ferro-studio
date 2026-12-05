import test from "node:test";
import assert from "node:assert/strict";
import { semanticSymbolLanguage } from "../src/language/semantic-symbol-actions.ts";

test("semantic symbol commands are available for Ferro", () => {
  assert.equal(semanticSymbolLanguage("ferro-rust"), "ferro-rust");
});

test("semantic symbol commands stay unavailable for Rust source", () => {
  assert.equal(semanticSymbolLanguage("rust"), null);
});
