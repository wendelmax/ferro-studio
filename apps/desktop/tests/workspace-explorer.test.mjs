import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  collectWorkspaceFiles,
  desktopProjectLibraryChoices,
  explorerTree,
  flattenWorkspaceEntries,
  programaNamespaces,
  workspaceCreateFileOptions,
  workspaceFileKind,
  workspaceParentFolders,
  workspaceProjectBadge,
  workspaceProjectForFolder,
  workspaceRenameFileName,
  workspaceSourceFileName,
  workspaceSubfolderPath,
} from "../src/workspace/workspace-explorer.ts";

test("cenas referenciadas expõem namespaces para o completador do projeto", () => {
  const programa = {
    projects: [
      {
        key: "Jogo",
        references: [],
        sceneNamespaces: [{ name: "Fase1", functions: [], constants: ["jogador", "moedas"] }],
      },
    ],
  };

  assert.deepEqual(programaNamespaces(programa, "Jogo"), [
    { name: "Fase1", functions: [], constants: ["jogador", "moedas"] },
  ]);
});

test("programa lista chaves, referências e telas agrupadas sem repetir os projetos", () => {
  const file = (path) => ({ kind: "file", name: path.split("/").at(-1), path });
  const folder = (path, entries) => ({ kind: "folder", name: path.split("/").at(-1), path, entries });
  const entries = [
    file("demo.programa"),
    folder("App", [file("App/app.projeto"), file("App/Principal.design"), file("App/Principal.fer")]),
    folder("Lib", [file("Lib/lib.projeto")]),
  ];
  const programa = {
    name: "Demo",
    manifestPath: "demo.programa",
    initial: "Tela",
    projects: [
      {
        key: "Tela",
        displayName: "A Interface",
        manifestPath: "App/app.projeto",
        folder: "App",
        references: ["Logica"],
      },
      {
        key: "Logica",
        displayName: "Regras",
        manifestPath: "Lib/lib.projeto",
        folder: "Lib",
        references: [],
        closed: true,
      },
    ],
  };
  const [root] = explorerTree("Pasta", entries, programa);
  assert.equal(root.kind, "programa");
  assert.equal(root.name, "Demo");
  assert.deepEqual(
    root.entries.map(({ kind, name }) => [kind, name]),
    [["project", "Tela"]],
  );
  assert.deepEqual(
    root.entries[0].entries.map(({ kind, name }) => [kind, name]),
    [
      ["references", "Referências"],
      ["screen", "Principal"],
    ],
  );
  assert.equal(root.entries[0].entries[0].entries[0].name, "Logica");
});

test("somente jogos usam o selo Partida no Explorador", () => {
  assert.equal(workspaceProjectBadge({ kind: "game", isInitial: true }), "partida");
  assert.equal(workspaceProjectBadge({ kind: "desktop", isInitial: true }), "projeto");
  assert.equal(workspaceProjectBadge({ kind: "game", isInitial: false }), "projeto");
});

test("projetos de janela oferecem Recursos, sem a biblioteca de Regras ou o termo Sprites", () => {
  assert.deepEqual(desktopProjectLibraryChoices("janelas"), {
    logicVisible: false,
    logic: false,
    resourcesVisible: true,
    resources: true,
    resourcesDetailVisible: false,
  });
  assert.deepEqual(desktopProjectLibraryChoices("jogo"), {
    logicVisible: true,
    logic: true,
    resourcesVisible: true,
    resources: true,
    resourcesDetailVisible: true,
  });
  assert.deepEqual(desktopProjectLibraryChoices("console"), {
    logicVisible: true,
    logic: true,
    resourcesVisible: false,
    resources: false,
    resourcesDetailVisible: false,
  });
});

