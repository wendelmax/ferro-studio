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
  assert.match(
    html,
    /id="home-new-project"[^>]*>[\s\S]*?<strong>Novo Projeto<\/strong>[\s\S]*?<\/button>/,
  );
  assert.match(html, /id="btn-new-project" title="Novo projeto \(Ctrl\+Shift\+N\)"/);
  assert.match(html, /id="workspace-new-project" title="Novo projeto \(Ctrl\+Shift\+N\)"/);
  const explorer = ideSource();
  assert.match(
    explorer,
    /\$\("btn-new-project"\)\.onclick = \(\) => openDesktopProjectDialog\(\);/,
  );
  assert.match(
    explorer,
    /\$\("workspace-new-project"\)\.onclick = \(\) => openDesktopProjectDialog\(\);/,
  );
  const calls = [];
  const shortcut = createIdeShortcuts(
    new Proxy({}, { get: (_, name) => () => calls.push(name) }),
  ).find((item) => item.command === "Novo projeto");
  assert.equal(shortcut?.label, "Ctrl+Shift+N");
  assert.ok(
    shortcut.matches({ ctrlKey: true, shiftKey: true, altKey: false, metaKey: false, key: "N" }),
  );
  shortcut.action();
  assert.deepEqual(calls, ["newProject"]);
});

