import assert from "node:assert/strict";
import test from "node:test";
import { createRefactorPreview } from "../src/editor/refactor-preview.ts";

function fixture(overrides = {}) {
  const events = [];
  let tab = { id: 1, language: "ferro-rust" };
  let state = { doc: { toString: () => "fonte", length: 5 }, selection: { main: { from: 1, to: 3 } } };
  const view = {
    get state() {
      return state;
    },
    dispatch(spec) {
      events.push(["dispatch", spec]);
    },
    focus() {
      events.push(["focus"]);
    },
  };
  const ui = {
    dialog: {
      open: false,
      showModal() {
        this.open = true;
      },
      close() {
        this.open = false;
      },
    },
    title: { textContent: "" },
    summary: { textContent: "" },
    before: { textContent: "" },
    after: { textContent: "" },
    apply: { onclick: null },
    cancel: { onclick: null },
  };
  const refactor = createRefactorPreview({
    activeTab: () => tab,
    view,
    isRunning: () => false,
    hasOpenDialog: () => false,
    preview: async (...args) => {
      events.push(["preview", ...args]);
      return {
        title: "Extrair",
        summary: "Resumo",
        before: "antes",
        after: "depois",
        edits: [{ from: 0, to: 1, insert: "x" }],
      };
    },
    applyChanges: (edits) => events.push(["applyChanges", edits]),
    setStatus: (...args) => events.push(["status", ...args]),
    ui,
    ...overrides,
  });
  return {
    refactor,
    events,
    ui,
    view,
    setTab: (next) => {
      tab = next;
    },
    setState: (next) => {
      state = next;
    },
  };
}

test("requests a preview for the current selection and waits for explicit confirmation", async () => {
  const f = fixture();
  await f.refactor.open();
  assert.deepEqual(f.events[0], ["preview", "fonte", 1, 3]);
  assert.equal(f.ui.before.textContent, "antes");
  assert.equal(f.ui.after.textContent, "depois");
  assert.equal(f.ui.dialog.open, true);
  assert.equal(
    f.events.some(([name]) => name === "applyChanges"),
    false,
  );
  await f.ui.apply.onclick();
  assert.deepEqual(
    f.events.find(([name]) => name === "applyChanges"),
    ["applyChanges", [{ from: 0, to: 1, insert: "x" }]],
  );
});

test("canceling the preview never edits the document", async () => {
  const f = fixture();
  await f.refactor.open();
  f.ui.cancel.onclick();
  assert.equal(
    f.events.some(([name]) => name === "applyChanges"),
    false,
  );
});

test("ignores a preview when the source or tab changed before it returns", async () => {
  let resolve;
  const f = fixture({
    preview: () =>
      new Promise((done) => {
        resolve = done;
      }),
  });
  const pending = f.refactor.open();
  f.setState({ doc: { toString: () => "alterada", length: 8 }, selection: { main: { from: 0, to: 0 } } });
  resolve({ title: "x", summary: "x", before: "x", after: "x", edits: [] });
  await pending;
  assert.equal(f.ui.dialog.open, false);
});

test("rejects stale previews if the document changes while the dialog is open", async () => {
  const f = fixture();
  await f.refactor.open();
  f.setState({ doc: { toString: () => "alterada", length: 8 }, selection: { main: { from: 0, to: 0 } } });
  await f.ui.apply.onclick();
  assert.equal(
    f.events.some(([name]) => name === "applyChanges"),
    false,
  );
  assert.ok(f.events.some(([name, message]) => name === "status" && message.includes("desatualizada")));
});

test("does not offer refactoring to unsupported, running, or dialog-blocked contexts", async () => {
  const f = fixture({ isRunning: () => true });
  await f.refactor.open();
  assert.deepEqual(f.events, []);
  f.setTab({ id: 2, language: "rust" });
  await f.refactor.open();
  assert.deepEqual(f.events, []);
});
