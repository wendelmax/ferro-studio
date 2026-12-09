import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

const read = (relativePath) => readFileSync(new URL(relativePath, import.meta.url), "utf8");

test("api/types.ts re-exports every generated ferro-service DTO", () => {
  const generated = read("../src/api/service-types.generated.ts");
  const typesTs = read("../src/api/types.ts");

  const declared = [...generated.matchAll(/^export (?:interface|type) ([A-Za-z0-9_]+)/gm)].map(([, name]) => name);
  assert.ok(declared.length >= 30, "esperava ao menos 30 DTOs gerados em service-types.generated.ts");

  for (const name of declared) {
    assert.match(typesTs, new RegExp(`\\b${name}\\b`), `types.ts precisa re-exportar o DTO gerado ${name}`);
  }
});

test("every ferro_service DTO referenced in Tauri commands exists in service-types.generated.ts", () => {
  const generated = read("../src/api/service-types.generated.ts");
  const commandsDir = new URL("../src-tauri/src/commands/", import.meta.url);
  const commandSources = readdirSync(commandsDir)
    .filter((file) => file.endsWith(".rs"))
    .map((file) => read(`../src-tauri/src/commands/${file}`));
  const tauriLib = [read("../src-tauri/src/lib.rs"), ...commandSources].join("\n");

  const serviceDtos = new Set([...tauriLib.matchAll(/ferro_service::([A-Z][A-Za-z0-9_]*)/g)].map(([, name]) => name));
  // FerroExample in Rust is exposed as FerroExampleInfo in TS (mapped via is_visual in Tauri).
  const aliasMap = new Map([["FerroExample", "FerroExampleInfo"]]);
  const nonDtoTypes = new Set([
    "CodeBehind",
    "LineIndex",
    "MarkupKind",
    "RunHandle",
    "RunObserver",
    "RunOptions",
    "Sources",
  ]);

  for (const rustName of serviceDtos) {
    if (nonDtoTypes.has(rustName)) continue;
    const tsName = aliasMap.get(rustName) ?? rustName;
    assert.match(
      generated,
      new RegExp(`export (?:interface|type) ${tsName}\\b`),
      `DTO ferro_service::${rustName} (${tsName}) usado em src-tauri/src/lib.rs ou commands/ precisa estar em service-types.generated.ts`,
    );
  }
});

test("Tauri-local DTOs in types.ts preserve expected fields and tags", () => {
  const typesTs = read("../src/api/types.ts");
  const updatesRs = read("../src-tauri/src/updates.rs");
  const executablesRs = read("../src-tauri/src/executables.rs");
  const bibliotecaRs = read("../src-tauri/src/biblioteca.rs");

  assert.match(updatesRs, /#\[serde\(tag = "status", rename_all = "snake_case"\)\]/);
  for (const status of ["available", "current", "unpublished"]) {
    assert.match(typesTs, new RegExp(`status: "${status}"`));
  }

  assert.match(executablesRs, /pub struct ExecutableTarget/);
  assert.match(typesTs, /export interface ExecutableTarget/);

  assert.match(bibliotecaRs, /pub struct LibraryItem/);
  assert.match(typesTs, /export type LibraryItem =/);
});

test("Cargo Test Explorer API registers, runs and can cancel a Cargo test session", () => {
  const runApi = read("../src/api/run.ts");
  const tauriLib = read("../src-tauri/src/lib.rs");
  const commandSource = read("../src-tauri/src/commands/run.rs");

  assert.match(runApi, /export const testCargoProject = .*invoke<CargoProjectTestResult>\("cargo_test_project"/s);
  assert.match(tauriLib, /commands::run::cargo_test_project/);
  assert.match(commandSource, /pub async fn cargo_test_project\(/);
  assert.match(commandSource, /test_cargo_project_with_cancel/);
});
