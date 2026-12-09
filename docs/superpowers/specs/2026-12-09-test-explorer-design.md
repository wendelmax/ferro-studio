# Test Explorer Design

## Intent

Unify the existing `.licao` case runner and Cargo test runner in the Testes panel. Developers and learners should see which supported targets are available, run a selected target or all targets, understand the result, and discard results that belong to an obsolete document or workspace.

## Goals

- Discover open Ferro exercises with runnable cases and active Cargo workspaces.
- Deduplicate Cargo targets by workspace and prevent duplicate concurrent runs.
- Run one target or all targets; rerun failed targets and cancel a running Cargo test.
- Keep exercise results scoped to the exact document revision and Cargo results scoped to workspace identity and run generation.
- Show pass/fail/build/cancel states, summaries, and output details that the executor provides.
- Keep keyboard access and clear empty, unavailable-toolchain, build-error, and cancelled states.

## Non-goals

- Create a general test framework for arbitrary `.fer` files.
- Dynamically enumerate Cargo crates or test functions beyond `cargo test` output.
- Cancel exercise evaluation where the evaluator has no cancellation API.
- Invent file/line navigation when Cargo output has no source location.

## Constraints

- Reuse `test_cargo_project_with_cancel` and its `CargoProjectTestResult` from `ferro-service`.
- Reuse exercise evaluation and its stale-document guard.
- Cargo may run build scripts, procedural macros, and test code; preserve explicit consent and existing process limits.
- Do not start more than one run for the same target; `Executar todos` runs targets sequentially.

## Approaches

1. **Replace the current panel with one result stream.** Simple, but hides individual target state and makes reruns ambiguous.
2. **Add a target list and independent result rows inside the existing Testes panel. Selected.** Preserves the existing panel entry point, makes target identity and concurrency visible, and lets each executor retain its own detail.
3. **Create a separate Test Explorer window.** Rejected because it duplicates navigation and output UI without adding capabilities the current panel lacks.

## Behavior

Each discovered target has a stable ID, kind (`exercise` or `cargo`), display name, workspace/tab identity, and the revision token used for its latest run. Exercise targets use the existing immutable document identity plus generation. Cargo targets use workspace ID plus a per-workspace generation; changing or closing the workspace invalidates in-flight results. A target row offers run, cancel when supported, status, summary, and available detail. The panel offers Run all and rerun failed. Run all is sequential and skips targets that became stale or already active.

Cargo test is registered through the existing run registry, obtains explicit consent before execution, calls the existing service API, and sends the result into the target row. A failed Cargo run displays bounded stdout/stderr and test failure names; it only offers source navigation when a concrete file and line can be parsed reliably. Exercise results retain their case failures and hints.

If no targets exist, explain how to open a `.licao` exercise or a Cargo workspace. If Cargo is detected but unavailable, explain that Cargo must be installed. The list, row actions, status, and result details remain keyboard and screen-reader accessible.

## Implementation decisions

- Keep discovery and state transitions in a focused frontend module; keep UI rendering in the existing exercise workbench/Testes panel composition.
- Use the existing Tauri run IDs and `stop` command for Cargo cancellation.
- Use one run generation per target and verify workspace/tab presence before applying a completion.
- Keep Cargo stdout/stderr intact up to service output bounds; do not synthesize a source location.

## Acceptance

The issue #592 acceptance criteria and verification remain authoritative, including switching between target kinds, no duplicate runs, stale-result rejection, failure detail/navigation only when locatable, and accessible empty/unavailable/cancel/build states.
