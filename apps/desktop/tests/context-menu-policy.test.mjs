import assert from "node:assert/strict";
import test from "node:test";
import {
  installDesktopContextMenuPolicy,
  isEditableContextTarget,
} from "../src/shell/context-menu.ts";

function targetFor(selectorMatches) {
  return { closest: (selector) => (selectorMatches ? { selector } : null) };
}

test("native context actions are kept for editable controls", () => {
  assert.equal(isEditableContextTarget(targetFor(true)), true);
});

test("native browser context menu is not kept for other app surfaces", () => {
  assert.equal(isEditableContextTarget(targetFor(false)), false);
  assert.equal(isEditableContextTarget(null), false);
});

test("desktop policy suppresses browser navigation menus but keeps editing menus", () => {
  let listener;
  installDesktopContextMenuPolicy({
    addEventListener: (_type, callback) => {
      listener = callback;
    },
  });
  let prevented = 0;
  listener({ target: targetFor(false), preventDefault: () => prevented++ });
  listener({ target: targetFor(true), preventDefault: () => prevented++ });
  assert.equal(prevented, 1);
});
