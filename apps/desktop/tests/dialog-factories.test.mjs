import assert from "node:assert/strict";
import { test } from "node:test";
import { createDomEnvironment } from "./support/dom-env.mjs";

test("mountBuildDialogs creates accessible release and build-result dialogs idempotently", async () => {
  const { body } = createDomEnvironment();
  const { mountBuildDialogs } = await import("../src/run/build-dialogs.ts");

  const first = mountBuildDialogs(body);
  const second = mountBuildDialogs(body);
  assert.equal(first.releaseDialog, second.releaseDialog);
  assert.equal(first.resultDialog, second.resultDialog);

  assert.equal(first.releaseDialog.id, "release-dialog");
  assert.equal(first.releaseDialog.getAttribute("aria-labelledby"), "release-title");
  assert.equal(first.releaseDialog.getAttribute("aria-describedby"), "release-description");
  assert.equal(first.releaseVersion.value, "1.0.0");
  assert.equal(first.releaseSubmit.type, "submit");
  assert.equal(first.releaseCancel.type, "button");

  assert.equal(first.resultDialog.id, "build-result-dialog");
  assert.equal(first.resultOpen.type, "button");
  assert.equal(first.resultClose.type, "button");

  first.resultDialog.showModal();
  assert.equal(first.resultDialog.open, true);
  first.resultDialog.close();
  assert.equal(first.resultDialog.open, false);
});

test("createFindDialogElement creates find-and-replace dialog without HTML template", async () => {
  createDomEnvironment();
  const { createFindDialogElement } = await import("../src/language/find-dialog.ts");

  const dialog = createFindDialogElement();
  assert.equal(dialog.className, "find-dialog");
  assert.equal(dialog.getAttribute("aria-labelledby"), "find-title");
  assert.ok(dialog.querySelector('[main-field="true"]'));
  assert.ok(dialog.querySelector('[name="replace"]'));
  assert.ok(dialog.querySelector('[name="replace-one"]'));
  assert.ok(dialog.querySelector('[name="replace-all"]'));
  assert.ok(dialog.querySelector('[name="cancel"]'));
  assert.ok(dialog.querySelector('[role="status"]'));
});

test("createRenameDialog creates accessible symbol rename dialog", async () => {
  const { body, byId } = createDomEnvironment();
  const { createRenameDialog } = await import("../src/editor/rename-dialog.ts");

  const dialog = createRenameDialog(body);
  assert.equal(dialog.id, "rename");
  assert.equal(dialog.getAttribute("aria-labelledby"), "rename-title");
  assert.equal(byId.get("rename-input").required, true);
  assert.equal(byId.get("rename-submit").type, "submit");
  assert.equal(byId.get("rename-cancel").type, "button");
  assert.equal(byId.get("rename-error").hidden, true);
});

test("learning dialog factories create exercises, results, and lesson-author dialogs", async () => {
  const { body, byId } = createDomEnvironment();
  const { createExercisesDialog, createExerciseResultsDialog } = await import("../src/learning/exercise-dialogs.ts");
  const { createLessonAuthorDialog } = await import("../src/learning/lesson-author-dialog.ts");

  const exercises = createExercisesDialog(body);
  const results = createExerciseResultsDialog(body);
  const author = createLessonAuthorDialog(body);

  assert.equal(exercises.id, "exercises");
  assert.equal(exercises.getAttribute("aria-labelledby"), "exercises-title");
  assert.equal(byId.get("exercise-solve").disabled, true);
  assert.equal(byId.get("exercise-import").type, "button");
  assert.equal(byId.get("exercise-author").type, "button");

  assert.equal(results.id, "exercise-results");
  assert.equal(byId.get("exercise-hints").hidden, true);

  assert.equal(author.id, "lesson-author");
  assert.equal(author.getAttribute("aria-labelledby"), "lesson-author-title");
  assert.equal(byId.get("lesson-author-title-input").required, true);
  assert.equal(byId.get("lesson-author-validate").type, "button");
  assert.equal(byId.get("lesson-author-save").className, "primary");
});

test("workspace secondary dialog factories create programa-reference and screen-rename dialogs", async () => {
  const { body, byId } = createDomEnvironment();
  const { createProgramaReferenceDialog, createScreenRenameDialog, mountWorkspaceDialogElements } = await import(
    "../src/workspace/dialog-elements.ts"
  );

  mountWorkspaceDialogElements(body);
  assert.equal(createProgramaReferenceDialog(body).id, "programa-reference-dialog");
  assert.equal(createScreenRenameDialog(body).id, "screen-rename-dialog");
  assert.equal(byId.get("programa-reference-target").required, true);
  assert.equal(byId.get("programa-reference-cancel").type, "button");
  assert.equal(byId.get("screen-rename-submit").type, "submit");
  assert.equal(byId.get("screen-rename-cancel").type, "button");
});

test("settings, theme-editor, and tips factories preserve all controls and accessibility metadata", async () => {
  const { body, byId } = createDomEnvironment();
  const { createSettingsDialog } = await import("../src/shell/settings-dialog.ts");
  const { createThemeEditorDialog } = await import("../src/themes/theme-editor-dialog.ts");
  const { createTipsDialog } = await import("../src/help/tips-dialog.ts");

  const settings = createSettingsDialog(body);
  const themeEditor = createThemeEditorDialog(body);
  const tips = createTipsDialog(body);

  assert.equal(settings.getAttribute("data-testid"), "settings-view");
  assert.equal(byId.get("editor-tab-size").querySelectorAll("option").length, 3);
  assert.equal(byId.get("settings-guidance-reset").type, "button");
  assert.equal(byId.get("editor-themes").type, "button");

  assert.equal(themeEditor.id, "theme-editor");
  assert.equal(byId.get("theme-name").required, true);
  assert.equal(byId.get("theme-apply-base").type, "button");
  assert.equal(byId.get("theme-cancel").type, "button");

  assert.equal(tips.id, "tips");
  assert.equal(byId.get("tips-tab-syntax").getAttribute("aria-selected"), "true");
  assert.equal(byId.get("tips-tab-ide").getAttribute("aria-selected"), "false");
  assert.equal(byId.get("tips-help").hidden, true);
});