test("o diálogo Novo arquivo oferece Cena somente no projeto de jogo selecionado", () => {
  const programa = {
    projects: [
      { key: "Janela", kind: "desktop", folder: "Janela" },
      { key: "Jogo", kind: "game", folder: "Jogos/Principal" },
      { key: "Recursos", kind: "library", folder: "Recursos" },
    ],
  };
  assert.equal(workspaceProjectForFolder(programa, "Jogos/Principal/Fases"), programa.projects[1]);
  assert.deepEqual(workspaceCreateFileOptions("game"), [
    { value: "source", label: "Ferro (.fer)" },
    { value: "scene", label: "Cena 2D (.cena)" },
  ]);
  assert.deepEqual(workspaceCreateFileOptions("desktop"), [{ value: "source", label: "Ferro (.fer)" }]);
  assert.deepEqual(workspaceCreateFileOptions("library"), [{ value: "source", label: "Ferro (.fer)" }]);
  assert.deepEqual(workspaceCreateFileOptions(undefined), [{ value: "source", label: "Ferro (.fer)" }]);
});

import { apiSource, ideSource } from "./support/ide-source.mjs";
import { ideStyles } from "./support/ide-styles.mjs";

test("collapsed folders hide descendants and expanded folders preserve tree depth", () => {
  const entries = [
    {
      kind: "folder",
      name: "Aulas",
      path: "Aulas",
      entries: [{ kind: "file", name: "inicio.por", path: "Aulas/inicio.por" }],
    },
    { kind: "file", name: "programa.fer", path: "programa.fer" },
  ];

  assert.deepEqual(flattenWorkspaceEntries(entries), [
    { entry: entries[0], depth: 0, position: 1, setSize: 2 },
    { entry: entries[1], depth: 0, position: 2, setSize: 2 },
  ]);
  assert.deepEqual(flattenWorkspaceEntries(entries, new Set(["Aulas"])), [
    { entry: entries[0], depth: 0, position: 1, setSize: 2 },
    { entry: entries[0].entries[0], depth: 1, position: 1, setSize: 1 },
    { entry: entries[1], depth: 0, position: 2, setSize: 2 },
  ]);
});

test("collects all workspace files recursively in tree order", () => {
  const entries = [
    {
      kind: "folder",
      name: "Aulas",
      path: "Aulas",
      entries: [
        { kind: "file", name: "inicio.por", path: "Aulas/inicio.por" },
        {
          kind: "folder",
          name: "Avançado",
          path: "Aulas/Avançado",
          entries: [{ kind: "file", name: "ownership.rs", path: "Aulas/Avançado/ownership.rs" }],
        },
      ],
    },
    { kind: "file", name: "atividade.pex", path: "atividade.pex" },
  ];
  assert.deepEqual(collectWorkspaceFiles(entries), [
    entries[0].entries[0],
    entries[0].entries[1].entries[0],
    entries[1],
  ]);
  assert.deepEqual(collectWorkspaceFiles([]), []);
});

test("classifies Ferro, Rust, and Ferro lesson files case-insensitively and ignora extensões não suportadas", () => {
  assert.equal(workspaceFileKind("aula.POR"), null);
  assert.equal(workspaceFileKind("ponte.zzz"), null);
  assert.equal(workspaceFileKind("ponte.FER"), "ferro-rust");
  assert.equal(workspaceFileKind("main.RS"), "rust");
  assert.equal(workspaceFileKind("listas.LICAO"), "exercise");
  assert.equal(workspaceFileKind("listas.fer.JSON"), null);
  assert.equal(workspaceFileKind("listas.PEX"), null);
  assert.equal(workspaceFileKind("leia-me.md"), null);
});

test("workspace source creation rejects Rust while recognizing existing Rust files", () => {
  assert.equal(workspaceFileKind("main.rs"), "rust");
  assert.throws(() => workspaceSourceFileName("main", "rust"), /tipo de arquivo/i);
});

test("builds new Ferro and scene filenames from the selected type", () => {
  assert.equal(workspaceSourceFileName("ola", "source"), "ola.fer");
  assert.equal(workspaceSourceFileName("ponte.fer", "source"), "ponte.fer");
  assert.equal(workspaceSourceFileName("moderno.FER", "source"), "moderno.FER");
  assert.equal(workspaceSourceFileName("Fase1", "scene"), "Fase1.cena");
  assert.equal(workspaceSourceFileName("Fase2.CENA", "scene"), "Fase2.CENA");
});

