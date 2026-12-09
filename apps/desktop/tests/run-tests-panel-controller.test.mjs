import assert from "node:assert/strict";
import test from "node:test";
import {
  cargoTestPanelState,
  cargoTestStatus,
  exerciseTestPanelState,
  exerciseTestStatus,
  isCurrentExerciseTestRequest,
} from "../src/learning/exercise-test-panel.ts";
import { createTestsPanelController } from "../src/run/tests-panel.ts";

function fixture(overrides = {}) {
  const document = { text: "funcao inicio() {}" };
  const tab = {
    id: 1,
    path: "basico.fer",
    language: "ferro-rust",
    exercise: { name: "basico.fer", exercise: { cases: 2 }, ferro: true },
    exerciseTestGeneration: 0,
    saved: document.text,
    state: { doc: document },
  };
  const view = {
    title: "",
    status: "",
    runHidden: false,
    runDisabled: false,
    runText: "",
    results: [],
    resultsHidden: true,
    clearResults() {
      this.results = [];
    },
    setTitle(value) {
      this.title = value;
    },
    setStatus(value) {
      this.status = value;
    },
    setRunHidden(value) {
      this.runHidden = value;
    },
    setRunDisabled(value) {
      this.runDisabled = value;
    },
    setRunText(value) {
      this.runText = value;
    },
    appendResult(value) {
      this.results.push(value);
    },
    setResultsHidden(value) {
      this.resultsHidden = value;
    },
  };
  let active = tab;
  let tabList = [tab];
  let currentDocument = document;
  let generation = 0;
  let cargoAvailable = false;
  let runId = null;
  let pending = false;
  let evaluate = async () => ({
    current: true,
    evaluation: { total: 2, passed: 1, failures: ["Caso 2 falhou"], hints: ["Confira a condição"] },
    progress: { completed: true },
  });
  const controller = createTestsPanelController({
    tabs: () => tabList,
    activeTab: () => active,
    activeId: () => 1,
    currentDocument: () => currentDocument,
    documentForTab: (current) => current.state.doc,
    cargoAvailable: () => cargoAvailable,
    runId: () => runId,
    runPending: () => pending,
    tabName: (current) => current.path,
    evaluateExercise: (...args) => evaluate(...args),
    cargoTestPanelState,
    cargoTestStatus,
    exerciseTestPanelState,
    exerciseTestStatus,
    isCurrentExerciseTestRequest,
    runCargoTests: async () => {},
    view,
    ...overrides.dependencies,
  });
  return {
    controller,
    tab,
    view,
    setActive: (value) => {
      active = value;
    },
    setTabs: (value) => {
      tabList = value;
    },
    setCurrentDocument: (value) => {
      currentDocument = value;
    },
    setGeneration: (value) => {
      generation = value;
      tab.exerciseTestGeneration = value;
    },
    getGeneration: () => generation,
    setCargoAvailable: (value) => {
      cargoAvailable = value;
    },
    setRunId: (value) => {
      runId = value;
    },
    setPending: (value) => {
      pending = value;
    },
    setEvaluate: (value) => {
      evaluate = value;
    },
  };
}

test("exercise test panel renders current case count and labels", () => {
  const { controller, view } = fixture();

  controller.render();

  assert.equal(view.title, "Testes — basico.fer");
  assert.equal(view.status, "2 casos configurados para este exercício (.fer).");
  assert.equal(view.runHidden, false);
  assert.equal(view.runDisabled, false);
  assert.equal(view.runText, "Executar casos");
  assert.equal(view.resultsHidden, true);
});

test("Cargo target execution stores the result and uses one registered cancellable run", async () => {
  const document = { toString: () => "fn main() {}" };
  const tab = {
    id: 7,
    path: "src/lib.fer",
    language: "rust",
    cargoProject: true,
    workspaceId: "workspace-a",
    workspacePath: "src/lib.fer",
    state: { doc: document },
  };
  let registered = 0;
  let ran = 0;
  const { controller } = fixture({
    dependencies: {
      tabs: () => [tab],
      activeTab: () => tab,
      activeId: () => tab.id,
      currentDocument: () => document,
      documentForTab: () => document,
      cargoAvailable: () => true,
      registerCargoTest: async () => ++registered,
      confirmCargoTest: async () => true,
      runCargoProjectTest: async () => {
        ran += 1;
        return {
          status: "passed",
          passed: 2,
          failed: 0,
          ignored: 0,
          failures: [],
          stdout: "ok",
          stderr: "",
          exitCode: 0,
          reason: null,
        };
      },
    },
  });

  await controller.runTarget("cargo:workspace-a");

  assert.equal(registered, 1);
  assert.equal(ran, 1);
  assert.equal(tab.cargoTestRun.status, "completed");
  assert.equal(tab.cargoTestRun.result.passed, 2);
  assert.equal(tab.cargoTestRun.result.stdout, "ok");
});

