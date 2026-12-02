# Editor de cenas para jogos 2D Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement issue #394 with editable `.cena` files, typed scene data, Macroquad preview, and a game example using the scene.

**Architecture:** Add a scene format and analyzer alongside `.projeto` in `ferro-tela`, resolve scene resources in the existing program loader, and expose scene data as typed namespace constants without writing generated `.fer` files. Extend the desktop editor's format routing with a scene canvas and run its preview through the existing Macroquad game runtime.

**Tech Stack:** Rust (`ferro-tela`, `ferro-service`, Tauri workspace), TypeScript designer, Macroquad game runtime, Node and Rust integration tests.

**Spec:** `docs/superpowers/specs/2026-12-02-editor-cenas-jogos-design.md`

## Review Focus

- `.cena` parsing/formatting must preserve user properties and give source spans for diagnostics.
- Scene identifiers must resolve to the same concrete resource declared in project references.
- List members must expose stable parallel vectors and reject inconsistent properties.
- Scene preview dimensions and rendering must match the configured game window and exported/runtime Macroquad path.
- Editor operations must preserve unknown markup and never write generated `.fer` files.

### Task 1: Scene syntax and validation

**Files:** `crates/ferro-tela/src/scene.rs`, `crates/ferro-tela/src/lib.rs`, `crates/ferro-tela/tests/scene.rs`.

- [ ] Add a failing parser/validator test for a scene with an image and typed user property.
- [ ] Add a failing test for duplicate names, undeclared resources, out-of-stage coordinates, and inconsistent list members.
- [ ] Implement AST analysis and canonical formatting for `.cena` using shared markup parser primitives.
- [ ] Run focused scene tests and format tests.

### Task 2: Program loading and scene namespaces

**Files:** `crates/ferro-service/src/programa.rs`, program HIR/namespace integration, loader tests.

- [ ] Add a failing `.programa` integration test where game code reads `Fase1.jogador.x` and `Fase1.jogador.imagem` from a referenced image.
- [ ] Add a failing test for unresolved resource and inconsistent scene list schema.
- [ ] Load and validate `.cena` assets safely inside game projects/libraries and expose typed constants to analysis, VM, autocomplete and export.
- [ ] Verify no generated `.fer` source is written to disk.

### Task 3: Scene editor and file navigation

**Files:** desktop file-format registry, Tauri workspace commands, editor tabs, designer modules/styles, desktop tests.

- [ ] Add failing tests that a `.cena` opens in visual mode and toggles to markup mode.
- [ ] Implement scene-specific canvas objects, selection, drag/resize, property editing and library sprite palette.
- [ ] Add file save/rename/create handling without converting scene markup to `.design`.
- [ ] Test round-tripping of unknown/user properties and editor undo/redo.

### Task 4: Macroquad preview and example migration

**Files:** game preview lifecycle, `crates/ferro-tela/assets/exemplos`, `crates/ferro-service/tests` and CI.

- [ ] Add a failing test for rendering a scene into the configured game-window preview.
- [ ] Connect the scene canvas preview to the Macroquad rendering path and project resource loader.
- [ ] Update Coletor de Estrelas so the initial ship location and background come from a scene.
- [ ] Run the sample in VM and exported Rust; add preview smoke coverage.

### Task 5: Full verification and issue update

- [ ] Run relevant Rust and desktop tests, game smoke, formatting, lint and `git diff --check`.
- [ ] Review all acceptance criteria in issue #394 and update the issue/PR.
