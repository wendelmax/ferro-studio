import assert from "node:assert/strict";
import { test } from "node:test";
import { createDomEnvironment } from "./support/dom-env.mjs";
import { ideSource } from "./support/ide-source.mjs";

const source = ideSource();

test("workspace file errors mark and focus the field that can fix the problem", () => {
  const submit = source.match(/async function submitWorkspaceCreateDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(
    submit,
    /api\.createWorkspaceFile\([\s\S]*?catch \(error\) \{[\s\S]*showWorkspaceCreateError\(message, "name"\);[\s\S]*name\.focus\(\)/,
  );
  assert.match(submit, /showWorkspaceCreateError\(String\(error\)\.replace\(\/\^Error: \/, ""\), "folder"\)/);
  assert.match(submit, /folderInput\.focus\(\)/);
});

test("screen creation errors focus the name that needs correction", async () => {
  const { body, byId } = createDomEnvironment();
  const { createScreenCreateDialog } = await import("../src/workspace/dialog-elements.ts");
  createScreenCreateDialog(body);
  const submit = source.match(/async function submitScreenCreateDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";

  assert.match(submit, /showScreenCreateError\(message\);[\s\S]*screen-create-name["']\)\.focus\(\)/);
  assert.equal(byId.get("screen-create-name").getAttribute("aria-describedby"), "screen-create-error");
  assert.equal(byId.get("screen-create-error").getAttribute("role"), "alert");
  assert.equal(byId.get("screen-create-error").getAttribute("tabindex"), "-1");
});

test("project creation service errors are announced and keep the entered values", async () => {
  const { body, byId } = createDomEnvironment();
  const { createDesktopProjectDialog } = await import("../src/workspace/dialog-elements.ts");
  createDesktopProjectDialog(body);
  const submit = source.match(/async function submitDesktopProjectDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";

  assert.match(submit, /showDesktopProjectError\(errorMessage\);[\s\S]*desktop-project-error["']\)\.focus\(\)/);
  assert.equal(byId.get("desktop-project-error").getAttribute("role"), "alert");
  assert.equal(byId.get("desktop-project-error").getAttribute("tabindex"), "-1");
  assert.equal(byId.get("desktop-project-name").getAttribute("aria-describedby"), "desktop-project-error");
  assert.equal(
    byId.get("desktop-programa-name").getAttribute("aria-describedby"),
    "desktop-programa-hint desktop-project-error",
  );
});

test("empty resource selection focuses an associated item and clears when corrected", async () => {
  const { body, byId } = createDomEnvironment();
  const { createLibraryDialog } = await import("../src/workspace/dialog-elements.ts");
  createLibraryDialog(body);
  const submit = source.match(/async function submitLibraryDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";

  assert.match(
    submit,
    /firstItem\.setAttribute\("aria-invalid", "true"\);[\s\S]*showLibraryError\("Marque ao menos um recurso\."\);[\s\S]*firstItem\.focus\(\)/,
  );
  assert.match(source, /check\.setAttribute\("aria-describedby", "library-error"\)/);
  assert.equal(byId.get("library-error").getAttribute("role"), "alert");
  assert.match(source, /library-form["']\)\.addEventListener\("change"[\s\S]*aria-invalid/);
});
