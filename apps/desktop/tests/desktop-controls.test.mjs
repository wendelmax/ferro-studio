import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { ideSource } from "./support/ide-source.mjs";

const shellCss = readFileSync(new URL("../src/styles/shell.css", import.meta.url), "utf8");
const projectDialogs = readFileSync(new URL("../src/shell/project-dialogs.ts", import.meta.url), "utf8");
const main = ideSource();

test("titlebar compacts its action labels and drag area on narrow windows", () => {
  const compact = shellCss.slice(shellCss.indexOf("@media (max-width: 960px)"));
  assert.match(compact, /\.titlebar-actions\s+button\s*>\s*span:not\(\[data-icon\]\)\s*\{\s*display:\s*none/s);
  assert.match(compact, /\.titlebar-drag\s*\{[^}]*min-width:\s*0/s);
  assert.match(compact, /\.titlebar-workspace-btn\s*\{[^}]*max-width:\s*100px/s);
});

test("screen preview is opened through the .tela file and F7, without a duplicate toolbar button", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  assert.doesNotMatch(html, /id="btn-ui-preview"/);
  assert.match(main, /F7[\s\S]{0,120}(?:showScreen|screen)/i);
  assert.doesNotMatch(main, /syncScreenPreviewButton|toggleUiPreview/);
});

test("undo and redo are global workbench actions, not designer-only controls", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  assert.match(html, /id="btn-undo"/);
  assert.match(html, /id="btn-redo"/);
  const designToolbar = html.match(/<div id="design-toolbar"[\s\S]*?<\/div>/)?.[0] ?? "";
  assert.doesNotMatch(designToolbar, /design-undo|design-redo/);
  assert.match(main, /\$\("btn-undo"\)\.addEventListener\("click", \(\) => undo\(view\)\)/);
  assert.match(main, /\$\("btn-redo"\)\.addEventListener\("click", \(\) => redo\(view\)\)/);
});

test("update dialog uses a label that matches opening the GitHub releases page", () => {
  assert.match(projectDialogs, /(?:updateDownload|downloadButton)\.textContent = "Ver versões no GitHub"/);
  assert.doesNotMatch(projectDialogs, /(?:updateDownload|downloadButton)\.textContent = "Baixar atualização"/);
});