test("Cargo result follows its workspace when the tab that started it closes", async () => {
  const first = {
    id: 7,
    path: "src/lib.rs",
    language: "rust",
    cargoProject: true,
    workspaceId: "workspace-shared",
    workspacePath: "src/lib.rs",
    state: { doc: { toString: () => "" } },
  };
  const second = {
    ...first,
    id: 8,
    path: "src/main.rs",
    workspacePath: "src/main.rs",
    state: { doc: { toString: () => "" } },
  };
  let currentTabs = [first, second];
  let finish;
  const { controller } = fixture({
    dependencies: {
      tabs: () => currentTabs,
      activeTab: () => first,
      activeId: () => first.id,
      currentDocument: () => first.state.doc,
      documentForTab: (tab) => tab.state.doc,
      cargoAvailable: () => true,
      registerCargoTest: async () => 44,
      confirmCargoTest: async () => true,
      runCargoProjectTest: () =>
        new Promise((resolve) => {
          finish = resolve;
        }),
    },
  });

  const run = controller.runTarget("cargo:workspace-shared");
  await new Promise((resolve) => setTimeout(resolve, 0));
  currentTabs = [second];
  finish({
    status: "passed",
    passed: 3,
    failed: 0,
    ignored: 0,
    failures: [],
    stdout: "ok",
    stderr: "",
    exitCode: 0,
    reason: null,
  });
  await run;

  assert.equal(second.cargoTestRun?.status, "completed");
  assert.equal(second.cargoTestRun?.result.passed, 3);
});

test("Cargo registration errors become a visible run error without escaping the panel action", async () => {
  const tab = {
    id: 9,
    path: "Cargo.toml",
    language: "rust",
    cargoProject: true,
    workspaceId: "workspace-error",
    workspacePath: "Cargo.toml",
    state: { doc: {} },
  };
  const { controller } = fixture({
    dependencies: {
      tabs: () => [tab],
      activeTab: () => tab,
      activeId: () => tab.id,
      currentDocument: () => tab.state.doc,
      documentForTab: () => tab.state.doc,
      cargoAvailable: () => true,
      registerCargoTest: async () => {
        throw new Error("Falha ao registrar");
      },
      confirmCargoTest: async () => true,
      runCargoProjectTest: async () => {
        throw new Error("não deve executar");
      },
    },
  });

  await assert.doesNotReject(controller.runTarget("cargo:workspace-error"));
  assert.equal(tab.cargoTestRun?.status, "error");
  assert.match(tab.cargoTestRun?.message ?? "", /Falha ao registrar/);
});

test("discards a registered Cargo run if its workspace closes before execution starts", async () => {
  const tab = {
    id: 17,
    path: "src/main.rs",
    language: "rust",
    cargoProject: true,
    workspaceId: "workspace-closing",
    workspacePath: "src/main.rs",
    state: { doc: {} },
  };
  let currentTabs = [tab];
  let register;
  let stopped = 0;
  let executed = 0;
  const { controller } = fixture({
    dependencies: {
      tabs: () => currentTabs,
      activeTab: () => tab,
      activeId: () => tab.id,
      currentDocument: () => tab.state.doc,
      documentForTab: () => tab.state.doc,
      cargoAvailable: () => true,
      registerCargoTest: () =>
        new Promise((resolve) => {
          register = resolve;
        }),
      confirmCargoTest: async () => true,
      stopCargoTest: async () => {
        stopped += 1;
        return true;
      },
      runCargoProjectTest: async () => {
        executed += 1;
        throw new Error("não deve iniciar");
      },
    },
  });

  const run = controller.runTarget("cargo:workspace-closing");
  await new Promise((resolve) => setTimeout(resolve, 0));
  currentTabs = [];
  register(99);
  await run;

  assert.equal(stopped, 1);
  assert.equal(executed, 0);
});

