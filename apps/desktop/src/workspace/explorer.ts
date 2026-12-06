import { icon } from "../icons.ts";
// Explorador do workspace: orquestra estado, árvore, ações de programa e diálogos.

import { ask } from "@tauri-apps/plugin-dialog";
import * as api from "../api/index.ts";
import { $ } from "../dom.ts";
import { applyWorkspaceReferenceFix, type createFileEdits } from "../files/file-edits.ts";
import type { RecentWorkspaceEntry, RecentWorkspaceKind } from "../files/recent-workspaces.ts";
import type { ContextualHelpLevel } from "../help/contextual-guidance.ts";
import { ferroExerciseDocument } from "../learning/exercise-opening.ts";
import type { ExerciseDocument } from "../learning/exercises.ts";
import type { ContextMenuEntry } from "../shell/context-menu.ts";
import { setStatus } from "../shell/status.ts";
import type { Tab, WorkspaceFileRef } from "../state/tab.ts";
import { type WorkspaceContextActions, workspaceContextMenuEntries } from "./context-menu.ts";
import { mountWorkspaceDialogElements } from "./dialog-elements.ts";
import { createWorkspaceDialogs } from "./dialogs.ts";
import { bindWorkspaceTreeKeyboard, renderWorkspaceTree } from "./tree-view.ts";
import {
  closeWorkspaceTabs,
  collectWorkspaceFiles,
  EXPLORER_VIEW_KEY,
  type ExplorerEntry,
  type ExplorerView,
  groupScreens,
  PROGRAMA_ROOT_PATH,
  PROJECT_ROOT_PATH,
  type ProgramaInfo,
  parseExplorerView,
  programaNamespaces,
  programaProjectForPath,
  programaProjectPath,
  projectStartFile,
  type ScreenEntry,
  screensContaining,
  type WorkspaceEntry,
  workspaceCloseScope,
  workspaceCreateFileOptions,
  workspaceFileKind,
  workspaceParentFolders,
  workspaceProjectForFolder,
} from "./workspace-explorer.ts";
import { applyWorkspaceRenameToTabs, prepareWorkspaceRename } from "./workspace-file-actions.ts";

type WorkspaceFile = Extract<WorkspaceEntry, { kind: "file" }>;
export const GAME_CARGO_RUN_HINT =
  "Executar como Rust pelo workspace Cargo não está disponível quando a partida é Jogo. Use a VM do Ferro.";

/** O que o explorador precisa das abas e do resto da IDE. */
export interface WorkspaceExplorerHost {
  tabs(): Tab[];
  replaceTabs(tabs: Tab[]): void;
  activeTab(): Tab | undefined;
  activeId(): number;
  homeId: number;
  activate(id: number): void;
  newTab(): void;
  openWorkspaceSource(source: string, path: string, workspaceFile: WorkspaceFileRef): Tab;
  openExercise(document: ExerciseDocument, workspaceExercise: WorkspaceFileRef & { exercise: true }): void;
  isDirty(tab: Tab): boolean;
  /** Troca o texto de uma aba pelo que está no disco, sem marcar alteração. */
  reloadTab(tab: Tab, text: string): void;
  reloadManifestTab(tab: Tab, text: string): void;
  fileEdits: ReturnType<typeof createFileEdits>;
  scheduleAutoSave(tabId: number): void;
  save(): Promise<boolean>;
  saveAs(): Promise<boolean>;
  saveTab(tabId: number): Promise<boolean>;
  flushAutoSave(tabId: number): Promise<boolean>;
  cancelAutoSave(tabId: number): void;
  renderTabs(): void;
  setExplorerVisible(visible: boolean): void;
  /** O nó de uma tela foi aberto: a aba ativa é o `.design` dela e deve ir para o modo visual. */
  screenOpened?(): void;
  contextualGuidance: {
    level(): ContextualHelpLevel;
    isDismissed(id: string): boolean;
    dismiss(id: string): void;
  };
  /** Detecção de Cargo.toml terminada para uma aba Rust (`checked` é falso se ela falhou). */
  cargoProjectDetected(tab: Tab, checked: boolean): void;
  exportProgramaWeb(): Promise<void>;
  programaChanged(): void;
  recentWorkspaces: {
    remember(path: string, kind: RecentWorkspaceKind): void;
    forget(path: string): void;
  };
  showMenu?: (entries: readonly ContextMenuEntry[], x: number, y: number, label?: string) => void;
}

