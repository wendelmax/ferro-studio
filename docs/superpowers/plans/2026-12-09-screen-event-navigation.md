# Screen Event Navigation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Navigate between event attributes in a screen's `.design` file, their handler declarations in the paired `.fer`, and the controls that reference a handler.

**Architecture:** The Rust service extracts event references from the parsed `.design` AST and returns handler names, element paths, and UTF-16 spans. The desktop uses paired open buffers, exposes navigation from event properties, and resolves code symbols with the screen's code-behind type context before selecting one or more matching design elements.

**Tech Stack:** Rust (`ferro-service`, `ferro-tela`), Tauri IPC, TypeScript, CodeMirror, Node test runner.

**Spec:** GitHub issue #588.

## Global Constraints

- Support only paired `.design` and `.fer` screen files in this issue.
- Use parser spans and semantic symbol resolution; do not use regex for `.design` references.
- Prefer unsaved tab contents over disk contents.
- Treat returned IPC spans as UTF-16 offsets for CodeMirror.
- Ignore async results when the active tab or source snapshot changed.
- Present multiple design references as a keyboard-accessible choice list.

## Review Focus

- Nested controls and duplicate handler references must retain separate paths.
- Whitespace around event values must not shift selection offsets.
- Unicode before attributes or handlers must preserve UTF-16 positions.
- Missing, malformed, or unsaved paired files must not navigate to stale locations.
- Switching tabs while IPC is pending must not activate an old target.

---

### Task 1: Extract screen event references and handler positions

**Files:**
- Modify `crates/ferro-service/src/designer.rs`
- Modify `crates/ferro-service/src/lib.rs`
- Modify `crates/ferro-service/src/rename.rs`
- Modify `apps/desktop/src-tauri/src/commands/editor.rs`
- Modify `apps/desktop/src-tauri/src/lib.rs`
- Modify `apps/desktop/src/api/editor.ts`
- Modify generated TypeScript service types
- Test Rust service and TypeScript API behavior

- [x] Add Rust tests for nested and duplicate event refs, trimmed spans, UTF-16 offsets, and code-behind declaration locations.
- [x] Implement AST event extraction and code-behind-aware symbol resolution.
- [x] Regenerate DTOs and run targeted Rust and desktop API tests.

### Task 2: Navigate from the designer event inspector to code

**Files:**
- Modify `apps/desktop/src/designer/side-panel.ts`
- Modify `apps/desktop/src/designer/designer-shell.ts`
- Modify `apps/desktop/src/main.ts`
- Test `apps/desktop/tests/designer-handlers.test.mjs` and side-panel behavior

- [x] Add an action for populated event fields that opens the paired code-behind and selects the handler.
- [ ] Verify that missing handlers and buffers remain intact and that controls with multiple event types route to the chosen event.

### Task 3: Navigate from code to one or more design references

**Files:**
- Create `apps/desktop/src/designer/screen-event-navigation.ts`
- Modify `apps/desktop/src/editor/symbol-navigation.ts`
- Modify `apps/desktop/src/editor/navigation-bindings.ts`
- Modify `apps/desktop/src/designer/designer-shell.ts`
- Modify `apps/desktop/src/main.ts`
- Test navigation, async staleness, and multi-reference choice

- [x] Add tests for one reference, multiple references, Unicode positions, and stale async results.
- [x] Resolve the handler symbol with the paired design's code-behind options and map it to event references.
- [x] Open the design tab and select the matching element; show a keyboard-accessible chooser when several elements reference it.
- [ ] Run desktop tests, lint, typecheck, and build.

### Task 4: Verify and deliver

- [ ] Run Rust formatting, affected crate tests, desktop tests, lint, typecheck, and build.
- [ ] Rebase on `origin/main`, commit, and push to the draft PR for issue #588.
- [ ] Fix any CI failures and mark the PR ready only after all required jobs are green.
- [ ] Do not merge; report the PR and CI results to the parent agent for coordinated merge.
