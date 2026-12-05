import assert from "node:assert/strict";
import test from "node:test";
import {
  chooseImageResource,
  imageChoiceOptions,
  imageResourcePaths,
  isImageResourcePath,
  workspaceRelativeImagePath,
} from "../src/designer/image-resource.ts";

test("lista somente imagens compatíveis e mantém ordenação estável", () => {
  assert.deepEqual(
    imageResourcePaths(["recursos/z.WEBP", "janela.design", "recursos/a.png", "som.wav"]),
    ["recursos/a.png", "recursos/z.WEBP"],
  );
  assert.equal(isImageResourcePath("recursos/foto.jpeg"), true);
  assert.equal(isImageResourcePath("recursos/som.wav"), false);
});

test("converte seleção local em caminho relativo somente dentro da raiz", () => {
  assert.equal(
    workspaceRelativeImagePath("/projetos/App", "/projetos/App/recursos/logo.png"),
    "recursos/logo.png",
  );
  assert.equal(workspaceRelativeImagePath("/projetos/App", "/projetos/App/../fora.png"), null);
  assert.equal(workspaceRelativeImagePath("/projetos/App", "/fora/logo.png"), null);
  assert.equal(workspaceRelativeImagePath("/projetos/App", "/projetos/App/arquivo.fer"), null);
  assert.equal(
    workspaceRelativeImagePath("C:\\Apps\\Jogo", "c:\\apps\\jogo\\recursos\\navio.PNG"),
    "recursos/navio.PNG",
  );
});

test("cancelar não chama alteração e recurso ausente continua visível", async () => {
  const current = "recursos/removido.png";
  assert.deepEqual(imageChoiceOptions(current, ["recursos/logo.png"]), [
    current,
    "recursos/logo.png",
  ]);
  let applied = false;
  const selected = await chooseImageResource(
    async () => null,
    () => {
      applied = true;
    },
  );
  assert.equal(selected, null);
  assert.equal(applied, false, "cancelamento não pode gravar o design");
  assert.equal(
    await chooseImageResource(
      async () => "recursos/novo.png",
      (path) => {
        applied = path === "recursos/novo.png";
      },
    ),
    "recursos/novo.png",
  );
  assert.equal(applied, true);
  assert.deepEqual(imageChoiceOptions("recursos/logo.png", ["recursos/logo.png"]), [
    "recursos/logo.png",
  ]);
});
