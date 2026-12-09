// Comandos e eventos IPC do designer visual e execução de telas.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { ScreenSnapshot } from "../../../shared/designer/live-tree.ts";
import type {
  DataField,
  DesignAccessibilityFinding,
  DesignEdit,
  DesignNode,
  DesignSchema,
  ScreenEventReference,
} from "./types.ts";

export const designTree = (source: string) => invoke<DesignNode | null>("design_tree", { source });
export const designAccessibilityAudit = (source: string) =>
  invoke<DesignAccessibilityFinding[]>("design_accessibility_audit", { source });

/** Novo texto do `.design`; rejeita com a mensagem quando a edição não vale. */
export const editDesign = (source: string, edits: DesignEdit[]) => invoke<string>("edit_design", { source, edits });
export const editScene = (source: string, edits: DesignEdit[]) => invoke<string>("edit_scene", { source, edits });
export const designSchema = () => invoke<DesignSchema>("design_schema");
export const screenDataFields = (designSource: string, codeSource: string) =>
  invoke<DataField[]>("screen_data_fields", { designSource, codeSource });

export const screenEventReferences = (designSource: string, handler: string) =>
  invoke<ScreenEventReference[]>("screen_event_references", { designSource, handler });
export const screenEventHandlerAt = (codeSource: string, designSource: string, offset: number) =>
  invoke<string>("screen_event_handler_at", { codeSource, designSource, offset });

/** Executa uma tela numa janela própria; devolve o rótulo da janela. */
/** Num workspace, `workspaceId` e `designPath` deixam valer as permissões do `.projeto`. */
export const startScreenRun = (
  designSource: string,
  codeSource: string,
  workspaceId: string | null = null,
  designPath: string | null = null,
) => invoke<string>("screen_run_start", { designSource, codeSource, workspaceId, designPath });

/** Saída de `escreva` e erros das telas em execução, para o console. */
export const listenScreenOutput = (handler: (output: { label: string; text: string; error: boolean }) => void) =>
  listen<{ label: string; text: string; error: boolean }>("screen-run:output", (event) => handler(event.payload));

/**
 * Resposta da tela ao vivo no canvas (#558), no formato do playground:
 * `{ ok, session, tree, step }` ao abrir, `{ ok, step }` num evento e
 * `{ ok: false, error }` quando não deu.
 */
export type LiveScreenResult = {
  ok: boolean;
  error?: string;
  session?: number | null;
  tree?: DesignNode | null;
  step?: LiveScreenStep;
};

export type LiveScreenStep = {
  snapshot: ScreenSnapshot;
  handler: string | null;
  output: string;
  step: number;
  open?: { screen: string; callback: string | null };
  close?: boolean;
};

/** Inicia a tela no canvas, encerrando a execução anterior. */
export const startLiveScreen = (
  designSource: string,
  codeSource: string,
  workspaceId: string | null = null,
  designPath: string | null = null,
) => invoke<LiveScreenResult>("screen_live_start", { designSource, codeSource, workspaceId, designPath });

export const dispatchLiveScreen = (id: number, event: { control: string; event: string; value?: unknown }) =>
  invoke<LiveScreenResult>("screen_live_dispatch", { id, event });

export const openLiveScreen = (parent: number, designSource: string, codeSource: string) =>
  invoke<LiveScreenResult>("screen_live_open", { parent, designSource, codeSource });

export const closeLiveScreen = (id: number, accept: boolean) =>
  invoke<LiveScreenResult>("screen_live_close", { id, accept });

/** Encerra as telas do canvas. */
export const stopLiveScreens = () => invoke<void>("screen_live_stop");
