# Designer Component Events Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Let users create any event declared for a component from that component's Structure context menu.

**Architecture:** The Structure menu derives event names from `DesignElementInfo.attributes` where `type === "event"`. `createHandler(path, event?)` accepts a specific event and otherwise preserves its current default-event behavior.

**Tech Stack:** TypeScript, Node.js built-in test runner, Vite.

**Spec:** `docs/superpowers/specs/2026-12-03-designer-component-events-design.md`

## Global Constraints

- Event names and declarations must come from the design schema.
- Preserve default-event double-click behavior.
- Do not change Ferro compiler or handler signatures.

## Review Focus

- Components with no events must not show event actions: test empty event list.
- Components with multiple events must show each action in schema order: test entries.
- Existing and default handler behavior must remain intact: run designer handler tests.
- Selecting an explicit event must bind that attribute rather than the default: test `createHandler(path, event)`.

---

### Task 1: Add event choices to the Structure menu

**Files:**
- Modify: `apps/desktop/src/designer/side-panel.ts`
- Test: `apps/desktop/tests/designer-structure-menu.test.mjs`

**Interfaces:**
- `structureContextMenuEntries(row, edit, remove, events, createHandler)` takes `events: string[]` and invokes `createHandler(eventName)` for each event entry.

- [x] **Step 1: Write failing tests** for multiple events appearing in declaration order and for an empty list producing no event action.
- [x] **Step 2: Run** `node --experimental-strip-types tests/designer-structure-menu.test.mjs`; confirm the new expectations fail.
- [x] **Step 3: Implement** event list entries and derive them from the selected schema element's event attributes.
- [x] **Step 4: Run** the focused test file and confirm it passes.

### Task 2: Create a selected event handler

**Files:**
- Modify: `apps/desktop/src/designer/designer-shell.ts`
- Test: `apps/desktop/tests/designer-shell.test.mjs`

**Interfaces:**
- `createHandler(path: string, eventName?: string): Promise<boolean>`; explicit name overrides `info.defaultEvent`, omission preserves current behavior.

- [x] **Step 1: Write a failing test** calling `createHandler("0", "AoAlterar")` on a component whose default is `AoClicar`; assert the `AoAlterar` attribute and handler are created.
- [x] **Step 2: Run** `node --experimental-strip-types tests/designer-shell.test.mjs`; confirm the explicit-event expectation fails.
- [x] **Step 3: Implement** the optional argument and pass each menu entry's event name to it.
- [x] **Step 4: Run** focused designer tests, then `npm test` and `npm run build` from `apps/desktop`.
- [x] **Step 5: Commit** the finished change.
