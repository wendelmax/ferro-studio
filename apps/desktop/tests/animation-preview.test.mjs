import assert from "node:assert/strict";
import test from "node:test";
import { mountAnimationPreview } from "../src/designer/animation-preview.ts";

function element() {
  const listeners = new Map();
  return {
    children: [],
    disabled: false,
    checked: true,
    value: "",
    textContent: "",
    width: 480,
    height: 320,
    files: [],
    attributes: {},
    addEventListener(type, callback) {
      listeners.set(type, callback);
    },
    removeEventListener(type, callback) {
      if (listeners.get(type) === callback) listeners.delete(type);
    },
    dispatch(type, event = {}) {
      return listeners.get(type)?.(event);
    },
    append(...children) {
      this.children.push(...children);
    },
    replaceChildren(...children) {
      this.children = children;
    },
    setAttribute(name, value) {
      this.attributes[name] = value;
    },
    click() {
      this.dispatch("click", { target: this });
    },
    showModal() {
      this.open = true;
    },
    getContext() {
      return { clearRect() {}, drawImage() {}, imageSmoothingEnabled: true };
    },
  };
}

function setup(dimensions = { width: 20, height: 10 }) {
  globalThis.document = { createElement: () => element() };
  const elements = Object.fromEntries(
    [
      "trigger",
      "dialog",
      "fileInput",
      "choose",
      "canvas",
      "frames",
      "status",
      "previous",
      "play",
      "pause",
      "next",
      "restart",
      "loop",
    ].map((key) => [key, element()]),
  );
  elements.loop.checked = true;
  const revoked = [];
  const callbacks = [];
  const runtime = {
    createImage: () => ({
      src: "",
      naturalWidth: dimensions.width,
      naturalHeight: dimensions.height,
      decode: async () => {},
    }),
    createObjectURL: (file) => `blob:${file.name}`,
    revokeObjectURL: (url) => revoked.push(url),
    requestFrame: (callback) => {
      callbacks.push(callback);
      return callbacks.length;
    },
    cancelFrame() {},
    now: () => 0,
  };
  const preview = mountAnimationPreview(elements, runtime);
  return { elements, preview, revoked, callbacks };
}

test("diálogo seleciona uma sequência temporária, reproduz, pausa e libera arquivos ao fechar", async () => {
  const { elements, preview, revoked, callbacks } = setup();
  elements.trigger.click();
  assert.equal(elements.dialog.open, true);
  assert.equal(
    await preview.loadFiles([
      { name: "passo10.png", type: "image/png" },
      { name: "passo2.png", type: "image/png" },
    ]),
    true,
  );
  assert.match(elements.frames.children[0].children[0].textContent, /passo2/);
  assert.match(elements.frames.children[1].children[0].textContent, /passo10/);
  assert.equal(elements.play.disabled, false);

  elements.play.click();
  callbacks[0](0);
  callbacks[1](120);
  assert.match(elements.status.textContent, /Quadro 2 de 2/);
  elements.pause.click();
  assert.equal(elements.pause.disabled, true);

  elements.dialog.dispatch("close");
  assert.deepEqual(revoked, ["blob:passo2.png", "blob:passo10.png"]);
  assert.equal(elements.frames.children.length, 0);
  assert.match(elements.status.textContent, /temporária/);
  delete globalThis.document;
});

test("recusa sequências acima do orçamento sem manter URLs abertos", async () => {
  const { elements, preview, revoked } = setup({ width: 3000, height: 3000 });
  const result = await preview.loadFiles([
    { name: "quadro1.png", type: "image/png" },
    { name: "quadro2.png", type: "image/png" },
  ]);
  assert.equal(result, false);
  assert.match(elements.status.textContent, /16\.000\.000 pixels/);
  assert.deepEqual(revoked, ["blob:quadro1.png", "blob:quadro2.png"]);
  delete globalThis.document;
});
