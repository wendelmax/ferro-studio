import assert from "node:assert/strict";
import test from "node:test";
import {
  advanceAnimation,
  animationSequenceError,
  MAX_ANIMATION_FRAMES,
  MAX_ANIMATION_PIXELS,
} from "../src/designer/animation-sequence.ts";

test("avança entre quadros considerando a duração individual", () => {
  assert.deepEqual(advanceAnimation([100, 250], 0, 99, true), {
    frame: 0,
    elapsed: 99,
    playing: true,
  });
  assert.deepEqual(advanceAnimation([100, 250], 0, 110, true), {
    frame: 1,
    elapsed: 10,
    playing: true,
  });
});

test("loop repete a sequência e sem loop para no último quadro", () => {
  assert.deepEqual(advanceAnimation([80, 120], 1, 125, true), {
    frame: 0,
    elapsed: 5,
    playing: true,
  });
  assert.deepEqual(advanceAnimation([80, 120], 1, 125, false), {
    frame: 1,
    elapsed: 0,
    playing: false,
  });
});

test("limita a sequência por quantidade de quadros e pixels decodificados", () => {
  assert.equal(MAX_ANIMATION_FRAMES, 120);
  assert.equal(MAX_ANIMATION_PIXELS, 16_000_000);
  assert.equal(animationSequenceError([]), "Selecione pelo menos uma imagem.");
  assert.equal(
    animationSequenceError(Array.from({ length: MAX_ANIMATION_FRAMES + 1 }, () => ({ width: 1, height: 1 }))),
    "A prévia aceita no máximo 120 quadros.",
  );
  assert.equal(animationSequenceError([{ width: 4096, height: 4097 }]), "A prévia é limitada a 16.000.000 pixels.");
  assert.equal(
    animationSequenceError([
      { width: 100, height: 100 },
      { width: 200, height: 100 },
    ]),
    null,
  );
});