export function mountWorkspaceExplorer(host: WorkspaceExplorerHost) {
  mountWorkspaceDialogElements();
  let workspaceState: api.WorkspaceListing | null = null;
  let programa: ProgramaInfo | null = null;
  let programaUpdating = false;
  let workspaceLoading = false;
  let closingRootId: string | undefined;
  let workspaceRequest = 0;
  let selectedWorkspacePath: string | null = null;
  let selectedWorkspaceFolder: string | null = null;
  const expandedWorkspaceFolders = new Set<string>();
  let workspaceError: string | null = null;
  let workspaceExportPending = false;
  /** O nó do projeto da pasta aberta fica aberto até o usuário recolher. */
  let rootProjectCollapsed = false;

  const saveTab = async (tab: Tab) => {
    host.activate(tab.id);
    try {
      return await host.save();
    } catch {
      return false;
    }
  };

  const isOpenIn = (tab: Tab, workspaceId: string | undefined, path: string | undefined) =>
    tab.workspaceId === workspaceId && (tab.workspacePath === path || tab.workspaceExercisePath === path);

  function programaStart() {
    return programa?.projects.find((project) => project.isInitial);
  }

  function adoptPrograma(graph: ProgramaInfo | null) {
    programa = graph;
    for (const tab of host.tabs()) {
      if (!workspaceState || tab.workspaceId !== workspaceState.id) continue;
      const path = tab.workspacePath ?? tab.workspaceExercisePath;
      tab.projectKey = path ? programaProjectForPath(graph, path)?.key : undefined;
    }
  }

  const hasProgramaManifest = (entries: readonly WorkspaceEntry[]) =>
    entries.some((entry) => entry.kind === "file" && entry.path.toLowerCase().endsWith(".programa"));

  function selectOptions(select: HTMLSelectElement, options: { value: string; label: string }[], value: string) {
    const hadFocus = document.activeElement === select;
    select.replaceChildren(...options.map(({ value, label }) => new Option(label, value)));
    select.value = value;
    if (hadFocus) select.focus();
  }

  function renderProgramaControls() {
    const closed = programa?.projects.filter((project) => project.closed) ?? [];
    $("programa-controls").hidden = !closed.length;
    const close = $<HTMLButtonElement>("workspace-close");
    close.hidden = !workspaceState;
    close.disabled = workspaceLoading || programaUpdating;
    close.textContent = closeScope() ?? "Fechar pasta";
    $("programa-reopen-label").hidden = !closed.length;
    selectOptions(
      $<HTMLSelectElement>("programa-reopen"),
      [
        { value: "", label: "Escolha o projeto…" },
        ...closed.map((project) => ({ value: project.key, label: project.key })),
      ],
      "",
    );
  }

  /** Visão do Explorador (programa ou pastas), lembrada neste computador. */
  let explorerView: ExplorerView = (() => {
    try {
      return parseExplorerView(localStorage.getItem(EXPLORER_VIEW_KEY));
    } catch {
      return "programa";
    }
  })();

  function setExplorerView(view: ExplorerView) {
    explorerView = view;
    try {
      localStorage.setItem(EXPLORER_VIEW_KEY, view);
    } catch {
      // Sem armazenamento local: a escolha vale só nesta sessão.
    }
    renderWorkspaceExplorer();
  }

  function contextFolder(entry: ExplorerEntry): string | null {
    if (entry.kind === "programa") return null;
    if (entry.kind === "project") return entry.info.folder || null;
    if (entry.kind === "references" || entry.kind === "reference") {
      return programa?.projects.find((project) => project.key === entry.projectKey)?.folder || null;
    }
    if (entry.kind === "screen") {
      const parents = workspaceParentFolders(entry.folder ?? entry.design.path);
      return parents.length ? parents[parents.length - 1] : null;
    }
    if (entry.kind === "folder")
      return entry.path === PROJECT_ROOT_PATH || entry.path === PROGRAMA_ROOT_PATH ? null : entry.path;
    const parents = workspaceParentFolders(entry.path);
    return parents.length ? parents[parents.length - 1] : null;
  }

  let dialogs: ReturnType<typeof createWorkspaceDialogs>;

  function contextActions(entry: ExplorerEntry, button: HTMLButtonElement): WorkspaceContextActions {
    const actions: WorkspaceContextActions = {};
    if (entry.kind === "file" || entry.kind === "screen" || entry.kind === "reference") {
      actions.open = () => button.click();
    }
    if (entry.kind === "programa" || entry.kind === "project") {
      const manifest = entry.kind === "programa" ? entry.manifest : entry.project;
      actions.properties = () => void openWorkspaceFile(manifest).catch((error) => setStatus(String(error), "error"));
    }
    if (entry.kind === "project" && entry.info.kind !== "library" && !entry.info.isInitial) {
      actions.setInitial = () => void updatePrograma((id) => api.setProgramaInitial(id, entry.info.key));
    }
    if (entry.kind === "programa") actions.createProject = () => $<HTMLButtonElement>("workspace-new-project").click();
    if (entry.kind === "folder" || entry.kind === "programa" || entry.kind === "project") {
      actions.createFile = () => {
        selectedWorkspaceFolder = contextFolder(entry);
        dialogs.openWorkspaceCreateDialog();
      };
      actions.createScreen = () => {
        selectedWorkspaceFolder = contextFolder(entry);
        dialogs.openScreenCreateDialog();
      };
    }
    if (entry.kind === "file") {
      actions.rename = () => dialogs.openWorkspaceRenameDialog(entry);
      actions.delete = () => dialogs.openWorkspaceDeleteDialog(entry);
    }
    if (entry.kind === "screen") {
      actions.rename = () => dialogs.openScreenRenameDialog(entry);
      if (!entry.folder) actions.convert = () => void convertScreen(entry);
    }
    if (entry.kind === "folder") actions.toggle = () => button.click();
    if (entry.kind === "folder" && entry.path === PROJECT_ROOT_PATH) actions.close = () => void closeWorkspace();
    if (entry.kind === "programa") actions.close = () => void closeWorkspace();
    if (entry.kind === "project") actions.close = () => void closeWorkspace(entry.info.key);
    if (entry.kind === "references") actions.addReference = () => chooseReference(entry.projectKey);
    if (entry.kind === "reference")
      actions.removeReference = () => void changeReference(entry.projectKey, entry.name, false);
    return actions;
  }

  function renderWorkspaceExplorer() {
    renderWorkspaceTree({
      workspaceState,
      programa,
      explorerView,
      workspaceLoading,
      workspaceError,
      workspaceExportPending,
      selectedWorkspacePath,
      expandedWorkspaceFolders,
      rootProjectCollapsed,
      contextualGuidance: host.contextualGuidance,
      renderExpandIcon: (isExpanded) => icon(isExpanded ? "chevron-down" : "chevron-right"),
      onBindContextMenu: (button, entry, tree) => {
        button.addEventListener("contextmenu", (event) => {
          if (!host.showMenu) return;
          const entries = workspaceContextMenuEntries(entry, contextActions(entry, button));
          if (!entries.length) return;
          event.preventDefault();
          selectedWorkspacePath = entry.kind === "screen" ? entry.design.path : entry.path;
          selectedWorkspaceFolder = contextFolder(entry);
          for (const item of tree.querySelectorAll<HTMLButtonElement>("[role=treeitem]")) {
            item.setAttribute("aria-selected", String(item === button));
          }
          button.focus();
          host.showMenu(entries, event.clientX, event.clientY, `Ações para ${entry.name}`);
        });
      },
      onSelectScreen: (screen) => {
        selectedWorkspacePath = screen.design.path;
        // Arquivos novos vão para a pasta do projeto, não para dentro da pasta da tela.
        const parents = workspaceParentFolders(screen.folder ?? screen.design.path);
        selectedWorkspaceFolder = parents.length ? parents[parents.length - 1] : null;
        expandedWorkspaceFolders.add(screen.path);
        renderWorkspaceExplorer();
        void openWorkspaceFile(screen.design, { preview: true })
          .then(() => host.screenOpened?.())
          .catch((error) => {
            workspaceError = String(error);
            renderWorkspaceExplorer();
            setStatus(String(error), "error");
          });
      },
      onToggleRoot: (path, tree) => {
        selectedWorkspaceFolder = null;
        rootProjectCollapsed = !rootProjectCollapsed;
        renderWorkspaceExplorer();
        tree.querySelector<HTMLButtonElement>(`[data-path="${CSS.escape(path)}"]`)?.focus();
      },
      onToggleBranch: (entry, tree) => {
        selectedWorkspaceFolder =
          entry.kind === "project"
            ? entry.info.folder || null
            : entry.kind === "references"
              ? programa?.projects.find((project) => project.key === entry.projectKey)?.folder || null
              : entry.path;
        if (expandedWorkspaceFolders.has(entry.path)) expandedWorkspaceFolders.delete(entry.path);
        else expandedWorkspaceFolders.add(entry.path);
        renderWorkspaceExplorer();
        tree.querySelector<HTMLButtonElement>(`[data-path="${CSS.escape(entry.path)}"]`)?.focus();
      },
      onOpenReference: (name) => void openProgramaProject(name),
      onSelectFile: (entry) => {
        selectedWorkspacePath = entry.path;
        const parents = workspaceParentFolders(entry.path);
        selectedWorkspaceFolder = parents.length ? parents[parents.length - 1] : null;
        renderWorkspaceExplorer();
        void openWorkspaceFile(entry, { preview: true }).catch((error) => {
          workspaceError = String(error);
          renderWorkspaceExplorer();
          setStatus(String(error), "error");
        });
      },
      onKeepOpen: keepOpen,
      onOpenProperties: (project) => {
        selectedWorkspacePath = project.path;
        renderWorkspaceExplorer();
        void openWorkspaceFile(project).catch((error) => setStatus(String(error), "error"));
      },
      onCloseProject: async (key) => {
        await closeWorkspace(key);
      },
      onExportProgramaWeb: host.exportProgramaWeb,
      onAddReference: chooseReference,
      onRemoveReference: (projectKey, name) => changeReference(projectKey, name, false),
      onRenameScreen: (screen) => dialogs.openScreenRenameDialog(screen),
      onConvertScreen: convertScreen,
      onRenameFile: (entry) => dialogs.openWorkspaceRenameDialog(entry),
      onDeleteFile: (entry) => dialogs.openWorkspaceDeleteDialog(entry),
      renderProgramaControls,
    });
  }

  $("workspace-tree-guidance-dismiss").addEventListener("click", () => {
    host.contextualGuidance.dismiss("explorer-empty");
    renderWorkspaceExplorer();
  });

  async function loadPrograma(listing: api.WorkspaceListing) {
    if (!hasProgramaManifest(listing.entries)) return null;
    return api.workspaceProgramaInfo(listing.id);
  }

  function initialFile(listing: api.WorkspaceListing) {
    if (!programa) return projectStartFile(listing.entries);
    const path = programaStart()?.startPath ?? programa.manifestPath;
    return collectWorkspaceFiles(listing.entries).find((file) => file.path === path);
  }

  async function updatePrograma(edit: (workspaceId: string) => Promise<ProgramaInfo>): Promise<boolean> {
    const workspace = workspaceState;
    if (!workspace || workspaceLoading || programaUpdating) return false;
    programaUpdating = true;
    renderProgramaControls();
    try {
      const updated = await edit(workspace.id);
      if (workspace.id !== workspaceState?.id) return false;
      adoptPrograma(updated);
      host.programaChanged();
      return true;
    } catch (error) {
      setStatus(String(error), "error");
      return false;
    } finally {
      programaUpdating = false;
      renderWorkspaceExplorer();
    }
  }

  async function openProgramaProject(key: string, openFile = true) {
    let project = programa?.projects.find((item) => item.key === key);
    if (!project) return;
    if (project.closed && !(await updatePrograma((id) => api.showProgramaProject(id, key)))) return;
    project = programa?.projects.find((item) => item.key === key);
    if (!project) return;
    rootProjectCollapsed = false;
    expandedWorkspaceFolders.add(programaProjectPath(key));
    selectedWorkspaceFolder = project.folder || null;
    renderWorkspaceExplorer();
    if (!openFile) return;
    const path = project.startPath ?? project.manifestPath;
    const entry = collectWorkspaceFiles(workspaceState?.entries ?? []).find((item) => item.path === path);
    if (entry) await openWorkspaceFile(entry).catch((error) => setStatus(String(error), "error"));
  }

  let referenceTarget: string | null = null;
  function chooseReference(projectKey: string) {
    const project = programa?.projects.find((item) => item.key === projectKey);
    if (!project || programaUpdating) return;
    const candidates = (programa?.projects ?? []).filter(
      (item) =>
        item.key !== projectKey &&
        !project.references.includes(item.key) &&
        (project.kind !== "library" || item.kind === "library") &&
        (project.purpose !== "logic" || item.purpose !== "game") &&
        (project.purpose !== "resources" || item.purpose === "logic"),
    );
    if (!candidates.length) {
      setStatus("Não há outro projeto elegível para referenciar.", "error");
      return;
    }
    referenceTarget = projectKey;
    const select = $<HTMLSelectElement>("programa-reference-target");
    selectOptions(
      select,
      candidates.map((item) => ({ value: item.key, label: `${item.key} — ${item.displayName}` })),
      candidates[0].key,
    );
    $<HTMLDialogElement>("programa-reference-dialog").showModal();
    select.focus();
  }

  async function changeReference(projectKey: string, reference: string, add: boolean) {
    const manifestPath = programa?.projects.find((item) => item.key === projectKey)?.manifestPath;
    if (!manifestPath) return;
    await updatePrograma(async (id) => {
      const root = await api.workspaceRootPath(id);
      const target = {
        workspaceId: id,
        workspacePath: manifestPath,
        path: `${root.replace(/[\\/]$/, "")}/${manifestPath}`,
      };
      return host.fileEdits.editManifest(target, {
        tabs: host.tabs,
        isDirty: host.isDirty,
        mutate: () =>
          add
            ? api.addProgramaReference(id, projectKey, reference, target.workspacePath)
            : api.removeProgramaReference(id, projectKey, reference, target.workspacePath),
        refresh: host.reloadManifestTab,
        resumeAutoSave: (tab) => host.scheduleAutoSave(tab.id),
      });
    });
  }

  async function addReferenceForTab(
    tab: Tab,
    reference: string,
  ): Promise<{ status: "applied"; manifestPath: string } | { status: "unavailable" } | { status: "failed" }> {
    if (!programa || !workspaceState || tab.workspaceId !== workspaceState.id) return { status: "unavailable" };
    const projectKey =
      tab.projectKey ?? (tab.workspacePath ? programaProjectForPath(programa, tab.workspacePath)?.key : undefined);
    const manifestPath = projectKey
      ? programa.projects.find((item) => item.key === projectKey)?.manifestPath
      : undefined;
    if (!projectKey || !manifestPath) return { status: "unavailable" };
    let editedManifest: string | null = null;
    const ok = await updatePrograma(async (id) => {
      const result = await applyWorkspaceReferenceFix(host.fileEdits, id, projectKey, reference, manifestPath, {
        rootPath: api.workspaceRootPath,
        add: api.addProgramaReference,
        tabs: host.tabs,
        isDirty: host.isDirty,
        refresh: host.reloadManifestTab,
        resumeAutoSave: (item) => host.scheduleAutoSave(item.id),
      });
      editedManifest = result.manifestPath;
      return result.info;
    });
    return ok && editedManifest ? { status: "applied", manifestPath: editedManifest } : { status: "failed" };
  }

  function closeScope() {
    if (!workspaceState) return null;
    return workspaceCloseScope(
      hasProgramaManifest(workspaceState.entries),
      undefined,
      workspaceHasManifest(workspaceState.entries),
    );
  }

  function activeProjectKey() {
    const active = host.activeTab();
    return programa && active?.workspaceId === workspaceState?.id ? active?.projectKey : undefined;
  }

  $("workspace-close").onclick = () => void closeWorkspace();
  $<HTMLSelectElement>("programa-reopen").onchange = (event) => {
    const key = (event.currentTarget as HTMLSelectElement).value;
    if (key) void openProgramaProject(key);
  };
  $("programa-reference-cancel").onclick = () => $<HTMLDialogElement>("programa-reference-dialog").close();
  $<HTMLFormElement>("programa-reference-form").onsubmit = (event) => {
    event.preventDefault();
    const reference = $<HTMLSelectElement>("programa-reference-target").value;
    $<HTMLDialogElement>("programa-reference-dialog").close();
    if (referenceTarget && reference) void changeReference(referenceTarget, reference, true);
  };

  async function openWorkspaceProject() {
    if (workspaceLoading) return;
    const request = ++workspaceRequest;
    workspaceLoading = true;
    workspaceError = null;
    renderWorkspaceExplorer();
    try {
      const opened = await api.openProject();
      if (request !== workspaceRequest || !opened) return;
      const graph = await loadPrograma(opened.workspace);
      if (request !== workspaceRequest) return;
      workspaceState = opened.workspace;
      adoptPrograma(graph);
      selectedWorkspaceFolder = null;
      expandedWorkspaceFolders.clear();
      workspaceError = null;
      host.setExplorerVisible(true);
      rootProjectCollapsed = false;
      const start = initialFile(opened.workspace);
      selectedWorkspacePath = start?.path ?? opened.manifestPath;
      renderWorkspaceExplorer();
      const rootPath = await api.workspaceRootPath(opened.workspace.id);
      host.recentWorkspaces.remember(rootPath, "project");
      if (start) await openWorkspaceFile(start);
      else if (!host.activeTab()) host.newTab();
      setStatus(`${programa ? "Programa" : "Projeto"} aberto: ${programa?.name ?? opened.workspace.name}`, "ok");
    } catch (error) {
      if (request === workspaceRequest) {
        workspaceError = String(error);
        setStatus(String(error), "error");
      }
    } finally {
      if (request === workspaceRequest) {
        workspaceLoading = false;
        renderWorkspaceExplorer();
      }
    }
  }

  async function openWorkspaceFolder() {
    if (workspaceLoading) return;
    const request = ++workspaceRequest;
    workspaceLoading = true;
    workspaceError = null;
    renderWorkspaceExplorer();
    try {
      const selected = await api.openWorkspace();
      if (request !== workspaceRequest || !selected) return;
      workspaceState = selected;
      programa = null;
      selectedWorkspacePath = null;
      selectedWorkspaceFolder = null;
      expandedWorkspaceFolders.clear();
      workspaceError = null;
      host.setExplorerVisible(true);
      const graph = await loadPrograma(selected);
      if (request !== workspaceRequest) return;
      adoptPrograma(graph);
      if (!host.activeTab()) {
        const tabs = host.tabs();
        const previousTab = tabs[tabs.length - 1];
        if (previousTab) host.activate(previousTab.id);
        else host.newTab();
      }
      renderWorkspaceExplorer();
      const rootPath = await api.workspaceRootPath(selected.id);
      host.recentWorkspaces.remember(rootPath, workspaceHasManifest(selected.entries) ? "project" : "folder");
      setStatus(`Pasta aberta: ${selected.name}`, "ok");
    } catch (error) {
      if (request === workspaceRequest) {
        workspaceError = String(error);
        renderWorkspaceExplorer();
        setStatus(String(error), "error");
      }
    } finally {
      if (request === workspaceRequest) {
        workspaceLoading = false;
        renderWorkspaceExplorer();
      }
    }
  }

  async function openRecent(entry: RecentWorkspaceEntry) {
    if (workspaceLoading) return;
    const request = ++workspaceRequest;
    workspaceLoading = true;
    workspaceError = null;
    renderWorkspaceExplorer();
    try {
      const opened = await api.openRecentWorkspace(entry.path, entry.kind === "project");
      if (request !== workspaceRequest) return;
      if (opened.status === "unavailable") {
        host.recentWorkspaces.forget(entry.path);
        setStatus(`${opened.message} Removido dos recentes.`, "error");
        return;
      }
      workspaceState = opened.workspace;
      programa = null;
      selectedWorkspaceFolder = null;
      expandedWorkspaceFolders.clear();
      workspaceError = null;
      host.setExplorerVisible(true);
      const graph = await loadPrograma(opened.workspace);
      if (request !== workspaceRequest) return;
      adoptPrograma(graph);
      const isProject = entry.kind === "project" || workspaceHasManifest(opened.workspace.entries);
      const start = isProject ? initialFile(opened.workspace) : undefined;
      selectedWorkspacePath = start?.path ?? opened.manifestPath ?? null;
      renderWorkspaceExplorer();
      const rootPath = await api.workspaceRootPath(opened.workspace.id);
      host.recentWorkspaces.remember(rootPath, isProject ? "project" : "folder");
      if (start) await openWorkspaceFile(start);
      else if (!host.activeTab()) host.newTab();
      setStatus(`${isProject ? "Projeto" : "Pasta de trabalho"} reaberto: ${opened.workspace.name}`, "ok");
    } catch (error) {
      if (request === workspaceRequest) {
        workspaceError = String(error);
        renderWorkspaceExplorer();
        setStatus(String(error), "error");
      }
    } finally {
      if (request === workspaceRequest) {
        workspaceLoading = false;
        renderWorkspaceExplorer();
      }
    }
  }

  function workspaceHasManifest(entries: api.WorkspaceListing["entries"]) {
    return entries.some((entry) => entry.kind === "file" && /\.(programa|projeto)$/i.test(entry.path));
  }

  async function refreshWorkspace(): Promise<boolean> {
    const selected = workspaceState;
    if (!selected || workspaceLoading) return false;
    const request = ++workspaceRequest;
    workspaceLoading = true;
    workspaceError = null;
    renderWorkspaceExplorer();
    try {
      const refreshed = await api.refreshWorkspace(selected.id);
      if (request !== workspaceRequest || workspaceState?.id !== selected.id) return false;
      workspaceState = refreshed;
      const graph = await loadPrograma(refreshed);
      if (request !== workspaceRequest) return false;
      adoptPrograma(graph);
      workspaceError = null;
      renderWorkspaceExplorer();
      setStatus(`Projeto atualizado: ${refreshed.name}`, "ok");
      return true;
    } catch (error) {
      if (request === workspaceRequest) {
        workspaceError = String(error);
        renderWorkspaceExplorer();
        setStatus(String(error), "error");
      }
      return false;
    } finally {
      if (request === workspaceRequest) {
        workspaceLoading = false;
        renderWorkspaceExplorer();
      }
    }
  }

  async function restoreWorkspaceOnStartup() {
    const request = ++workspaceRequest;
    try {
      const restored = await api.restoreWorkspace();
      if (request !== workspaceRequest || !restored) return;
      workspaceState = restored;
      programa = null;
      selectedWorkspacePath = null;
      expandedWorkspaceFolders.clear();
      host.setExplorerVisible(true);
      const graph = await loadPrograma(restored);
      if (request !== workspaceRequest) return;
      adoptPrograma(graph);
      renderWorkspaceExplorer();
      const rootPath = await api.workspaceRootPath(restored.id);
      host.recentWorkspaces.remember(rootPath, workspaceHasManifest(restored.entries) ? "project" : "folder");
      setStatus(`Última pasta reaberta: ${restored.name}`, "ok");
    } catch (error) {
      if (request === workspaceRequest) setStatus(String(error), "error");
    }
  }

  async function closeWorkspace(projectKey?: string): Promise<boolean> {
    const selected = workspaceState;
    if (!selected || workspaceLoading || programaUpdating) return false;
    if (projectKey === undefined) closingRootId = selected.id;
    workspaceLoading = true;
    workspaceError = null;
    renderWorkspaceExplorer();
    try {
      const result = await closeWorkspaceTabs({
        tabs: host.tabs,
        workspaceId: selected.id,
        projectKey,
        isDirty: host.isDirty,
        save: async (tab) => {
          if (!(await host.flushAutoSave(tab.id))) return false;
          if (!host.isDirty(tab)) return true;
          host.activate(tab.id);
          return tab.workspacePath ? host.saveTab(tab.id) : host.saveAs();
        },
        commit: async () => {
          if (projectKey === undefined) {
            await api.closeWorkspace(selected.id);
            ++workspaceRequest;
            workspaceState = null;
            programa = null;
            selectedWorkspacePath = null;
            selectedWorkspaceFolder = null;
            expandedWorkspaceFolders.clear();
            rootProjectCollapsed = false;
          } else {
            const graph = await api.closeProgramaProject(selected.id, projectKey);
            adoptPrograma(graph);
            expandedWorkspaceFolders.delete(programaProjectPath(projectKey));
            if (programaProjectForPath(graph, selectedWorkspacePath ?? "")?.key === projectKey) {
              selectedWorkspaceFolder = null;
              selectedWorkspacePath = null;
            }
          }
        },
      });
      if (!result) return false;
      const { closing, remaining } = result;
      for (const tab of closing) host.cancelAutoSave(tab.id);
      host.replaceTabs(remaining);
      const next = remaining.find((tab) => tab.id === host.activeId()) ?? remaining[remaining.length - 1];
      host.activate(next?.id ?? host.homeId);
      host.setExplorerVisible(true);
      host.renderTabs();
      setStatus(
        projectKey === undefined ? `Trabalho fechado: ${selected.name}` : `Projeto fechado: ${projectKey}`,
        "ok",
      );
      return true;
    } catch (error) {
      workspaceError = String(error);
      setStatus(String(error), "error");
      return false;
    } finally {
      closingRootId = undefined;
      workspaceLoading = false;
      renderWorkspaceExplorer();
    }
  }

  /** A aba de visualização do arquivo vira uma aba comum. */
  function keepOpen(path: string) {
    const tab = host
      .tabs()
      .find((candidate) => candidate.workspaceId === workspaceState?.id && candidate.workspacePath === path);
    if (!tab?.preview) return;
    tab.preview = false;
    host.renderTabs();
  }

  /** Mostra o arquivo no Explorador: abre as pastas acima dele e o seleciona. */
  function reveal(workspaceId: string | undefined, path: string) {
    if (!workspaceState || workspaceId !== workspaceState.id) return;
    selectedWorkspacePath = path;
    for (const folder of workspaceParentFolders(path)) expandedWorkspaceFolders.add(folder);
    const project = programaProjectForPath(programa, path);
    if (project) expandedWorkspaceFolders.add(programaProjectPath(project.key));
    rootProjectCollapsed = false;
    host.setExplorerVisible(true);
    renderWorkspaceExplorer();
    const row =
      $("workspace-tree").querySelector<HTMLButtonElement>(`[data-path="${CSS.escape(path)}"]`) ??
      $("workspace-tree").querySelector<HTMLButtonElement>('.is-selected, [aria-selected="true"]');
    row?.scrollIntoView({ block: "nearest" });
    row?.focus();
  }

  async function openWorkspaceFile(entry: WorkspaceFile, options: { preview?: boolean } = {}) {
    if (!workspaceState || workspaceState.id === closingRootId) return;
    await host.fileEdits.run({ workspaceId: workspaceState.id, workspacePath: entry.path }, () =>
      openAvailableWorkspaceFile(entry, options),
    );
  }

  async function openAvailableWorkspaceFile(entry: WorkspaceFile, options: { preview?: boolean }) {
    const selected = workspaceState;
    if (!selected) return;
    const kind = workspaceFileKind(entry.path);
    if (!kind) return;
    const project = programaProjectForPath(programa, entry.path);
    if (project?.closed) return;
    if (project) {
      expandedWorkspaceFolders.add(programaProjectPath(project.key));
      for (const parent of workspaceParentFolders(entry.path)) expandedWorkspaceFolders.add(parent);
    }
    if (kind === "exercise") {
      const existingExercise = host
        .tabs()
        .find((tab) => tab.workspaceId === selected.id && tab.workspaceExercisePath === entry.path);
      if (existingExercise) {
        host.activate(existingExercise.id);
        return;
      }
      const loaded = await api.readWorkspaceFile(selected.id, entry.path);
      if (workspaceState?.id !== selected.id) return;
      const summary = await api.inspectFerroExercise(loaded.source);
      if (workspaceState?.id !== selected.id) return;
      const exerciseDoc = ferroExerciseDocument(
        summary,
        summary.title || loaded.path.split("/").pop() || entry.name,
        loaded.source,
      );
      host.openExercise(exerciseDoc, {
        id: selected.id,
        path: loaded.relativePath,
        preferenceKey: selected.preferenceKey,
        projectKey: project?.key,
        exercise: true,
      });
      setStatus(`Exercício aberto: ${entry.path}`, "ok");
      return;
    }

    const existing = host.tabs().find((tab) => tab.workspaceId === selected.id && tab.workspacePath === entry.path);
    if (existing) {
      if (!options.preview && existing.preview) existing.preview = false;
      host.activate(existing.id);
      return;
    }
    // Só uma aba de visualização: a nova toma o lugar da anterior, se ela não foi editada.
    const previous = options.preview ? host.tabs().find((tab) => tab.preview && !host.isDirty(tab)) : undefined;
    const loaded = await api.readWorkspaceFile(selected.id, entry.path);
    if (workspaceState?.id !== selected.id) return;
    const current = host.activeTab();
    if (current && !current.path && !current.exampleName && !host.isDirty(current) && host.tabs().length === 1) {
      host.replaceTabs([]);
    }
    const tab = host.openWorkspaceSource(loaded.source, loaded.path, {
      id: selected.id,
      path: loaded.relativePath,
      preferenceKey: selected.preferenceKey,
      projectKey: project?.key,
    });
    tab.workspacePath = loaded.relativePath;
    if (options.preview) tab.preview = true;
    if (previous) {
      const others = host.tabs().filter((candidate) => candidate !== tab);
      const index = others.indexOf(previous);
      if (index >= 0) {
        others.splice(index, 1, tab);
        host.replaceTabs(others);
        host.renderTabs();
      }
    }
    if (tab.language === "rust") {
      void api
        .workspaceCargoProjectAvailable(selected.id, loaded.relativePath)
        .then((available) => {
          tab.cargoProject = available;
          host.cargoProjectDetected(tab, true);
        })
        .catch((error: unknown) => {
          tab.cargoProject = false;
          console.error("Não foi possível verificar Cargo.toml:", error);
          host.cargoProjectDetected(tab, false);
        });
    }
    setStatus(`Aberto: ${entry.path}`, "ok");
  }

  async function convertScreen(screen: ScreenEntry) {
    const workspace = workspaceState;
    if (!workspace) return;
    const paths = screen.entries.map((file) => file.path);
    const openTabs = host.tabs().filter((tab) => paths.some((path) => isOpenIn(tab, workspace.id, path)));
    const previousActive = host.activeId();
    for (const path of paths) {
      const preparation = await prepareWorkspaceRename({
        tabs: openTabs,
        sourcePath: path,
        isDirty: host.isDirty,
        confirmSave: () =>
          ask(`A tela ${screen.name} tem alterações não salvas. Salvar antes de mover os arquivos?`, {
            title: "Pôr a tela na pasta",
            kind: "warning",
            okLabel: "Salvar e mover",
            cancelLabel: "Cancelar",
          }),
        saveTab,
      });
      host.activate(previousActive);
      if (preparation === "cancelled") return;
      if (preparation === "save-failed") {
        setStatus("Não foi possível salvar. A tela não foi movida.", "error");
        return;
      }
    }
    try {
      const converted = await api.convertWorkspaceScreen(workspace.id, screen.design.path);
      if (workspaceState?.id !== workspace.id) return;
      for (const move of converted.moved) {
        applyWorkspaceRenameToTabs(openTabs, move.from, move.to);
      }
      host.renderTabs();
      workspaceState = converted.listing;
      selectedWorkspacePath = converted.designPath;
      renderWorkspaceExplorer();
      setStatus(`Tela ${screen.name} agora está na pasta ${screen.name}.tela`, "ok");
    } catch (error) {
      setStatus(String(error).replace(/^Error: /, ""), "error");
    }
  }

  /** Abre a pasta quando não há workspace; senão mostra ou oculta o explorador. */
  function toggleExplorer() {
    if (!workspaceState) {
      void openWorkspaceFolder();
      return;
    }
    host.setExplorerVisible(Boolean($("workspace-explorer").hidden));
  }

  $("home-open-folder").onclick = () => void openWorkspaceFolder();
  $("home-open-project").onclick = () => void openWorkspaceProject();
  $("workspace-view-programa").onclick = () => setExplorerView("programa");
  $("workspace-view-pastas").onclick = () => setExplorerView("pastas");
  dialogs = createWorkspaceDialogs({
    getWorkspaceState: () => workspaceState,
    setWorkspaceState: (next) => {
      workspaceState = next;
    },
    getPrograma: () => programa,
    adoptPrograma,
    getWorkspaceLoading: () => workspaceLoading,
    getSelectedWorkspacePath: () => selectedWorkspacePath,
    setSelectedWorkspacePath: (path) => {
      selectedWorkspacePath = path;
    },
    getSelectedWorkspaceFolder: () => selectedWorkspaceFolder,
    setSelectedWorkspaceFolder: (folder) => {
      selectedWorkspaceFolder = folder;
    },
    clearExpandedFolders: () => expandedWorkspaceFolders.clear(),
    addExpandedFolder: (folder) => expandedWorkspaceFolders.add(folder),
    setWorkspaceError: (error) => {
      workspaceError = error;
    },
    nextRequest: () => ++workspaceRequest,
    isCurrentRequest: (request) => request === workspaceRequest,
    setExportPending: (pending) => {
      workspaceExportPending = pending;
    },
    isExportPending: () => workspaceExportPending,
    renderExplorer: renderWorkspaceExplorer,
    setExplorerVisible: (visible) => host.setExplorerVisible(visible),
    loadPrograma,
    refreshWorkspace,
    workspaceHasManifest,
    rememberRecent: (path, kind) => host.recentWorkspaces.remember(path, kind),
    openWorkspaceFile,
    screenOpened: host.screenOpened,
    activeProjectKey,
    createFileOptions: () => {
      const project = workspaceProjectForFolder(programa, selectedWorkspaceFolder);
      return workspaceCreateFileOptions(project?.kind);
    },
    tabs: () => host.tabs(),
    replaceTabs: (tabs) => host.replaceTabs(tabs),
    activeId: () => host.activeId(),
    homeId: host.homeId,
    activate: (id) => host.activate(id),
    isDirty: (tab) => host.isDirty(tab),
    saveTab,
    reloadTab: (tab, source) => host.reloadTab(tab, source),
    cancelAutoSave: (tabId) => host.cancelAutoSave(tabId),
    renderTabs: () => host.renderTabs(),
  });
  $("btn-explorer").onclick = toggleExplorer;
  const titlebarWorkspace = document.querySelector<HTMLButtonElement>("#titlebar-workspace");
  if (titlebarWorkspace) titlebarWorkspace.onclick = toggleExplorer;

  bindWorkspaceTreeKeyboard(
    $("workspace-tree"),
    (collapsed) => {
      rootProjectCollapsed = collapsed;
    },
    (path, expanded) => {
      if (expanded) expandedWorkspaceFolders.add(path);
      else expandedWorkspaceFolders.delete(path);
    },
    renderWorkspaceExplorer,
  );

  return {
    render: renderWorkspaceExplorer,
    renderProgramaControls,
    activeProjectKey,
    addReferenceForTab,
    currentPrograma() {
      const initial = programaStart();
      return workspaceState && programa && initial ? { workspaceId: workspaceState.id, programa, initial } : null;
    },
    namespacesForTab(tab: Tab | undefined) {
      if (!workspaceState || !tab || tab.workspaceId !== workspaceState.id) return [];
      const project = tab.workspacePath && programaProjectForPath(programa, tab.workspacePath);
      return programaNamespaces(programa, project ? project.key : undefined);
    },
    handlesPrograma(tab: Tab) {
      if (tab.exercise || tab.language === "rust") return false;
      return Boolean(
        tab.projectKey ||
          tab.workspacePath?.toLowerCase().endsWith(".programa") ||
          (tab.workspaceId === workspaceState?.id &&
            tab.workspacePath &&
            programaProjectForPath(programa, tab.workspacePath)),
      );
    },
    inspectPrograma(tab: Tab | undefined, source: string) {
      if (!tab?.workspaceId || !tab.workspacePath) return Promise.resolve(null);
      if (
        !tab.projectKey &&
        !tab.workspacePath.toLowerCase().endsWith(".programa") &&
        (tab.workspaceId !== workspaceState?.id || !hasProgramaManifest(workspaceState.entries))
      )
        return Promise.resolve(null);
      return api.inspectPrograma(tab.workspaceId, tab.workspacePath, source);
    },
    showInitial: async () => {
      const project = programaStart();
      if (project) await openProgramaProject(project.key);
    },
    restore: restoreWorkspaceOnStartup,
    openFolder: openWorkspaceFolder,
    close: closeWorkspace,
    isClosingRootTab: (tab: Tab) => closingRootId !== undefined && tab.workspaceId === closingRootId,
    kind(): "folder" | "project" | "programa" | null {
      if (!workspaceState || workspaceLoading) return null;
      if (hasProgramaManifest(workspaceState.entries)) return "programa";
      return workspaceHasManifest(workspaceState.entries) ? "project" : "folder";
    },
    openRecent,
    toggleExplorer,
    reveal,
    /** Diálogo *Nova tela* (ADR 0018, Emenda 6). */
    newScreen: dialogs.openScreenCreateDialog,
    /** Abre o diálogo "Novo projeto desktop" já com um projeto de exemplo. */
    newDesktopProject(example: { id: string; name: string; kind?: api.ProjectKind }) {
      dialogs.openDesktopProjectDialog(example);
    },
    /** Arquivos diretamente dentro de uma pasta do workspace aberto ("" é a raiz). */
    filesIn(workspaceId: string | undefined, folder: string): string[] {
      if (workspaceId !== workspaceState?.id) return [];
      const prefix = folder ? `${folder}/` : "";
      return collectWorkspaceFiles(workspaceState?.entries ?? [])
        .map((file) => file.path)
        .filter((path) => path.startsWith(prefix) && !path.slice(prefix.length).includes("/"));
    },
    /** Todos os caminhos de arquivo do workspace, inclusive subpastas. */
    allFiles(workspaceId: string | undefined): string[] {
      if (workspaceId !== workspaceState?.id) return [];
      return collectWorkspaceFiles(workspaceState?.entries ?? []).map((file) => file.path);
    },
    /** Se o arquivo existe no workspace aberto. */
    hasFile(workspaceId: string | undefined, path: string): boolean {
      return (
        workspaceId === workspaceState?.id &&
        collectWorkspaceFiles(workspaceState?.entries ?? []).some((file) => file.path === path)
      );
    },
    /**
     * Cria um arquivo vazio no workspace aberto (`relativePath` com subpasta,
     * se houver) e o abre numa aba; falso se o workspace mudou.
     */
    async createFile(workspaceId: string | undefined, relativePath: string): Promise<boolean> {
      const selected = workspaceState;
      if (!selected || workspaceId !== selected.id) return false;
      const slash = relativePath.lastIndexOf("/");
      const folder = slash >= 0 ? relativePath.slice(0, slash) : undefined;
      const fileName = relativePath.slice(slash + 1);
      const refreshed = await api.createWorkspaceFile(selected.id, fileName, folder);
      if (workspaceState?.id !== selected.id) return false;
      workspaceState = refreshed;
      workspaceError = null;
      selectedWorkspacePath = relativePath;
      for (const parent of workspaceParentFolders(relativePath)) expandedWorkspaceFolders.add(parent);
      for (const screen of screensContaining(groupScreens(refreshed.entries), relativePath))
        expandedWorkspaceFolders.add(screen);
      renderWorkspaceExplorer();
      const created = collectWorkspaceFiles(refreshed.entries).find((entry) => entry.path === relativePath);
      if (!created) return false;
      await openWorkspaceFile(created);
      return true;
    },
    /** Abre um arquivo do workspace aberto pelo caminho relativo; falso se ele não existir. */
    async openFile(workspaceId: string | undefined, path: string): Promise<boolean> {
      if (workspaceId !== workspaceState?.id) return false;
      const entry = collectWorkspaceFiles(workspaceState?.entries ?? []).find((file) => file.path === path);
      if (!entry) return false;
      const project = programaProjectForPath(programa, path);
      if (project?.closed && !(await updatePrograma((id) => api.showProgramaProject(id, project.key)))) return false;
      await openWorkspaceFile(entry);
      const active = host.activeTab();
      return active !== undefined && isOpenIn(active, workspaceId, path);
    },
    /** Marca o arquivo como selecionado na árvore, se pertencer ao workspace aberto. */
    select(workspaceId: string | undefined, path: string | undefined) {
      if (workspaceId === workspaceState?.id && path) {
        selectedWorkspacePath = path;
        renderWorkspaceExplorer();
      }
    },
  };
}
