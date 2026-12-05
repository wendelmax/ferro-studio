import assert from "node:assert/strict";
import { test } from "node:test";
import { ideSource } from "./support/ide-source.mjs";

const source = ideSource();

test("project opening failures after creation preserve the new project and report the stage", () => {
  const submit =
    source.match(/async function submitDesktopProjectDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(submit, /api\.createDesktopProject\([\s\S]*?catch[\s\S]*showDesktopProjectError/);
  assert.match(
    submit,
    /(?:workspaceState = created\.listing;|deps\.setWorkspaceState\(created\.listing\);)[\s\S]*catch[\s\S]*setStatus\(\s*`Projeto criado, mas/,
  );
});

test("screen opening failures after creation preserve the screen and report the stage", () => {
  const submit =
    source.match(/async function submitScreenCreateDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(submit, /api\.createWorkspaceScreen\([\s\S]*?catch[\s\S]*showScreenCreateError/);
  assert.match(
    submit,
    /dialog\.close\("created"\);[\s\S]*showScreen\(created\)[\s\S]*catch[\s\S]*setStatus\(\s*`Tela criada, mas/,
  );
});

test("resource additions retain a visible refresh failure instead of reporting success", () => {
  const refresh = source.match(/async function refreshWorkspace\([\s\S]*?\n {2}}/)?.[0] ?? "";
  const submit = source.match(/async function submitLibraryDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(refresh, /return true/);
  assert.match(refresh, /catch[\s\S]*return false/);
  assert.match(submit, /await refreshWorkspace\(\)[\s\S]*if \(!refreshed\)[\s\S]*setStatus/);
  assert.match(
    submit,
    /if \(\$<HTMLDialogElement>\("library-dialog"\)\.open\)[\s\S]*showLibraryError[\s\S]*else if \(addedToWorkspace\)[\s\S]*setStatus/,
  );
});
