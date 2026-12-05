import test from "node:test";
import assert from "node:assert/strict";
import { jumpToDiagnostic } from "../src/language/diagnostics.ts";

test("diagnóstico abre seu arquivo antes de aplicar o offset", async () => {
  const actions = [];
  const open = async (file) => {
    await Promise.resolve();
    actions.push(["open", file]);
    return file !== "missing.fer";
  };
  const goTo = (offset) => actions.push(["offset", offset]);
  await jumpToDiagnostic("Regras/regra.fer", 17, open, goTo);
  await jumpToDiagnostic("missing.fer", 21, open, goTo);
  await jumpToDiagnostic(undefined, 10, open, goTo);
  assert.deepEqual(actions, [
    ["open", "Regras/regra.fer"],
    ["offset", 17],
    ["open", "missing.fer"],
    ["offset", 10],
  ]);
});
