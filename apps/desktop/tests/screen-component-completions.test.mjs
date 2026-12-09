import assert from "node:assert/strict";
import test from "node:test";
import {
  completeFerro,
  screenComponentCompletions,
  screenPropertyCompletions,
} from "../src/language/ferro-language.ts";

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
  const result = await completeFerro(
    contextAt(source, "tela."),
    () => [],
    async (windowType) => {
      assert.equal(windowType, "JanelaPrincipal");
      return [
        { label: "btnSalvar", type: "property", detail: "Botao" },
        { label: "imagemLogo", type: "property", detail: "Imagem" },
      ];
    },
  );
  assert.deepEqual(
    result.options.map(({ label, detail }) => [label, detail]),
    [
      ["btnSalvar", "Botao"],
      ["imagemLogo", "Imagem"],
    ],
  );
});

test("code-behind completion follows a local alias of the window parameter", async () => {
  const source = [
    "funcao botao1_clicar(tela: JanelaPrincipal) -> JanelaPrincipal {",
    "    seja mutavel t: JanelaPrincipal = tela;",
    '    Dialogo.mensagem("oi {t.caixaTexto2.texto}");',
    "    t.caixaTexto2.",
    "}",
  ].join("\n");
  let requested;
  const result = await completeFerro(
    contextAt(source, "t.caixaTexto2."),
    () => [],
    async (windowType, path) => {
      requested = [windowType, path];
      return [{ label: "texto", type: "property", detail: "CaixaTexto: cadeia" }];
    },
  );
  assert.deepEqual(requested, ["JanelaPrincipal", ["caixaTexto2"]]);
  assert.equal(result.options[0].label, "texto");
});

test("completion forwards the selected component path for its properties", async () => {
  const source = "funcao salvar(tela: JanelaPrincipal) -> JanelaPrincipal {\n    tela.btnSalvar.\n}";
  let requested;
  const result = await completeFerro(
    contextAt(source, "tela.btnSalvar."),
    () => [],
    async (windowType, path) => {
      requested = [windowType, path];
      return [{ label: "texto", type: "property", detail: "Botao: cadeia" }];
    },
  );
  assert.deepEqual(requested, ["JanelaPrincipal", ["btnSalvar"]]);
  assert.equal(result.options[0].label, "texto");
});

test("screen receiver properties take priority over the Tela standard library module", async () => {
  const source = "funcao btnOla_clicar(tela: JanelaPrincipal) -> JanelaPrincipal {\n    tela.txtNome.\n}";
  let requested;
  const result = await completeFerro(
    contextAt(source, "tela.txtNome."),
    () => [],
    async (windowType, path) => {
      requested = [windowType, path];
      return [{ label: "texto", type: "property", detail: "CaixaTexto: cadeia" }];
    },
  );
  assert.deepEqual(requested, ["JanelaPrincipal", ["txtNome"]]);
  assert.equal(result.options[0].label, "texto");
});

test("screen receiver components take priority over a program namespace with the same name", async () => {
  const source = "funcao btnSalvar_clicar(tela: JanelaPrincipal) -> JanelaPrincipal {\n    tela.btnSalvar.\n}";
  const result = await completeFerro(
    contextAt(source, "tela.btnSalvar."),
    () => [{ name: "tela", functions: ["abrir"], constants: [], members: { btnSalvar: ["errado"] } }],
    async (windowType, path) => {
      assert.equal(windowType, "JanelaPrincipal");
      assert.deepEqual(path, ["btnSalvar"]);
      return [{ label: "texto", type: "property", detail: "Botao: cadeia" }];
    },
  );
  assert.equal(result.options[0].label, "texto");
});

test("Telas module completions remain available outside a screen receiver", async () => {
  const source = "funcao inicio() {\n    Telas.\n}";
  const result = completeFerro(
    contextAt(source, "Telas."),
    () => [],
    async () => [],
  );
  assert.ok(result.options.some(({ label }) => label === "abrir"));
});

test("a standard-library namespace keeps its identity when a parameter has the same name", async () => {
  const source = "funcao salvar(Dialogo: JanelaPrincipal) -> JanelaPrincipal {\n    Dialogo.\n}";
  const result = completeFerro(
    contextAt(source, "Dialogo."),
    () => [],
    async () => [{ label: "controle", type: "property" }],
  );
  assert.ok(result.options.some(({ label }) => label === "mensagem"));
  assert.ok(!result.options.some(({ label }) => label === "controle"));
});

test("ordinary local values do not produce screen component suggestions", async () => {
  const source = "funcao calcular(valor: inteiro) -> inteiro {\n    valor.\n}";
  const result = completeFerro(
    contextAt(source, "valor."),
    () => [],
    async () => [],
  );
  assert.equal(await result, null);
});

test("screen completion lists named controls from nested designer elements", () => {
  const tree = {
    tag: "Janela",
    attributes: [{ name: "Nome", value: "JanelaPrincipal" }],
    children: [
      {
        tag: "Pilha",
        attributes: [],
        children: [
          { tag: "Botao", attributes: [{ name: "Nome", value: "btnSalvar" }], children: [] },
          { tag: "Imagem", attributes: [{ name: "Nome", value: "imagemLogo" }], children: [] },
        ],
      },
      { tag: "DadosExemplo", attributes: [], children: [] },
    ],
  };
  assert.deepEqual(
    screenComponentCompletions(tree, "JanelaPrincipal").map(({ label, detail }) => [label, detail]),
    [
      ["btnSalvar", "Botao"],
      ["imagemLogo", "Imagem"],
    ],
  );
  assert.deepEqual(screenComponentCompletions(tree, "OutraJanela"), []);
});

test("component completion lists only code-behind properties that the screen type exposes", () => {
  const tree = {
    tag: "Janela",
    attributes: [{ name: "Nome", value: "JanelaPrincipal" }],
    children: [{ tag: "Botao", attributes: [{ name: "Nome", value: "btnSalvar" }], children: [] }],
  };
  const schema = {
    elements: [
      {
        name: "Botao",
        layout: "none",
        attributes: [
          { name: "Nome", type: "name", placement: "any" },
          { name: "TextoVazio", type: "text", placement: "any" },
          { name: "Habilitado", type: "bool", placement: "any" },
          { name: "AoClicar", type: "event", placement: "any" },
          { name: "Ancora", type: "anchors", placement: "free" },
          { name: "X", type: "integer", placement: "free" },
          { name: "Formato", type: "integer", placement: "any" },
        ],
      },
    ],
  };
  const options = screenPropertyCompletions(tree, schema, "JanelaPrincipal", ["btnSalvar"]);
  assert.deepEqual(
    options.map(({ label }) => label),
    ["texto_vazio", "habilitado", "x"],
  );
  assert.equal(options.find(({ label }) => label === "x").detail, "Botao: inteiro");
  assert.equal(options.find(({ label }) => label === "habilitado").detail, "Botao: logico");
  assert.deepEqual(screenPropertyCompletions(tree, schema, "JanelaPrincipal", ["missing"]), []);
});
