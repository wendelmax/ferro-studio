# Editor Split Orientation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let users switch the secondary editor between side-by-side and stacked layouts.

**Architecture:** Add an orientation toggle button to the secondary editor header. `createSplitEditor` owns the orientation state, updates accessible button text/pressed state, and applies a CSS class to `.editor-area`; closing the split resets orientation to side-by-side.

**Tech Stack:** TypeScript, CSS, Node.js test runner.

**Spec:** `docs/superpowers/specs/2026-12-03-editor-split-orientation-design.md`

## Global Constraints

- Existing split open, swap, and close behavior must remain unchanged.
- The default split orientation is side-by-side.
- Closing the split restores side-by-side as the next default.

## Review Focus

- Toggle is available only while a secondary editor is open: test visibility and state reset.
- Toggle direction and accessible labels stay synchronized: test both directions.
- Both panes remain sized and usable in stacked CSS layout: build verifies CSS integration.

---

### Task 1: Add orientation state and control

**Files:**
- Modify: `apps/desktop/src/editor/split-editor.ts`
- Create: `apps/desktop/src/editor/split-orientation.ts`
- Modify: `apps/desktop/src/styles/editor.css`
- Test: `apps/desktop/tests/editor-split-orientation.test.mjs`

- [x] **Step 1: Write failing tests** for initial orientation, toggling, accessible state, and reset on close.
- [x] **Step 2: Run the focused test** and confirm it fails because the orientation control does not exist.
- [x] **Step 3: Implement** the header toggle, class changes, labels, and stacked CSS rules.
- [x] **Step 4: Run** focused tests, `npm test`, and `npm run build` from `apps/desktop`.
- [ ] **Step 5: Commit** the finished change.
