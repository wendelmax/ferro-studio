# Edit Secondary Editor Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Edit and save the secondary tab without activating it in the main editor.

**Architecture:** The secondary CodeMirror view remains separate, but accepted changes and selection are applied to the tab's existing canonical `EditorState`, preserving its extensions. Its update callback schedules autosave and rerenders dirty tab state. A per-tab transaction filter and editable facet honor file locks.

**Tech Stack:** TypeScript, CodeMirror 6, Node.js test runner.

**Spec:** `docs/superpowers/specs/2026-12-03-edit-secondary-editor-design.md`

## Global Constraints

- Preserve the canonical tab state's extensions.
- Schedule autosave with the secondary tab ID.
- Respect workspace file locks and closing-root-tab protections.
- Keep main-editor-only actions tied to the active tab.

## Review Focus

- Secondary document changes update the canonical tab text: unit-test document and selection synchronization.
- Secondary document changes notify the autosave callback with that tab: unit-test callback.
- Locked tabs reject changes: transaction-filter test.
- Switching the secondary tab refreshes from canonical state: run split editor suite/build.

---

### Task 1: Synchronize edits into the canonical tab state

**Files:**
- Create: `apps/desktop/src/editor/secondary-editor-state.ts`
- Test: `apps/desktop/tests/secondary-editor-state.test.mjs`

- [x] **Step 1: Write failing tests** for persisting document changes, selection-only changes, and rejecting edits when locked.
- [x] **Step 2: Run** `node --experimental-strip-types tests/secondary-editor-state.test.mjs`; confirm the expected missing helper failure.
- [x] **Step 3: Implement** a helper that applies changes and selection to the existing tab state without replacing its extensions.
- [x] **Step 4: Run** focused tests and confirm they pass.

### Task 2: Enable editable and autosaved secondary views

**Files:**
- Modify: `apps/desktop/src/editor/split-editor.ts`
- Modify: `apps/desktop/src/main.ts`
- Test: `apps/desktop/tests/editor-split-orientation.test.mjs` or split editor tests

- [x] **Step 1: Add coverage** that the secondary update path persists state and invokes document-changed for that tab.
- [x] **Step 2: Implement** an update listener, editable facet, per-tab lock filter, and `documentChanged(tab)` dependency.
- [x] **Step 3: Wire** autosave scheduling and locked-tab detection from `main.ts`.
- [x] **Step 4: Run** focused tests, `npm test`, and `npm run build` from `apps/desktop`.
- [x] **Step 5: Update** the visual E2E expectation to verify the secondary editor is editable without activation; all 49 + 49 + 20 checks pass.
- [x] **Step 6: Commit** the finished change.