test("the workspace create dialog offers 2D scene files", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createWorkspaceCreateDialog } = await import("../src/workspace/dialog-elements.ts");
  createWorkspaceCreateDialog(body);
  const sceneOption = byId
    .get("workspace-create-language")
    .querySelectorAll("option")
    .find((opt) => opt.value === "scene");
  assert.equal(sceneOption?.textContent, "Cena 2D (.cena)");
});

test("workspace create dialog derives file types from the selected project's kind", () => {
  const explorer = readFileSync(new URL("../src/workspace/explorer.ts", import.meta.url), "utf8");
  assert.match(explorer, /workspaceProjectForFolder\(programa, selectedWorkspaceFolder\)/);
  assert.match(explorer, /workspaceCreateFileOptions\(project\?\.kind\)/);
});

test("rejects empty names, path separators, and extensions that conflict with the language", () => {
  assert.throws(() => workspaceSourceFileName("", "source"), /nome/i);
  assert.throws(() => workspaceSourceFileName("../fora", "source"), /nome/i);
  assert.throws(() => workspaceSourceFileName("subpasta\\programa", "source"), /nome/i);
  assert.throws(() => workspaceSourceFileName("programa.por", "source"), /extensão/i);
});

test("renames a workspace file while preserving its original extension", () => {
  assert.equal(workspaceRenameFileName("novo", "antigo.fer"), "novo.fer");
  assert.equal(workspaceRenameFileName("ponte.fer", "classico.fer"), "ponte.fer");
  assert.equal(workspaceRenameFileName("crates.rs", "main.rs"), "crates.rs");
  assert.equal(workspaceRenameFileName("atividade", "exercicio.licao"), "atividade.licao");
  assert.equal(workspaceRenameFileName("atividade.licao", "exercicio.licao"), "atividade.licao");
  assert.equal(workspaceRenameFileName(" nome.fer ", " nome.fer "), " nome.fer ");
});

test("rejects unsafe rename names and extension changes", () => {
  assert.throws(() => workspaceRenameFileName("", "antigo.fer"), /nome/i);
  assert.throws(() => workspaceRenameFileName("../fora", "antigo.fer"), /nome/i);
  assert.throws(() => workspaceRenameFileName("novo.rs", "antigo.fer"), /extensão/i);
  assert.throws(() => workspaceRenameFileName("novo", "notas.txt"), /extensão/i);
  assert.throws(() => workspaceRenameFileName("novo", "antigo.por"), /extensão/i);
});

test("home action and explorer tree expose stable accessible controls", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  assert.match(html, /id="home-open-folder"/);
  assert.match(html, /id="workspace-explorer"/);
  assert.match(html, /id="workspace-tree"[^>]*role="tree"/);
  assert.match(html, /data-testid="project-tree"/);
});

test("home start page creates Ferro directly without offering new Rust files", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const main = ideSource();
  const css = ideStyles();

  assert.match(
    html,
    /<button id="home-new"[^>]*Ferro \(\.fer\)[^>]*>[\s\S]*?<strong>Novo Arquivo<\/strong>[\s\S]*?<\/button>/,
  );
  assert.doesNotMatch(html, /home-new-menu|home-new-rust|Novo Rust \(\.rs\)/);
  assert.doesNotMatch(html, /id="home-new-por"/);
  assert.match(main, /\$\("home-new"\)\.onclick = \(\) => newTab\(\);/);
  assert.match(main, /function newTab\(\s*text = FERRO_TEMPLATE/);
  assert.doesNotMatch(main, /mountHomeNewFileMenu|newRustFile/);
  assert.doesNotMatch(main, /const newFerroButton = document\.createElement/);
  assert.doesNotMatch(main, /const newRustButton = document\.createElement/);
  assert.doesNotMatch(css, /\.home-new-menu|\.home-new-file-group/);
});

