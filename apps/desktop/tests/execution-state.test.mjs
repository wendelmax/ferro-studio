import assert from "node:assert/strict";
import test from "node:test";
import { createExecutionState, isExecutionBusy } from "../src/run/execution-state.ts";

test("execution state starts idle and derives pending/running busy state", () => {
  const state = createExecutionState();

  assert.deepEqual(state, {
    runId: null,
    runTabId: null,
    pendingEvents: null,
    ferroRunPending: false,
    paused: null,
  });
  assert.equal(isExecutionBusy(state), false);

  state.ferroRunPending = true;
  assert.equal(isExecutionBusy(state), true);
  state.ferroRunPending = false;
  state.pendingEvents = [];
  assert.equal(isExecutionBusy(state), true);
  state.pendingEvents = null;
  state.runId = 12;
  assert.equal(isExecutionBusy(state), true);
  state.runId = null;
  assert.equal(isExecutionBusy(state), false);
});
