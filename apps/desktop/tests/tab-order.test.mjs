import test from "node:test";
import assert from "node:assert/strict";
import { moveTab, tabsToClose, withPinnedFirst } from "../src/state/tab-order.ts";

const ids = (tabs) => tabs.map((tab) => tab.id);

test("drag moves a tab before or after another", () => {
  const tabs = [{ id: 1 }, { id: 2 }, { id: 3 }, { id: 4 }];
  assert.deepEqual(ids(moveTab(tabs, 1, 3, true)), [2, 3, 1, 4]);
  assert.deepEqual(ids(moveTab(tabs, 4, 2, false)), [1, 4, 2, 3]);
  assert.deepEqual(ids(moveTab(tabs, 2, 2, false)), [1, 2, 3, 4]);
  assert.deepEqual(ids(moveTab(tabs, 9, 2, false)), [1, 2, 3, 4]);
});

test("pinned tabs stay on the left", () => {
  const tabs = [{ id: 1, pinned: true }, { id: 2 }, { id: 3 }];
  assert.deepEqual(ids(moveTab(tabs, 3, 1, false)), [1, 3, 2]);
  assert.deepEqual(ids(moveTab(tabs, 1, 3, true)), [1, 2, 3]);
  assert.deepEqual(ids(withPinnedFirst([{ id: 1 }, { id: 2, pinned: true }])), [2, 1]);
});

test("close scopes skip pinned tabs", () => {
  const tabs = [{ id: 1, pinned: true }, { id: 2, dirty: true }, { id: 3 }, { id: 4 }];
  const dirty = (tab) => Boolean(tab.dirty);
  assert.deepEqual(tabsToClose(tabs, 3, "others", dirty), [2, 4]);
  assert.deepEqual(tabsToClose(tabs, 2, "right", dirty), [3, 4]);
  assert.deepEqual(tabsToClose(tabs, 4, "saved", dirty), [3, 4]);
  assert.deepEqual(tabsToClose(tabs, 4, "all", dirty), [2, 3, 4]);
});
