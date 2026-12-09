import assert from "node:assert/strict";
import test from "node:test";
import { createDomEnvironment } from "./support/dom-env.mjs";

test("refactor dialog exposes a safe before/after preview and explicit apply/cancel actions", async () => {
  const { body, byId } = createDomEnvironment();
  const { createRefactorDialog } = await import("../src/editor/refactor-dialog.ts");
  const dialog = createRefactorDialog(body);
  assert.equal(dialog.getAttribute("aria-labelledby"), "refactor-preview-title");
  assert.ok(byId.get("refactor-preview-before"));
  assert.ok(byId.get("refactor-preview-after"));
  assert.equal(byId.get("refactor-preview-apply").type, "button");
  assert.equal(byId.get("refactor-preview-cancel").type, "button");
});
