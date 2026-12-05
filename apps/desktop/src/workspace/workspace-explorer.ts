import type {
  ProgramaInfo,
  ProgramaInfoProject,
  ProgramaNamespace,
  WorkspaceEntry,
} from "../api/types.ts";
import {
  classifyFile,
  describeExtensions,
  fileExtension,
  isMarkupKind,
  stripFileExtension,
} from "../files/file-formats.ts";

export type { ProgramaInfo, ProgramaInfoProject, ProgramaNamespace, WorkspaceEntry };

/** O marcador de projeto inicial só é relevante para jogos. */
export function workspaceProjectBadge(
  project: Pick<ProgramaInfoProject, "kind" | "isInitial">,
): "partida" | "projeto" {
  return project.kind === "game" && project.isInitial ? "partida" : "projeto";
}

export function desktopProjectLibraryChoices(kind: "programa" | "console" | "janelas" | "jogo") {
  return {
    logicVisible: kind !== "janelas",
    logic: kind === "jogo" || kind === "console",
    resourcesVisible: kind !== "console",
    resources: kind === "jogo" || kind === "janelas",
    resourcesDetailVisible: kind === "jogo",
  };
}

export function programaNamespaces(
  programa: Pick<ProgramaInfo, "projects"> | null,
  projectKey?: string,
): ProgramaNamespace[] {
  if (!programa || !projectKey) return [];
  const projects = new Map(programa.projects.map((project) => [project.key, project]));
  const namespaces: ProgramaNamespace[] = [];
  const visited = new Set<string>();
  const pending = [projectKey];
  while (pending.length) {
    const key = pending.pop()!;
    if (visited.has(key)) continue;
    visited.add(key);
    const project = projects.get(key);
    if (!project) continue;
    if (project.namespace) namespaces.push(project.namespace);
    namespaces.push(...(project.sceneNamespaces ?? []));
    pending.push(...project.references);
  }
  return namespaces;
}

export function programaProjectForPath(programa: ProgramaInfo | null, path: string) {
  if (!programa || path === programa.manifestPath) return undefined;
  for (const matches of [
    (project: ProgramaInfoProject) => project.manifestPath === path,
    (project: ProgramaInfoProject) => project.startPath === path,
    (project: ProgramaInfoProject) => project.ownedPaths?.includes(path),
  ]) {
    const explicit = programa.projects.filter(matches);
    if (explicit.length) return explicit.length === 1 ? explicit[0] : undefined;
  }
  const nearest = programa.projects
    .filter((project) => !project.folder || path.startsWith(`${project.folder}/`))
    .sort((a, b) => b.folder.length - a.folder.length);
  return nearest[0]?.folder === nearest[1]?.folder ? undefined : nearest[0];
}

export function workspaceProjectForFolder(
  programa: Pick<ProgramaInfo, "projects"> | null,
  folder: string | null,
) {
  if (!programa || folder === null) return undefined;
  const candidates = programa.projects
    .filter(
      (project) =>
        folder === project.folder ||
        Boolean(project.folder && folder.startsWith(`${project.folder}/`)),
    )
    .sort((a, b) => b.folder.length - a.folder.length);
  if (candidates[0]?.folder === candidates[1]?.folder) return undefined;
  return candidates[0];
}

export function workspaceCreateFileOptions(kind: ProgramaInfoProject["kind"] | undefined) {
  const options = [{ value: "source", label: "Ferro (.fer)" }];
  if (kind === "game") options.push({ value: "scene", label: "Cena 2D (.cena)" });
  return options;
}

export function workspaceCloseScope(programa: boolean, projectKey?: string, project = false) {
  if (projectKey !== undefined || (!programa && project)) return "Fechar projeto";
  return programa ? "Fechar programa" : "Fechar pasta";
}

export function workspaceTabsToClose<T extends { workspaceId?: string; projectKey?: string }>(
  tabs: readonly T[],
  workspaceId: string,
  projectKey?: string,
): T[] {
  return tabs.filter(
    (tab) =>
      tab.workspaceId === workspaceId &&
      (projectKey === undefined || tab.projectKey === projectKey),
  );
}

/** Fechar um projeto não pode ampliar seu escopo depois de salvar o manifesto. */
export async function closeWorkspaceTabs<
  T extends { id: number; workspaceId?: string; projectKey?: string },
