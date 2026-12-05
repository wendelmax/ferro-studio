// Comandos e eventos IPC do designer visual e execução de telas.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { DataField, DesignEdit, DesignNode, DesignSchema } from "./types.ts";

export const designTree = (source: string) => invoke<DesignNode | null>("design_tree", { source });

/** Novo texto do `.design`; rejeita com a mensagem quando a edição não vale. */
export const editDesign = (source: string, edits: DesignEdit[]) =>
  invoke<string>("edit_design", { source, edits });
export const editScene = (source: string, edits: DesignEdit[]) =>
  invoke<string>("edit_scene", { source, edits });
export const designSchema = () => invoke<DesignSchema>("design_schema");
export const screenDataFields = (designSource: string, codeSource: string) =>
  invoke<DataField[]>("screen_data_fields", { designSource, codeSource });

/** Executa uma tela numa janela própria; devolve o rótulo da janela. */
/** Num workspace, `workspaceId` e `designPath` deixam valer as permissões do `.projeto`. */
export const startScreenRun = (
  designSource: string,
  codeSource: string,
  workspaceId: string | null = null,
  designPath: string | null = null,
) => invoke<string>("screen_run_start", { designSource, codeSource, workspaceId, designPath });

/** Saída de `escreva` e erros das telas em execução, para o console. */
export const listenScreenOutput = (
  handler: (output: { label: string; text: string; error: boolean }) => void,
) =>
  listen<{ label: string; text: string; error: boolean }>("screen-run:output", (event) =>
    handler(event.payload),
  );
