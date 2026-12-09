import assert from "node:assert/strict";
import test from "node:test";
import { sceneAlignmentGuides, sceneLogicalPoint, snapScenePoint } from "../src/designer/scene-grid.ts";

test("scene snap rounds logical positions to configured steps and clamps at zero", () => {
  assert.deepEqual(snapScenePoint({ x: 19, y: 37 }, 10), { x: 20, y: 40 });
  assert.deepEqual(snapScenePoint({ x: -2, y: 4 }, 8), { x: 0, y: 8 });
});

test("scene pointer coordinates stay logical across zoom levels", () => {
  assert.deepEqual(
    sceneLogicalPoint(
      { x: 150, y: 90 },
      { left: 50, top: 30, width: 400, height: 300 },
      { width: 800, height: 600 },
      { x: 20, y: 10 },
    ),
    { x: 180, y: 110 },
  );
});

test("scene guides identify center alignment", () => {
  assert.deepEqual(sceneAlignmentGuides({ x: 390, y: 100, width: 20, height: 30 }, { width: 800, height: 600 }), [
    "vertical",
  ]);
});
