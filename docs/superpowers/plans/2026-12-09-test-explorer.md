# Unified Test Explorer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Unify discovery, execution, cancellation, and results for open Ferro exercise cases and active Cargo workspaces in the existing Testes panel.

**Architecture:** Add a pure target/state model in `learning/test-explorer.ts`, adapt the existing tests panel controller to run targets and reject stale completions, and extend the existing Tauri Cargo run path with a dedicated `cargo test` command. Keep executor-specific result detail while sharing target identity and panel presentation.

**Tech Stack:** TypeScript, Node test runner, Tauri commands, Rust `ferro-service`, existing CodeMirror tab/workspace state.

**Spec:** `docs/superpowers/specs/2026-12-09-test-explorer-design.md`

## Global Constraints

- Reuse `test_cargo_project_with_cancel` and `CargoProjectTestResult`.
- Preserve explicit consent, process limits, output bounds, and cancellation for Cargo.
- Exercise result identity includes document object and generation.
- Cargo result identity includes workspace ID and generation.
- `Executar todos` is sequential and deduplicates Cargo workspace IDs.
- Never invent a source/line for test output without a concrete location.
- No general test framework for arbitrary `.fer` files.

## Review Focus

- A tab closes or switches workspace while Cargo is running; its result must not attach to the replacement workspace. Test in Task 4.
- The same Cargo workspace has multiple open Rust tabs; discovery and Run all must contain one Cargo target. Test in Task 1.
- A target is already running when Run all is requested; it must not start twice. Test in Task 3.
- Cargo is unavailable or the command fails before test execution; the target must show a distinct actionable state. Test in Task 2.
- Cargo output contains no reliable location; details remain visible without an invented navigation action. Test in Task 5.

---

### Task 1: Target discovery and identity model

**Files:**
- Create: `apps/desktop/src/learning/test-explorer.ts`
- Modify: `apps/desktop/src/state/tab.ts`
- Test: `apps/desktop/tests/test-explorer.test.mjs`

**Interfaces:**
- Produces `TestTarget` discriminated union: exercise target `{ id, kind: "exercise", tabId, document, generation, name }`; Cargo target `{ id, kind: "cargo", workspaceId, workspacePath, generation, name }`.
- Produces `discoverTestTargets(tabs: Tab[]): TestTarget[]`, deduplicating Cargo targets by workspace ID and including only exercises with at least one case.
- Produces `isCurrentTestTarget(target, currentTarget, exists): boolean` based on ID and generation plus tab/workspace existence.

- [ ] **Step 1: Write failing discovery tests** for one exercise, two Cargo tabs in one workspace, two Cargo workspaces, and an exercise with zero cases.
- [ ] **Step 2: Run** `node --experimental-strip-types --test tests/test-explorer.test.mjs`; confirm the missing module/functions fail.
- [ ] **Step 3: Implement** the target types and pure discovery/currentness helpers; add generation state to `Tab` only where required.
- [ ] **Step 4: Run** the same test command; all discovery and currentness assertions pass.

### Task 2: Safe Cargo test command

**Files:**
- Modify: `apps/desktop/src-tauri/src/commands/run.rs`
- Modify: `apps/desktop/src-tauri/src/lib.rs`
- Modify: `apps/desktop/src/api/run.ts`
- Modify: `apps/desktop/src/api/types.ts` and generated types if required
- Test: `apps/desktop/tests/ipc-contracts.test.mjs`

**Interfaces:**
- Add Tauri `cargo_test_project(runs, workspace, id, workspace_id, manifest_path, confirmed) -> Result<CargoProjectTestResult, String>`.
- Add API `registerRustSourceRun()` + `testCargoProject(id, workspaceId, manifestPath, confirmed)` using existing Cargo test DTO.
- Consumes existing `stop(id)` to cancel.

