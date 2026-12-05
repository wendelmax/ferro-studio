import assert from "node:assert/strict";
import test from "node:test";
import {
  emptyTipsState,
  loadTipsState,
  pickRandomTip,
  saveTipsState,
  setTipsCategory,
} from "../src/help/tips-selection.ts";

const IDS = {
  syntax: ["a", "b", "c"],
  ide: ["x", "y"],
};

function stateWith(patch) {
  const state = emptyTipsState();
  return {
    ...state,
    ...patch,
  };
}

test("loadTipsState devolve o estado inicial para entrada ausente ou corrompida", () => {
  assert.deepEqual(loadTipsState(null, IDS), emptyTipsState());
  assert.deepEqual(loadTipsState("{", IDS), emptyTipsState());
  assert.deepEqual(loadTipsState("null", IDS), emptyTipsState());
  assert.deepEqual(loadTipsState("[]", IDS), emptyTipsState());
});

test("loadTipsState troca categoria inválida por syntax", () => {
  const raw = JSON.stringify({
    category: "bogus",
    syntax: { seen: ["a"], recent: ["b"], lastId: "c" },
    ide: { seen: ["x"], recent: [], lastId: null },
  });
  const loaded = loadTipsState(raw, IDS);
  assert.strictEqual(loaded.category, "syntax");
  assert.deepEqual(loaded.syntax, { seen: ["a"], recent: ["b"], lastId: "c" });
  assert.deepEqual(loaded.ide, { seen: ["x"], recent: [], lastId: null });
});

test("loadTipsState preserva a categoria ide quando válida", () => {
  const raw = JSON.stringify({
    category: "ide",
    syntax: { seen: [], recent: [], lastId: null },
    ide: { seen: [], recent: [], lastId: null },
  });
  assert.strictEqual(loadTipsState(raw, IDS).category, "ide");
});

test("loadTipsState descarta ids desconhecidos de seen, recent e lastId", () => {
  const raw = JSON.stringify({
    category: "syntax",
    syntax: { seen: ["a", "fantasma"], recent: ["b", "fantasma"], lastId: "fantasma" },
    ide: { seen: ["x", "a"], recent: ["y", "a"], lastId: "a" },
  });
  const loaded = loadTipsState(raw, IDS);
  assert.deepEqual(loaded.syntax, { seen: ["a"], recent: ["b"], lastId: null });
  assert.deepEqual(loaded.ide, { seen: ["x"], recent: ["y"], lastId: null });
});

test("loadTipsState normaliza arrays e limita recent a cinco ids", () => {
  const bigIds = { syntax: ["a", "b", "c", "d", "e", "f", "g"], ide: [] };
  const raw = JSON.stringify({
    category: "syntax",
    syntax: { seen: "a", recent: ["a", "b", "c", "d", "e", "f"], lastId: 42 },
    ide: { seen: null, recent: {}, lastId: null },
  });
  const loaded = loadTipsState(raw, bigIds);
  assert.deepEqual(loaded.syntax, {
    seen: [],
    recent: ["b", "c", "d", "e", "f"],
    lastId: null,
  });
  assert.deepEqual(loaded.ide, { seen: [], recent: [], lastId: null });
});

test("saveTipsState produz JSON que loadTipsState reconstrói", () => {
  const saved = saveTipsState(emptyTipsState());
  assert.equal(typeof saved, "string");
  assert.deepEqual(loadTipsState(saved, IDS), emptyTipsState());
});

test("setTipsCategory troca apenas a categoria e não muta o estado recebido", () => {
  const state = stateWith({
    syntax: { seen: ["a"], recent: ["a"], lastId: "a" },
  });
  const before = structuredClone(state);
  const changed = setTipsCategory(state, "ide");
  assert.deepEqual(changed, { ...state, category: "ide" });
  assert.deepEqual(state, before);
});

function syntaxTip(id) {
  return {
    id,
    badge: "Sintaxe",
    title: id,
    visual: id,
    description: id,
    snippet: id,
    covers: [],
    category: "syntax",
  };
}

function ideTip(id) {
  return {
    id,
    badge: "IDE",
    title: id,
    shortcut: "Ctrl+K",
    visual: id,
    description: id,
    category: "ide",
  };
}

const ITEMS = [ideTip("x"), syntaxTip("a"), syntaxTip("b"), syntaxTip("c")];

function syntaxState(patch) {
  return {
    ...emptyTipsState(),
    syntax: { seen: [], recent: [], lastId: null, ...patch },
  };
}

test("pickRandomTip escolhe o primeiro item da categoria no estado inicial", () => {
  const result = pickRandomTip(ITEMS, emptyTipsState(), () => 0);
  assert.strictEqual(result.tip.id, "a");
  assert.deepEqual(result.state.syntax, { seen: ["a"], recent: ["a"], lastId: "a" });
});

test("pickRandomTip não repete o lastId", () => {
  const result = pickRandomTip(ITEMS, syntaxState({ lastId: "a" }), () => 0);
  assert.notStrictEqual(result.tip.id, "a");
  assert.strictEqual(result.tip.id, "b");
  assert.strictEqual(result.state.syntax.lastId, "b");
});

test("pickRandomTip relaxa recent quando não há elegíveis fora dele", () => {
  const state = syntaxState({ recent: ["a", "b"], lastId: "c" });
  const result = pickRandomTip(ITEMS, state, () => 0);
  assert.strictEqual(result.tip.id, "a");
  assert.strictEqual(result.state.syntax.lastId, "a");
});

test("pickRandomTip reinicia seen quando todas as dicas já foram vistas", () => {
  const state = syntaxState({ seen: ["a", "b", "c"], recent: [], lastId: null });
  const result = pickRandomTip(ITEMS, state, () => 0);
  assert.strictEqual(result.tip.id, "a");
  assert.deepEqual(result.state.syntax.seen, ["a"]);
});

test("pickRandomTip prefere dicas ainda não vistas", () => {
  const state = syntaxState({ seen: ["a"], recent: [], lastId: null });
  const result = pickRandomTip(ITEMS, state, () => 0);
  assert.strictEqual(result.tip.id, "b");
  assert.deepEqual(result.state.syntax.seen, ["a", "b"]);
});

test("pickRandomTip devolve o escolhido em seen, recent e lastId", () => {
  const result = pickRandomTip(ITEMS, emptyTipsState(), () => 0.99);
  assert.strictEqual(result.tip.id, "c");
  assert.ok(result.state.syntax.seen.includes("c"));
  assert.ok(result.state.syntax.recent.includes("c"));
  assert.strictEqual(result.state.syntax.lastId, "c");
});

test("pickRandomTip sorteia dentro da categoria ativa", () => {
  const state = { ...emptyTipsState(), category: "ide" };
  const result = pickRandomTip(ITEMS, state, () => 0);
  assert.strictEqual(result.tip.id, "x");
  assert.deepEqual(result.state.ide, { seen: ["x"], recent: ["x"], lastId: "x" });
  assert.deepEqual(result.state.syntax, { seen: [], recent: [], lastId: null });
});

test("pickRandomTip não muta os itens nem o estado recebidos", () => {
  const state = syntaxState({ seen: ["b"], recent: ["a"], lastId: "a" });
  const stateBefore = structuredClone(state);
  const itemsBefore = structuredClone(ITEMS);
  pickRandomTip(ITEMS, state, () => 0);
  assert.deepEqual(state, stateBefore);
  assert.deepEqual(ITEMS, itemsBefore);
});