test("o diálogo oferece programa de console, aplicativo com janelas ou jogo 2D", () => {
  const dialog = html.match(/<dialog id="desktop-project-dialog"[\s\S]*?<\/dialog>/)?.[0] ?? "";
  assert.match(dialog, /name="project-kind" value="programa" checked/);
  assert.match(dialog, /name="project-kind" value="janelas"/);
  assert.match(dialog, /name="project-kind" value="jogo"/);
  // Aplicativo e jogo nascem num programa: nome do projeto e do programa, como no Visual Studio.
  assert.doesNotMatch(dialog, /value="programa-com-projetos"/);
  assert.match(dialog, /id="desktop-project-name"[\s\S]*id="desktop-programa-name"/);
  assert.match(dialog, /id="desktop-programa-logic"[\s\S]*id="desktop-programa-resources"/);
  const open = ideSource().match(/function openDesktopProjectDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(open, /\$\("desktop-project-kind"\)\.hidden = Boolean\(example\);/);
  // `$` só acha por id: o seletor do tipo precisa de querySelector (o exemplo dava "null").
  assert.doesNotMatch(open, /\$<HTMLInputElement>\('input\[/);
  // O exemplo marca o próprio tipo (aplicativo ou jogo).
  assert.match(open, /const kind = example\.kind \?\? "janelas";/);
  assert.match(
    open,
    /document\s*\.querySelector<HTMLInputElement>\(\s*`input\[name="project-kind"\]\[value="\$\{kind\}"\]`,?\s*\)/,
  );
});

test("the dialog asks for the name before the system folder picker", () => {
  assert.match(
    html,
    /<dialog id="desktop-project-dialog"[\s\S]*id="desktop-project-name"[\s\S]*Escolher local e criar[\s\S]*<\/dialog>/,
  );
  assert.match(html, /id="desktop-project-name" type="text" required maxlength="64"/);
  assert.match(
    api,
    /invoke<DesktopProjectCreated \| null>\(\s*"workspace_create_desktop_project",\s*\{\s*name,\s*example,\s*kind,\s*programa,?\s*\},?\s*\)/,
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
  const submit =
    ideSource().match(/async function submitDesktopProjectDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(submit, /validateDesktopProjectName\(programName\)/);
  assert.ok(
    submit.indexOf("validateDesktopProjectName(name)") < submit.indexOf("api.createDesktopProject"),
  );
});

test("creation dialogs block duplicate submits and cancellation while work is pending", () => {
  const source = ideSource();
  const projectSubmit =
    source.match(/async function submitDesktopProjectDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  const screenSubmit =
    source.match(/async function submitScreenCreateDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  const fileSubmit =
    source.match(/async function submitWorkspaceCreateDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(projectSubmit, /desktopProjectCreationPending\) return/);
  assert.match(screenSubmit, /screenCreationPending\) return/);
  assert.match(fileSubmit, /workspaceFileCreationPending\) return/);
  assert.match(source, /if \(desktopProjectCreationPending\) event\.preventDefault\(\)/);
  assert.match(source, /if \(screenCreationPending\) event\.preventDefault\(\)/);
  assert.match(source, /if \(workspaceFileCreationPending\) event\.preventDefault\(\)/);
});

test("a created project opens as workspace with its first screen", () => {
  const submit =
    ideSource().match(/async function submitDesktopProjectDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(submit, /api\.createDesktopProject\(name, desktopProjectExample, kind, options\)/);
  assert.match(
    submit,
    /if \((?:request !== workspaceRequest|!deps\.isCurrentRequest\(request\)) \|\| !created\) \{[\s\S]*?return;/,
  );
  assert.match(
    submit,
    /(?:workspaceState = created\.listing;|deps\.setWorkspaceState\(created\.listing\);)/,
  );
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
    /function openDesktopProjectDialog\(\s*example: \{ id: string; name: string; kind\?: api\.ProjectKind \} \| null = null,?\s*\)/,
  );
  assert.match(source, /desktopProjectExample = example\?\.id \?\? null;/);
  assert.match(
    source,
    /const openDesktopExample = \(id: string, name: string, kind: api\.ProjectKind\) =>\s+workspaceExplorer\.newDesktopProject\(\{ id, name, kind \}\);/,
  );
  assert.match(
    source,
    /mountExamples\(\$\("home-examples-browser"\), openExample, openDesktopExample\)/,
  );
  assert.match(tauri, /desktop_example_projects,/);
});

test("nova tela: diálogo, botão no Explorador, paleta e comando do Tauri", () => {
  const dialog = html.match(/<dialog id="screen-create-dialog"[\s\S]*?<\/dialog>/)?.[0] ?? "";
  assert.match(dialog, /id="screen-create-name" type="text" required/);
  assert.match(html, /id="workspace-new-screen" title="Nova tela/);
  assert.match(
    api,
    /invoke<WorkspaceScreenResult>\("workspace_create_screen", \{ workspaceId, name, folder \}\)/,
  );
  assert.match(
    api,
    /invoke<WorkspaceScreenResult>\("workspace_convert_screen", \{ workspaceId, designPath \}\)/,
  );
  assert.match(tauri, /workspace::workspace_create_screen,/);
  assert.match(tauri, /workspace::workspace_convert_screen,/);
  const calls = [];
  const shortcut = createIdeShortcuts(
    new Proxy({}, { get: (_, name) => () => calls.push(name) }),
  ).find((item) => item.command === "Nova tela");
  shortcut.action();
  assert.deepEqual(calls, ["newScreen"]);
  const source = ideSource();
  assert.match(source, /\$\("workspace-new-screen"\)\.onclick = openScreenCreateDialog;/);
  // Tela nova nunca fica dentro de outra pasta Nome.tela.
  assert.match(
    source,
    /while \(parts\.length && screenOfFolder\(parts\[parts\.length - 1\]\)\) parts\.pop\(\);/,
  );
  // Só a tela solta ganha o botão de converter, e as abas seguem os arquivos.
  assert.match(source, /if \(entry\.kind === "screen" && !entry\.folder\) \{/);
  assert.match(source, /applyWorkspaceRenameToTabs\(openTabs, move\.from, move\.to\)/);
});

test("renomear tela: botão em cada nó de tela, salva antes e recarrega as abas", () => {
  assert.match(
    html,
    /<dialog id="screen-rename-dialog"[\s\S]*id="screen-rename-name"[\s\S]*<\/dialog>/,
  );
  assert.match(
    api,
    /invoke<WorkspaceScreenResult & \{ changed: string\[\] \}>\(\s*"workspace_rename_screen",\s*\{\s*workspaceId,\s*designPath,\s*newName,?\s*\},?\s*\)/,
  );
  assert.match(tauri, /workspace::workspace_rename_screen,/);
  const source = ideSource();
  assert.match(source, /rename\.dataset\.action = "workspace-rename-screen";/);
  const submit =
    source.match(/async function submitScreenRenameDialog[\s\S]*?\n {2}}\n/)?.[0] ?? "";
  assert.match(submit, /await saveOpenFiles\(\s*workspace\.id,\s*affected,/);
  assert.match(submit, /applyWorkspaceRenameToTabs\(tabs, move\.from, move\.to\)/);
  assert.match(submit, /(?:host|deps)\.reloadTab\(tab, file\.source\);/);
});

test("biblioteca de recursos: botão no Explorador, diálogo e comandos do Tauri", () => {
  assert.match(html, /id="workspace-library" title="Biblioteca de recursos/);
  const dialog = html.match(/<dialog id="library-dialog"[\s\S]*?<\/dialog>/)?.[0] ?? "";
  assert.match(dialog, /id="library-sprites"/);
  assert.match(dialog, /id="library-sounds"/);
  assert.match(dialog, /recursos\/sprites\//);
  assert.match(api, /invoke<LibraryItem\[\]>\("library_items"\)/);
  assert.match(api, /invoke<string\[\]>\("library_add", \{ workspaceId, paths \}\)/);
  assert.match(tauri, /biblioteca::library_items,/);
  assert.match(tauri, /biblioteca::library_add,/);
  const source = ideSource();
  assert.match(source, /\$\("workspace-library"\)\.onclick = \(\) => void openLibraryDialog\(\);/);
  assert.match(source, /await api\.addLibraryItems\(workspace\.id, paths\);/);
});

test("o Explorador tem o alternador Programa | Pastas, lembrado neste computador", () => {
  assert.match(
    html,
    /id="workspace-view" class="workspace-view" role="group" aria-label="Visão do Explorador"/,
  );
  assert.match(html, /id="workspace-view-programa"[^>]*aria-pressed="true"/);
  assert.match(html, /id="workspace-view-pastas"[^>]*aria-pressed="false"/);
  const source = ideSource();
  assert.match(source, /localStorage\.setItem\(EXPLORER_VIEW_KEY, view\)/);
  assert.match(source, /explorerView === "pastas"\s*\? explorerFolderTree/);
});

test("num programa, a Biblioteca cadastra os itens na biblioteca de recursos", () => {
  assert.match(
    html,
    /<dialog id="library-dialog"[\s\S]*id="library-target-label" hidden[\s\S]*id="library-target"/,
  );
  assert.match(
    api,
    /invoke<LibraryProgramaAdded>\(\s*"library_add_to_programa",\s*\{\s*workspaceId,\s*libraryKey,\s*paths,\s*usedBy,?\s*\},?\s*\)/,
  );
  assert.match(tauri, /workspace::programa::library_add_to_programa,/);
  const source = ideSource();
  assert.match(source, /project\.kind === "library" && project\.purpose === "resources"/);
  assert.match(source, /api\.addLibraryItemsToPrograma\(\s*workspace\.id,\s*library,\s*paths/);
  assert.match(source, /Prontos para usar: \$\{constants\}/);
});
