import assert from "node:assert/strict";
import test from "node:test";
import { createPreferencesStore } from "../src/shell/preferences-store.ts";

test("createPreferencesStore lê, atualiza e notifica assinantes apenas quando o valor muda", () => {
  const store = createPreferencesStore({
    consoleFont: "12",
    tipsStartup: false,
  });

  assert.equal(store.get("consoleFont"), "12");
  assert.equal(store.get("tipsStartup"), false);

  const fontUpdates = [];
  const tipUpdates = [];
  const unsubscribeFont = store.subscribe("consoleFont", (value) => fontUpdates.push(value));
  store.subscribe("tipsStartup", (value) => tipUpdates.push(value));

  store.set("consoleFont", "12");
  assert.deepEqual(fontUpdates, []);

  store.set("consoleFont", "14");
  store.set("tipsStartup", true);
  assert.deepEqual(fontUpdates, ["14"]);
  assert.deepEqual(tipUpdates, [true]);
  assert.equal(store.get("consoleFont"), "14");
  assert.equal(store.get("tipsStartup"), true);

  unsubscribeFont();
  store.set("consoleFont", "16");
  assert.deepEqual(fontUpdates, ["14"]);
});
