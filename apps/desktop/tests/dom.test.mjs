import assert from "node:assert/strict";
import { afterEach, test } from "node:test";
import { $ } from "../src/dom.ts";

const originalDocument = globalThis.document;

afterEach(() => {
  globalThis.document = originalDocument;
});

test("$ retorna o elemento quando o id existe no DOM", () => {
  const expected = { id: "status" };
  globalThis.document = {
    getElementById: (id) => (id === "status" ? expected : null),
  };

  assert.equal($("status"), expected);
});

test("$ lança erro explícito quando o id não existe no DOM", () => {
  globalThis.document = {
    getElementById: () => null,
  };

  assert.throws(() => $("elemento-inexistente"), {
    message: "Elemento #elemento-inexistente ausente no DOM",
  });
});
