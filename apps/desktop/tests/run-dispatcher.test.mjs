import assert from "node:assert/strict";
import test from "node:test";
import { createRunDispatcher } from "../src/run/dispatcher.ts";

function fixture() {
  const calls = [];
  const document = { id: "document" };
  const editorState = { id: "editor-state" };
  let tab = { language: "ferro-rust" };
  let busy = false;
  let paused = false;
  const dispatcher = createRunDispatcher({
    isBusy: () => busy,
    activeTab: () => tab,
    currentDocument: () => document,
    editorState: () => editorState,
    argumentsText: () => "arg1 arg2",
    breakpointLines: (state) => {
      calls.push(["breakpoints", state]);
      return [3, 8];
    },
    rustExecution: { run: async (pause) => calls.push(["rust", pause]) },
    setStatus: (message, kind) => calls.push(["status", message, kind]),
    ferroRustExecution: { run: async (...args) => calls.push(["ferro", ...args]) },
    isPaused: () => paused,
    debugContinue: async () => calls.push(["continue"]),
    debugStepOver: async () => calls.push(["step"]),
    stop: async () => calls.push(["stop"]),
    programaExecution: {
      handles: (current) => current.programa === true,
      editorVm: (current, debug) => (current.game && (debug || !current.library) ? {} : undefined),
      run: async (current, asRust, debug) =>
        calls.push(["programa", current.language, asRust, debug]),
    },
    screenExecution: {
      handles: (current) => current.screen === true,
      run: async (current) => calls.push(["tela", current.language]),
    },
  });
  return {
    calls,
    document,
    editorState,
    dispatcher,
    setTab: (value) => {
      tab = value;
    },
    setBusy: (value) => {
      busy = value;
    },
    setPaused: (value) => {
      paused = value;
    },
  };
}

test("busy and no-tab guards prevent starting a program", async () => {
  const f = fixture();
  f.setBusy(true);
  await f.dispatcher.runProgram();
  f.setBusy(false);
  f.setTab(undefined);
  await f.dispatcher.runProgram();
  assert.deepEqual(f.calls, []);
});

test("blocks standalone Rust execution but keeps Ferro's generated Rust path", async () => {
  const f = fixture();
  f.setTab({ language: "rust" });
  await f.dispatcher.runProgram(true, false);
  f.setTab({ language: "ferro-rust" });
  await f.dispatcher.runProgram(true, true);
  assert.deepEqual(f.calls, [
    [
      "status",
      "Arquivos .rs não são suportados. Abra um arquivo .fer ou uma lição .licao.",
      "error",
    ],
    ["breakpoints", f.editorState],
    ["ferro", { language: "ferro-rust" }, f.document, [3, 8], true, true],
  ]);
});

test("continues or steps when paused, otherwise starts execution", async () => {
  const f = fixture();
  await f.dispatcher.runOrContinue();
  await f.dispatcher.stepDebugOrStart();
  f.setPaused(true);
  await f.dispatcher.runOrContinue();
  await f.dispatcher.stepDebugOrStart();
  assert.deepEqual(f.calls, [
    ["breakpoints", f.editorState],
    ["ferro", { language: "ferro-rust" }, f.document, [3, 8], false, false],
    ["breakpoints", f.editorState],
    ["ferro", { language: "ferro-rust" }, f.document, [3, 8], true, false],
    ["continue"],
    ["step"],
  ]);
});

test("delegates stop to the existing debugger controller", async () => {
  const f = fixture();
  await f.dispatcher.stopProgram();
  assert.deepEqual(f.calls, [["stop"]]);
});

test("markup tabs never start a FERRO or Rust run", async () => {
  const f = fixture();
  f.setTab({ language: "markup" });
  await f.dispatcher.runProgram();
  await f.dispatcher.runProgram(true);
  assert.deepEqual(f.calls, []);
});

test("telas rodam numa janela própria, a partir do .design ou do código", async () => {
  const f = fixture();
  f.setTab({ language: "markup", screen: true });
  await f.dispatcher.runProgram();
  f.setTab({ language: "ferro-rust", screen: true });
  await f.dispatcher.runProgram();
  assert.deepEqual(f.calls, [
    ["tela", "markup"],
    ["tela", "ferro-rust"],
  ]);
});

test("programa tem precedência sobre tela isolada; jogo preserva VM do editor e depuração", async () => {
  const f = fixture();
  f.setTab({ language: "markup", programa: true, screen: true });
  await f.dispatcher.runProgram();
  const game = { language: "ferro-rust", programa: true, game: true, library: true };
  f.setTab(game);
  await f.dispatcher.runProgram();
  await f.dispatcher.stepDebugOrStart();
  await f.dispatcher.runProgram(false, true);
  assert.deepEqual(f.calls, [
    ["programa", "markup", false, false],
    ["programa", "ferro-rust", false, false],
    ["breakpoints", f.editorState],
    ["ferro", game, f.document, [3, 8], true, false],
    ["programa", "ferro-rust", true, false],
  ]);
});