>(deps: {
  tabs: () => T[];
  workspaceId: string;
  projectKey?: string;
  isDirty: (tab: T) => boolean;
  save: (tab: T) => Promise<boolean>;
  commit: () => Promise<void>;
}): Promise<{ closing: T[]; remaining: T[] } | null> {
  const captured = workspaceTabsToClose(deps.tabs(), deps.workspaceId, deps.projectKey);
  const ids = new Set(captured.map(({ id }) => id));
  const inScope = (tab: T) =>
    ids.has(tab.id) || (deps.projectKey === undefined && tab.workspaceId === deps.workspaceId);
  for (const tab of captured) {
    if (!(await deps.save(tab))) return null;
  }
  if (deps.tabs().some((tab) => inScope(tab) && deps.isDirty(tab))) return null;
  await deps.commit();
  const tabs = deps.tabs();
  const closing = tabs.filter((tab) => inScope(tab) && !deps.isDirty(tab));
  const closed = new Set(closing.map(({ id }) => id));
  return { closing, remaining: tabs.filter((tab) => !closed.has(tab.id)) };
}

export type WorkspaceFileEntry = Extract<WorkspaceEntry, { kind: "file" }>;

export function collectWorkspaceFiles(entries: readonly WorkspaceEntry[]): WorkspaceFileEntry[] {
  const files: WorkspaceFileEntry[] = [];
  for (const entry of entries) {
    if (entry.kind === "file") files.push(entry);
    else files.push(...collectWorkspaceFiles(entry.entries));
  }
  return files;
}

/**
 * Nó de tela do Explorador (ADR 0018, Emendas 2 e 6): a pasta `Nome.tela` com
 * `Nome.design` e `Nome.fer` dentro, ou uma tela solta, com os dois arquivos
 * lado a lado. O caminho do nó é o da pasta (ou do `.design`, na tela solta)
 * com o sufixo {@link SCREEN_PATH_SUFFIX}.
 */
export type ScreenEntry = {
  kind: "screen";
  name: string;
  path: string;
  design: WorkspaceFileEntry;
  code: WorkspaceFileEntry | null;
  duplicateCode: boolean;
  /** A pasta `Nome.tela`; `null` numa tela solta. */
  folder: string | null;
  entries: WorkspaceFileEntry[];
};

/** Extensão da pasta de uma tela (Emenda 6). */
export const SCREEN_FOLDER_EXTENSION = ".tela";

/** Nome da tela de uma pasta `Nome.tela`; `null` para outras pastas. */
export function screenOfFolder(name: string): string | null {
  if (!name.toLowerCase().endsWith(SCREEN_FOLDER_EXTENSION)) return null;
  const screen = name.slice(0, -SCREEN_FOLDER_EXTENSION.length);
  return screen ? screen : null;
}

/** Pasta `Nome.tela` com o `Nome.design` dentro vira um nó de tela. */
function screenFolder(folder: Extract<WorkspaceEntry, { kind: "folder" }>): ScreenEntry | null {
  const name = screenOfFolder(folder.name);
  if (!name) return null;
  const files = folder.entries.filter(
    (entry): entry is WorkspaceFileEntry => entry.kind === "file",
  );
  const isPart = (entry: WorkspaceFileEntry, kind: string) =>
    classifyFile(entry.name)?.kind === kind && stripFileExtension(entry.name) === name;
  const design = files.find((entry) => isPart(entry, "design"));
  if (!design) return null;
  const codes = files.filter((entry) => isPart(entry, "source"));
  const others = folder.entries.filter(
    (entry) => entry !== design && !codes.includes(entry as WorkspaceFileEntry),
  );
  return {
    kind: "screen",
    name,
    path: `${folder.path}${SCREEN_PATH_SUFFIX}`,
    design,
    code: codes[0] ?? null,
    duplicateCode: codes.length > 1,
    folder: folder.path,
    entries: [design, ...codes, ...collectWorkspaceFiles(others)],
  };
}

/**
 * Entrada exibida no Explorador: a listagem do backend com os nós de tela.
 * Uma pasta com `.projeto` é um projeto, como no Visual Studio: o nó mostra o
 * projeto com tudo dentro, e o manifesto fica em `project` (abre pelas
 * propriedades do projeto), fora da lista de arquivos.
 */
