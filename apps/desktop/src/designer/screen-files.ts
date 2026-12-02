/**
 * Os dois arquivos de uma tela (ADR 0018, Emenda 2): o `.design` e o
 * code-behind. Cada um é analisado com o outro — o `.fer` enxerga os tipos da
 * tela e o `.design` confere se os eventos apontam para funções que existem.
 * O texto do irmão vem da aba aberta (com o que ainda não foi salvo) ou do
 * disco.
 */
import type { Inspection, RustExport } from "../api.ts";
import { fileKind } from "../file-formats.ts";
import type { Tab } from "../state/tab.ts";
import { codeBehindCandidates, designPathForCode } from "./designer-shell.ts";
import { screenOfFolder } from "../workspace-explorer.ts";

export interface ScreenFilesHost {
  tabs: () => Tab[];
  /** Texto atual de uma aba (o do editor, para a aba ativa). */
  tabSource: (tab: Tab) => string;
  hasFile: (workspaceId: string | undefined, path: string) => boolean;
  /** Arquivos diretamente dentro de uma pasta ("" é a raiz). */
  filesIn: (workspaceId: string | undefined, folder: string) => string[];
  readFile: (workspaceId: string, path: string) => Promise<string>;
}

/**
 * Prévia Rust (modo Ponte): o código de uma tela é traduzido com os tipos da
 * janela, que vêm do `.design`; sem isso a tradução não conhece a janela.
 */
export async function exportSource(
  host: ScreenFilesHost,
  exporters: { exportFerroRust: (source: string) => Promise<RustExport>; exportCodeBehind: (source: string, designSource: string) => Promise<RustExport> },
  source: string,
  tab: Tab | undefined,
): Promise<RustExport> {
  const design = screenDesignFor(host, tab);
  if (tab?.workspaceId && design) {
    const designSource = await screenFileSource(host, tab.workspaceId, design);
    if (designSource !== null) return exporters.exportCodeBehind(source, designSource);
  }
  return exporters.exportFerroRust(source);
}

export interface ScreenInspectors {
  inspectFerroRust: (source: string) => Promise<Inspection>;
  inspectCodeBehind: (source: string, designSource: string, manifestSource: string | null) => Promise<Inspection>;
  inspectMarkup: (source: string, path: string, checkCode?: boolean, codeSource?: string | null) => Promise<Inspection>;
}

/** Texto de um arquivo da tela: a aba aberta ganha do disco; `null` se ele não existe. */
export async function screenFileSource(host: ScreenFilesHost, workspaceId: string, path: string): Promise<string | null> {
  const open = host.tabs().find((tab) => tab.workspaceId === workspaceId && tab.workspacePath === path);
  if (open) return host.tabSource(open);
  if (!host.hasFile(workspaceId, path)) return null;
  return host.readFile(workspaceId, path).catch(() => null);
}

/** Caminho do `.design` de um code-behind aberto, se a tela existir. */
export function screenDesignFor(host: ScreenFilesHost, tab: Tab | undefined): string | null {
  if (!tab?.workspaceId || !tab.workspacePath) return null;
  const design = designPathForCode(tab.workspacePath);
  return design && host.hasFile(tab.workspaceId, design) ? design : null;
}

/** Code-behind existente de um `.design` (`.fer`, ou `.fer` antigo). */
export function screenCodeFor(host: ScreenFilesHost, tab: Tab): string | null {
  if (!tab.workspaceId || !tab.workspacePath) return null;
  return codeBehindCandidates(tab.workspacePath).find((path) => host.hasFile(tab.workspaceId, path)) ?? null;
}

/** Se a aba é um dos arquivos de uma tela (o `.design` ou o code-behind dele). */
export function isScreenFile(host: ScreenFilesHost, tab: Tab | undefined): boolean {
  if (!tab?.workspaceId || !tab.workspacePath) return false;
  return fileKind(tab.workspacePath) === "design" || fileKind(tab.workspacePath) === "scene" || screenDesignFor(host, tab) !== null;
}

/**
 * Pasta do projeto de um arquivo de tela: a pasta dele, ou a de cima quando
 * ele está na pasta da própria tela (`Nome.tela/Nome.design`, Emenda 6).
 */
export function projectFolderOf(path: string): string {
  const parts = path.split("/");
  const file = parts.pop() ?? "";
  const folder = parts[parts.length - 1];
  const screen = folder === undefined ? null : screenOfFolder(folder);
  if (screen !== null && file.slice(0, file.lastIndexOf(".")) === screen) parts.pop();
  return parts.join("/");
}

/** Texto do `.projeto` do projeto de um arquivo, se houver (o primeiro em ordem alfabética). */
export async function projectManifestFor(host: ScreenFilesHost, workspaceId: string, path: string): Promise<string | null> {
  const folder = projectFolderOf(path);
  const manifest = host.filesIn(workspaceId, folder).filter((file) => file.toLowerCase().endsWith(".projeto")).sort()[0];
  return manifest ? screenFileSource(host, workspaceId, manifest) : null;
}

/**
 * Inspeção de código-fonte: o code-behind de uma tela usa os tipos do
 * `.design` e, num projeto, confere as permissões do `.projeto`.
 */
export async function inspectSource(host: ScreenFilesHost, inspectors: ScreenInspectors, source: string, tab: Tab | undefined): Promise<Inspection> {
  const design = screenDesignFor(host, tab);
  if (tab?.workspaceId && design) {
    const designSource = await screenFileSource(host, tab.workspaceId, design);
    if (designSource !== null) {
      const manifest = await projectManifestFor(host, tab.workspaceId, design);
      return inspectors.inspectCodeBehind(source, designSource, manifest);
    }
  }
  return inspectors.inspectFerroRust(source);
}

/** Inspeção de marcação: um `.design` de workspace confere os eventos com o code-behind. */
export async function inspectMarkupFile(host: ScreenFilesHost, inspectors: ScreenInspectors, source: string, tab: Tab | undefined): Promise<Inspection> {
  const path = tab?.workspacePath ?? tab?.path ?? "tela.design";
  if (!tab?.workspaceId || !tab.workspacePath || fileKind(tab.workspacePath) !== "design") {
    return inspectors.inspectMarkup(source, path);
  }
  const code = screenCodeFor(host, tab);
  const codeSource = code ? await screenFileSource(host, tab.workspaceId, code) : null;
  return inspectors.inspectMarkup(source, path, true, codeSource);
}

type FormatChange = { from: number; to: number; insert: string };

/** Formatação de código-fonte: o code-behind de uma tela usa os tipos do `.design`. */
export async function formatSource(
  host: ScreenFilesHost,
  formatters: {
    formatFerroRust: (source: string) => Promise<FormatChange[] | null>;
    formatCodeBehind: (source: string, designSource: string) => Promise<FormatChange[] | null>;
  },
  source: string,
  tab: Tab | undefined,
): Promise<FormatChange[] | null> {
  const design = screenDesignFor(host, tab);
  if (tab?.workspaceId && design) {
    const designSource = await screenFileSource(host, tab.workspaceId, design);
    if (designSource !== null) return formatters.formatCodeBehind(source, designSource);
  }
  return formatters.formatFerroRust(source);
}
