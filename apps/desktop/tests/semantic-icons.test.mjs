import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import { ICON_NAMES, resolveIconName } from "../src/icons.ts";

const root = new URL("../../../", import.meta.url);

test("the icon catalog exposes common navigation and editor actions", () => {
  for (const name of [
    "refresh",
    "copy",
    "plus",
    "chevron-down",
    "chevron-left",
    "chevron-right",
    "check",
    "folder-close",
  ]) {
    assert.ok(ICON_NAMES.includes(name), `missing desktop icon: ${name}`);
    assert.equal(resolveIconName(name), name);
  }
});

test("desktop chrome uses semantic icons for glyph-only actions", async () => {
  const markup = await readFile(new URL("apps/desktop/index.html", root), "utf8");
  const cases = [
    ["btn-export-menu", "chevron-down"],
    ["workspace-refresh", "refresh"],
    ["workspace-export", "copy"],
    ["workspace-new-file", "file-plus"],
    ["workspace-close", "folder-close"],
    ["utilities-close", "window-close"],
    ["help-history-back", "chevron-left"],
    ["help-history-forward", "chevron-right"],
  ];

  for (const [id, icon] of cases) {
    const button = new RegExp(`<button\\b[^>]*\\bid="${id}"[^>]*>([\\s\\S]*?)<\\/button>`).exec(
      markup,
    )?.[1];
    assert.ok(button, `missing button ${id}`);
    assert.match(button, new RegExp(`data-icon="${icon}"`), `${id} should use ${icon}`);
  }
});

test("dynamic tabs and content trees use action and category icons", async () => {
  const files = await Promise.all(
    [
      "apps/desktop/src/state/tabs-view.ts",
      "apps/desktop/src/language/outline.ts",
      "apps/desktop/src/workspace/explorer.ts",
      "apps/desktop/src/learning/start-page.ts",
      "apps/desktop/src/learning/examples.ts",
    ].map((path) => readFile(new URL(path, root), "utf8")),
  );
  const [tabs, outline, explorer, learning, examples] = files;

  assert.match(tabs, /dependencies\.icon\("plus"\)/);
  assert.match(tabs, /dependencies\.icon\("window-close"\)/);
  assert.match(outline, /icon\(nested\.hidden \? "chevron-right" : "chevron-down"\)/);
  assert.match(explorer, /icon\(isExpanded \? "chevron-down" : "chevron-right"\)/);
  assert.match(learning, /icon\("check"\)/);
  assert.match(examples, /icon\("tree-fer"\)/);
});