export type ExplorerEntry =
  | {
      kind: "folder";
      name: string;
      path: string;
      entries: ExplorerEntry[];
      project?: WorkspaceFileEntry;
    }
  | {
      kind: "programa";
      name: string;
      path: string;
      entries: ExplorerEntry[];
      manifest: WorkspaceFileEntry;
    }
  | {
      kind: "project";
      name: string;
      path: string;
      entries: ExplorerEntry[];
      project: WorkspaceFileEntry;
      info: ProgramaInfoProject;
    }
  | { kind: "references"; name: string; path: string; entries: ExplorerEntry[]; projectKey: string }
  | { kind: "reference"; name: string; path: string; projectKey: string }
  | WorkspaceFileEntry
  | ScreenEntry;

/** Caminho do nó do projeto quando a pasta aberta é o próprio projeto. */
export const PROJECT_ROOT_PATH = "#projeto";
export const PROGRAMA_ROOT_PATH = "#programa";
export const programaProjectPath = (key: string) => `${PROGRAMA_ROOT_PATH}/${key}`;

export function isExplorerBranch(
  entry: ExplorerEntry,
): entry is Extract<ExplorerEntry, { entries: unknown }> {
  return "entries" in entry;
}

function isManifest(entry: WorkspaceEntry): entry is WorkspaceFileEntry {
  return entry.kind === "file" && classifyFile(entry.name)?.kind === "manifest";
}

/** O `.projeto` de uma pasta (o primeiro em ordem alfabética), se houver. */
function manifestOf(entries: readonly WorkspaceEntry[]): WorkspaceFileEntry | undefined {
  return entries.filter(isManifest).sort((a, b) => a.name.localeCompare(b.name))[0];
}

/**
 * A árvore do Explorador: telas agrupadas e pastas de projeto como nós de
 * projeto. Quando a pasta aberta é um projeto, tudo fica dentro de um nó com
 * o nome dela ({@link PROJECT_ROOT_PATH}).
 */
export function explorerTree(
  name: string,
  entries: readonly WorkspaceEntry[],
  programa?: ProgramaInfo | null,
): ExplorerEntry[] {
  if (programa) {
    const file = (path: string): WorkspaceFileEntry => ({
      kind: "file",
      path,
      name: path.split("/").pop()!,
    });
    const folders = new Map<string, readonly WorkspaceEntry[]>([["", entries]]);
    const index = (children: readonly WorkspaceEntry[]) => {
      for (const child of children) {
        if (child.kind !== "folder") continue;
        folders.set(child.path, child.entries);
        index(child.entries);
      }
    };
    index(entries);
    const manifests = new Set([
      programa.manifestPath,
      ...programa.projects.map((project) => project.manifestPath),
    ]);
    const owners = new Map(
      collectWorkspaceFiles(entries).map(({ path }) => [
        path,
        programaProjectForPath(programa, path)?.key,
      ]),
    );
    const filesFor = (children: readonly WorkspaceEntry[], key?: string): WorkspaceEntry[] =>
      children.flatMap((child): WorkspaceEntry[] => {
        if (child.kind === "file")
          return !manifests.has(child.path) && owners.get(child.path) === key ? [child] : [];
        const entries = filesFor(child.entries, key);
        return entries.length ? [{ ...child, entries }] : [];
      });
    return [
      {
        kind: "programa",
        name: programa.name,
        path: PROGRAMA_ROOT_PATH,
        manifest: file(programa.manifestPath),
        entries: [
          ...programa.projects
            .filter((project) => !project.closed)
            .map((info): ExplorerEntry => {
              const path = programaProjectPath(info.key);
              const references = `${path}/referencias`;
              return {
                kind: "project",
                name: info.key,
                path,
                info,
                project: file(info.manifestPath),
                entries: [
                  {
                    kind: "references",
                    name: "Referências",
                    path: references,
                    projectKey: info.key,
                    entries: info.references.map((key) => ({
                      kind: "reference",
                      name: key,
                      path: `${references}/${key}`,
                      projectKey: info.key,
                    })),
                  },
                  ...groupScreens(filesFor(folders.get(info.folder) ?? [], info.key)),
                ],
              };
            }),
          ...groupScreens(filesFor(entries)),
        ],
      },
    ];
  }
  const grouped = groupScreens(entries);
  const manifest = manifestOf(entries);
  if (!manifest) return grouped;
  return [
    {
      kind: "folder",
      name,
      path: PROJECT_ROOT_PATH,
      project: manifest,
      entries: grouped.filter((entry) => entry !== manifest),
    },
  ];
}