test("cancel delegates the active Cargo run to the shared stop command", async () => {
  const tab = {
    id: 19,
    path: "src/main.rs",
    language: "rust",
    cargoProject: true,
    workspaceId: "workspace-cancel",
    workspacePath: "src/main.rs",
    state: { doc: {} },
  };
  let finish;
  let stopped;
  const { controller } = fixture({
    dependencies: {
      tabs: () => [tab],
      activeTab: () => tab,
      activeId: () => tab.id,
      currentDocument: () => tab.state.doc,
      documentForTab: () => tab.state.doc,
      cargoAvailable: () => true,
      registerCargoTest: async () => 121,
      confirmCargoTest: async () => true,
      stopCargoTest: async (id) => {
        stopped = id;
        return true;
      },
      runCargoProjectTest: () =>
        new Promise((resolve) => {
          finish = resolve;
        }),
    },
  });

  const run = controller.runTarget("cargo:workspace-cancel");
  await new Promise((resolve) => setTimeout(resolve, 0));
  await controller.cancelTarget("cargo:workspace-cancel");
  finish({
    status: "cancelled",
    passed: 0,
    failed: 0,
    ignored: 0,
    failures: [],
    stdout: "",
    stderr: "",
    exitCode: null,
    reason: "cancelled",
  });
  await run;

  assert.equal(stopped, 121);
  assert.equal(tab.cargoTestRun.status, "completed");
  assert.equal(tab.cargoTestRun.result.status, "cancelled");
});

test("run all is sequential across exercise targets and does not start duplicate work", async () => {
  const first = {
    id: 31,
    path: "primeiro.fer",
    language: "ferro-rust",
    exercise: { name: "Primeiro", exercise: { cases: 1 } },
    state: { doc: { toString: () => "primeiro" } },
  };
  const second = {
    ...first,
    id: 32,
    path: "segundo.fer",
    exercise: { name: "Segundo", exercise: { cases: 1 } },
    state: { doc: { toString: () => "segundo" } },
  };
  let active = 0;
  let maximumActive = 0;
  const order = [];
  const { controller } = fixture({
    dependencies: {
      tabs: () => [first, second],
      activeTab: () => first,
      activeId: () => first.id,
      currentDocument: () => first.state.doc,
      documentForTab: (tab) => tab.state.doc,
      evaluateExercise: async (_exercise, source) => {
        active += 1;
        maximumActive = Math.max(maximumActive, active);
        order.push(source);
        await new Promise((resolve) => setTimeout(resolve, 1));
        active -= 1;
        return { current: true, evaluation: { total: 1, passed: 1, failures: [] }, progress: { completed: true } };
      },
    },
  });

  const firstRun = controller.runAll();
  await controller.runAll();
  await firstRun;

  assert.deepEqual(order, ["primeiro", "segundo"]);
  assert.equal(maximumActive, 1);
});

test("running exercise cases records the result and hints for the current document", async () => {
  const { controller, tab, view } = fixture();

  await controller.runExerciseTests();

  assert.equal(tab.exerciseTestRun.status, "completed");
  assert.deepEqual(tab.exerciseTestRun.result, {
    total: 2,
    passed: 1,
    failures: ["Caso 2 falhou"],
    hints: ["Confira a condição"],
    completed: true,
  });
  assert.equal(view.status, "1 de 2 casos aprovados (.fer). Exercício concluído nesta revisão.");
  assert.deepEqual(view.results, ["Caso 2 falhou", "Dica: Confira a condição"]);
  assert.equal(view.resultsHidden, false);
});

test("a result from a superseded document does not replace the current document's test state", async () => {
  const { controller, tab, view, setEvaluate, setCurrentDocument } = fixture();
  setEvaluate(async (_exercise, _source, isCurrent) => {
    setCurrentDocument({ text: "novo documento" });
    assert.equal(isCurrent(), false);
    return { current: false, evaluation: { total: 2, passed: 0, failures: [] }, progress: { completed: false } };
  });

  await controller.runExerciseTests();

  assert.equal(tab.exerciseTestRun.status, "running");
  assert.equal(view.status, "2 casos configurados para este exercício (.fer).");
});

test("Cargo test button stays disabled without Cargo or while a run is active", () => {
  const { controller, view, setActive, setCargoAvailable, setRunId } = fixture();
  setActive({
    id: 1,
    path: "Cargo.toml",
    language: "rust",
    cargoProject: true,
    cargoTestRun: undefined,
    state: { doc: {} },
  });
  controller.render();
  assert.equal(view.runDisabled, true);

  setCargoAvailable(true);
  setRunId(9);
  controller.render();
  assert.equal(view.runDisabled, true);
});
