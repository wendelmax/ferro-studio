# Trilha Didática de Objetos, Funções e Estados — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox syntax for tracking.

**Goal:** Deliver the approved desktop learning progression through searchable help, runnable Ferro examples, and one small two-screen project.

**Architecture:** Keep explanations in the existing desktop help catalogs and examples in the current Ferro/project catalogs. Reuse the existing screen runtime and static contracts; add regression tests at the help, exercise, and example-template boundaries.

**Tech Stack:** Ferro frontend/VM, Rust integration tests, TypeScript help catalog, desktop examples.

**Spec:** `docs/superpowers/specs/2026-12-02-trilha-didatica-objetos-funcoes-estados.md`

## Global Constraints

- Desktop only; no web integration.
- Do not change window transfer or result semantics.
- Do not present unsupported closures, first-class functions, or collection operators as Ferro syntax.
- Explain that functional style is a design choice, not a purity guarantee.
- All examples labeled executable must compile and have asserted output or validated project events.

## Review Focus

- A returned `Opcao<Registro>` must distinguish save from cancel in the parent screen.
- Both screen-local declarations for transferred data must remain structurally identical.
- The contract example must dispatch to both concrete implementations through one generic function.
- The learning exercise must be included in the trail exercise catalog and execute for each case.
- Help navigation must resolve the new topic from its search text and contextual keywords.

---

### Task 1: Add a small two-screen data-transfer example

**Files:** `crates/ferro-tela/assets/exemplos/editar-perfil/*`, `crates/ferro-tela/src/project.rs`, `crates/ferro-tela/tests/project.rs`

- [x] Add a desktop example with `JanelaPrincipal` and `EditarPerfil`. The parent passes `Perfil` to the child, handles `Opcao::Algum(perfil)` by updating its data, and leaves data unchanged for `Opcao::Nenhum`. Child save calls `Telas.concluir`; cancel calls `Telas.fechar`.
- [x] Add a project-template test that checks both designs, expected screen files, callback signatures, and the matching `Perfil` fields.
- [x] Run `cargo test --no-default-features -p ferro-tela --test project exemplo_editar_perfil`.

### Task 2: Add runnable contract example and exercise

**Files:** `crates/ferro-service/assets/exemplos-ferro/15-contratos-generics.fer`, `crates/ferro-service/src/ferro_examples.rs`, `crates/ferro-service/assets/exercicios/15-contrato-generico.licao`, `apps/desktop/src/learning/trail.ts`, migration/count tests.

- [x] Add one example with two records implementing a shared contract and called through the same generic function; assert both values in the example VM test.
- [x] Add one exercise whose unfinished generic operation is `item.medida()`, with cases for both record implementations.
- [x] Add a final contracts stage in the learning trail and verify unique IDs, example presence, and exercise definition linkage.
- [x] Run the focused example, exercise, and learning-trail tests.

### Task 3: Explain the progression in desktop help

**Files:** `apps/desktop/src/ferro-help.ts`, `apps/desktop/src/help-navigation.ts`, `apps/desktop/src/help-assets/topicos/linguagem_ferro/index.html`, `apps/desktop/tests/ferro-help.test.mjs`.

- [x] Add searchable help that orders records, named functions, enums/results and screen return values, functional-style transformations and their language limits, then contracts/generics.
- [x] Point to the introductory two-screen example and identify the Diário de Estudos as an advanced existing example.
- [x] Add contextual mappings for contract syntax and the new topic's key terms.
- [x] Test topic presence, ordering/limits, and contextual resolution.

### Task 4: Verify the examples and desktop suite

- [x] Run relevant Rust suites, desktop full test suite, `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, and `git diff --check`.
- [x] Review the final diff against issue #423 and update the issue after the PR is opened.


## Execução

- Task 1: projeto desktop `Editar perfil` registrado e coberto por teste de template e teste integrado de salvar/cancelar entre janelas.
- Task 2: exemplo de contratos executado para `Retangulo` e `Quadrado`; exercício genérico adicionado à trilha e validado.
- Task 3: tópico didático, busca contextual e ligação na página inicial da ajuda adicionados.
- Task 4: `cargo test -p ferro-tela --test project` (28 passed); teste integrado `exemplo_editar_perfil` (1 passed); exemplo, exercício e migração dos exemplos passaram; `npm test` (137 passed); `cargo clippy --all-targets -- -D warnings`, `cargo fmt --all --check` e `git diff --check` passaram.

Final review: self-review (no subagent tool).
