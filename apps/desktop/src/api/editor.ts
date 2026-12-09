// Comandos IPC de inspeção, formatação e refatoração do editor.

import { invoke } from "@tauri-apps/api/core";
import type { Inspection, RefactorPreview, SymbolLocation } from "./types.ts";

export const formatFerroRust = (source: string) =>
  invoke<{ from: number; to: number; insert: string }[] | null>("format_ferro_rs", { source });

/** Calcula uma prévia tipada de refatoração para seleção/cursor Ferro. */
export const previewRefactorFerroRust = (source: string, from: number, to: number) =>
  invoke<RefactorPreview | null>("preview_refactor_ferro_rs", { source, from, to });

/** Formata o code-behind de uma tela com os tipos do `.design` dela. */
export const formatCodeBehind = (source: string, designSource: string) =>
  invoke<{ from: number; to: number; insert: string }[] | null>("format_code_behind", { source, designSource });

export const renameTargetFerroRust = (source: string, offset: number) =>
  invoke<{ name: string; occurrences: number }>("rename_target_ferro_rs", { source, offset });

export const renameSymbolFerroRust = (source: string, offset: number, name: string) =>
  invoke<{ from: number; to: number; insert: string }[]>("rename_symbol_ferro_rs", { source, offset, name });

export const resolveSymbolFerroRust = (source: string, offset: number) =>
  invoke<SymbolLocation>("resolve_symbol_ferro_rs", { source, offset });

export const inspectFerroRust = (source: string) => invoke<Inspection>("inspect_ferro_rs", { source });

/** Diagnósticos e estrutura de um `.design` ou `.projeto`; o tipo vem da extensão de `path`. */
/**
 * Com `checkCode`, um `.design` também confere as ligações de eventos com o
 * code-behind (`codeSource`; `null` quando a tela ainda não tem código).
 */
export const inspectMarkup = (source: string, path: string, checkCode = false, codeSource: string | null = null) =>
  invoke<Inspection>("inspect_markup", { source, path, checkCode, codeSource });

/** Code-behind de uma tela, analisado com os tipos do `.design` dela (ADR 0018). */
/** Com o `.projeto` da pasta, o uso de um serviço sem permissão vira aviso. */
export const inspectCodeBehind = (source: string, designSource: string, manifestSource: string | null = null) =>
  invoke<Inspection>("inspect_code_behind", { source, designSource, manifestSource });

/** Formata um `.design` ou `.projeto`; `null` quando há erro de sintaxe. */
export const formatMarkup = (source: string) =>
  invoke<{ from: number; to: number; insert: string }[] | null>("format_markup", { source });

export const inspectPrograma = (workspaceId: string, relativePath: string, source: string) =>
  invoke<Inspection | null>("workspace_inspect_programa", { workspaceId, relativePath, source });
