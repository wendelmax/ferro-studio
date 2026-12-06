import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { createIdeShortcuts } from "../src/commands/ide-shortcuts.ts";
import { validateDesktopProjectName } from "../src/workspace/workspace-explorer.ts";
import { apiSource, ideSource } from "./support/ide-source.mjs";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const api = apiSource();
const tauri = readFileSync(new URL("../src-tauri/src/lib.rs", import.meta.url), "utf8");

test("novo projeto na tela inicial, no editor, no Explorador e em Ctrl+Shift+N", () => {
  assert.match(html, /id="home-new-project"[^>]*>[\s\S]*?<strong>Novo Projeto<\/strong>[\s\S]*?<\/button>/);
  assert.match(html, /id="btn-new-project" title="Novo projeto \(Ctrl\+Shift\+N\)"/);
  assert.match(html, /id="workspace-new-project" title="Novo projeto \(Ctrl\+Shift\+N\)"/);
  const explorer = ideSource();
  assert.match(explorer, /\$\("btn-new-project"\)\.onclick = \(\) => openDesktopProjectDialog\(\);/);
  assert.match(explorer, /\$\("workspace-new-project"\)\.onclick = \(\) => openDesktopProjectDialog\(\);/);
  const calls = [];
  const shortcut = createIdeShortcuts(new Proxy({}, { get: (_, name) => () => calls.push(name) })).find(
    (item) => item.command === "Novo projeto",
  );
  assert.equal(shortcut?.label, "Ctrl+Shift+N");
  assert.ok(shortcut.matches({ ctrlKey: true, shiftKey: true, altKey: false, metaKey: false, key: "N" }));
  shortcut.action();
  assert.deepEqual(calls, ["newProject"]);
});

test("o diálogo oferece programa de console, aplicativo com janelas ou jogo 2D", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createDesktopProjectDialog } = await import("../src/workspace/dialog-elements.ts");
  const dialog = createDesktopProjectDialog(body);
  const kinds = dialog.querySelectorAll("input").filter((input) => input.name === "project-kind");
  assert.equal(kinds.find((input) => input.value === "programa")?.checked, true);
  assert.ok(kinds.some((input) => input.value === "janelas"));
  assert.ok(kinds.some((input) => input.value === "jogo"));
  // Aplicativo e jogo nascem num programa: nome do projeto e do programa, como no Visual Studio.
  assert.equal(
    kinds.some((input) => input.value === "programa-com-projetos"),
    false,
  );
  assert.ok(byId.get("desktop-project-name"));
  assert.ok(byId.get("desktop-programa-name"));
  assert.ok(byId.get("desktop-programa-logic"));
  assert.ok(byId.get("desktop-programa-resources"));
  const open = ideSource().match(/function openDesktopProjectDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(open, /\$\("desktop-project-kind"\)\.hidden = Boolean\(example\);/);
  // `$` só acha por id: o seletor do tipo precisa de querySelector (o exemplo dava "null").
  assert.doesNotMatch(open, /\$<HTMLInputElement>\('input\[/);
  // O exemplo marca o próprio tipo (aplicativo ou jogo).
  assert.match(open, /const kind = example\.kind \?\? "janelas";/);
  assert.match(
    open,
    /document\.querySelector<HTMLInputElement>\(`input\[name="project-kind"\]\[value="\$\{kind\}"\]`\)/,
  );
});

test("the dialog asks for the name before the system folder picker", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createDesktopProjectDialog } = await import("../src/workspace/dialog-elements.ts");
  createDesktopProjectDialog(body);
  const nameInput = byId.get("desktop-project-name");
  assert.equal(nameInput.type, "text");
  assert.equal(nameInput.required, true);
  assert.equal(nameInput.getAttribute("maxlength"), "64");
  assert.equal(byId.get("desktop-project-submit").textContent, "Escolher local e criar");
  assert.match(
    api,
    /invoke<DesktopProjectCreated \| null>\("workspace_create_desktop_project", \{ name, example, kind, programa \}\)/,
  );
  assert.match(tauri, /workspace::workspace_create_desktop_project,/);
});

