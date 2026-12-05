import assert from "node:assert/strict";
import { test } from "node:test";
import { ideSource } from "./support/ide-source.mjs";

const source = ideSource();

test("create dialogs remember their opener and restore it only after cancellation", () => {
  for (const id of ["desktop-project", "screen-create", "workspace-create"]) {
    assert.match(source, new RegExp(`captureDialogOpener\\(dialog\\);[\\s\\S]*?${id}-dialog`));
    assert.match(source, new RegExp(`${id}-dialog[\\s\\S]*?addEventListener\\("close"`));
  }
  assert.match(
    source,
    /function restoreDialogOpener\([\s\S]*returnValue !== successValue[\s\S]*dialogOpeners\.get\(dialog\)\?\.focus\(\)/,
  );
  assert.match(source, /restoreDialogOpener\(dialog, "created"\)/);
});

test("library preview audio stops on every close path, including Escape", () => {
  assert.match(
    source,
    /library-dialog["']\)\.addEventListener\("cancel"[\s\S]*stopLibraryAudio\(\)/,
  );
  assert.match(
    source,
    /library-dialog["']\)\.addEventListener\("close"[\s\S]*stopLibraryAudio\(\)/,
  );
  assert.match(source, /function stopLibraryAudio\(\)[\s\S]*libraryAudio\?\.pause\(\)/);
});

test("resource picker cancellation leaves the library dialog and workspace unchanged", () => {
  const importer =
    source.match(/async function importLocalLibraryFiles\([\s\S]*?\n {2}}/)?.[0] ?? "";
  assert.match(
    importer,
    /const selected = await openDialog\([\s\S]*?if \(!selected\) return;[\s\S]*importLocalResources/,
  );
  assert.match(
    importer,
    /setLibraryOperationPending\(true\)[\s\S]*finally[\s\S]*setLibraryOperationPending\(false\)/,
  );
});

test("pending create and library operations cannot be dismissed or duplicated", () => {
  assert.match(
    source,
    /desktop-project-dialog["']\)\.addEventListener\("cancel", \(event\) => \{\s*if \(desktopProjectCreationPending\) event\.preventDefault\(\)/,
  );
  assert.match(
    source,
    /screen-create-dialog["']\)\.addEventListener\("cancel", \(event\) => \{\s*if \(screenCreationPending\) event\.preventDefault\(\)/,
  );
  assert.match(
    source,
    /workspace-create-dialog["']\)\.addEventListener\("cancel", \(event\) => \{\s*if \(workspaceFileCreationPending\) event\.preventDefault\(\)/,
  );
  assert.match(
    source,
    /library-dialog["']\)\.addEventListener\("cancel", \(event\) => \{\s*if \(libraryOperationPending\) \{\s*event\.preventDefault\(\)/,
  );
  assert.match(source, /if \(libraryOperationPending\) return;/);
  assert.match(
    source,
    /if \(!(?:workspaceState|deps\.getWorkspaceState\(\)) \|\| workspaceFileCreationPending \|\| dialog\.open\)\s*return;/,
  );
  assert.match(source, /if \(\s*libraryOperationPending\s*\|\|\s*libraryDialogLoading/);
  assert.match(
    source,
    /function setLibraryOperationPending\(pending: boolean\)[\s\S]*library-cancel["']\)\.disabled = pending/,
  );
});
