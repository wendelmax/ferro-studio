import test from "node:test";
import assert from "node:assert/strict";
import { workspaceCloseScope, workspaceTabsToClose } from "../src/workspace-explorer.ts";

test("Fechar projeto fecha apenas as abas do projeto na raiz atual", () => {
  const tabs = [
    { id: 1, workspaceId: "a", projectKey: "App" },
    { id: 2, workspaceId: "a", projectKey: "Lib" },
    { id: 3, workspaceId: "b", projectKey: "App" },
    { id: 4, workspaceId: "a" },
    { id: 5 },
  ];
  assert.equal(workspaceCloseScope(true, "App"), "Fechar projeto");
  assert.deepEqual(workspaceTabsToClose(tabs, "a", "App").map(({ id }) => id), [1]);
  assert.equal(workspaceCloseScope(true), "Fechar programa");
  assert.deepEqual(workspaceTabsToClose(tabs, "a").map(({ id }) => id), [1, 2, 4]);
});
