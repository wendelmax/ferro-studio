import assert from "node:assert/strict";
import test from "node:test";
import { EditorState } from "@codemirror/state";
import {
  screenDeclarationsField,
  screenDeclarationText,
  setScreenDeclarationsEffect,
} from "../src/designer/codebehind-declarations.ts";

test("generated screen declarations are presented as a read-only view of designer members", () => {
  assert.equal(
    screenDeclarationText("JanelaPrincipal", [
      { label: "btnSalvar", detail: "Botao" },
      { label: "imagemLogo", detail: "Imagem" },
    ]),
    [
      "// Componentes declarados em JanelaPrincipal.design (gerados pelo designer)",
      "// tela.btnSalvar: Botao",
      "// tela.imagemLogo: Imagem",
    ].join("\n"),
  );
});

test("empty screen member lists hide the generated declaration view", () => {
  assert.equal(screenDeclarationText("JanelaPrincipal", []), "");
});

test("the generated member block stays outside the source document and can be cleared", () => {
  const source =
    "funcao btnSalvar_clicar(tela: JanelaPrincipal) -> JanelaPrincipal { retorne tela; }";
  const state = EditorState.create({ doc: source, extensions: [screenDeclarationsField] });
  const generated = state.update({
    effects: setScreenDeclarationsEffect.of("// tela.btnSalvar: Botao"),
  }).state;
  assert.equal(generated.doc.toString(), source);
  let decorations = 0;
  generated.field(screenDeclarationsField).between(0, source.length, () => decorations++);
  assert.equal(decorations, 1);

  const cleared = generated.update({ effects: setScreenDeclarationsEffect.of("") }).state;
  let remaining = 0;
  cleared.field(screenDeclarationsField).between(0, source.length, () => remaining++);
  assert.equal(remaining, 0);
});
