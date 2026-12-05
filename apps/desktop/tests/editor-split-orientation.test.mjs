import assert from "node:assert/strict";
import test from "node:test";
import {
  createSplitOrientation,
  splitOrientationButtonState,
} from "../src/editor/split-orientation.ts";

test("editor split starts side by side and toggles to stacked", () => {
  const orientation = createSplitOrientation();
  assert.equal(orientation.current(), "side-by-side");
  assert.deepEqual(splitOrientationButtonState(orientation.current()), {
    label: "Empilhar editores",
    title: "Empilhar editores",
    pressed: false,
  });
  assert.equal(orientation.toggle(), "stacked");
  assert.deepEqual(splitOrientationButtonState(orientation.current()), {
    label: "Colocar editores lado a lado",
    title: "Colocar editores lado a lado",
    pressed: true,
  });
});

test("editor split can return side by side and closing resets its orientation", () => {
  const orientation = createSplitOrientation();
  assert.equal(orientation.toggle(), "stacked");
  assert.equal(orientation.toggle(), "side-by-side");
  orientation.toggle();
  orientation.reset();
  assert.equal(orientation.current(), "side-by-side");
});
