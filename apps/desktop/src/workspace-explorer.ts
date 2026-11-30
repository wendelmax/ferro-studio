import { classifyFile, describeExtensions, fileExtension, isMarkupKind, stripFileExtension } from "./file-formats.ts";

export type WorkspaceEntry =
  | { kind: "folder"; name: string; path: string; entries: WorkspaceEntry[] }
  | { kind: "file"; name: string; path: string };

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
  const files = folder.entries.filter((entry): entry is WorkspaceFileEntry => entry.kind === "file");
  const isPart = (entry: WorkspaceFileEntry, kind: string) =>
    classifyFile(entry.name)?.kind === kind && stripFileExtension(entry.name) === name;
  const design = files.find((entry) => isPart(entry, "design"));
  if (!design) return null;
  const codes = files.filter((entry) => isPart(entry, "source"));
  const others = folder.entries.filter((entry) => entry !== design && !codes.includes(entry as WorkspaceFileEntry));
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
  | { kind: "folder"; name: string; path: string; entries: ExplorerEntry[]; project?: WorkspaceFileEntry }
  | WorkspaceFileEntry
  | ScreenEntry;

/** Caminho do nó do projeto quando a pasta aberta é o próprio projeto. */
export const PROJECT_ROOT_PATH = "#projeto";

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
export function explorerTree(name: string, entries: readonly WorkspaceEntry[]): ExplorerEntry[] {
  const grouped = groupScreens(entries);
  const manifest = manifestOf(entries);
  if (!manifest) return grouped;
  return [{ kind: "folder", name, path: PROJECT_ROOT_PATH, project: manifest, entries: grouped.filter((entry) => entry !== manifest) }];
}

export const SCREEN_PATH_SUFFIX = "#tela";

/** Agrupa cada `Nome.design` com o code-behind `.fer`/`.fer` da mesma pasta num nó de tela. */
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
      grouped.push(screenFolder(entry) ?? (manifest
        ? { ...entry, project: manifest, entries: children.filter((child) => child !== manifest) }
        : { ...entry, entries: children }));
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
    grouped.push(entry);
  }
  return grouped;
}

/** Nós de tela que contêm o arquivo de `path`, para expandi-los ao abrir o arquivo. */
export function screensContaining(entries: readonly ExplorerEntry[], path: string): string[] {
  const found: string[] = [];
  for (const entry of entries) {
    if (entry.kind === "folder") found.push(...screensContaining(entry.entries, path));
    else if (entry.kind === "screen" && entry.entries.some((file) => file.path === path)) found.push(entry.path);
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
      if (entry.kind !== "file" && expanded.has(entry.path)) visit(entry.entries, depth + 1);
    });
  };
  visit(entries, 0);
  return rows;
}

export function workspaceFileKind(path: string): "ferro-rust" | "rust" | "exercise" | "markup" | null {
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
  return "Fe";
}

export function workspaceSourceFileName(name: string, kind: "source" | "rust"): string {
  const trimmed = name.trim();
  if (!trimmed || trimmed === "." || trimmed === ".." || /[\\/]/.test(trimmed)) {
    throw new Error("Informe um nome de arquivo sem pastas.");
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
export function projectStartFile(entries: readonly WorkspaceEntry[]): WorkspaceFileEntry | undefined {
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