test("workspace create dialog exposes Ferro and scene choices, but no Rust choice", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createWorkspaceCreateDialog } = await import("../src/workspace/dialog-elements.ts");
  const dialog = createWorkspaceCreateDialog(body);
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  assert.match(html, /id="workspace-new-file"/);
  assert.equal(dialog.id, "workspace-create-dialog");
  assert.equal(dialog.getAttribute("aria-labelledby"), "workspace-create-title");
  assert.equal(byId.get("workspace-create-name").getAttribute("aria-describedby"), "workspace-create-error");
  const options = byId.get("workspace-create-language").querySelectorAll("option");
  assert.equal(options[0].value, "source");
  assert.equal(options[0].selected, true);
  assert.match(options[0].textContent, /\.fer\)$/);
  assert.equal(options[1].value, "scene");
  assert.match(options[1].textContent, /\.cena\)$/);
  assert.equal(
    options.some((opt) => opt.value === "rust" || opt.value === "por"),
    false,
  );
  assert.equal(byId.get("workspace-create-error").getAttribute("role"), "alert");
  assert.ok(byId.get("workspace-create-submit"));
  assert.ok(byId.get("workspace-create-cancel"));
});

test("startup has a typed Tauri route to restore the last workspace", () => {
  const api = apiSource();
  const main = ideSource();
  assert.match(api, /restoreWorkspace\s*=\s*\(\)\s*=>\s*invoke<WorkspaceListing\s*\|\s*null>\("workspace_restore"\)/);
  assert.match(main, /restoreWorkspaceOnStartup\(\)/);
  assert.match(main, /api\.restoreWorkspace\(\)/);
});

test("workspace rename has an accessible dialog and a typed Tauri route", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createWorkspaceRenameDialog } = await import("../src/workspace/dialog-elements.ts");
  const dialog = createWorkspaceRenameDialog(body);
  const api = apiSource();
  const main = ideSource();
  const css = ideStyles();
  assert.match(main, /workspace-rename-file/);
  assert.equal(dialog.id, "workspace-rename-dialog");
  assert.equal(dialog.getAttribute("aria-labelledby"), "workspace-rename-title");
  assert.equal(byId.get("workspace-rename-name").getAttribute("aria-describedby"), "workspace-rename-error");
  assert.equal(byId.get("workspace-rename-error").getAttribute("role"), "status");
  assert.ok(byId.get("workspace-rename-submit"));
  assert.ok(byId.get("workspace-rename-cancel"));
  assert.match(api, /renameWorkspaceFile/);
  assert.match(api, /"workspace_rename_file"/);
  assert.match(main, /prepareWorkspaceRename/);
  assert.match(css, /@media \(hover: none\), \(pointer: coarse\)[\s\S]*?\.workspace-file-actions\s*\{\s*opacity: 1;/);
});

test("workspace delete has an accessible destructive confirmation and typed Tauri route", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createWorkspaceDeleteDialog } = await import("../src/workspace/dialog-elements.ts");
  const dialog = createWorkspaceDeleteDialog(body);
  const api = apiSource();
  const main = ideSource();

  assert.match(main, /workspace-delete-file/);
  assert.equal(dialog.id, "workspace-delete-dialog");
  assert.equal(dialog.getAttribute("aria-labelledby"), "workspace-delete-title");
  assert.equal(dialog.getAttribute("aria-describedby"), "workspace-delete-description");
  assert.equal(byId.get("workspace-delete-warning").getAttribute("role"), "status");
  assert.equal(byId.get("workspace-delete-warning").getAttribute("aria-live"), "polite");
  assert.ok(byId.get("workspace-delete-save"));
  assert.ok(byId.get("workspace-delete-submit"));
  assert.ok(byId.get("workspace-delete-cancel"));
  assert.match(api, /deleteWorkspaceFile/);
  assert.match(api, /"workspace_delete_file"/);
  assert.match(main, /deleteWorkspaceFileFlow/);
});

