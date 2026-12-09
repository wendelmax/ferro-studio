import assert from "node:assert/strict";
import test from "node:test";
import { StringStream } from "@codemirror/language";
import { completeMarkup, markupStreamParser } from "../src/editor/markup-language.ts";

function tokens(line) {
  const state = markupStreamParser.startState();
  const stream = new StringStream(line, 4, 4);
  const out = [];
  while (!stream.eol()) {
    const style = markupStreamParser.token(stream, state);
    if (style) out.push([stream.current(), style]);
    stream.start = stream.pos;
  }
  return out;
}

function completionContext(source) {
  return { pos: source.length, state: { doc: { toString: () => source } } };
}

const designSchema = {
  window: {
    name: "Janela",
    label: "Janela",
    description: "Janela desktop",
    category: "container",
    layout: "free",
    attributes: [],
  },
  elements: [
    {
      name: "CaixaTexto",
      label: "Caixa de texto",
      description: "Entrada de texto",
      category: "control",
      layout: "none",
      attributes: [
        { name: "Nome", description: "Nome do controle", type: "name", required: false },
        { name: "X", description: "Posição horizontal", type: "integer", required: false },
      ],
    },
    {
      name: "MenuContexto",
      label: "Menu de contexto",
      description: "Menu contextual",
      category: "component",
      layout: "menu",
      attributes: [
        { name: "Nome", description: "Nome do menu", type: "name", required: false },
        { name: "Alvo", description: "Controle associado", type: "text", required: true },
      ],
    },
  ],
};

test("highlights tags, attributes, values and bindings of a .design line", () => {
  assert.deepEqual(tokens('<Rotulo Texto="Olá, {dados.nome}!" />'), [
    ["<", "angleBracket"],
    ["Rotulo", "tagName"],
    ["Texto", "attributeName"],
    ["=", "operator"],
    ['"', "attributeValue"],
    ["Olá, ", "attributeValue"],
    ["{dados.nome}", "string.special"],
    ["!", "attributeValue"],
    ['"', "attributeValue"],
    ["/>", "angleBracket"],
  ]);
});

test("escaped braces and entities are not bindings", () => {
  const styles = tokens('<Rotulo Texto="\\{a\\} &amp;" />').map(([, style]) => style);
  assert.ok(!styles.includes("string.special"));
  assert.ok(styles.includes("character"));
});

test("comments and closing tags", () => {
  assert.deepEqual(tokens("<!-- nota -->"), [["<!-- nota -->", "comment"]]);
  assert.deepEqual(tokens("</Pilha>"), [
    ["</", "angleBracket"],
    ["Pilha", "tagName"],
    [">", "angleBracket"],
  ]);
});

test("offers component tags and switches to attributes after a space", () => {
  const tagResult = completeMarkup(completionContext("<CaixaTexto"), designSchema);
  assert.ok(tagResult.options.some(({ label }) => label === "CaixaTexto"));

  const attributeResult = completeMarkup(completionContext("<CaixaTexto "), designSchema);
  assert.ok(
    attributeResult.options.some(({ label, detail }) => label === "Nome" && detail.startsWith("Acesso no code-behind")),
  );
  assert.ok(attributeResult.options.some(({ label }) => label === "X"));
  assert.ok(!attributeResult.options.some(({ label }) => label === "CaixaTexto"));
});

test("marks required attributes in the attribute completion list", () => {
  const result = completeMarkup(completionContext("<MenuContexto "), designSchema);
  assert.equal(result.options.find(({ label }) => label === "Alvo")?.detail, "Obrigatório · text");
});
