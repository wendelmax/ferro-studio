import assert from "node:assert/strict";
import test from "node:test";
import {
  canDebugSource,
  canFormatSource,
  canRunAsRust,
  canRunSource,
} from "../src/run/runtime-capabilities.ts";

test("Ferro runs and debugs in the VM without rustc and runs generated Rust only when rustc is available", () => {
  assert.equal(canRunSource("ferro-rust", null), true);
  assert.equal(canRunSource("ferro-rust", false), true);
  assert.equal(canRunSource("ferro-rust", true), true);
  assert.equal(canRunAsRust("ferro-rust", null), false);
  assert.equal(canRunAsRust("ferro-rust", false), false);
  assert.equal(canRunAsRust("ferro-rust", true), true);
  assert.equal(canRunAsRust("rust", true), false);
  assert.equal(canDebugSource("ferro-rust"), true);
  assert.equal(canFormatSource("ferro-rust", null), true);
  assert.equal(canFormatSource("ferro-rust", false), true);
  assert.equal(canFormatSource("ferro-rust", true), true);
});

test("independent Rust files cannot run, debug or format", () => {
  assert.equal(canRunSource("rust", null), false);
  assert.equal(canRunSource("rust", false), false);
  assert.equal(canRunSource("rust", true), false);
  assert.equal(canDebugSource("rust"), false);
  assert.equal(canFormatSource("rust", null), false);
  assert.equal(canFormatSource("rust", false), false);
  assert.equal(canFormatSource("rust", true), false);
});

test("desktop markup is formatted but never run, debugged or exported to Rust", () => {
  assert.equal(canRunSource("markup", true), false);
  assert.equal(canRunAsRust("markup", true), false);
  assert.equal(canDebugSource("markup"), false);
  assert.equal(canFormatSource("markup", null), true);
});