export const SCREEN_PATH_SUFFIX = "#tela";

/** Agrupa `.design` com code-behind e mantém `.cena` como arquivo visual independente. */
export function groupScreens(entries: readonly WorkspaceEntry[]): ExplorerEntry[] {
  const designs = new Set<string>();
  const codes = new Map<string, WorkspaceFileEntry[]>();
  for (const entry of entries) {
    if (entry.kind !== "file") continue;
    const kind = classifyFile(entry.name)?.kind;
    const stem = stripFileExtension(entry.name);
    if (kind === "design") designs.add(stem);
    else if (kind === "source") {
      const list = codes.get(stem) ?? [];
      list.push(entry);
      codes.set(stem, list);
    }
  }
  const grouped: ExplorerEntry[] = [];
  for (const entry of entries) {
    if (entry.kind === "folder") {
      const manifest = manifestOf(entry.entries);
      const children = groupScreens(entry.entries);
      grouped.push(
        screenFolder(entry) ??
          (manifest
            ? {
                ...entry,
                project: manifest,
                entries: children.filter((child) => child !== manifest),
              }
            : { ...entry, entries: children }),
      );
      continue;
    }
    const kind = classifyFile(entry.name)?.kind;
    const stem = stripFileExtension(entry.name);
    if (kind === "source" && designs.has(stem)) continue;
    if (kind === "design") {
      const matchingCodes = [...(codes.get(stem) ?? [])].sort((a, b) => {
        const aLegacy = classifyFile(a.name)?.legacy ? 1 : 0;
        const bLegacy = classifyFile(b.name)?.legacy ? 1 : 0;
        return aLegacy - bLegacy;
      });
      const code = matchingCodes[0] ?? null;
      grouped.push({
        kind: "screen",
        name: stem,
        path: `${entry.path}${SCREEN_PATH_SUFFIX}`,
        design: entry,
        code,
        duplicateCode: matchingCodes.length > 1,
        folder: null,
        entries: [entry, ...matchingCodes],
      });
      continue;
    }
    if (kind === "scene") {
      grouped.push({
        kind: "screen",
        name: stem,
        path: `${entry.path}${SCREEN_PATH_SUFFIX}`,
        design: entry,
        code: null,
        duplicateCode: false,
        folder: null,
        entries: [entry],
      });
      continue;
    }
    grouped.push(entry);
  }
  return grouped;
}

/** Nós de tela que contêm o arquivo de `path`, para expandi-los ao abrir o arquivo. */
export function screensContaining(entries: readonly ExplorerEntry[], path: string): string[] {
  const found: string[] = [];
  for (const entry of entries) {
    if (entry.kind === "screen" && entry.entries.some((file) => file.path === path))
      found.push(entry.path);
    else if (isExplorerBranch(entry)) found.push(...screensContaining(entry.entries, path));
  }
  return found;
}

export function flattenWorkspaceEntries(
  entries: ExplorerEntry[],
  expanded: ReadonlySet<string> = new Set(),
): { entry: ExplorerEntry; depth: number; position: number; setSize: number }[] {
  const rows: { entry: ExplorerEntry; depth: number; position: number; setSize: number }[] = [];
  const visit = (children: ExplorerEntry[], depth: number) => {
    children.forEach((entry, index) => {
      rows.push({ entry, depth, position: index + 1, setSize: children.length });
      if (isExplorerBranch(entry) && expanded.has(entry.path)) visit(entry.entries, depth + 1);
    });
  };
  visit(entries, 0);
  return rows;
}

export function workspaceFileKind(
  path: string,
): "ferro-rust" | "rust" | "exercise" | "markup" | null {
  const kind = classifyFile(path)?.kind ?? null;
  if (kind === "lesson") return "exercise";
  if (kind === "source") return "ferro-rust";
  if (kind === "rust") return "rust";
  if (isMarkupKind(kind)) return "markup";
  return null;
}

/** Marcador curto do tipo de arquivo no Explorador. */
export function workspaceFileMarker(path: string): string {
  const kind = classifyFile(path)?.kind;
  if (kind === "rust") return "R";
  if (kind === "lesson") return "EX";
  if (kind === "manifest" || kind === "programa") return "PJ";
  if (kind === "design") return "TL";
  if (kind === "scene") return "2D";
  return "Fe";
}

