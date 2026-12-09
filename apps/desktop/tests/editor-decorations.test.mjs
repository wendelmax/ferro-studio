import assert from "node:assert/strict";
import test from "node:test";
import { EditorState } from "@codemirror/state";
import {
  breakpointLines,
  breakpoints,
  clearTemporaryBreakpoints,
  conditionalBreakpointConfigs,
  conditionalBreakpoints,
  consumeTemporaryBreakpoint,
  inlineDebugValues,
  permanentBreakpointLines,
  setConditionalBreakpoint,
  setInlineDebugValues,
  temporaryBreakpointLines,
  temporaryBreakpoints,
  toCodeMirror,
  toggleBreakpoint,
  toggleTemporaryBreakpoint,
} from "../src/editor/decorations.ts";

const stateWith = (doc) =>
  EditorState.create({ doc, extensions: [breakpoints, conditionalBreakpoints, temporaryBreakpoints] });
const lineStart = (state, line) => state.doc.line(line).from;

test("breakpoints toggle on and off and are reported as sorted line numbers", () => {
  let state = stateWith("a\nb\nc\nd\n");
  state = state.update({
    effects: [toggleBreakpoint.of(lineStart(state, 3)), toggleBreakpoint.of(lineStart(state, 1))],
  }).state;
  assert.deepEqual(breakpointLines(state), [1, 3]);
  state = state.update({ effects: toggleBreakpoint.of(lineStart(state, 3)) }).state;
  assert.deepEqual(breakpointLines(state), [1]);
});

test("breakpoints follow the code when lines are inserted above them", () => {
  let state = stateWith("a\nb\nc\n");
  state = state.update({ effects: toggleBreakpoint.of(lineStart(state, 2)) }).state;
  state = state.update({ changes: { from: 0, insert: "novo\noutro\n" } }).state;
  assert.deepEqual(breakpointLines(state), [4]);
});

test("conditional breakpoint configs follow edits and report source lines", () => {
  let state = stateWith("a\nb\nc\n");
  state = state.update({
    effects: setConditionalBreakpoint.of({ position: lineStart(state, 2), condition: "n > 2" }),
  }).state;
  assert.deepEqual(conditionalBreakpointConfigs(state), [{ line: 2, condition: "n > 2" }]);
  assert.deepEqual(breakpointLines(state), []);
  state = state.update({ changes: { from: 0, insert: "novo\n" } }).state;
  assert.deepEqual(conditionalBreakpointConfigs(state), [{ line: 3, condition: "n > 2" }]);
});

test("temporary breakpoints are reported separately and follow edited lines", () => {
  let state = stateWith("a\nb\nc\n");
  state = state.update({
    effects: [toggleBreakpoint.of(lineStart(state, 2)), toggleTemporaryBreakpoint.of(lineStart(state, 3))],
  }).state;

  assert.deepEqual(breakpointLines(state), [2, 3]);
  assert.deepEqual(permanentBreakpointLines(state), [2]);
  assert.deepEqual(temporaryBreakpointLines(state), [3]);

  state = state.update({ changes: { from: 0, insert: "novo\n" } }).state;
  assert.deepEqual(permanentBreakpointLines(state), [3]);
  assert.deepEqual(temporaryBreakpointLines(state), [4]);

  const withoutTemporary = consumeTemporaryBreakpoint(state, 4);
  assert.ok(withoutTemporary);
  state = withoutTemporary;
  assert.deepEqual(temporaryBreakpointLines(state), []);
  assert.deepEqual(breakpointLines(state), [3]);
  assert.equal(consumeTemporaryBreakpoint(state, 3), null);

  state = state.update({ effects: clearTemporaryBreakpoints.of(null) }).state;
  assert.deepEqual(temporaryBreakpointLines(state), []);
});

test("inline debug decoration follows the paused line and clears on source edits", () => {
  let state = EditorState.create({ doc: "primeira\nsegunda", extensions: [inlineDebugValues] });
  state = state.update({ effects: setInlineDebugValues.of({ line: 2, text: "nome = Ada" }) }).state;
  assert.equal(state.field(inlineDebugValues).size, 1);

  state = state.update({ changes: { from: 0, insert: "linha nova\n" } }).state;
  assert.equal(state.field(inlineDebugValues).size, 0);

  state = state.update({ effects: setInlineDebugValues.of({ line: 3, text: "nome = Ada" }) }).state;
  assert.equal(state.field(inlineDebugValues).size, 1);
  state = state.update({ effects: setInlineDebugValues.of(null) }).state;
  assert.equal(state.field(inlineDebugValues).size, 0);
});

test("diagnostics are clamped to the document and keep the help text", () => {
  const info = {
    severity: "error",
    code: "ferro.type",
    message: "Tipos incompatíveis",
    help: "Converta o valor",
    start: { offset: 4, line: 1, column: 5 },
    end: { offset: 4, line: 1, column: 5 },
  };
  assert.deepEqual(toCodeMirror(info, 10), {
    from: 4,
    to: 5,
    severity: "error",
    source: "ferro.type",
    message: "Tipos incompatíveis\nAjuda: Converta o valor",
  });
  const beyond = toCodeMirror(
    { ...info, help: null, start: { ...info.start, offset: 50 }, end: { ...info.end, offset: 60 } },
    10,
  );
  assert.equal(beyond.from, 10);
  assert.equal(beyond.to, 10);
  assert.equal(beyond.message, "Tipos incompatíveis");
});
