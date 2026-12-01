# Home and IDE Examples View Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox syntax for tracking.

**Goal:** Give examples a clear home tab and an optional standalone view in the code IDE without interrupting direct coding.

**Architecture:** Add a third home view for examples and make the catalog browser mount against a supplied root so the same browser can live in both the home and a central IDE view. Open the IDE view through the command palette and Ctrl+Alt+E, preserve the active code tab, and remove the duplicate Learn activity button while retaining the concepts command.

**Tech Stack:** TypeScript, HTML, CSS, Node built-in test runner.

**Spec:** docs/superpowers/specs/2026-11-30-home-examples-tab-design.md

## Global Constraints

- The home screen always opens on Começar; the selected home view is not persisted between sessions.
- The examples view in the IDE is opened only by an explicit command or shortcut and returns to the active code tab.
- Both catalog views preserve search, preview, and the existing Ferro, game, and desktop-project open actions.
- Keep the concepts panel available from the command palette.
- Use the existing shortcut dispatch and command palette; do not add dependencies.

## Review Focus

- A previously selected learn or examples view must not reopen automatically. Test startup always selecting start and not writing/restoring a view preference.
- Two catalog instances must not share DOM selectors or selection state. Test root-scoped selectors and independent browser roots.
- Opening examples must preserve the active code tab. Test open then return behavior.
- Ctrl+Alt+E must not duplicate another shortcut. Test its key match and unique label.
- Removing the Learn activity must leave the concepts command and home Learn tab available. Test the activity markup and command registration.

---

### Task 1: Add the Examples tab to the home screen

**Files:**
- Modify: apps/desktop/index.html
- Modify: apps/desktop/src/learning/start-page.ts
- Create: apps/desktop/src/learning/home-view-state.ts
- Modify: apps/desktop/src/main.ts
- Modify: apps/desktop/src/styles/home.css
- Test: apps/desktop/tests/home-examples.test.mjs

**Interfaces:**
- Extend HomeView to "start" | "learn" | "examples".
- Do not persist the selected home view; always show start at app startup.
- Export nextHomeView(view, direction) from the dependency-free home-view-state module.
- Expose a show(view) route for all three home views.

- [x] Step 1: Write failing tests for the third accessible tab/panel, the default Começar view, and not persisting a prior learning view.
- [x] Step 2: Run the focused tests and confirm they fail because startup still restores the previous view.
- [x] Step 3: Add the third home tab and move the catalog browser markup into its tabpanel; keep the lesson trail and learning actions in Aprender.
- [x] Step 4: Update home view selection and keyboard navigation to cycle through all three views, and always start in Começar without restoring a prior learning view.
- [x] Step 5: Run the focused tests and confirm the home tab requirements pass.

### Task 2: Mount independent catalog browsers in home and IDE views

**Files:**
- Modify: apps/desktop/index.html
- Modify: apps/desktop/src/examples.ts
- Modify: apps/desktop/src/main.ts
- Modify: apps/desktop/src/styles/home.css
- Test: apps/desktop/tests/home-examples.test.mjs
- Test: apps/desktop/tests/desktop-project.test.mjs

**Interfaces:**
- Change mountExamples to receive a root HTMLElement, then query search, list, empty state, preview, and buttons only inside that root.
- Keep example-open callbacks and catalog behavior unchanged.

- [x] Step 1: Extend failing tests to assert home and IDE browsers have separate roots and browser controls use root-scoped selectors.
- [x] Step 2: Run the focused tests and confirm duplicate roots are not currently supported.
- [x] Step 3: Add an IDE examples view in the central workspace with a return-to-code action and its own browser root.
- [x] Step 4: Refactor mountExamples(root, ...) to scope all queries and preview styling to the supplied root; mount it once for home and once for the IDE view, preserving existing open callbacks.
- [x] Step 5: Run the focused tests and confirm both views expose independent browsers.

### Task 3: Add the IDE command and remove duplicate Learn navigation

**Files:**
- Modify: apps/desktop/index.html
- Modify: apps/desktop/src/commands/ide-shortcuts.ts
- Modify: apps/desktop/src/main.ts
- Modify: apps/desktop/src/shell/activity-bar.ts
- Test: apps/desktop/tests/ide-shortcuts.test.mjs
- Test: apps/desktop/tests/design-as-code-shell.test.mjs
- Test: apps/desktop/tests/activity-bar.test.mjs
- Test: apps/desktop/tests/command-palette.test.mjs
- Test: apps/desktop/tests/e2e-visual.mjs

**Interfaces:**
- Add action openExamples to IdeShortcutActions.
- Add command Abrir exemplos with Ctrl+Alt+E; its action shows the IDE examples view without changing the active editor tab.
- Remove the activity-bar Learn item and its home-navigation special case; keep Abrir painel Aprender in the command palette.

- [x] Step 1: Write failing tests for the Ctrl+Alt+E command/action, unique shortcut label, missing Learn activity item, and preserved palette command for concepts.
- [x] Step 2: Run the focused tests and confirm the current activity and shortcut catalog fail those expectations.
- [x] Step 3: Wire the examples view to the command and shortcut; its return action restores the active code tab.
- [x] Step 4: Remove the Learn activity button and simplify activity-bar dependencies while retaining the home button and concept-panel command.
- [x] Step 5: Run the focused tests and confirm navigation and shortcut requirements pass.

### Task 4: Check integration

**Files:**
- Verify: apps/desktop/tests/home-examples.test.mjs
- Verify: apps/desktop/tests/ide-shortcuts.test.mjs
- Verify: apps/desktop/tests/design-as-code-shell.test.mjs
- Verify: apps/desktop/tests/e2e-visual.mjs

- [x] Run the full frontend test suite and confirm all tests pass.
- [x] Run npm run build in apps/desktop and confirm TypeScript and Vite compilation pass.
- [x] Run npm run test:e2e and confirm both viewport sizes pass.
- [x] Review the final diff for duplicate IDs, unintended automatic learning views, and changes to existing example open behavior.
