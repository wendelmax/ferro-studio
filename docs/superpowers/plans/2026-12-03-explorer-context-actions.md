# Explorer Context Actions Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Show item-specific workspace actions from right-click in the Explorer tree.

**Architecture:** A pure helper maps an Explorer entry and supplied callbacks to context-menu entries. The tree row handler selects the item, uses the helper, and prevents the native menu only if custom entries exist. `showContextMenu` is injected from the IDE through the workspace shell.

**Tech Stack:** TypeScript, DOM contextmenu events, Node.js test runner.

**Spec:** `docs/superpowers/specs/2026-12-03-explorer-context-actions-design.md`

## Global Constraints

- Reuse current file, screen, project, folder, and reference flows.
- Generic browser menus are suppressed in the IDE, while native editing menus remain available in editable controls.
- Destructive actions continue through existing confirmation dialogs.

## Review Focus

- File menu offers open, rename, and delete: pure helper test.
- Project/folder/screen/reference menus expose only valid actions: type-specific helper tests.
- Items without actions never open an IDE context menu: helper and handler-guard tests.
- Editable controls retain native cut/copy/paste context actions: desktop policy test.
- Existing Explorer behavior stays intact: full desktop tests/build.

---

### Task 1: Define item-specific context actions

**Files:**
- Create: `apps/desktop/src/workspace/context-menu.ts`
- Test: `apps/desktop/tests/workspace-context-menu.test.mjs`

- [x] **Step 1: Write failing tests** for file, project, screen, reference, and actionless entries.
- [x] **Step 2: Run** `node --experimental-strip-types tests/workspace-context-menu.test.mjs`; confirm the helper is missing.
- [x] **Step 3: Implement** the pure mapping from entry kind to labeled callbacks.
- [x] **Step 4: Run** the focused tests and confirm they pass.

### Task 2: Wire right-click behavior into the Explorer

**Files:**
- Modify: `apps/desktop/src/workspace/explorer.ts`
- Modify: `apps/desktop/src/files/workspace-files-shell.ts`
- Modify: `apps/desktop/src/main.ts`
- Test: `apps/desktop/tests/workspace-explorer.test.mjs`
- Test: `apps/desktop/tests/context-menu-policy.test.mjs`

- [x] **Step 1: Add coverage** that contextmenu is handled only for tree entries with actions.
- [x] **Step 2: Implement** selection and action callbacks on tree items; globally suppress generic browser menus while preserving editable-control menus.
- [x] **Step 3: Inject** the IDE's `showContextMenu` through the workspace shell.
- [x] **Step 4: Run** focused tests, `npm test`, and `npm run build` from `apps/desktop`.
- [x] **Step 5: Commit** the finished change.
