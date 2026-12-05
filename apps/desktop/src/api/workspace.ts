// Comandos IPC de workspace, programa, arquivos, telas e biblioteca de recursos.

import { invoke } from "@tauri-apps/api/core";
import type {
  DesktopProjectCreated,
  LibraryItem,
  LibraryProgramaAdded,
  OpenRecentWorkspaceResult,
  ProgramaInfo,
  ProgramaTemplateOptions,
  ProjectKind,
  WorkspaceDeleteResult,
  WorkspaceExportResult,
  WorkspaceFile,
  WorkspaceListing,
  WorkspaceRenameResult,
  WorkspaceScreenResult,
} from "./types.ts";

export const workspaceCargoProjectAvailable = (workspaceId: string, relativeSource: string) =>
  invoke<boolean>("workspace_cargo_project_available", { workspaceId, relativeSource });

export const openWorkspace = () => invoke<WorkspaceListing | null>("workspace_open");
export const workspaceRootPath = (workspaceId: string) =>
  invoke<string>("workspace_root_path", { workspaceId });
export const openRecentWorkspace = (path: string, project: boolean) =>
  invoke<OpenRecentWorkspaceResult>("workspace_open_recent", { path, project });

/** Abre o projeto pelo `.projeto`: a pasta dele vira o workspace. */
export const openProject = () =>
  invoke<{ workspace: WorkspaceListing; manifestPath: string } | null>("workspace_open_project");
export const openPrograma = () =>
  invoke<{ workspace: WorkspaceListing; manifestPath: string } | null>("workspace_open_programa");
export const workspaceProgramaInfo = (workspaceId: string) =>
  invoke<ProgramaInfo | null>("workspace_programa_info", { workspaceId });
export const addProgramaReference = (
  workspaceId: string,
  projectKey: string,
  reference: string,
  manifestPath: string,
) =>
  invoke<{ info: ProgramaInfo; source: string }>("workspace_add_reference", {
    workspaceId,
    projectKey,
    reference,
    manifestPath,
  });
export const removeProgramaReference = (
  workspaceId: string,
  projectKey: string,
  reference: string,
  manifestPath: string,
) =>
  invoke<{ info: ProgramaInfo; source: string }>("workspace_remove_reference", {
    workspaceId,
    projectKey,
    reference,
    manifestPath,
  });
export const setProgramaInitial = (workspaceId: string, projectKey: string) =>
  invoke<ProgramaInfo>("workspace_set_initial", { workspaceId, projectKey });
export const closeProgramaProject = (workspaceId: string, projectKey: string) =>
  invoke<ProgramaInfo>("workspace_close_project", { workspaceId, projectKey });
export const showProgramaProject = (workspaceId: string, projectKey: string) =>
  invoke<ProgramaInfo>("workspace_show_project", { workspaceId, projectKey });

/**
 * Pede o local ao usuário e cria o projeto; `null` se a escolha for cancelada.
 * Com `example`, cria a partir de um projeto de exemplo (sempre com janelas).
 */
export const createDesktopProject = (
  name: string,
  example: string | null = null,
  kind: ProjectKind = "janelas",
  programa?: ProgramaTemplateOptions,
) =>
  invoke<DesktopProjectCreated | null>("workspace_create_desktop_project", {
    name,
    example,
    kind,
    programa,
  });

export const refreshWorkspace = (workspaceId: string) =>
  invoke<WorkspaceListing>("workspace_refresh", { workspaceId });
export const restoreWorkspace = () => invoke<WorkspaceListing | null>("workspace_restore");
/** Fecha a raiz de trabalho e impede sua restauração automática na próxima inicialização. */
export const closeWorkspace = (workspaceId: string) =>
  invoke<void>("workspace_close", { workspaceId });
export const readWorkspaceFile = (workspaceId: string, relativePath: string) =>
  invoke<WorkspaceFile>("workspace_read_file", { workspaceId, relativePath });