/** Validação local alinhada ao nome de pasta aceito pelo backend. */
export function validateDesktopProjectName(name: string): string | null {
  const trimmed = name.trim();
  if (!trimmed) return "Informe o nome do projeto.";
  if ([...trimmed].length > 64) return "O nome do projeto pode ter no máximo 64 caracteres.";
  if (/\p{Cc}/u.test(trimmed))
    return "O nome do projeto não pode ter quebras de linha nem tabulações.";
  if (/[\\/:*?"<>|]/.test(trimmed)) {
    return "O nome do projeto será o nome da pasta e não pode conter barras ou caracteres reservados.";
  }
  if (trimmed.startsWith(".") || trimmed.endsWith(".")) {
    return "O nome do projeto não pode começar nem terminar com ponto.";
  }
  const asciiName = trimmed
    .toLocaleLowerCase("pt-BR")
    .replace(/[áàâãä]/g, "a")
    .replace(/[éèêë]/g, "e")
    .replace(/[íìîï]/g, "i")
    .replace(/[óòôõö]/g, "o")
    .replace(/[úùûü]/g, "u")
    .replace(/ç/g, "c")
    .replace(/ñ/g, "n");
  if (!/[a-z0-9]/.test(asciiName)) {
    return "O nome do projeto precisa ter ao menos uma letra ou um número.";
  }
  return null;
}

export function workspaceSourceFileName(name: string, kind: "source" | "scene"): string {
  const trimmed = name.trim();
  if (!trimmed || trimmed === "." || trimmed === ".." || /[\\/]/.test(trimmed)) {
    throw new Error("Informe um nome de arquivo sem pastas.");
  }
  if (kind !== "source" && kind !== "scene") {
    throw new Error("Esse tipo de arquivo não pode ser criado por este fluxo.");
  }
  if (trimmed.endsWith(".")) {
    throw new Error("O nome do arquivo não pode terminar com ponto.");
  }

  if (trimmed.includes(".") && classifyFile(trimmed)?.kind !== kind) {
    throw new Error(`A extensão do nome deve ser ${describeExtensions([kind])}.`);
  }
  return trimmed.includes(".") ? trimmed : `${trimmed}.${fileExtension(kind)}`;
}

export function workspaceSubfolderPath(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed) return "";
  if (trimmed.includes("\\")) {
    throw new Error("Use '/' para separar subpastas.");
  }
  if (trimmed.startsWith("/") || /^[a-zA-Z]:/.test(trimmed)) {
    throw new Error("Informe uma subpasta relativa dentro do projeto.");
  }
  const withoutTrailing = trimmed.replace(/\/+$/, "");
  if (!withoutTrailing) {
    throw new Error("Informe uma subpasta relativa dentro do projeto.");
  }
  const segments = withoutTrailing.split("/");
  for (const segment of segments) {
    if (!segment || segment === "." || segment === "..") {
      throw new Error("Informe uma subpasta relativa válida dentro do projeto.");
    }
  }
  return segments.join("/");
}

export function workspaceParentFolders(relativePath: string): string[] {
  const segments = relativePath.split("/").filter(Boolean);
  const parents: string[] = [];
  for (let i = 1; i < segments.length; i++) {
    parents.push(segments.slice(0, i).join("/"));
  }
  return parents;
}

export function workspaceRenameFileName(name: string, currentPath: string): string {
  const currentName = currentPath.split(/[\\/]/).pop() ?? currentPath;
  if (name === currentName) return currentName;
  const trimmed = name.trim();
  if (!trimmed || trimmed === "." || trimmed === ".." || /[\\/]/.test(trimmed)) {
    throw new Error("Informe um nome de arquivo sem pastas.");
  }
  if (trimmed.endsWith(".")) {
    throw new Error("O nome do arquivo não pode terminar com ponto.");
  }

  // Só programas e exercícios são renomeados aqui; a marcação muda de nome
  // junto com a tela.
  const current = classifyFile(currentName);
  if (!current || isMarkupKind(current.kind)) {
    throw new Error("A extensão deste arquivo não pode ser alterada no Explorador.");
  }
  if (classifyFile(trimmed)?.kind === current.kind) return trimmed;
  if (trimmed.includes(".")) {
    throw new Error(`A extensão deve continuar sendo .${current.extension}.`);
  }
  return `${trimmed}.${current.extension}`;
}

