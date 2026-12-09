import assert from "node:assert/strict";
import test from "node:test";
import { createLiveRun, createLiveView, LIVE_RUN_DELAY_MS } from "../src/designer/live-run.ts";

const tree = (name, children = []) => ({
  tag: "Janela",
  attributes: [{ name: "Nome", value: name }],
  children,
  from: 0,
  to: 0,
});
const timerNode = {
  tag: "Temporizador",
  attributes: [
    { name: "Nome", value: "relogio" },
    { name: "Intervalo", value: "100" },
    { name: "AoDisparar", value: "tique" },
  ],
  children: [],
  from: 0,
  to: 0,
};
const snapshot = (titulo, controles = {}) => ({ janela: { titulo }, controles, dados: null });
const step = (extra = {}) => ({ snapshot: snapshot("Contador"), handler: null, output: "", step: 0, ...extra });

function harness({
  sources = { design: "<Janela />", code: "", workspaceId: "w", designPath: "App/A.design", name: "A.design" },
} = {}) {
  const calls = [];
  const painted = [];
  const errors = [];
  const states = [];
  const outputs = [];
  const statuses = [];
  const pending = new Map();
  const intervals = new Map();
  let nextTimer = 1;
  let startResult = { ok: true, session: 1, tree: tree("A"), step: step() };
  const api = {
    start: async (design, code, workspaceId, designPath) => {
      calls.push(["start", design, code, workspaceId, designPath]);
      return typeof startResult === "function" ? startResult() : startResult;
    },
    dispatch: async (id, event) => {
      calls.push(["dispatch", id, event.control, event.event]);
      return { ok: true, step: step({ output: `evento ${event.control}\n` }) };
    },
    open: async (parent, design) => {
      calls.push(["open", parent, design]);
      return { ok: true, session: parent + 1, tree: tree("B"), step: step() };
    },
    close: async (id, accept) => {
      calls.push(["close", id, accept]);
      return { ok: true, session: id === 2 ? 1 : null, step: step({ output: "voltou\n" }) };
    },
    stop: async () => {
      calls.push(["stop"]);
    },
  };
  let currentSources = sources;
  const live = createLiveRun({
    api,
    sources: async () => currentSources,
    screenSources: async (name) => (name === "B" ? { design: '<Janela Nome="B" />', code: "" } : null),
    view: {
      paint: (stack, actions) => painted.push({ stack: [...stack], actions }),
      showError: (message) => errors.push(message),
      state: (state) => states.push(state),
      clear: () => painted.push({ stack: [], cleared: true }),
    },
    clock: {
      setInterval: (callback, ms) => {
        const handle = nextTimer++;
        intervals.set(handle, { callback, ms });
        return handle;
      },
      clearInterval: (handle) => intervals.delete(handle),
    },
    setTimeout: (callback, delay) => {
      const handle = nextTimer++;
      pending.set(handle, { callback, delay });
      return handle;
    },
    clearTimeout: (handle) => pending.delete(handle),
    output: (text, error) => outputs.push(error ? `erro:${text}` : text),
    setStatus: (message, kind) => statuses.push([message, kind]),
  });
  return {
    live,
    calls,
    painted,
    errors,
    states,
    outputs,
    statuses,
    pending,
    intervals,
    setStart: (result) => {
      startResult = result;
    },
    setSources: (next) => {
      currentSources = next;
    },
    fire: async () => {
      const timers = [...pending.values()];
      pending.clear();
      for (const timer of timers) timer.callback();
      await live.idle();
    },
  };
}

test("live window uses the selected preview size while keeping logical controls", () => {
  globalThis.document = {
    activeElement: null,
    createElement(tagName) {
      const element = {
        tagName,
        children: [],
        attributes: {},
        dataset: {},
        style: {
          values: {},
          setProperty(name, value) {
            this.values[name] = value;
          },
        },
        classList: { add() {} },
        append(...children) {
          this.children.push(...children);
        },
        setAttribute(name, value) {
          this.attributes[name] = value;
        },
        addEventListener() {},
      };
      return element;
    },
  };
  const stage = {
    children: [],
    replaceChildren(...children) {
      this.children = children;
    },
    append(...children) {
      this.children.push(...children);
    },
  };
  const view = createLiveView({
    stage,
    error: { hidden: true, textContent: "" },
    state: { textContent: "", dataset: {} },
    sizes: () => ({}),
    images: () => new Map(),
    previewSize: () => ({ width: 320, height: 240 }),
  });
  const liveTree = {
    tag: "Janela",
    path: [],
    attributes: [
      { name: "Nome", value: "Janela" },
      { name: "Titulo", value: "Teste" },
      { name: "Largura", value: "500" },
      { name: "Altura", value: "400" },
    ],
    text: null,
    from: 0,
    to: 0,
    children: [
      {
        tag: "Botao",
        path: [0],
        attributes: [
          { name: "Nome", value: "salvar" },
          { name: "Texto", value: "Salvar" },
          { name: "X", value: "8" },
          { name: "Y", value: "12" },
        ],
        text: null,
        from: 0,
        to: 0,
        children: [],
      },
    ],
  };

  view.paint([{ tree: liveTree, snapshot: { janela: { titulo: "Teste" }, controles: {}, dados: null } }], {
    close() {},
    dispatch() {},
  });

  const liveWindow = stage.children[0].children[1].children[0];
  assert.equal(liveWindow.style.values.width, "320px");
  assert.equal(liveWindow.style.values.height, "240px");
  assert.equal(liveWindow.children[0].style.values.left, "8px");
  assert.equal(liveWindow.children[0].style.values.width, "100px");
  delete globalThis.document;
});

