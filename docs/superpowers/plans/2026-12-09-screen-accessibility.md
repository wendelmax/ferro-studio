# Screen accessibility audit Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a deterministic accessibility audit for Ferro Tela designs and explicit label-to-control associations.

**Architecture:** Extend the `.design` schema and validator with `Para`, then use that relationship in Slint generation and a pure audit API. Show findings in the designer side panel with selection actions and update them alongside the parsed tree.

**Tech Stack:** Rust `ferro-tela` / `ferro-service`, TypeScript desktop designer, Node and Cargo test suites.

**Spec:** `docs/superpowers/specs/2026-12-09-screen-accessibility-design.md`

## Global Constraints

- Warnings do not block preview or execution.
- Do not infer label relationships from proximity.
- Do not report focus-order defects without verifiable runtime evidence.
- Do not warn when Slint already provides an effective accessible name.

## Review Focus

- A label references a missing or invalid control: validation points to `Para` and suggests a valid name.
- Explicit `Descricao` and linked label coexist: generated name is deterministic and the audit does not report a missing name.
- Label and target are nested in containers/tabs: path mapping still selects the right component.
- Malformed `.design` source: audit safely returns no findings while normal parse diagnostics remain visible.
- Preview recompilation updates the inspector without stealing keyboard focus.

### Task 1: Model associations and accessible names

**Files:** `crates/ferro-tela/src/schema.rs`, `crates/ferro-tela/src/validate.rs`, `crates/ferro-tela/src/slint.rs`, `crates/ferro-tela/tests/design.rs`, `crates/ferro-tela/tests/slint.rs`.

- [ ] Add failing tests for recognized `Para`, unresolved references, and generated `accessible-label`.
- [ ] Run the targeted Rust tests and confirm the new cases fail for missing schema/validation/output.
- [ ] Add `ValueType::ControlReference`, `Rotulo.Para`, and a post-tree reference check; do not register the referenced name as a declaration.
- [ ] Generate `accessible-label` for `Descricao` and associated Rotulo text, preserving existing widget labels and explicit-description precedence.
- [ ] Run `cargo test -p ferro-tela design` and `cargo test -p ferro-tela slint`.

### Task 2: Pure accessibility findings and service API

**Files:** `crates/ferro-tela/src/accessibility.rs`, `crates/ferro-tela/src/lib.rs`, `crates/ferro-service/src/designer.rs`, `crates/ferro-service/src/lib.rs`, Tauri design command/registration, generated service types and API.

- [ ] Add failing Rust tests for unnamed text-entry controls, named buttons/tabs, associated labels, explicit descriptions, and stable element paths.
- [ ] Run tests and confirm missing audit API/finding behavior.
- [ ] Implement `accessibility_audit(source) -> Vec<AccessibilityFinding>` with severity, message, path, and property; malformed source yields no audit findings.
- [ ] Expose the function through service-generated TypeScript types and Tauri IPC; retain ordinary design diagnostics separately.
- [ ] Run `cargo test -p ferro-tela` and focused service IPC/type tests.

### Task 3: Inspector warnings and navigation

**Files:** `apps/desktop/src/api/designer.ts`, `apps/desktop/src/designer/designer-shell.ts`, `apps/desktop/src/designer/side-panel.ts`, related tests.

- [ ] Add failing tests for accessible finding list, severity/message/property text, and selecting a finding's path without changing focus when refresh completes.
- [ ] Run targeted tests and confirm the warning section/navigation are absent.
- [ ] Request audit findings for each current design render, discard stale responses by render generation/source identity, and pass findings to the side panel.
- [ ] Render a labelled, keyboard-operable inspector section; selecting a finding selects its path and highlights it in the canvas.
- [ ] Verify findings recompute on edits and do not block preview; run relevant frontend tests and lint.

### Task 4: Help, full verification, and PR

**Files:** existing Ferro Tela/desktop help content and relevant tests.

- [ ] Document `Rotulo.Para`, `Descricao`, the rules, and remediations with tests.
- [ ] Run `cargo fmt --all --check`, `cargo test -p ferro-tela`, `cargo test -p ferro-service`, `npm test`, `npm run build`, and `npm run lint`.
- [ ] Inspect the diff, commit, push branch `issue/598`, and open a PR closing #598.