- [ ] **Step 1: Write failing IPC/type tests** for command name, arguments, and result serialization.
- [ ] **Step 2: Run** the targeted test; confirm expected command/type is missing.
- [ ] **Step 3: Implement** workspace-root validation, manifest confinement, explicit consent, cancellation registration/removal, and blocking service execution via `spawn_blocking`.
- [ ] **Step 4: Run** `cargo fmt --all --check`, `cargo test -p ferro-service cargo_project`, and targeted npm IPC tests.

### Task 3: Multi-target panel controller

**Files:**
- Modify: `apps/desktop/src/run/tests-panel.ts`
- Modify: `apps/desktop/src/learning/exercise-workbench.ts`
- Modify: `apps/desktop/src/state/tab.ts`
- Test: `apps/desktop/tests/run-tests-panel-controller.test.mjs`

**Interfaces:**
- Add controller operations `runTarget(id)`, `runAll()`, `rerunFailed()`, and `cancelTarget(id)`.
- Inject discovery, Cargo registration/execution/stop, consent, active workspace identity, and target-list view operations.
- Keep exercise evaluator and its current revision guard.

- [ ] **Step 1: Write failing controller tests** for sequential run-all, duplicate suppression, rerun failures, cancellation, and workspace/document stale completion.
- [ ] **Step 2: Run** targeted controller tests and confirm they fail on missing multi-target behavior.
- [ ] **Step 3: Implement** per-target generation/status transitions; check currentness before storing any completion; run all sequentially and skip stale/running IDs.
- [ ] **Step 4: Run** targeted controller tests; verify run order and stale-result rejection.

### Task 4: Accessible target-list UI

**Files:**
- Modify: `apps/desktop/index.html`
- Modify: `apps/desktop/src/learning/exercise-workbench.ts`
- Modify: `apps/desktop/src/styles/panels.css`
- Test: `apps/desktop/tests/exercise-test-panel.test.mjs`
- Test: `apps/desktop/tests/run-tests-panel-controller.test.mjs`

- [ ] **Step 1: Write failing view tests** for empty guidance, Cargo-unavailable guidance, target list labels, running/cancel state, counts, and keyboard-operable row actions.
- [ ] **Step 2: Run** targeted panel tests and confirm new view behavior is absent.
- [ ] **Step 3: Implement** target rows, Run all, rerun failed, cancel, and status/details using semantic buttons, labelled list, `role="status"`, and `role="alert"` for errors.
- [ ] **Step 4: Run** targeted panel tests and `npm run lint`.

### Task 5: Results, details, and optional navigation

**Files:**
- Modify: `apps/desktop/src/learning/test-explorer.ts`
- Modify: `apps/desktop/src/run/tests-panel.ts`
- Modify: `apps/desktop/src/learning/exercise-workbench.ts`
- Test: `apps/desktop/tests/test-explorer.test.mjs`
- Test: `apps/desktop/tests/run-tests-panel-controller.test.mjs`

- [ ] **Step 1: Write failing tests** for pass/fail/build/cancel summaries, retained bounded stdout/stderr, and navigation only for parsed concrete file/line locations.
- [ ] **Step 2: Run** targeted tests and confirm unsupported result/navigation paths fail.
- [ ] **Step 3: Implement** result formatting; allow source navigation only when the Cargo diagnostic parser returns a validated workspace-relative path and positive line.
- [ ] **Step 4: Run** targeted tests and service Cargo tests.

### Task 6: Full verification and PR

**Files:**
- Verify changed frontend and Rust crates; no unrelated files.

- [ ] **Step 1: Run** `npm test`, `npm run build`, and `npm run lint` from `apps/desktop`.
- [ ] **Step 2: Run** `cargo fmt --all --check`, `cargo test -p ferro-service`, `cargo clippy -p ferro-service --all-targets -- -D warnings`, and `cargo check -p ferro-desktop --lib`.
- [ ] **Step 3: Inspect** `git diff --check` and confirm only issue #592 files are included.
- [ ] **Step 4: Commit** as `feat: unificar execução de testes no Test Explorer`, push branch `issue/592`, and open a PR with `Closes #592`.
