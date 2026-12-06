import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { Compartment, EditorState } from "@codemirror/state";
import { createEditorExtensionFactory } from "../src/editor/extensions.ts";

function fixture() {
  const calls = [];
  const marker = (name) => {
    calls.push(name);
    return EditorState.tabSize.of(name === "rust" ? 8 : name === "ferro" ? 2 : 4);
  };
  const dependencies = {
    sourceLanguage: new Compartment(),
    ferroTools: new Compartment(),
    theme: new Compartment(),
    ferroExtensions: () => [marker("ferroTools")],
    rustExtensions: () => [marker("rustTools")],
    ferroRustLanguage: () => marker("ferro"),
    rustLanguage: () => marker("rust"),
    editorColors: EditorState.tabSize.of(4),
    editorTheme: () => EditorState.tabSize.of(4),
    findDialog: EditorState.tabSize.of(4),
    editorSearchKeys: [],
    onEditorClick: () => false,
    onGoToDeclaration: () => true,
    onUpdate: () => {},
  };
  return { createExtensions: createEditorExtensionFactory(dependencies), calls };
}

test("selects language and tooling extensions for FERRO and Rust", () => {
  const { createExtensions, calls } = fixture();

  const ferro = createExtensions("ferro-rust");
  const rust = createExtensions("rust");

  assert.ok(ferro.length > 10);
  assert.ok(rust.length > 10);
  assert.deepEqual(calls, ["ferroTools", "ferro", "rustTools", "rust"]);
});

test("routes mouse, F12, and editor updates through injected shell handlers", async () => {
  const module = await readFile(new URL("../src/editor/extensions.ts", import.meta.url), "utf8");
  const main = await readFile(new URL("../src/main.ts", import.meta.url), "utf8");
  const shell = await readFile(new URL("../src/editor/editor-shell.ts", import.meta.url), "utf8");

  assert.match(module, /EditorView\.domEventHandlers\([\s\S]*dependencies\.onEditorClick/);
  assert.match(module, /key: "F12", run: dependencies\.onGoToDeclaration/);
  assert.match(module, /EditorView\.updateListener\.of\(dependencies\.onUpdate\)/);
  assert.doesNotMatch(main, /createEditorExtensionFactory\(/);
  assert.match(shell, /createEditorExtensionFactory\(/);
  assert.match(shell, /onEditorClick: editorNavigation\.onEditorClick/);
  assert.match(shell, /onGoToDeclaration: editorNavigation\.onGoToDeclaration/);
  assert.match(shell, /onUpdate: editorUpdateHandler/);
});