test("validates project and program folder names before opening the folder picker", () => {
  assert.equal(validateDesktopProjectName("Calculadora 2"), null);
  assert.equal(validateDesktopProjectName("Ação"), null);
  assert.match(validateDesktopProjectName("   "), /nome/i);
  assert.match(validateDesktopProjectName("nome\nnovo"), /quebras de linha/i);
  assert.match(validateDesktopProjectName("🙂"), /letra ou um número/i);
  assert.match(validateDesktopProjectName("../fora"), /pasta/i);
  assert.match(validateDesktopProjectName("nome."), /ponto/i);
  assert.match(validateDesktopProjectName("a".repeat(65)), /64 caracteres/i);
  const submit = ideSource().match(/async function submitDesktopProjectDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(submit, /validateDesktopProjectName\(programName\)/);
  assert.ok(submit.indexOf("validateDesktopProjectName(name)") < submit.indexOf("api.createDesktopProject"));
});

test("creation dialogs block duplicate submits and cancellation while work is pending", () => {
  const source = ideSource();
  const projectSubmit = source.match(/async function submitDesktopProjectDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  const screenSubmit = source.match(/async function submitScreenCreateDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  const fileSubmit = source.match(/async function submitWorkspaceCreateDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(projectSubmit, /desktopProjectCreationPending\) return/);
  assert.match(screenSubmit, /screenCreationPending\) return/);
  assert.match(fileSubmit, /workspaceFileCreationPending\) return/);
  assert.match(source, /if \(desktopProjectCreationPending\) event\.preventDefault\(\)/);
  assert.match(source, /if \(screenCreationPending\) event\.preventDefault\(\)/);
  assert.match(source, /if \(workspaceFileCreationPending\) event\.preventDefault\(\)/);
});

test("a created project opens as workspace with its first screen", () => {
  const submit = ideSource().match(/async function submitDesktopProjectDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(submit, /api\.createDesktopProject\(name, desktopProjectExample, kind, options\)/);
  assert.match(
    submit,
    /if \((?:request !== workspaceRequest|!deps\.isCurrentRequest\(request\)) \|\| !created\) \{[\s\S]*?return;/,
  );
  assert.match(submit, /(?:workspaceState = created\.listing;|deps\.setWorkspaceState\(created\.listing\);)/);
  assert.match(
    submit,
    /(?:selectedWorkspacePath = created\.openPath;|deps\.setSelectedWorkspacePath\(created\.openPath\);)/,
  );
  assert.match(submit, /await openWorkspaceFile\(/);
  assert.match(submit, /showDesktopProjectError\(/);
  assert.match(submit, /validateDesktopProjectName\(/);
  assert.match(submit, /desktopProjectCreationPending/);
});

test("projetos de exemplo abrem o mesmo diálogo, com o nome já preenchido", () => {
  const source = ideSource();
  assert.match(
    source,
    /function openDesktopProjectDialog\(example: \{ id: string; name: string; kind\?: api\.ProjectKind \} \| null = null\)/,
  );
  assert.match(source, /desktopProjectExample = example\?\.id \?\? null;/);
  assert.match(
    source,
    /const openDesktopExample = \(id: string, name: string, kind: api\.ProjectKind\) =>\s+workspaceExplorer\.newDesktopProject\(\{ id, name, kind \}\);/,
  );
  assert.match(source, /mountExamples\(\$\("home-examples-browser"\), openExample, openDesktopExample\)/);
  assert.match(tauri, /desktop_example_projects,/);
});

test("nova tela: diálogo, botão no Explorador, paleta e comando do Tauri", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createScreenCreateDialog } = await import("../src/workspace/dialog-elements.ts");
  createScreenCreateDialog(body);
  assert.equal(byId.get("screen-create-name").type, "text");
  assert.equal(byId.get("screen-create-name").required, true);
  assert.match(html, /id="workspace-new-screen" title="Nova tela/);
  assert.match(api, /invoke<WorkspaceScreenResult>\("workspace_create_screen", \{ workspaceId, name, folder \}\)/);
  assert.match(api, /invoke<WorkspaceScreenResult>\("workspace_convert_screen", \{ workspaceId, designPath \}\)/);
  assert.match(tauri, /workspace::workspace_create_screen,/);
  assert.match(tauri, /workspace::workspace_convert_screen,/);
  const calls = [];
  const shortcut = createIdeShortcuts(new Proxy({}, { get: (_, name) => () => calls.push(name) })).find(
    (item) => item.command === "Nova tela",
  );
  shortcut.action();
  assert.deepEqual(calls, ["newScreen"]);
  const source = ideSource();
  assert.match(source, /\$\("workspace-new-screen"\)\.onclick = openScreenCreateDialog;/);
  // Tela nova nunca fica dentro de outra pasta Nome.tela.
  assert.match(source, /while \(parts\.length && screenOfFolder\(parts\[parts\.length - 1\]\)\) parts\.pop\(\);/);
  // Só a tela solta ganha o botão de converter, e as abas seguem os arquivos.
  assert.match(source, /if \(entry\.kind === "screen" && !entry\.folder\) \{/);
  assert.match(source, /applyWorkspaceRenameToTabs\(openTabs, move\.from, move\.to\)/);
});

test("renomear tela: botão em cada nó de tela, salva antes e recarrega as abas", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createScreenRenameDialog } = await import("../src/workspace/dialog-elements.ts");
  createScreenRenameDialog(body);
  assert.ok(byId.get("screen-rename-name"));
  assert.match(
    api,
    /invoke<WorkspaceScreenResult & \{ changed: string\[\] \}>\("workspace_rename_screen", \{\s*workspaceId,\s*designPath,\s*newName,?\s*\}\)/,
  );
  assert.match(tauri, /workspace::workspace_rename_screen,/);
  const source = ideSource();
  assert.match(source, /rename\.dataset\.action = "workspace-rename-screen";/);
  const submit = source.match(/async function submitScreenRenameDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(submit, /await saveOpenFiles\(\s*workspace\.id,\s*affected,/);
  assert.match(submit, /applyWorkspaceRenameToTabs\(tabs, move\.from, move\.to\)/);
  assert.match(submit, /(?:host|deps)\.reloadTab\(tab, file\.source\);/);
});

test("biblioteca de recursos: botão no Explorador, diálogo e comandos do Tauri", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createLibraryDialog } = await import("../src/workspace/dialog-elements.ts");
  const dialog = createLibraryDialog(body);
  assert.match(html, /id="workspace-library" title="Biblioteca de recursos/);
  assert.ok(byId.get("library-sprites"));
  assert.ok(byId.get("library-sounds"));
  assert.match(dialog.textContent, /recursos\/sprites\//);
  assert.match(api, /invoke<LibraryItem\[\]>\("library_items"\)/);
  assert.match(api, /invoke<string\[\]>\("library_add", \{ workspaceId, paths \}\)/);
  assert.match(tauri, /biblioteca::library_items,/);
  assert.match(tauri, /biblioteca::library_add,/);
  const source = ideSource();
  assert.match(source, /\$\("workspace-library"\)\.onclick = \(\) => void openLibraryDialog\(\);/);
  assert.match(source, /await api\.addLibraryItems\(workspace\.id, paths\);/);
});

test("o Explorador tem o alternador Programa | Pastas, lembrado neste computador", () => {
  assert.match(html, /id="workspace-view" class="workspace-view" role="group" aria-label="Visão do Explorador"/);
  assert.match(html, /id="workspace-view-programa"[^>]*aria-pressed="true"/);
  assert.match(html, /id="workspace-view-pastas"[^>]*aria-pressed="false"/);
  const source = ideSource();
  assert.match(source, /localStorage\.setItem\(EXPLORER_VIEW_KEY, view\)/);
  assert.match(source, /explorerView === "pastas"\s*\? explorerFolderTree/);
});

test("num programa, a Biblioteca cadastra os itens na biblioteca de recursos", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createLibraryDialog } = await import("../src/workspace/dialog-elements.ts");
  createLibraryDialog(body);
  assert.equal(byId.get("library-target-label").hidden, true);
  assert.ok(byId.get("library-target"));
  assert.match(
    api,
    /invoke<LibraryProgramaAdded>\("library_add_to_programa", \{ workspaceId, libraryKey, paths, usedBy \}\)/,
  );
  assert.match(tauri, /workspace::programa::library_add_to_programa,/);
  const source = ideSource();
  assert.match(source, /project\.kind === "library" && project\.purpose === "resources"/);
  assert.match(source, /api\.addLibraryItemsToPrograma\(\s*workspace\.id,\s*library,\s*paths/);
  assert.match(source, /Prontos para usar: \$\{constants\}/);
});
