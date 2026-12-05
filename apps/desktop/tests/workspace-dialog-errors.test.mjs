import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { ideSource } from "./support/ide-source.mjs";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const source = ideSource();

test("workspace file errors mark and focus the field that can fix the problem", () => {
  const submit =
    source.match(/async function submitWorkspaceCreateDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(
    submit,
    /api\.createWorkspaceFile\([\s\S]*?catch \(error\) \{[\s\S]*showWorkspaceCreateError\(message, "name"\);[\s\S]*name\.focus\(\)/,
  );
  assert.match(
    submit,
    /showWorkspaceCreateError\(String\(error\)\.replace\(\/\^Error: \/, ""\), "folder"\)/,
  );
  assert.match(submit, /folderInput\.focus\(\)/);
});

test("screen creation errors focus the name that needs correction", () => {
  const submit =
    source.match(/async function submitScreenCreateDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";

  assert.match(
    submit,
    /showScreenCreateError\(message\);[\s\S]*screen-create-name["']\)\.focus\(\)/,
  );
  assert.match(html, /id="screen-create-name"[^>]*aria-describedby="screen-create-error"/);
  assert.match(html, /id="screen-create-error" role="alert"[^>]*tabindex="-1"/);
});

test("project creation service errors are announced and keep the entered values", () => {
  const submit =
    source.match(/async function submitDesktopProjectDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  const dialog = html.match(/<dialog id="desktop-project-dialog"[\s\S]*?<\/dialog>/)?.[0] ?? "";

  assert.match(
    submit,
    /showDesktopProjectError\(errorMessage\);[\s\S]*desktop-project-error["']\)\.focus\(\)/,
  );
  assert.match(dialog, /id="desktop-project-error" role="alert"[^>]*tabindex="-1"/);
  assert.match(dialog, /id="desktop-project-name"[^>]*aria-describedby="desktop-project-error"/);
  assert.match(
    dialog,
    /id="desktop-programa-name"[^>]*aria-describedby="desktop-programa-hint desktop-project-error"/,
  );
});

test("empty resource selection focuses an associated item and clears when corrected", () => {
  const submit = source.match(/async function submitLibraryDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  const dialog = html.match(/<dialog id="library-dialog"[\s\S]*?<\/dialog>/)?.[0] ?? "";

  assert.match(
    submit,
    /firstItem\.setAttribute\("aria-invalid", "true"\);[\s\S]*showLibraryError\("Marque ao menos um recurso\."\);[\s\S]*firstItem\.focus\(\)/,
  );
  assert.match(source, /check\.setAttribute\("aria-describedby", "library-error"\)/);
  assert.match(dialog, /id="library-error" role="alert"/);
  assert.match(source, /library-form["']\)\.addEventListener\("change"[\s\S]*aria-invalid/);
});