/** Prévia de imagem relativa ao workspace, validada contra caminhos externos. */
export const workspaceImageDataUrl = (workspaceId: string, relativePath: string) =>
  invoke<string>("workspace_image_data_url", { workspaceId, relativePath });
export const writeWorkspaceFile = (workspaceId: string, relativePath: string, source: string) =>
  invoke<void>("workspace_write_file", { workspaceId, relativePath, source });
export const createWorkspaceFile = (workspaceId: string, fileName: string, folder?: string) =>
  invoke<WorkspaceListing>("workspace_create_file", {
    workspaceId,
    fileName,
    folder: folder || null,
  });

/** *Nova tela*: cria `Nome.tela/` com o `.design` e o `.fer` na pasta `folder`. */
export const createWorkspaceScreen = (workspaceId: string, name: string, folder: string | null) =>
  invoke<WorkspaceScreenResult>("workspace_create_screen", { workspaceId, name, folder });
/** Renomeia uma tela; `changed` são arquivos que só mudaram de texto (outras telas, `.projeto`). */
export const renameWorkspaceScreen = (workspaceId: string, designPath: string, newName: string) =>
  invoke<WorkspaceScreenResult & { changed: string[] }>("workspace_rename_screen", {
    workspaceId,
    designPath,
    newName,
  });
/** Correção rápida: acrescenta o serviço em `Permissoes` no `.projeto` do projeto da tela. */
export const workspacePermissionTarget = (workspaceId: string, designPath: string) =>
  invoke<{ path: string; relativePath: string }>("workspace_permission_target", {
    workspaceId,
    designPath,
  });
export const addWorkspacePermission = (
  workspaceId: string,
  designPath: string,
  module: string,
  manifestPath: string,
) =>
  invoke<{ manifestPath: string; source: string }>("workspace_add_permission", {
    workspaceId,
    designPath,
    module,
    manifestPath,
  });
/** Põe uma tela solta na pasta `Nome.tela`. */
export const convertWorkspaceScreen = (workspaceId: string, designPath: string) =>
  invoke<WorkspaceScreenResult>("workspace_convert_screen", { workspaceId, designPath });
export const renameWorkspaceFile = (workspaceId: string, relativePath: string, newName: string) =>
  invoke<WorkspaceRenameResult>("workspace_rename_file", { workspaceId, relativePath, newName });
export const deleteWorkspaceFile = (workspaceId: string, relativePath: string) =>
  invoke<WorkspaceDeleteResult>("workspace_delete_file", { workspaceId, relativePath });
export const exportWorkspaceFiles = (workspaceId: string, relativePaths: string[]) =>
  invoke<WorkspaceExportResult | null>("workspace_export", { workspaceId, relativePaths });

export const listLibrary = () => invoke<LibraryItem[]>("library_items");
/** Copia itens da biblioteca para `recursos/` do projeto; devolve os caminhos copiados. */
export const addLibraryItems = (workspaceId: string, paths: string[]) =>
  invoke<string[]>("library_add", { workspaceId, paths });
/** Importa arquivos PNG/WAV escolhidos no computador para recursos/ do projeto. */
export const importLocalResources = (workspaceId: string, paths: string[]) =>
  invoke<string[]>("library_import_files", { workspaceId, paths });
/** Copia os itens para `recursos/` da biblioteca de recursos e cadastra um `<Recurso>` para cada um. */
export const addLibraryItemsToPrograma = (
  workspaceId: string,
  libraryKey: string,
  paths: string[],
  usedBy: string | null,
) =>
  invoke<LibraryProgramaAdded>("library_add_to_programa", {
    workspaceId,
    libraryKey,
    paths,
    usedBy,
  });
/** Importa arquivos locais e cadastra recursos numa Biblioteca de Recursos do programa. */
export const importLocalResourcesToPrograma = (
  workspaceId: string,
  libraryKey: string,
  paths: string[],
  usedBy: string | null,
) =>
  invoke<LibraryProgramaAdded>("library_import_files_to_programa", {
    workspaceId,
    libraryKey,
    paths,
    usedBy,
  });
