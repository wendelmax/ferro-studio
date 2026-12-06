import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { workspaceExportStatus } from "../src/workspace/workspace-export-state.ts";
import { apiSource, ideSource } from "./support/ide-source.mjs";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const api = apiSource();
const main = ideSource();
const workspaceRust = readFileSync(new URL("../src-tauri/src/workspace.rs", import.meta.url), "utf8");
const libRust = readFileSync(new URL("../src-tauri/src/lib.rs", import.meta.url), "utf8");

test("workspace export exposes a selectable local-copy dialog", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createWorkspaceExportDialog } = await import("../src/workspace/dialog-elements.ts");
  const dialog = createWorkspaceExportDialog(body);
  assert.match(html, /id="workspace-export"[^>]*disabled/);
  assert.equal(dialog.id, "workspace-export-dialog");
  assert.equal(dialog.getAttribute("aria-labelledby"), "workspace-export-title");
  assert.equal(byId.get("workspace-export-files").getAttribute("role"), "group");
  assert.equal(byId.get("workspace-export-empty").getAttribute("role"), "status");
  assert.equal(byId.get("workspace-export-status").getAttribute("role"), "status");
  assert.equal(byId.get("workspace-export-error").getAttribute("role"), "alert");
  assert.match(html, /id="status" role="status" aria-live="polite"/);
  assert.match(byId.get("workspace-export-description").textContent, /cópia local/i);
  assert.doesNotMatch(dialog.textContent, /publicar|upload|nuvem/i);
});

test("export sends only checked relative paths through the typed Tauri command", () => {
  assert.match(api, /exportWorkspaceFiles[\s\S]*invoke<WorkspaceExportResult\s*\|\s*null>\("workspace_export"/);
  assert.match(main, /collectWorkspaceFiles\((?:workspaceState|deps\.getWorkspaceState\(\))\?\.entries/);
  assert.match(main, /#workspace-export-files input:checked/);
  assert.match(main, /exportWorkspaceFiles\([^,]+,\s*relativePaths\)/);
  assert.match(main, /workspace-export-select-all/);
  assert.match(main, /workspace-export-select-none/);
  assert.match(main, /input\.disabled = (?:workspaceExportPending|exportPending);/);
  assert.match(main, /if \(cancelled\)[\s\S]*workspaceExportStatus\(selectedCount, "cancelled"\)/);
});

test("Rust export command is registered and uses the native folder picker", () => {
  assert.match(
    workspaceRust,
    /pub async fn workspace_export[\s\S]*relative_paths: Vec<String>[\s\S]*blocking_pick_folder/,
  );
  assert.match(workspaceRust, /fn copy_selected_files_from_dir_with_hook[\s\S]*open_selected_file/);
  assert.match(workspaceRust, /options\.write\(true\)\.create_new\(true\)/);
  assert.match(workspaceRust, /fn same_directory_identity[\s\S]*same_file_identity/);
  assert.match(workspaceRust, /fn rollback_export[\s\S]*created_files[\s\S]*created_directories/);
  assert.match(workspaceRust, /fn directory\(&self, id: &str\)[\s\S]*try_clone/);
  assert.match(libRust, /workspace::workspace_export/);
});

test("cancelled export keeps its cancellation message after controls refresh", () => {
  assert.equal(workspaceExportStatus(1, "cancelled"), "Cópia cancelada. Nenhum arquivo foi copiado.");
  assert.equal(workspaceExportStatus(1, "selection"), "1 arquivo selecionado.");
});