test("Explorer handles right-click only on tree items with custom actions", () => {
  const explorer = readFileSync(new URL("../src/workspace/explorer.ts", import.meta.url), "utf8");
  const contextHandler = explorer.slice(explorer.indexOf('button.addEventListener("contextmenu"'));
  assert.notEqual(contextHandler, explorer);
  assert.match(contextHandler, /workspaceContextMenuEntries\(entry, contextActions\(entry, button\)\)/);
  assert.ok(contextHandler.indexOf("if (!entries.length) return;") < contextHandler.indexOf("event.preventDefault();"));
  assert.match(contextHandler, /host\.showMenu\(entries, event\.clientX, event\.clientY/);
});

test("project startup is configured from its context menu while execution stays global", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const explorer = readFileSync(new URL("../src/workspace/explorer.ts", import.meta.url), "utf8");
  assert.match(html, /id="btn-run"/);
  assert.doesNotMatch(html, /id="programa-initial"|id="programa-run"|id="programa-run-rust"/);
  assert.match(html, /id="programa-reopen"/);
  assert.match(
    explorer,
    /actions\.setInitial\s*=\s*\(\)\s*=>\s*void updatePrograma\(\(id\)\s*=>\s*api\.setProgramaInitial\(id, entry\.info\.key\)\)/,
  );
});