/**
 * Arquivo que abre junto com o projeto (como a solução no Visual Studio
 * abre o que estava em edição): a primeira tela `.design`, senão o programa
 * `.fer` mais raso (`principal.fer` ou `inicio.fer` primeiro).
 */
export function projectStartFile(
  entries: readonly WorkspaceEntry[],
): WorkspaceFileEntry | undefined {
  const files = collectWorkspaceFiles(entries);
  const depth = (file: WorkspaceFileEntry) => file.path.split("/").length;
  const shallowest = (candidates: WorkspaceFileEntry[]) =>
    [...candidates].sort((a, b) => depth(a) - depth(b) || a.path.localeCompare(b.path))[0];
  const designs = files.filter((file) => file.path.toLowerCase().endsWith(".design"));
  if (designs.length) return shallowest(designs);
  const programs = files.filter((file) => file.path.toLowerCase().endsWith(".fer"));
  const main = programs.filter((file) => /^(principal|inicio)\.fer$/i.test(file.name));
  return shallowest(main.length ? main : programs);
}

/** As duas visões do Explorador, como no Solution Explorer: o programa (projetos, referências e telas) ou as pastas como estão no disco. */
export type ExplorerView = "programa" | "pastas";
export const EXPLORER_VIEW_KEY = "ferro.explorador.visao";

export function parseExplorerView(value: string | null | undefined): ExplorerView {
  return value === "pastas" ? "pastas" : "programa";
}

/** Visão de pastas: o disco como ele é, com os manifestos e sem agrupar as telas. */
export function explorerFolderTree(entries: readonly WorkspaceEntry[]): ExplorerEntry[] {
  return entries.map(
    (entry): ExplorerEntry =>
      entry.kind === "folder"
        ? {
            kind: "folder",
            name: entry.name,
            path: entry.path,
            entries: explorerFolderTree(entry.entries),
          }
        : entry,
  );
}

/** O ícone de um nó do Explorador (nome em `icons.ts`). */
export function explorerIconName(entry: ExplorerEntry, expanded = false): string {
  switch (entry.kind) {
    case "programa":
      return "tree-programa";
    case "project":
      if (entry.info.kind === "game") return "tree-jogo";
      if (entry.info.kind === "desktop") return "tree-app";
      if (entry.info.kind === "console") return "tree-console";
      if (entry.info.purpose === "resources") return "tree-recursos";
      if (entry.info.purpose === "game") return "tree-biblioteca-jogo";
      return "tree-logica";
    case "references":
      return "tree-referencias";
    case "reference":
      return "tree-referencia";
    case "screen":
      return "tree-tela";
    case "folder":
      if (entry.project) return "tree-app";
      return expanded ? "folder-open" : "folder";
    case "file":
      return fileIconName(entry.name);
  }
}

function fileIconName(name: string): string {
  const kind = classifyFile(name)?.kind;
  if (kind === "source") return "tree-fer";
  if (kind === "rust") return "tree-rust";
  if (kind === "design") return "tree-design";
  if (kind === "manifest" || kind === "programa") return "tree-manifesto";
  if (kind === "lesson") return "tree-licao";
  const extension = name.split(".").pop()?.toLowerCase() ?? "";
  if (["png", "jpg", "jpeg", "gif", "bmp", "webp", "svg", "ico"].includes(extension))
    return "tree-imagem";
  if (["wav", "mp3", "ogg", "flac"].includes(extension)) return "tree-som";
  if (["json", "toml", "yaml", "yml", "csv", "xml"].includes(extension)) return "tree-dados";
  if (["md", "txt"].includes(extension)) return "tree-texto";
  return "tree-arquivo";
}

/** A cor do ícone: uma por família, como no Visual Studio. */
export function explorerIconTone(entry: ExplorerEntry): string {
  const name = explorerIconName(entry);
  if (name === "tree-programa") return "programa";
  if (
    name === "tree-app" ||
    name === "tree-tela" ||
    name === "tree-design" ||
    name === "tree-console"
  )
    return "app";
  if (name === "tree-jogo" || name === "tree-biblioteca-jogo") return "jogo";
  if (name === "tree-logica" || name === "tree-recursos") return "biblioteca";
  if (name === "folder" || name === "folder-open") return "pasta";
  if (name === "tree-fer") return "ferro";
  if (name === "tree-rust") return "rust";
  if (name === "tree-imagem" || name === "tree-som") return "midia";
  return "neutro";
}
