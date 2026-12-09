import assert from "node:assert/strict";
import test from "node:test";
import { discoverTestTargets, isCurrentTestTarget, testTargetFailed } from "../src/learning/test-explorer.ts";
import { renderTestTargetList } from "../src/learning/test-explorer-view.ts";

function tab(overrides = {}) {
  return {
    id: 1,
    path: "main.rs",
    language: "rust",
    saved: "",
    diagnostics: [],
    symbols: [],
    state: { doc: {} },
    ...overrides,
  };
}

test("discovers exercise targets with cases and ignores empty exercises", () => {
  const document = {};
  const targets = discoverTestTargets([
    tab({
      id: 4,
      path: "soma.fer",
      language: "ferro-rust",
      exercise: { name: "Soma", exercise: { cases: 2 } },
      state: { doc: document },
    }),
    tab({
      id: 5,
      path: "rascunho.fer",
      language: "ferro-rust",
      exercise: { name: "Rascunho", exercise: { cases: 0 } },
    }),
  ]);

  assert.deepEqual(targets, [
    {
      id: "exercise:4",
      kind: "exercise",
      tabId: 4,
      document,
      generation: 0,
      name: "Soma",
    },
  ]);
});

test("deduplicates Cargo tabs in one workspace but keeps separate workspaces", () => {
  const targets = discoverTestTargets([
    tab({ id: 10, workspaceId: "w1", workspacePath: "src/main.rs", cargoProject: true }),
    tab({ id: 11, workspaceId: "w1", workspacePath: "src/lib.rs", cargoProject: true }),
    tab({ id: 12, workspaceId: "w2", workspacePath: "src/main.rs", cargoProject: true }),
    tab({ id: 13, workspaceId: "w3", workspacePath: "src/main.rs", cargoProject: false }),
  ]);

  assert.deepEqual(targets, [
    {
      id: "cargo:w1",
      kind: "cargo",
      workspaceId: "w1",
      workspacePath: "src/main.rs",
      generation: 0,
      name: "Cargo — src/main.rs",
    },
    {
      id: "cargo:w2",
      kind: "cargo",
      workspaceId: "w2",
      workspacePath: "src/main.rs",
      generation: 0,
      name: "Cargo — src/main.rs",
    },
  ]);
});

test("a test target is current only for the matching identity and generation", () => {
  const target = { id: "exercise:4", kind: "exercise", tabId: 4, document: {}, generation: 2, name: "Soma" };

  assert.equal(isCurrentTestTarget(target, { ...target }, true), true);
  assert.equal(isCurrentTestTarget(target, { ...target, generation: 3 }, true), false);
  assert.equal(isCurrentTestTarget(target, { ...target, id: "exercise:5" }, true), false);
  assert.equal(isCurrentTestTarget(target, { ...target }, false), false);
});

test("rerun-failed classification includes errors and unsuccessful Cargo outcomes only", () => {
  const exercise = { id: "exercise:1", kind: "exercise", tabId: 1, document: {}, generation: 0, name: "Soma" };
  const cargo = {
    id: "cargo:w",
    kind: "cargo",
    workspaceId: "w",
    workspacePath: "src/main.rs",
    generation: 0,
    name: "Projeto",
  };

  assert.equal(testTargetFailed(exercise, undefined), false);
  assert.equal(testTargetFailed(exercise, { status: "error", source: {}, message: "falhou" }), true);
  assert.equal(
    testTargetFailed(exercise, { status: "completed", source: {}, result: { total: 2, passed: 2, failures: [] } }),
    false,
  );
  assert.equal(
    testTargetFailed(exercise, {
      status: "completed",
      source: {},
      result: { total: 2, passed: 1, failures: ["caso 2"] },
    }),
    true,
  );
  assert.equal(
    testTargetFailed(cargo, {
      status: "completed",
      source: {},
      result: { status: "passed", passed: 2, failed: 0, ignored: 0, failures: [] },
    }),
    false,
  );
  assert.equal(
    testTargetFailed(cargo, {
      status: "completed",
      source: {},
      result: { status: "build_error", passed: 0, failed: 0, ignored: 0, failures: [] },
    }),
    true,
  );
});

test("target rows expose unavailable and error states with keyboard-operable actions and Cargo details", () => {
  const elements = [];
  globalThis.document = {
    createElement(tagName) {
      const element = {
        tagName,
        children: [],
        attributes: {},
        textContent: "",
        disabled: false,
        append(...children) {
          this.children.push(...children);
          this.textContent += children.map((child) => child.textContent ?? "").join("");
        },
        setAttribute(name, value) {
          this.attributes[name] = value;
        },
      };
      elements.push(element);
      return element;
    },
  };
  const list = {
    children: [],
    hidden: false,
    replaceChildren(...children) {
      this.children = [...children];
    },
    append(...children) {
      this.children.push(...children);
    },
  };
  const cargo = {
    id: "cargo:w",
    kind: "cargo",
    workspaceId: "w",
    workspacePath: "src/main.rs",
    generation: 1,
    name: "Jogo",
  };
  const cargoUnavailable = { ...cargo, id: "cargo:unavailable", workspaceId: "unavailable", name: "Biblioteca" };
  const exercise = { id: "exercise:2", kind: "exercise", tabId: 2, document: {}, generation: 0, name: "Soma" };
  const runState = new Map([
    [
      cargo.id,
      {
        status: "completed",
        result: {
          status: "failed",
          passed: 1,
          failed: 1,
          ignored: 0,
          failures: ["jogo::tests::colisao"],
          stdout: "stdout",
          stderr: "stderr",
          reason: null,
        },
      },
    ],
    [exercise.id, { status: "error", message: "Falha do avaliador" }],
  ]);
  const calls = [];

  renderTestTargetList(list, [cargoUnavailable, cargo, exercise], (target) => runState.get(target.id), false, {
    run: (id) => calls.push(["run", id]),
    cancel: (id) => calls.push(["cancel", id]),
  });

  assert.equal(list.hidden, false);
  assert.equal(list.children.length, 3);
  const unavailableRow = list.children[0];
  const unavailableButton = unavailableRow.children.find((element) => element.tagName === "button");
  assert.equal(unavailableButton.disabled, true);
  assert.match(unavailableRow.textContent, /Cargo não está disponível/);
  const cargoRow = list.children[1];
  const cargoButton = cargoRow.children.find((element) => element.tagName === "button");
  assert.equal(cargoButton.disabled, true);
  assert.equal(cargoButton.attributes["aria-label"], "Executar testes: Jogo");
  assert.match(cargoRow.textContent, /jogo::tests::colisao/);
  assert.match(cargoRow.textContent, /stdout/);
  assert.match(cargoRow.textContent, /stderr/);
  assert.equal(
    cargoRow.children.some((element) => element.tagName === "details"),
    true,
  );
  cargoButton.onclick();
  assert.deepEqual(calls, [["run", cargo.id]]);

  const errorStatus = list.children[2].children.find((element) => element.attributes.role === "alert");
  assert.equal(errorStatus.textContent, "Falha do avaliador");
  delete globalThis.document;
});
