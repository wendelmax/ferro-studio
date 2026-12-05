import assert from "node:assert/strict";
import test from "node:test";
import { EditorState } from "@codemirror/state";
import { createEditorFormatter } from "../src/editor/format.ts";

function fixture(language = "ferro-rust", overrides = {}) {
  const events = [];
  let active = { id: 1, language };
  let state = EditorState.create({ doc: "codigo" });
  const view = {
    get state() {
      return state;
    },
    dispatch(spec) {
      events.push(["dispatch", spec]);
      state = state.update(spec).state;
    },
    focus() {
      events.push(["focus"]);
    },
  };
  const dependencies = {
    activeTab: () => active,
    isRunningTab: () => false,
    rustfmtAvailable: () => true,
    view,
    formatRust: async () => "formatado",
    formatFerroRust: async () => [{ from: 0, to: 6, insert: "formatado" }],
    setStatus: (message, kind) => events.push(["status", message, kind]),
    ...overrides,
  };
  return {
    formatter: createEditorFormatter(dependencies),
    dependencies,
    events,
    view,
    setActive: (tab) => {
      active = tab;
    },
    setState: (next) => {
      state = next;
    },
  };
}

test("Ferro uses its formatter and updates the editor", async () => {
  const calls = [];
  const { formatter, view, events } = fixture("ferro-rust", {
    formatFerroRust: async (source) => {
      calls.push(source);
      return [{ from: 0, to: 6, insert: "formatado" }];
    },
  });

  await formatter.formatCode();

  assert.deepEqual(calls, ["codigo"]);
  assert.equal(view.state.doc.toString(), "formatado");
  assert.deepEqual(
    events.map(([name]) => name),
    ["dispatch", "status", "focus"],
  );
});

test("reports when the Ferro source is already formatted without dispatching an edit", async () => {
  const { formatter, events } = fixture("ferro-rust", { formatFerroRust: async () => [] });

  await formatter.formatCode();

  assert.deepEqual(events, [["status", "O código já está formatado.", "ok"], ["focus"]]);
});

test("does not format a running tab and rejects independent .rs formatting", async () => {
  const running = fixture("ferro-rust", { isRunningTab: () => true });
  await running.formatter.formatCode();
  assert.deepEqual(running.events, []);

  const rust = fixture("rust");
  await rust.formatter.formatCode();
  assert.deepEqual(rust.events, [
    ["status", "Arquivos .rs não são suportados pelo editor. Abra um arquivo .fer.", "error"],
  ]);
});

test("ignores formatting results after the active document changes", async () => {
  let resolve;
  const { formatter, events, setState } = fixture("ferro-rust", {
    formatFerroRust: () =>
      new Promise((done) => {
        resolve = done;
      }),
  });
  const pending = formatter.formatCode();
  setState(EditorState.create({ doc: "outro documento" }));
  resolve([{ from: 0, to: 6, insert: "inadequado" }]);
  await pending;

  assert.deepEqual(events, []);
});

test("formats desktop markup with its own formatter and explains syntax errors", async () => {
  const calls = [];
  const { formatter, view, events } = fixture("markup", {
    formatMarkup: async (source) => {
      calls.push(source);
      return [{ from: 0, to: 6, insert: "<Janela />" }];
    },
    formatFerroRust: async () => {
      throw new Error("não deve formatar como FERRO");
    },
  });
  await formatter.formatCode();
  assert.deepEqual(calls, ["codigo"]);
  assert.equal(view.state.doc.toString(), "<Janela />");
  assert.ok(events.some(([kind, message]) => kind === "status" && message === "Código formatado."));

  const broken = fixture("markup", { formatMarkup: async () => null });
  await broken.formatter.formatCode();
  assert.ok(
    broken.events.some(
      ([kind, message]) =>
        kind === "status" && message.startsWith("Não foi possível formatar. Confira a marcação"),
    ),
  );
});
