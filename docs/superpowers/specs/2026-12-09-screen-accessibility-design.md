# Screen accessibility audit design

## Intent

Help people catch accessibility problems while designing a Ferro Tela window. The audit is deterministic, informative, tied to the `.design` tree, and can select the affected component in the inspector/canvas.

## Goals

- Let `<Rotulo Para="nomeDoControle">` explicitly associate visible text with a named control.
- Validate the reference and emit the association as Slint `accessible-label` for controls whose Slint widget does not derive a name from visible text.
- Report interactive controls that have neither an effective visible name nor `Descricao`.
- Keep audit findings non-blocking and navigable by keyboard.
- Recompute findings when the design changes and document the rules.

## Non-goals

- Claim complete WCAG conformance or replace assistive-technology testing.
- Infer label relationships from proximity or layout.
- Report focus order as an error without evidence from the generated/runtime tree.

## Approaches

1. **Explicit association plus static tree audit (chosen):** `Para` names the target, validation rejects unresolved targets, Slint generation transfers label text, and a pure audit uses schema and tree information. Deterministic and reviewable; requires an explicit attribute.
2. **Guess associations from nearby controls:** convenient in simple layouts, but creates false positives in nested or reordered layouts.
3. **Audit only the live Slint tree:** reflects runtime semantics, but cannot help when preview is unavailable and lacks source-level relationship metadata.

## Decisions

- `Para` is a non-binding `ControlReference`, not a control declaration.
- Explicit `Descricao` takes precedence over a linked `<Rotulo>`; existing widget-provided accessible names remain sufficient.
- Static audit warnings never block rendering or execution. Each warning carries element path and relevant property so the inspector can select the element.
- Rules cover only controls/conditions whose accessible naming can be proven from the `.design` source and Slint widget semantics.

## Acceptance

Follow issue #598: accessible names recognize visible widget text and associated labels; the inspector lists actionable, keyboard-accessible, non-blocking findings; findings update with edits; help explains remediation; tests cover valid and invalid references and prevent warnings for nested controls, labels, titled tabs, and widget-provided names.
