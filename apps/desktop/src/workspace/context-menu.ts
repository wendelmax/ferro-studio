import type { ContextMenuEntry } from "../shell/context-menu.ts";
import type { ExplorerEntry } from "./workspace-explorer.ts";

export type WorkspaceContextActions = {
  open?: () => unknown;
  properties?: () => unknown;
  createProject?: () => unknown;
  createFile?: () => unknown;
  createScreen?: () => unknown;
  rename?: () => unknown;
  delete?: () => unknown;
  close?: () => unknown;
  addReference?: () => unknown;
  removeReference?: () => unknown;
  toggle?: () => unknown;
  convert?: () => unknown;
  setInitial?: () => unknown;
};

/** Opções contextuais válidas para cada tipo de nó do Explorador. */
export function workspaceContextMenuEntries(
  entry: ExplorerEntry,
  actions: WorkspaceContextActions,
): ContextMenuEntry[] {
  const result: ContextMenuEntry[] = [];
  const add = (label: string, action?: () => unknown) => {
    if (action) result.push({ label, action });
  };
  const separator = () => {
    if (result.length && result[result.length - 1] !== "separator") result.push("separator");
  };

  switch (entry.kind) {
    case "file":
      add("Abrir", actions.open);
      separator();
      add("Renomear", actions.rename);
      add("Excluir", actions.delete);
      break;
    case "screen":
      add("Abrir tela", actions.open);
      separator();
      add("Renomear tela", actions.rename);
      if (!entry.folder) add("Pôr tela em uma pasta", actions.convert);
      break;
    case "folder":
      add("Novo arquivo", actions.createFile);
      add("Nova tela", actions.createScreen);
      add("Expandir/recolher", actions.toggle);
      add("Fechar pasta", actions.close);
      break;
    case "project":
      add("Propriedades do projeto", actions.properties);
      separator();
      if (entry.info.kind !== "library" && !entry.info.isInitial) {
        add("Definir como projeto de partida", actions.setInitial);
      }
      if (result[result.length - 1] !== "separator") separator();
      add("Novo arquivo", actions.createFile);
      add("Nova tela", actions.createScreen);
      separator();
      add("Fechar projeto", actions.close);
      break;
    case "programa":
      add("Propriedades do programa", actions.properties);
      add("Novo projeto", actions.createProject);
      separator();
      add("Fechar programa", actions.close);
      break;
    case "references":
      add("Adicionar referência", actions.addReference);
      break;
    case "reference":
      add("Abrir projeto", actions.open);
      separator();
      add("Remover referência", actions.removeReference);
      break;
  }
  while (result[result.length - 1] === "separator") result.pop();
  return result;
}
