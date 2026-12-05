import assert from "node:assert/strict";
import test from "node:test";
import { createEditorUpdateController } from "../src/editor/update-controller.ts";

function fixture({
  language = "ferro",
  learningMode = "bridge",
  panelVisible = true,
  centerActive = true,
} = {}) {
  const events = [];
  let state = { doc: { toString: () => "novo código" } };
  const tab = {
    id: 1,
    language,
    runtimeCompileDiagnostics: [{ message: "antigo" }],
    exercise: { id: 1 },
    exerciseTestGeneration: 4,
    exerciseTestRun: { status: "passed" },
  };
  const dependencies = {
    activeTab: () => tab,
    currentEditorState: () => state,
    renderMessages: () => events.push(["messages"]),
    renderExerciseTests: () => events.push(["exerciseTests"]),
    renderTabs: () => events.push(["tabs"]),
    learningMode: () => learningMode,
    selectionChanged: () => events.push(["selectionChanged"]),
    learningPanelVisible: () => panelVisible,
    renderLearningPanel: () => events.push(["renderLearningPanel"]),
    renderCursor: () => events.push(["cursor"]),
    centerActive: () => centerActive,
    centerSelection: () => events.push(["center"]),
  };
  return {
    handleUpdate: createEditorUpdateController(dependencies),
    dependencies,
    events,
    tab,
    setState: (next) => {
      state = next;
    },
  };
}

test("document changes clear transient state and refresh exercise, tabs, and selection", async () => {
  const { handleUpdate, events, tab, setState } = fixture();
  const state = { doc: { toString: () => "novo código" } };

  setState(state);
  handleUpdate({ docChanged: true, selectionSet: true, state });
  await new Promise((resolve) => queueMicrotask(resolve));

  assert.deepEqual(tab.runtimeCompileDiagnostics, []);
  assert.equal(tab.exerciseTestGeneration, 5);
  assert.equal(tab.exerciseTestRun, undefined);
  assert.deepEqual(
    events.map(([name]) => name),
    ["messages", "exerciseTests", "tabs", "renderLearningPanel", "cursor", "center"],
  );
});

test("selection updates do not rerender learning content and defer guarded centering", async () => {
  const { handleUpdate, events, setState } = fixture({ panelVisible: false });
  const updateState = {};

  handleUpdate({ docChanged: false, selectionSet: true, state: updateState });
  setState(updateState);
  await new Promise((resolve) => queueMicrotask(resolve));

  assert.deepEqual(
    events.map(([name]) => name),
    ["cursor", "center"],
  );
});

test("selection changes do not rerender learning content when a panel is visible", async () => {
  const { handleUpdate, events, setState } = fixture();

  handleUpdate({ docChanged: false, selectionSet: true, state: {} });
  setState({});
  await new Promise((resolve) => queueMicrotask(resolve));

  assert.deepEqual(
    events.map(([name]) => name),
    ["cursor"],
  );
});
