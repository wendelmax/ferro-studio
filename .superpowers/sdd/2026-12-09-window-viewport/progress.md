# SDD ledger — plan: docs/superpowers/plans/2026-12-09-window-viewport.md

Pre-flight: Task 1 produces `PreviewSize`, `parseCustomPreviewSize`, `findOverflowingControls`, and optional root-size override; Task 2 consumes `PreviewSize` in the shell/live renderer, and Task 3 consumes overflow results to present selectable warnings. Types are structural and do not introduce a cross-module runtime dependency.
Ruling: The `.design` schema lists `Ancora`, but the Slint generator does not emit runtime anchor behavior. The preview will use implemented layout rules and will not claim anchor-aware reflow; the UI will explain the limitation.
Baseline: `npm test` passed 154/154 before implementation.
Task 1: complete (commits dae3395..dae3395, tests: node --experimental-strip-types --test apps/desktop/tests/window-viewport.test.mjs apps/desktop/tests/designer-canvas-model.test.mjs → ℹ duration_ms 84.088405)
Task 2: complete (commits dae3395..dae3395, tests: node --experimental-strip-types --test apps/desktop/tests/designer-shell.test.mjs apps/desktop/tests/designer-live-run.test.mjs → ℹ duration_ms 119.520366)
Task 3: complete (commits dae3395..dae3395, tests: node --experimental-strip-types --test apps/desktop/tests/designer-shell.test.mjs apps/desktop/tests/window-viewport.test.mjs → ℹ duration_ms 114.829115)
