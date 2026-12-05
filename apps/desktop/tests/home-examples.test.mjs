import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { nextHomeView } from "../src/learning/home-view-state.ts";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const startPage = readFileSync(new URL("../src/learning/start-page.ts", import.meta.url), "utf8");

test("home examples tab controls its own accessible panel", () => {
  assert.match(html, /id="home-view-start"[^>]*aria-selected="true"/);
  assert.match(
    html,
    /id="home-view-examples"[^>]*role="tab"[^>]*aria-controls="home-examples"[^>]*data-home-view="examples"/,
  );
  assert.match(
    html,
    /id="home-examples"[^>]*role="tabpanel"[^>]*aria-labelledby="home-view-examples"/,
  );
  assert.match(html, /data-example-search/);
  assert.match(html, /data-example-open/);
});

test("home always opens on Começar without restoring a learning view", () => {
  assert.match(startPage, /showView\("start"\)/);
  assert.doesNotMatch(startPage, /localStorage\.(?:getItem|setItem)\("ferro\.home-view"/);
});

test("home tabs navigate cyclically with left and right arrows", () => {
  assert.equal(nextHomeView("learn", "right"), "examples");
  assert.equal(nextHomeView("examples", "right"), "start");
  assert.equal(nextHomeView("start", "left"), "examples");
});

test("home and IDE expose independent root-scoped example browsers", () => {
  const roots = [...html.matchAll(/data-examples-browser/g)];
  assert.equal(roots.length, 2);
  assert.match(html, /id="ide-examples-view"/);

  const examples = readFileSync(new URL("../src/learning/examples.ts", import.meta.url), "utf8");
  assert.match(examples, /mountExamples\(\s*root: HTMLElement/);
  assert.match(examples, /root\.querySelector<HTMLInputElement>\("\[data-example-search\]"\)/);
  assert.match(examples, /root\.querySelector<HTMLElement>\("\[data-example-preview\]"\)/);
});
