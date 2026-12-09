import assert from "node:assert/strict";
import test from "node:test";
import { createScreenEventNavigator } from "../src/designer/screen-event-navigation.ts";

const ref = (path, from) => ({ handler: "onClick", event: "AoClicar", path, from, to: from + 7 });

test("navigates to the exact event span for a unique code reference", async () => {
  const selected = [];
  const navigate = createScreenEventNavigator({
    resolveName: async () => "onClick",
    references: async () => [ref([0, 1], 20)],
    openDesign: async () => true,
    select: async (...args) => {
      selected.push(args);
      return true;
    },
    choose: async () => null,
  });
  assert.equal(await navigate("code", 4, "design", () => true, "ws", "screen.design"), "navigated");
  assert.deepEqual(selected, [[[0, 1], "design", { from: 20, to: 27 }]]);
});

test("offers a choice for duplicate handler references", async () => {
  const refs = [ref([0], 12), ref([1], 42)];
  let offered;
  const navigate = createScreenEventNavigator({
    resolveName: async () => "onClick",
    references: async () => refs,
    openDesign: async () => true,
    select: async () => true,
    choose: async (choices) => {
      offered = choices;
      return choices[1];
    },
  });
  assert.equal(await navigate("code", 0, "design", () => true, "ws", "screen.design"), "navigated");
  assert.equal(offered.length, 2);
});

test("ignores a pending result after the code buffer becomes stale", async () => {
  let finish;
  const navigate = createScreenEventNavigator({
    resolveName: () =>
      new Promise((resolve) => {
        finish = resolve;
      }),
    references: async () => [ref([0], 1)],
    openDesign: async () => true,
    select: async () => assert.fail("stale result must not select"),
    choose: async () => null,
  });
  let current = true;
  const pending = navigate("code", 0, "design", () => current, "ws", "screen.design");
  current = false;
  finish("onClick");
  assert.equal(await pending, "stale");
});
