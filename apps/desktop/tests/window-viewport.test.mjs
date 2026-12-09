import assert from "node:assert/strict";
import test from "node:test";
import { findOverflowingControls, PREVIEW_PRESETS, parseCustomPreviewSize } from "../src/designer/window-viewport.ts";
import { renderOverflowList } from "../src/designer/window-viewport-view.ts";

test("window preview presets cover common logical sizes", () => {
  assert.deepEqual(
    PREVIEW_PRESETS.map(({ id, width, height }) => ({ id, width, height })),
    [
      { id: "small", width: 320, height: 240 },
      { id: "vga", width: 640, height: 480 },
      { id: "svga", width: 800, height: 600 },
      { id: "hd", width: 1024, height: 768 },
    ],
  );
});

test("custom preview size accepts positive whole dimensions up to 4096", () => {
  assert.deepEqual(parseCustomPreviewSize("1280", "720"), { width: 1280, height: 720 });
  assert.deepEqual(parseCustomPreviewSize("1", "4096"), { width: 1, height: 4096 });
  for (const values of [
    ["", "300"],
    ["0", "300"],
    ["2.5", "300"],
    ["-2", "300"],
    ["4097", "300"],
  ]) {
    assert.equal(parseCustomPreviewSize(...values), null, `${values.join("×")} must be rejected`);
  }
});

test("overflow reports fully outside and partially clipped controls once", () => {
  const window = { left: 100, top: 50, right: 420, bottom: 290 };
  const controls = [
    { path: "0", name: "btnDentro", bounds: { left: 120, top: 70, right: 180, bottom: 100 } },
    { path: "1", name: "btnParcial", bounds: { left: 390, top: 100, right: 450, bottom: 132 } },
    { path: "2", name: "txtFora", bounds: { left: 450, top: 300, right: 520, bottom: 340 } },
    { path: "3", name: "naBorda", bounds: { left: 100, top: 50, right: 420, bottom: 290 } },
  ];

  assert.deepEqual(
    findOverflowingControls(window, controls).map(({ path, name, clipped }) => ({ path, name, clipped })),
    [
      { path: "1", name: "btnParcial", clipped: ["right"] },
      { path: "2", name: "txtFora", clipped: ["right", "bottom"] },
    ],
  );
});

test("overflow is empty for an empty or invalid window", () => {
  assert.deepEqual(findOverflowingControls({ left: 0, top: 0, right: 0, bottom: 0 }, []), []);
});

test("overflow view announces clipped controls and lets the user select one", () => {
  globalThis.document = {
    createElement(tagName) {
      return {
        tagName,
        children: [],
        attributes: {},
        textContent: "",
        append(...children) {
          this.children.push(...children);
        },
        setAttribute(name, value) {
          this.attributes[name] = value;
        },
        addEventListener(type, listener) {
          this[`on${type}`] = listener;
        },
      };
    },
  };
  const container = {
    hidden: true,
    children: [],
    replaceChildren(...children) {
      this.children = children;
    },
    append(...children) {
      this.children.push(...children);
    },
  };
  const selected = [];

  renderOverflowList(
    container,
    [
      {
        path: "0",
        name: "btnSalvar",
        tag: "Botao",
        bounds: { left: 390, top: 100, right: 450, bottom: 132 },
        clipped: ["right"],
      },
    ],
    (path) => selected.push(path),
  );

  assert.equal(container.hidden, false);
  assert.match(container.children[0].textContent, /1 controle fora/);
  assert.match(container.children[1].textContent, /âncoras ainda não são aplicadas/);
  const button = container.children[2].children[0].children[0];
  assert.equal(button.attributes["aria-label"], "Selecionar btnSalvar, controle fora da janela à direita");
  button.onclick();
  assert.deepEqual(selected, ["0"]);

  renderOverflowList(container, [], () => {});
  assert.equal(container.hidden, true);
  delete globalThis.document;
});
