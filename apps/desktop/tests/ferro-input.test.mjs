import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { apiSource } from "./support/ide-source.mjs";

const read = (path) => readFile(new URL(path, import.meta.url), "utf8");

test("Ferro routes leia through the console input IPC", async () => {
  const api = apiSource();
  const [main, shell, toolbar, backend, execution, runEvents] = await Promise.all([
    read("../src/main.ts"),
    read("../src/run/execution-controller-shell.ts"),
    read("../src/run/toolbar.ts"),
    read("../../../apps/desktop/src-tauri/src/lib.rs"),
    read("../src/run/ferro-execution.ts"),
    read("../src/run/run-events.ts"),
  ]);

  assert.match(shell, /runGeneratedRust: api\.runFerroRust/);
  assert.match(
    execution,
    /await dependencies\.runListeners[\s\S]*dependencies\.runGeneratedRust\(\s*registeredId,\s*source\b/,
  );
  assert.match(
    runEvents,
    /input\(id, expected\)[\s\S]*dependencies\.setInputHint[\s\S]*dependencies\.showInput/,
  );
  assert.match(main, /sendInput: api\.sendInput/);
  assert.match(toolbar, /dependencies\.sendInput\(id, line\)/);
  assert.match(api, /registerFerroRustRun[\s\S]*register_ferro_rs_run/);
  assert.match(backend, /run_ferro_rs_with_io[\s\S]*\.emit\([\s\n]*"run:input"/);
  assert.match(backend, /ferro_rs_input_senders[\s\S]*sender\.send\(line\)/);
});
