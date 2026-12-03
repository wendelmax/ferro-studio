import assert from "node:assert/strict";
import test from "node:test";
import { completeFerro, screenComponentCompletions } from "../src/ferro-language.ts";

function contextAt(source, needle) {
  const pos = source.lastIndexOf(needle) + needle.length;
  return {
    pos,
    explicit: true,
    state: { doc: { toString: () => source } },
    matchBefore(expression) {
      const before = source.slice(0, pos);
      const flags = expression.flags.replace(/[gy]/g, "");
      const match = before.match(new RegExp(`(?:${expression.source})$`, flags));
      return match ? { from: pos - match[0].length, text: match[0] } : null;
    },
  };
}

test("code-behind completion exposes named screen controls after the window argument", async () => {
  const source = "funcao btnSalvar_clicar(tela: JanelaPrincipal) -> JanelaPrincipal {\n    tela.\n}";
  const result = await completeFerro(contextAt(source, "tela."), () => [], async (windowType) => {
    assert.equal(windowType, "JanelaPrincipal");
    return [{ label: "btnSalvar", type: "property", detail: "Botao" }, { label: "imagemLogo", type: "property", detail: "Imagem" }];
  });
  assert.deepEqual(result.options.map(({ label, detail }) => [label, detail]), [
    ["btnSalvar", "Botao"], ["imagemLogo", "Imagem"],
  ]);
});

test("ordinary local values do not produce screen component suggestions", async () => {
  const source = "funcao calcular(valor: inteiro) -> inteiro {\n    valor.\n}";
  const result = completeFerro(contextAt(source, "valor."), () => [], async () => []);
  assert.equal(await result, null);
});

test("screen completion lists named controls from nested designer elements", () => {
  const tree = {
    tag: "Janela",
    attributes: [{ name: "Nome", value: "JanelaPrincipal" }],
    children: [
      { tag: "Pilha", attributes: [], children: [
        { tag: "Botao", attributes: [{ name: "Nome", value: "btnSalvar" }], children: [] },
        { tag: "Imagem", attributes: [{ name: "Nome", value: "imagemLogo" }], children: [] },
      ] },
      { tag: "DadosExemplo", attributes: [], children: [] },
    ],
  };
  assert.deepEqual(screenComponentCompletions(tree, "JanelaPrincipal").map(({ label, detail }) => [label, detail]), [
    ["btnSalvar", "Botao"], ["imagemLogo", "Imagem"],
  ]);
  assert.deepEqual(screenComponentCompletions(tree, "OutraJanela"), []);
});
