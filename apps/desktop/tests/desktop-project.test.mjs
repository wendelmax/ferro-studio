import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createIdeShortcuts } from "../src/commands/ide-shortcuts.ts";
import { ideSource } from "./support/ide-source.mjs";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const api = readFileSync(new URL("../src/api.ts", import.meta.url), "utf8");
const tauri = readFileSync(new URL("../src-tauri/src/lib.rs", import.meta.url), "utf8");

test("novo projeto na tela inicial, no editor, no Explorador e em Ctrl+Shift+N", () => {
  assert.match(html, /id="home-new-project"[^>]*>.*Novo Projeto<\/button>/);
  assert.match(html, /id="btn-new-project" title="Novo projeto \(Ctrl\+Shift\+N\)"/);
  assert.match(html, /id="workspace-new-project" title="Novo projeto \(Ctrl\+Shift\+N\)"/);
  const explorer = ideSource();
  assert.match(explorer, /\$\("btn-new-project"\)\.onclick = \(\) => openDesktopProjectDialog\(\);/);
  assert.match(explorer, /\$\("workspace-new-project"\)\.onclick = \(\) => openDesktopProjectDialog\(\);/);
  const calls = [];
  const shortcut = createIdeShortcuts(new Proxy({}, { get: (_, name) => () => calls.push(name) }))
    .find((item) => item.command === "Novo projeto");
  assert.equal(shortcut?.label, "Ctrl+Shift+N");
  assert.ok(shortcut.matches({ ctrlKey: true, shiftKey: true, altKey: false, metaKey: false, key: "N" }));
  shortcut.action();
  assert.deepEqual(calls, ["newProject"]);
});

test("o diálogo oferece programa de console ou aplicativo com janelas", () => {
  const dialog = html.match(/<dialog id="desktop-project-dialog"[\s\S]*?<\/dialog>/)?.[0] ?? "";
  assert.match(dialog, /name="project-kind" value="programa" checked/);
  assert.match(dialog, /name="project-kind" value="janelas"/);
  const open = ideSource().match(/function openDesktopProjectDialog[\s\S]*?\n  }\n/)?.[0] ?? "";
  assert.match(open, /\$\("desktop-project-kind"\)\.hidden = Boolean\(example\);/);
});

test("the dialog asks for the name before the system folder picker", () => {
  assert.match(html, /<dialog id="desktop-project-dialog"[\s\S]*id="desktop-project-name"[\s\S]*Escolher local e criar[\s\S]*<\/dialog>/);
  assert.match(html, /id="desktop-project-name" type="text" required maxlength="64"/);
  assert.match(api, /invoke<DesktopProjectCreated \| null>\("workspace_create_desktop_project", \{ name, example, kind \}\)/);
  assert.match(tauri, /workspace::workspace_create_desktop_project,/);
});

test("a created project opens as workspace with its first screen", () => {
  const submit = ideSource().match(/async function submitDesktopProjectDialog[\s\S]*?\n  }\n/)?.[0] ?? "";
  assert.match(submit, /api\.createDesktopProject\(name, desktopProjectExample, kind\)/);
  assert.match(submit, /if \(request !== workspaceRequest \|\| !created\) return;/);
  assert.match(submit, /workspaceState = created\.listing;/);
  assert.match(submit, /selectedWorkspacePath = created\.openPath;/);
  assert.match(submit, /await openWorkspaceFile\(/);
  assert.match(submit, /showDesktopProjectError\(/);
});

test("projetos de exemplo abrem o mesmo diálogo, com o nome já preenchido", () => {
  const source = ideSource();
  assert.match(source, /function openDesktopProjectDialog\(example: \{ id: string; name: string \} \| null = null\)/);
  assert.match(source, /desktopProjectExample = example\?\.id \?\? null;/);
  assert.match(source, /\(id, name\) => workspaceExplorer\.newDesktopProject\(\{ id, name \}\)/);
  assert.match(tauri, /desktop_example_projects,/);
});
