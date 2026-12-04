# Create Dialog Errors and Focus Implementation Plan

> **For agentic workers:** Use inline execution with the `superpowers:executing-plans` workflow. Steps use checkbox syntax for tracking.

**Goal:** Make validation and service errors in create dialogs accessible, associated with the relevant controls, and easy to correct or retry.

**Architecture:** Keep the current native `<dialog>` forms and existing per-dialog feedback functions. Mark only validation failures as invalid fields; focus the invalid control for field errors and the visible alert for service errors. Preserve entered values and selected library items across failures.

**Tech Stack:** TypeScript, native HTML dialogs and forms, Node test runner.

**Spec:** GitHub issue #501, child of #442.

## Global Constraints

- Keep the user-entered values and checked library choices after a failed operation.
- Continue using native dialogs and their existing modal behavior.
- Do not mark a field invalid for a general service failure when no field is responsible.
- Keep error text in Portuguese and identify a next action.

## Review Focus

- Invalid filename and invalid subfolder errors select and focus the correct input.
- A backend create error remains visible, preserves input, and allows retry.
- A project creation error is announced without pretending that the name itself is invalid.
- An empty library selection focuses an item and clears its stale error once corrected.
- Errors remain associated with controls across repeated open, fail, and retry cycles.

---

### Task 1: Workspace file and screen validation feedback

**Files:**
- Modify: `apps/desktop/src/workspace/explorer.ts`
- Modify: `apps/desktop/index.html`
- Test: `apps/desktop/tests/workspace-dialog-errors.test.mjs`

**Interfaces:**
- Keep the existing `showWorkspaceCreateError(message, invalidField)` and `showScreenCreateError(message)` helpers.
- Add test coverage for focused, invalid controls and error recovery.

- [ ] Write failing tests that assert filename errors mark/focus the name, folder errors mark/focus the folder, and screen creation errors mark/focus the name.
- [ ] Run the focused test and confirm it fails for missing feedback.
- [ ] Update input handlers to clear stale errors and update submit failure paths to focus the responsible field while preserving the form.
- [ ] Run the focused test and confirm it passes.

### Task 2: Project and resource-library error feedback

**Files:**
- Modify: `apps/desktop/src/workspace/explorer.ts`
- Modify: `apps/desktop/index.html`
- Test: `apps/desktop/tests/workspace-dialog-errors.test.mjs`

**Interfaces:**
- Service failures use the existing visible error paragraphs as alerts; they do not mark unrelated fields invalid.
- Empty library selection marks and focuses the first item, then clears the error when the user changes selection.

- [ ] Add failing tests for visible, focused project service errors and actionable empty-library errors.
- [ ] Run the focused test and confirm it fails for the expected missing behavior.
- [ ] Implement error focus, `aria-describedby` associations, and stale-error clearing without resetting user values.
- [ ] Run the focused test and confirm it passes.

### Task 3: Full verification and review

**Files:**
- Review: `apps/desktop/src/workspace/explorer.ts`, `apps/desktop/index.html`, tests, and this plan.

- [ ] Run the full desktop test suite and production build.
- [ ] Run `git diff --check` and inspect the final diff for preserved values, accessible labels, and unintended scope.
- [ ] Commit the focused implementation for issue #501.

