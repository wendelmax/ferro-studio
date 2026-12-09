import assert from "node:assert/strict";
import test from "node:test";
import { createAccessibilityAuditSection } from "../src/designer/side-panel.ts";
import { createDomEnvironment } from "./support/dom-env.mjs";

test("accessibility findings are announced and select their source component", () => {
  const previous = globalThis.document;
  createDomEnvironment();
  const selected = [];
  try {
    const section = createAccessibilityAuditSection(
      [
        {
          severity: "warning",
          rule: "accessibility.missing-name",
          message: "CaixaTexto sem nome acessível",
          path: [0, 1],
          property: "Descricao",
        },
      ],
      (finding) => selected.push(finding.path),
    );
    const button = section.querySelector("button");

    assert.equal(section.getAttribute("role"), "region");
    assert.equal(section.getAttribute("aria-label"), "Auditoria de acessibilidade");
    assert.match(button.textContent, /Aviso: CaixaTexto sem nome acessível/);
    assert.match(button.getAttribute("aria-label"), /Descricao/);
    button.onclick();
    assert.deepEqual(selected, [[0, 1]]);
  } finally {
    globalThis.document = previous;
  }
});

test("empty accessibility audit explains that no warnings were found", () => {
  const previous = globalThis.document;
  createDomEnvironment();
  try {
    const section = createAccessibilityAuditSection([], () => {});
    assert.match(section.textContent, /Nenhum aviso de acessibilidade/);
    assert.equal(section.querySelector("button"), null);
  } finally {
    globalThis.document = previous;
  }
});
