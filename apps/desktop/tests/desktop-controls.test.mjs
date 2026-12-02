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

test("screen preview is disabled unless the active file belongs to a screen", () => {
  assert.match(main, /function syncScreenPreviewButton\(tab: Tab \| undefined\) \{[\s\S]*?const available = isScreenFile\(screenFiles, tab\);[\s\S]*?button\.disabled = !available/);
  assert.match(main, /function syncLanguageControls\(tab: Tab\) \{[\s\S]*?syncScreenPreviewButton\(tab\)/);
  assert.match(main, /function activate\(id: number\) \{[\s\S]*?syncScreenPreviewButton\(activeTab\(\)\)/);
});

test("update dialog uses a label that matches opening the GitHub releases page", () => {
  assert.match(projectDialogs, /updateDownload\.textContent = "Ver versões no GitHub"/);
  assert.doesNotMatch(projectDialogs, /updateDownload\.textContent = "Baixar atualização"/);
});