test("Executar roda a tela com o .design e o code-behind e desenha a janela", async () => {
  const h = harness();
  h.setStart({ ok: true, session: 1, tree: tree("A"), step: step({ output: "abriu\n" }) });
  await h.live.start();
  assert.deepEqual(h.calls, [["start", "<Janela />", "", "w", "App/A.design"]]);
  assert.equal(h.live.stack().length, 1);
  assert.equal(h.painted.at(-1).stack[0].session, 1);
  assert.deepEqual(h.errors, [null]);
  assert.deepEqual(h.states, ["updating", "running"]);
  assert.deepEqual(h.outputs, ["abriu\n"]);

  // Um clique vai para a sessão e a janela é redesenhada.
  h.painted.at(-1).actions.dispatch(h.live.stack()[0], { control: "btnMais", event: "AoClicar" });
  await h.live.idle();
  assert.deepEqual(h.calls.at(-1), ["dispatch", 1, "btnMais", "AoClicar"]);
  assert.equal(h.outputs.at(-1), "evento btnMais\n");
});

test("editar refaz a tela uma vez só, depois do atraso", async () => {
  const h = harness();
  h.live.schedule();
  assert.equal(h.pending.size, 0, "sem Executar, editar não roda nada");
  await h.live.start();
  h.live.schedule();
  h.live.schedule();
  h.live.schedule();
  assert.equal(h.pending.size, 1);
  assert.equal([...h.pending.values()][0].delay, LIVE_RUN_DELAY_MS);
  assert.equal(h.calls.filter(([name]) => name === "start").length, 1);
  await h.fire();
  assert.equal(h.calls.filter(([name]) => name === "start").length, 2);
});

test("com erro de compilação, a última execução boa fica esmaecida com o erro por cima", async () => {
  const h = harness();
  await h.live.start();
  const good = h.live.stack()[0];
  const paints = h.painted.length;
  h.setStart({ ok: false, error: "A.fer: falta `}`" });
  h.live.schedule();
  await h.fire();
  assert.equal(h.errors.at(-1), "A.fer: falta `}`");
  assert.equal(h.states.at(-1), "error");
  assert.equal(h.live.stack()[0], good, "a última tela boa continua desenhada");
  assert.equal(h.painted.length, paints, "não redesenha por cima da tela boa");
  assert.match(h.statuses.at(-1)[0], /não compila/);

  // Corrigido, o erro some e a tela volta a rodar.
  h.setStart({ ok: true, session: 3, tree: tree("A"), step: step() });
  h.live.schedule();
  await h.fire();
  assert.equal(h.errors.at(-1), null);
  assert.equal(h.states.at(-1), "running");
  assert.equal(h.live.stack()[0].session, 3);
});

test("voltar para Editar para a sessão, os temporizadores e o atraso pendente", async () => {
  const h = harness();
  h.setStart({
    ok: true,
    session: 1,
    tree: tree("A", [timerNode]),
    step: step({ snapshot: snapshot("Relógio", { relogio: { ativo: true, intervalo: 100 } }) }),
  });
  await h.live.start();
  assert.equal(h.intervals.size, 1, "o temporizador ativo começa a disparar");
  [...h.intervals.values()][0].callback();
  await h.live.idle();
  assert.deepEqual(h.calls.at(-1), ["dispatch", 1, "relogio", "AoDisparar"]);

  h.live.schedule();
  h.live.stop();
  await h.live.idle();
  assert.equal(h.intervals.size, 0);
  assert.equal(h.pending.size, 0);
  assert.deepEqual(h.calls.at(-1), ["stop"]);
  assert.equal(h.live.stack().length, 0);
  assert.equal(h.live.isRunning(), false);
  assert.equal(h.painted.at(-1).cleared, true);
});

test("uma execução substituída ou parada no meio não desenha nada", async () => {
  const h = harness();
  let release;
  h.setStart(
    () =>
      new Promise((resolve) => {
        release = () => resolve({ ok: true, session: 1, tree: tree("A"), step: step() });
      }),
  );
  const running = h.live.start();
  await new Promise((resolve) => setImmediate(resolve));
  h.live.stop();
  release();
  await running;
  await h.live.idle();
  assert.equal(h.live.stack().length, 0);
  assert.ok(h.painted.every((paint) => paint.cleared));
  // O pedido de parar vai depois do início, pela mesma fila.
  assert.deepEqual(
    h.calls.map(([name]) => name),
    ["start", "stop"],
  );
});

test("Telas.abrir empilha a outra tela e fechar devolve a resposta à de baixo", async () => {
  const h = harness();
  h.setStart({ ok: true, session: 1, tree: tree("A"), step: step({ open: { screen: "B", callback: "voltou" } }) });
  await h.live.start();
  assert.deepEqual(
    h.live.stack().map((entry) => entry.session),
    [1, 2],
  );
  assert.deepEqual(h.calls[1], ["open", 1, '<Janela Nome="B" />']);
  h.painted.at(-1).actions.close(h.live.stack()[1]);
  await h.live.idle();
  assert.deepEqual(h.calls.at(-1), ["close", 2, false]);
  assert.deepEqual(
    h.live.stack().map((entry) => entry.session),
    [1],
  );
  assert.equal(h.outputs.at(-1), "voltou\n");
});

test("Telas.abrir de uma tela que não existe vira erro no console", async () => {
  const h = harness();
  h.setStart({ ok: true, session: 1, tree: tree("A"), step: step({ open: { screen: "Nada", callback: null } }) });
  await h.live.start();
  assert.match(h.outputs.at(-1), /^erro:.*Telas\.abrir\("Nada"\)/);
  assert.equal(h.statuses.at(-1)[1], "error");
});
