import assert from "node:assert/strict";
import test from "node:test";
import { callContextAt } from "../src/language/signature-context.ts";

test("counts current argument after commas and ignores nested calls", () => {
  const source = "f(g(a, b), c, ";
  assert.deepEqual(callContextAt(source, source.length), { name: "f", from: 0, open: 1, argument: 2 });
  const nested = "f(g(a, ";
  assert.deepEqual(callContextAt(nested, nested.length), { name: "g", from: 2, open: 3, argument: 1 });
});

test("ignores commas and parentheses in strings and comments", () => {
  const source = 'f("a, (b)", /* , ( */ x, // ,\n';
  assert.deepEqual(callContextAt(source, source.length), { name: "f", from: 0, open: 1, argument: 2 });
});

test("keeps offsets in UTF-16 when text before the call contains non-BMP Unicode", () => {
  const source = '"🙂" + Dialogo.mensagem(42, ';
  const context = callContextAt(source, source.length);
  assert.deepEqual(context, { name: "Dialogo.mensagem", from: 7, open: 23, argument: 1 });
});

test("does not report a call when cursor is in a string, comment, or outside parentheses", () => {
  assert.equal(callContextAt('f("unfinished', 13), null);
  assert.equal(callContextAt("f(a // comment,", 15), null);
  assert.equal(callContextAt("f(a)", 4), null);
});
