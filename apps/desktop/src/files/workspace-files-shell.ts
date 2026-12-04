import type { ExerciseDocument } from "../exercises";
import type { WorkspaceExerciseRef } from "../state/exercise-tab";
import { mountWorkspaceExplorer, type WorkspaceExplorerHost } from "../workspace/explorer";
import { createFileIO, type FileIODependencies } from "./io";
import { createRecentFiles } from "./recent";
import { createRecentFilesView } from "./recent-view";
import { createRecentWorkspaces, type RecentWorkspaceEntry } from "./recent-workspaces";
import { createRecentWorkspacesView, type RecentWorkspacesViewDependencies } from "./recent-workspaces-view";

type FileStateDependencies = Pick<FileIODependencies,
  "tabs" | "replaceTabs" | "activeTab" | "activate" | "isDirty"> & {
  newWorkspaceTab: () => void;
  newFileTab: FileIODependencies["newTab"];
};

type WorkspaceDependencies = Pick<WorkspaceExplorerHost,
  "activeId" | "homeId" | "openWorkspaceSource" | "renderTabs" | "setExplorerVisible" | "cargoProjectDetected" | "screenOpened" | "reloadTab"
  | "contextualGuidance" | "runPrograma" | "exportProgramaWeb" | "programaRunAvailability" | "programaChanged" | "flushAutoSave" | "cancelAutoSave"
  | "scheduleAutoSave" | "reloadManifestTab" | "showMenu"> & {
  openExercise: (document: ExerciseDocument, workspaceExercise?: WorkspaceExerciseRef) => void;
};

export interface WorkspaceFilesShellDependencies {
  state: FileStateDependencies;
  workspace: WorkspaceDependencies;
  files: Omit<FileIODependencies,
    "tabs" | "replaceTabs" | "activeTab" | "activate" | "newTab" | "isDirty" | "rememberRecent">;
  recentView: Pick<RecentWorkspacesViewDependencies, "recent" | "empty" | "list" | "document" | "icon">;
}

function localStorageOrNull(): Storage | null {
  try {
    return localStorage;
  } catch {
    return null;
  }
}

/** Composes file I/O, arquivos recentes e explorador com dependências cíclicas resolvidas localmente. */
export function createWorkspaceFilesShell(dependencies: WorkspaceFilesShellDependencies) {
  let fileIO!: ReturnType<typeof createFileIO>;
  let openRecentWorkspace: (entry: RecentWorkspaceEntry) => Promise<unknown> = async () => {
    throw new Error("Não foi possível reabrir este trabalho.");
  };
  const recentFilesView = createRecentFilesView({
    ...dependencies.recentView,
    openFile: (path) => fileIO.openFile(path),
    setStatus: dependencies.files.setStatus,
  });
  const recentFiles = createRecentFiles(localStorageOrNull(), () => {});
  const recentWorkspacesView = createRecentWorkspacesView({
    ...dependencies.recentView,
    openRecent: (entry) => openRecentWorkspace(entry),
    setStatus: dependencies.files.setStatus,
  });
  const recentWorkspaces = createRecentWorkspaces(localStorageOrNull(), (list) => recentWorkspacesView.render(list));
  fileIO = createFileIO({
    ...dependencies.files,
    tabs: dependencies.state.tabs,
    replaceTabs: dependencies.state.replaceTabs,
    activeTab: dependencies.state.activeTab,
    activate: dependencies.state.activate,
    newTab: dependencies.state.newFileTab,
    isDirty: dependencies.state.isDirty,
    rememberRecent: (path) => recentFiles.remember(path),
  });
  const workspaceExplorer = mountWorkspaceExplorer({
    tabs: dependencies.state.tabs,
    replaceTabs: dependencies.state.replaceTabs,
    activeTab: dependencies.state.activeTab,
    activeId: dependencies.workspace.activeId,
    homeId: dependencies.workspace.homeId,
    activate: dependencies.state.activate,
    newTab: dependencies.state.newWorkspaceTab,
    openWorkspaceSource: dependencies.workspace.openWorkspaceSource,
    openExercise: dependencies.workspace.openExercise,
    isDirty: dependencies.state.isDirty,
    save: () => fileIO.save(),
    saveAs: () => fileIO.save(true),
    saveTab: (tabId) => fileIO.saveTab(tabId),
    flushAutoSave: dependencies.workspace.flushAutoSave,
    cancelAutoSave: dependencies.workspace.cancelAutoSave,
    renderTabs: dependencies.workspace.renderTabs,
    setExplorerVisible: dependencies.workspace.setExplorerVisible,
    cargoProjectDetected: dependencies.workspace.cargoProjectDetected,
    screenOpened: () => dependencies.workspace.screenOpened?.(),
    reloadTab: dependencies.workspace.reloadTab,
    reloadManifestTab: dependencies.workspace.reloadManifestTab,
    scheduleAutoSave: dependencies.workspace.scheduleAutoSave,
    fileEdits: fileIO.fileEdits,
    contextualGuidance: dependencies.workspace.contextualGuidance,
    runPrograma: dependencies.workspace.runPrograma,
    exportProgramaWeb: dependencies.workspace.exportProgramaWeb,
    programaRunAvailability: dependencies.workspace.programaRunAvailability,
    programaChanged: dependencies.workspace.programaChanged,
    recentWorkspaces: {
      remember: (path, kind) => recentWorkspaces.remember(path, kind),
      forget: (path) => recentWorkspaces.forget(path),
    },
    showMenu: dependencies.workspace.showMenu,
  });
  openRecentWorkspace = workspaceExplorer.openRecent;

  workspaceExplorer.render();
  void workspaceExplorer.restore();
  recentWorkspacesView.render(recentWorkspaces.list());
  return { fileIO, recentFiles, recentFilesView, recentWorkspaces, recentWorkspacesView, workspaceExplorer };
}