test("validates relative subfolder paths and computes parent folders for expansion", () => {
  assert.equal(workspaceSubfolderPath(""), "");
  assert.equal(workspaceSubfolderPath("   "), "");
  assert.equal(workspaceSubfolderPath("aulas/modulo1"), "aulas/modulo1");
  assert.equal(workspaceSubfolderPath("aulas/modulo1/"), "aulas/modulo1");
  assert.throws(() => workspaceSubfolderPath("../fora"), /subpasta/i);
  assert.throws(() => workspaceSubfolderPath("aulas/./sub"), /subpasta/i);
  assert.throws(() => workspaceSubfolderPath("aulas//sub"), /subpasta/i);
  assert.throws(() => workspaceSubfolderPath("/absoluto"), /relativa/i);
  assert.throws(() => workspaceSubfolderPath("C:/windows"), /relativa/i);
  assert.throws(() => workspaceSubfolderPath("aulas\\modulo1"), /\//);
  assert.deepEqual(workspaceParentFolders("ola.fer"), []);
  assert.deepEqual(workspaceParentFolders("aulas/modulo1/ola.fer"), ["aulas", "aulas/modulo1"]);
});

test("workspace refresh, subfolder creation, and Cargo scaffold export expose accessible controls and IPC", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createWorkspaceCreateDialog } = await import("../src/workspace/dialog-elements.ts");
  createWorkspaceCreateDialog(body);
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const api = apiSource();
  const libRust = readFileSync(new URL("../src-tauri/src/lib.rs", import.meta.url), "utf8");
  const main = ideSource();

  assert.match(html, /id="workspace-refresh"[^>]*aria-label="Atualizar projeto"/);
  assert.equal(byId.get("workspace-create-folder").getAttribute("aria-describedby"), "workspace-create-error");
  assert.match(html, /id="btn-export"[^>]*aria-label="Compilar"/);
  assert.match(html, /id="btn-export-menu"[^>]*aria-haspopup="menu"/);
  assert.doesNotMatch(html, /id="rust-export-cargo"|id="design-export"|id="design-run"/);
  assert.match(api, /refreshWorkspace[\s\S]*invoke<WorkspaceListing>\("workspace_refresh"/);
  assert.match(api, /exportCargoProject[\s\S]*invoke<CargoScaffoldExportResult \| null>\("export_cargo_project"/);
  assert.match(libRust, /workspace::workspace_refresh/);
  assert.match(libRust, /workspace::export_cargo_project/);
  assert.match(main, /api\.refreshWorkspace/);
  assert.doesNotMatch(main, /api\.exportCargoProject/);
  const explorer = readFileSync(new URL("../src/workspace/explorer.ts", import.meta.url), "utf8");
  assert.doesNotMatch(explorer, /Exportar programa como workspace Cargo/);
  assert.match(main, /workspaceSubfolderPath/);
});

test("classifies desktop project markup and gives each file a marker", async () => {
  const { workspaceFileMarker } = await import("../src/workspace/workspace-explorer.ts");
  assert.equal(workspaceFileKind("App/JanelaPrincipal.DESIGN"), "markup");
  assert.equal(workspaceFileKind("App/meu-app.projeto"), "markup");
  assert.equal(workspaceFileKind("App/meu-app.programa"), "markup");
  assert.equal(workspaceFileMarker("App/JanelaPrincipal.design"), "TL");
  assert.equal(workspaceFileMarker("App/meu-app.projeto"), "PJ");
  assert.equal(workspaceFileMarker("App/meu-app.programa"), "PJ");
  assert.equal(workspaceFileMarker("ponte.zzz"), "Fe");
  assert.equal(workspaceFileMarker("main.rs"), "R");
  assert.equal(workspaceFileMarker("lista.licao"), "EX");
});

test("groups each .design with .fer of the same name into a screen node", async () => {
  const { groupScreens, screensContaining, SCREEN_PATH_SUFFIX } = await import(
    "../src/workspace/workspace-explorer.ts"
  );
  const file = (path) => ({ kind: "file", name: path.split("/").pop(), path });
  const entries = [
    {
      kind: "folder",
      name: "App",
      path: "App",
      entries: [
        file("App/Cadastro.design"),
        file("App/JanelaPrincipal.DESIGN"),
        file("App/JanelaPrincipal.fer"),
        file("App/meu-app.projeto"),
        file("App/util.fer"),
      ],
    },
    file("solto.fer"),
  ];

  const grouped = groupScreens(entries);
  const app = grouped[0];
  assert.equal(app.kind, "folder");
  assert.deepEqual(
    app.entries.map((entry) => [entry.kind, entry.name]),
    [
      ["screen", "Cadastro"],
      ["screen", "JanelaPrincipal"],
      ["file", "util.fer"],
    ],
  );
  assert.equal(app.project.path, "App/meu-app.projeto", "a pasta com .projeto é um projeto");
  const [cadastro, principal] = app.entries;
  assert.equal(cadastro.code, null);
  assert.equal(cadastro.duplicateCode, false);
  assert.deepEqual(
    cadastro.entries.map((f) => f.path),
    ["App/Cadastro.design"],
  );
  assert.equal(principal.path, `App/JanelaPrincipal.DESIGN${SCREEN_PATH_SUFFIX}`);
  assert.equal(principal.duplicateCode, false);
  assert.deepEqual(
    principal.entries.map((f) => f.path),
    ["App/JanelaPrincipal.DESIGN", "App/JanelaPrincipal.fer"],
  );
  assert.deepEqual(grouped[1], file("solto.fer"));

  assert.deepEqual(screensContaining(grouped, "App/JanelaPrincipal.fer"), [principal.path]);
  assert.deepEqual(screensContaining(grouped, "App/util.fer"), []);

  const rows = flattenWorkspaceEntries(grouped, new Set(["App", principal.path]));
  assert.deepEqual(
    rows.map((row) => [row.entry.name, row.depth]),
    [
      ["App", 0],
      ["Cadastro", 1],
      ["JanelaPrincipal", 1],
      ["JanelaPrincipal.DESIGN", 2],
      ["JanelaPrincipal.fer", 2],
      ["util.fer", 1],
      ["solto.fer", 0],
    ],
  );
});

test("a pasta Nome.tela com o .design e o .fer vira um nó de tela (Emenda 6)", async () => {
  const { groupScreens, screensContaining, screenOfFolder, SCREEN_PATH_SUFFIX } = await import(
    "../src/workspace/workspace-explorer.ts"
  );
  const file = (path) => ({ kind: "file", name: path.split("/").pop(), path });
  const folder = (path, entries) => ({ kind: "folder", name: path.split("/").pop(), path, entries });
  const entries = [
    folder("App", [
      folder("App/TelaPrincipal.tela", [
        file("App/TelaPrincipal.tela/TelaPrincipal.design"),
        file("App/TelaPrincipal.tela/TelaPrincipal.fer"),
      ]),
      folder("App/Vazia.tela", [file("App/Vazia.tela/notas.txt")]),
      file("App/app.projeto"),
    ]),
  ];
  const [app] = groupScreens(entries);
  assert.deepEqual(
    app.entries.map((entry) => [entry.kind, entry.name]),
    [
      ["screen", "TelaPrincipal"],
      ["folder", "Vazia.tela"],
    ],
  );
  const [principal] = app.entries;
  assert.equal(principal.path, `App/TelaPrincipal.tela${SCREEN_PATH_SUFFIX}`);
  assert.equal(principal.folder, "App/TelaPrincipal.tela");
  assert.equal(principal.design.path, "App/TelaPrincipal.tela/TelaPrincipal.design");
  assert.equal(principal.code.path, "App/TelaPrincipal.tela/TelaPrincipal.fer");
  assert.deepEqual(screensContaining([app], "App/TelaPrincipal.tela/TelaPrincipal.fer"), [principal.path]);
  assert.equal(screenOfFolder("X.TELA"), "X");
  assert.equal(screenOfFolder(".tela"), null);
});

test("a pasta com .projeto vira um nó de projeto com tudo dentro, como no Visual Studio", async () => {
  const { explorerTree, PROJECT_ROOT_PATH } = await import("../src/workspace/workspace-explorer.ts");
  const file = (path) => ({ kind: "file", name: path.split("/").pop(), path });
  const folder = (path, entries) => ({ kind: "folder", name: path.split("/").pop(), path, entries });
  const tela = folder("JanelaPrincipal.tela", [
    file("JanelaPrincipal.tela/JanelaPrincipal.design"),
    file("JanelaPrincipal.tela/JanelaPrincipal.fer"),
  ]);
  const [root] = explorerTree("Meu App", [tela, file("meu-app.projeto"), folder("recursos", [])]);
  assert.equal(root.path, PROJECT_ROOT_PATH);
  assert.equal(root.name, "Meu App");
  assert.equal(root.project.path, "meu-app.projeto");
  assert.deepEqual(
    root.entries.map((entry) => [entry.kind, entry.name]),
    [
      ["screen", "JanelaPrincipal"],
      ["folder", "recursos"],
    ],
  );

  // Sem .projeto na raiz, a árvore fica como era; um projeto numa subpasta vira nó de projeto ali.
  const nested = explorerTree("Aulas", [
    folder("App", [file("App/app.projeto"), file("App/util.fer")]),
    file("solto.fer"),
  ]);
  assert.deepEqual(
    nested.map((entry) => entry.name),
    ["App", "solto.fer"],
  );
  assert.equal(nested[0].project.path, "App/app.projeto");
  assert.deepEqual(
    nested[0].entries.map((entry) => entry.name),
    ["util.fer"],
  );
});

test("abrir projeto abre a primeira tela, senão o programa principal", async () => {
  const { projectStartFile } = await import("../src/workspace/workspace-explorer.ts");
  const file = (path) => ({ kind: "file", name: path.split("/").pop(), path });
  const folder = (path, entries) => ({ kind: "folder", name: path.split("/").pop(), path, entries });
  assert.equal(
    projectStartFile([
      file("Diario.projeto"),
      file("util.fer"),
      folder("telas", [folder("telas/Principal.tela", [file("telas/Principal.tela/Principal.design")])]),
    ])?.path,
    "telas/Principal.tela/Principal.design",
  );
  assert.equal(
    projectStartFile([file("Calc.projeto"), file("auxiliar.fer"), file("principal.fer")])?.path,
    "principal.fer",
  );
  assert.equal(
    projectStartFile([file("Calc.projeto"), folder("src", [file("src/b.fer")]), file("a.fer")])?.path,
    "a.fer",
  );
  assert.equal(projectStartFile([file("Vazio.projeto")]), undefined);
});

test("o Explorador alterna entre a visão de programa e a de pastas", async () => {
  const { explorerFolderTree, parseExplorerView } = await import("../src/workspace/workspace-explorer.ts");
  assert.equal(parseExplorerView(null), "programa");
  assert.equal(parseExplorerView("pastas"), "pastas");
  assert.equal(parseExplorerView("qualquer"), "programa");
  // Pastas: o disco como está, com o manifesto e sem agrupar a tela.
  const entries = [
    { kind: "file", name: "app.projeto", path: "app.projeto" },
    {
      kind: "folder",
      name: "JanelaPrincipal.tela",
      path: "JanelaPrincipal.tela",
      entries: [
        { kind: "file", name: "JanelaPrincipal.design", path: "JanelaPrincipal.tela/JanelaPrincipal.design" },
        { kind: "file", name: "JanelaPrincipal.fer", path: "JanelaPrincipal.tela/JanelaPrincipal.fer" },
      ],
    },
  ];
  const tree = explorerFolderTree(entries);
  assert.equal(tree[0].kind, "file");
  assert.equal(tree[1].kind, "folder");
  assert.equal(tree[1].entries.length, 2);
  assert.equal(tree[1].project, undefined);
});

test("cada nó do Explorador tem ícone e cor da sua família", async () => {
  const { explorerIconName, explorerIconTone } = await import("../src/workspace/workspace-explorer.ts");
  const { ICON_NAMES } = await import("../src/icons.ts");
  const info = (kind, purpose = null) => ({
    key: "K",
    displayName: "K",
    kind,
    purpose,
    references: [],
    isInitial: false,
    closed: false,
    folder: "K",
    manifestPath: "K/k.projeto",
    startPath: null,
  });
  const project = (kind, purpose) => ({
    kind: "project",
    name: "K",
    path: "#programa/K",
    entries: [],
    project: { kind: "file", name: "k.projeto", path: "K/k.projeto" },
    info: info(kind, purpose),
  });
  const file = (name) => ({ kind: "file", name, path: name });
  const cases = [
    [
      { kind: "programa", name: "P", path: "#programa", entries: [], manifest: file("p.programa") },
      "tree-programa",
      "programa",
    ],
    [project("desktop"), "tree-app", "app"],
    [project("game"), "tree-jogo", "jogo"],
    [project("library", "logic"), "tree-logica", "biblioteca"],
    [project("library", "resources"), "tree-recursos", "biblioteca"],
    [project("library", "game"), "tree-biblioteca-jogo", "jogo"],
    [
      { kind: "references", name: "Referências", path: "r", entries: [], projectKey: "K" },
      "tree-referencias",
      "neutro",
    ],
    [{ kind: "folder", name: "src", path: "src", entries: [] }, "folder", "pasta"],
    [file("principal.fer"), "tree-fer", "ferro"],
    [file("main.rs"), "tree-rust", "rust"],
    [file("Tela.design"), "tree-design", "app"],
    [file("app.projeto"), "tree-manifesto", "neutro"],
    [file("nave.png"), "tree-imagem", "midia"],
    [file("bipe.wav"), "tree-som", "midia"],
    [file("dados.json"), "tree-dados", "neutro"],
    [file("LEIA-ME.md"), "tree-texto", "neutro"],
  ];
  for (const [entry, name, tone] of cases) {
    assert.equal(explorerIconName(entry), name, entry.name);
    assert.equal(explorerIconTone(entry), tone, entry.name);
    assert.ok(ICON_NAMES.includes(name), `${name} existe em icons.ts`);
  }
  assert.equal(explorerIconName({ kind: "folder", name: "src", path: "src", entries: [] }, true), "folder-open");
});
