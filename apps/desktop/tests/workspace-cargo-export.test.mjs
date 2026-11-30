import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (relative) => readFileSync(new URL(relative, import.meta.url), "utf8");

test("Tauri exposes the program workspace export without invoking Cargo", () => {
  const commands = read("../src-tauri/src/screen_window.rs");
  const handlers = read("../src-tauri/src/lib.rs");
  assert.match(commands, /#\[tauri::command\]\s*pub async fn programa_export_cargo\s*\(/);
  assert.match(handlers, /screen_window::programa_export_cargo\b/);
  assert.doesNotMatch(commands, /Command::new\("cargo"\)/);
});

test("Cargo commands use a manifest path and do not run through a shell", () => {
  const runner = read("../../../crates/ferro-service/src/cargo_project.rs");
  const cargoInvocations = runner.split(/Command::new\("cargo"\)/).slice(1)
    .filter((invocation) => !/^\s*\.arg\("--version"\)/.test(invocation));
  assert.ok(cargoInvocations.length > 0);
  for (const invocation of cargoInvocations) {
    assert.match(invocation, /\.arg\("--manifest-path"\)/);
  }
  for (const source of [runner, read("../src-tauri/src/screen_window.rs")]) {
    assert.doesNotMatch(source, /\bsh\s+-c\b|Command::new\("(?:[^"]*\/)?(?:ba|da|z)?sh"\)/);
  }
});

test("the Cargo consent warning explains compilation of a generated workspace", () => {
  assert.match(read("../src/run/execution-controller-shell.ts"), /compila o workspace gerado/);
});

test("the IDE checks the project type before attempting to run Ferro as Rust", () => {
  const handlers = read("../src-tauri/src/lib.rs");
  const command = handlers.split("async fn run_ferro_rs(")[1].split("#[tauri::command]")[0];
  assert.match(command, /game_project_of[\s\S]*rust_run_unavailable_message[\s\S]*run_ferro_rs_with_io/);
  const execution = read("../src/run/ferro-execution.ts");
  assert.match(execution, /runGeneratedRust\(registeredId, source, tab\.workspaceId, tab\.workspacePath\)/);
});
