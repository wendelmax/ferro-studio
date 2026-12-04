import { icon } from "../icons.ts";
// Explorador do workspace: árvore de arquivos, abrir e restaurar pasta, e os
// diálogos de criar, renomear, excluir e exportar arquivos.

import { ask, open as openDialog } from "@tauri-apps/plugin-dialog";
import type { createFileEdits } from "../files/file-edits";
import * as api from "../api";
import type { RecentWorkspaceEntry, RecentWorkspaceKind } from "../files/recent-workspaces";
import { ALL_FILE_KINDS, describeExtensions } from "../file-formats.ts";
import { $ } from "../dom";
import { ferroExerciseDocument } from "../exercise-opening";
import type { ExerciseDocument } from "../exercises";
import { setStatus } from "../shell/status";
import type { ContextMenuEntry } from "../shell/context-menu.ts";
import type { Tab, WorkspaceFileRef } from "../state/tab";
import { applyWorkspaceRenameToTabs, deleteWorkspaceFileFlow, prepareWorkspaceRename } from "../workspace-file-actions";
import {
  collectWorkspaceFiles,
  flattenWorkspaceEntries,
  explorerTree,
  groupScreens,
  isExplorerBranch,
  PROGRAMA_ROOT_PATH,
  PROJECT_ROOT_PATH,
  programaProjectForPath,
  programaProjectPath,
  screenOfFolder,
  screensContaining,
  workspaceFileKind,
  workspaceParentFolders,
  workspaceRenameFileName,
  workspaceSourceFileName,
  workspaceSubfolderPath,
  validateDesktopProjectName,
  workspaceCloseScope,
  explorerFolderTree,
  explorerIconName,
  explorerIconTone,
  parseExplorerView,
  EXPLORER_VIEW_KEY,
  type ExplorerView,
  type ExplorerEntry,
  closeWorkspaceTabs,
  type ScreenEntry,
  type ProgramaInfo,
  programaNamespaces,
  workspaceProjectBadge,
  workspaceProjectForFolder,
  workspaceCreateFileOptions,
  desktopProjectLibraryChoices,
  projectStartFile,
  type WorkspaceEntry,
} from "../workspace-explorer";
import { workspaceExportStatus } from "../workspace-export-state";
import { projectFolderOf } from "../designer/screen-files";
import type { ContextualHelpLevel } from "../contextual-guidance";
import { workspaceContextMenuEntries, type WorkspaceContextActions } from "./context-menu.ts";

type WorkspaceFile = Extract<WorkspaceEntry, { kind: "file" }>;
export const GAME_CARGO_RUN_HINT = "Executar como Rust pelo workspace Cargo não está disponível quando a partida é Jogo. Use a VM do Ferro.";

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
  let workspaceFileCreationPending = false;
  let desktopProjectCreationPending = false;
  let screenCreationPending = false;
  let workspaceExportPending = false;
  let workspaceRenameTarget: WorkspaceFile | null = null;
  let workspaceRenamePending = false;
  let workspaceDeleteTarget: WorkspaceFile | null = null;
  let workspaceDeletePending = false;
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

  const dialogOpeners = new WeakMap<HTMLDialogElement, HTMLElement>();
  function captureDialogOpener(dialog: HTMLDialogElement) {
    dialogOpeners.delete(dialog);
    const opener = document.activeElement;
    if (opener instanceof HTMLElement) dialogOpeners.set(dialog, opener);
    dialog.returnValue = "";
  }
  function restoreDialogOpener(dialog: HTMLDialogElement, successValue: string) {
    if (dialog.returnValue !== successValue) dialogOpeners.get(dialog)?.focus();
    dialogOpeners.delete(dialog);
  }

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
    selectOptions($<HTMLSelectElement>("programa-reopen"), [
      { value: "", label: "Escolha o projeto…" },
      ...closed.map((project) => ({ value: project.key, label: project.key })),
    ], "");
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
    if (entry.kind === "folder") return entry.path === PROJECT_ROOT_PATH || entry.path === PROGRAMA_ROOT_PATH ? null : entry.path;
    const parents = workspaceParentFolders(entry.path);
    return parents.length ? parents[parents.length - 1] : null;
  }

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
        openWorkspaceCreateDialog();
      };
      actions.createScreen = () => {
        selectedWorkspaceFolder = contextFolder(entry);
        openScreenCreateDialog();
      };
    }
    if (entry.kind === "file") {
      actions.rename = () => openWorkspaceRenameDialog(entry);
      actions.delete = () => openWorkspaceDeleteDialog(entry);
    }
    if (entry.kind === "screen") {
      actions.rename = () => openScreenRenameDialog(entry);
      if (!entry.folder) actions.convert = () => void convertScreen(entry);
    }
    if (entry.kind === "folder") actions.toggle = () => button.click();
    if (entry.kind === "folder" && entry.path === PROJECT_ROOT_PATH) actions.close = () => void closeWorkspace();
    if (entry.kind === "programa") actions.close = () => void closeWorkspace();
    if (entry.kind === "project") actions.close = () => void closeWorkspace(entry.info.key);
    if (entry.kind === "references") actions.addReference = () => chooseReference(entry.projectKey);
    if (entry.kind === "reference") actions.removeReference = () => void changeReference(entry.projectKey, entry.name, false);
    return actions;
  }

  function renderWorkspaceExplorer() {
    $("workspace-explorer").setAttribute("aria-busy", String(workspaceLoading));
    const tree = $<HTMLUListElement>("workspace-tree");
    const message = $("workspace-tree-state");
    const name = $("workspace-name");
    const openButtons = [$<HTMLButtonElement>("home-open-project"), $<HTMLButtonElement>("home-open-folder"), $<HTMLButtonElement>("workspace-open-folder")];
    openButtons.forEach((button) => { button.disabled = workspaceLoading; });
    $<HTMLButtonElement>("workspace-refresh").disabled = !workspaceState || workspaceLoading;
    $<HTMLButtonElement>("workspace-export").disabled = !workspaceState || workspaceLoading || workspaceExportPending;
    $<HTMLButtonElement>("workspace-new-file").disabled = !workspaceState || workspaceLoading;
    $<HTMLButtonElement>("workspace-new-screen").disabled = !workspaceState || workspaceLoading;
    $<HTMLButtonElement>("workspace-library").disabled = !workspaceState || workspaceLoading;
    name.hidden = !workspaceState;
    name.textContent = workspaceState?.name ?? "";
    const titlebarWorkspaceName = document.querySelector<HTMLElement>("#titlebar-workspace-name");
    if (titlebarWorkspaceName) titlebarWorkspaceName.textContent = workspaceState?.name ?? "Sem projeto";
    const titlebarWorkspaceBtn = document.querySelector<HTMLButtonElement>("#titlebar-workspace");
    if (titlebarWorkspaceBtn) {
      titlebarWorkspaceBtn.title = workspaceState
        ? `Projeto aberto: ${workspaceState.name} (clique para alternar o Explorador)`
        : "Abrir pasta de projeto ou alternar o Explorador (Ctrl+Shift+E)";
    }

    renderProgramaControls();
    $("workspace-view").hidden = !workspaceState;
    $("workspace-view-programa").setAttribute("aria-pressed", String(explorerView === "programa"));
    $("workspace-view-pastas").setAttribute("aria-pressed", String(explorerView === "pastas"));
    const explorerEntries = explorerView === "pastas"
      ? explorerFolderTree(workspaceState?.entries ?? [])
      : explorerTree(workspaceState?.name ?? "", workspaceState?.entries ?? [], programa);
    if (selectedWorkspacePath) {
      for (const screen of screensContaining(explorerEntries, selectedWorkspacePath)) expandedWorkspaceFolders.add(screen);
    }
    // O nó do projeto da pasta aberta começa aberto, como no Visual Studio.
    const expanded = new Set(expandedWorkspaceFolders);
    if (!rootProjectCollapsed) expanded.add(programa ? PROGRAMA_ROOT_PATH : PROJECT_ROOT_PATH);
    const rows = flattenWorkspaceEntries(explorerEntries, expanded);
    tree.setAttribute("aria-label", workspaceState ? `Arquivos em ${workspaceState.name}` : "Arquivos do projeto");
    const items = rows.map(({ entry, depth, position, setSize }) => {
      const item = document.createElement("li");
      item.setAttribute("role", "none");
      const button = document.createElement("button");
      const isScreen = entry.kind === "screen";
      const isFolder = isExplorerBranch(entry);
      const isExpanded = isFolder && expanded.has(entry.path);
      const project = entry.kind === "folder" || entry.kind === "project" ? entry.project
        : entry.kind === "programa" ? entry.manifest : undefined;
      const marker = document.createElement("span");
      marker.className = "workspace-tree-marker";
      marker.setAttribute("aria-hidden", "true");
      // A seta de abrir e fechar fica antes do ícone, como no Solution Explorer.
      if (isFolder) marker.replaceChildren(icon(isExpanded ? "chevron-down" : "chevron-right"));
      const glyph = icon(explorerIconName(entry, isExpanded));
      glyph.classList.add("workspace-tree-icon", `tone-${explorerIconTone(entry)}`);
      const label = document.createElement("span");
      label.className = "workspace-tree-label";
      label.textContent = entry.name;
      button.type = "button";
      button.className = `workspace-tree-item${isFolder ? " is-folder" : " is-file"}${isScreen ? " is-screen" : ""}${project ? " is-project" : ""}`;
      button.dataset.path = entry.path;
      button.dataset.depth = String(depth);
      button.setAttribute("role", "treeitem");
      button.setAttribute("aria-level", String(depth + 1));
      button.setAttribute("aria-posinset", String(position));
      button.setAttribute("aria-setsize", String(setSize));
      button.setAttribute("aria-selected", String(
        isScreen ? selectedWorkspacePath === entry.design.path : !isFolder && selectedWorkspacePath === entry.path,
      ));
      button.style.paddingInlineStart = "8px";
      if (entry.kind === "screen") {
        // Nó de tela: abre o desenho e mostra o .design e o .fer dentro dele.
        const screen = entry;
        button.setAttribute("aria-expanded", String(isExpanded));
        button.setAttribute("aria-label", `${screen.name}, tela${screen.code ? " com código" : " sem código"}${isExpanded ? ", expandida" : ", recolhida"}`);
        button.title = screen.code
          ? `Tela ${screen.name}: ${screen.design.name} (desenho) e ${screen.code.name} (código)`
          : `Tela ${screen.name}: ${screen.design.name} (desenho); o código é criado no primeiro evento`;
        if (screen.folder) button.title += ` · pasta ${screen.folder.split("/").pop()}`;
        button.onclick = () => {
          selectedWorkspacePath = screen.design.path;
          // Arquivos novos vão para a pasta do projeto, não para dentro da pasta da tela.
          const parents = workspaceParentFolders(screen.folder ?? screen.design.path);
          selectedWorkspaceFolder = parents.length ? parents[parents.length - 1] : null;
          expandedWorkspaceFolders.add(screen.path);
          renderWorkspaceExplorer();
          void openWorkspaceFile(screen.design, { preview: true }).then(() => host.screenOpened?.()).catch((error) => {
            workspaceError = String(error);
            renderWorkspaceExplorer();
            setStatus(String(error), "error");
          });
        };
      } else if (isFolder) {
        button.setAttribute("aria-expanded", String(isExpanded));
        const labelKind = entry.kind === "programa" ? "programa" : entry.kind === "references" ? "referências" : project ? "projeto" : "pasta";
        button.setAttribute("aria-label", `${entry.name}, ${labelKind}${isExpanded ? ", expandido" : ", recolhido"}`);
        if (entry.kind === "project") button.title = `${entry.info.displayName} (${entry.info.manifestPath})`;
        else if (project) button.title = `${labelKind} ${entry.name} (${project.name})`;
        button.onclick = () => {
          if (entry.path === PROJECT_ROOT_PATH || entry.path === PROGRAMA_ROOT_PATH) {
            selectedWorkspaceFolder = null;
            rootProjectCollapsed = !rootProjectCollapsed;
            renderWorkspaceExplorer();
            tree.querySelector<HTMLButtonElement>(`[data-path="${CSS.escape(entry.path)}"]`)?.focus();
            return;
          }
          selectedWorkspaceFolder = entry.kind === "project" ? entry.info.folder || null
            : entry.kind === "references" ? programa?.projects.find((project) => project.key === entry.projectKey)?.folder || null : entry.path;
          if (expandedWorkspaceFolders.has(entry.path)) expandedWorkspaceFolders.delete(entry.path);
          else expandedWorkspaceFolders.add(entry.path);
          renderWorkspaceExplorer();
          tree.querySelector<HTMLButtonElement>(`[data-path="${CSS.escape(entry.path)}"]`)?.focus();
        };
      } else if (entry.kind === "reference") {
        button.setAttribute("aria-label", `${entry.name}, projeto referenciado`);
        button.onclick = () => void openProgramaProject(entry.name);
      } else {
        button.setAttribute("aria-label", `${entry.name}, arquivo`);
        button.onclick = () => {
          selectedWorkspacePath = entry.path;
          const parents = workspaceParentFolders(entry.path);
          selectedWorkspaceFolder = parents.length ? parents[parents.length - 1] : null;
          renderWorkspaceExplorer();
          void openWorkspaceFile(entry, { preview: true }).catch((error) => {
            workspaceError = String(error);
            renderWorkspaceExplorer();
            setStatus(String(error), "error");
          });
        };
      }
      // Clique simples abre em visualização; dois cliques mantêm a aba (VS Code).
      const keepPath = entry.kind === "screen" ? entry.design.path : entry.kind === "file" ? entry.path : null;
      if (keepPath) button.ondblclick = () => keepOpen(keepPath);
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
      button.append(marker, glyph, label);
      if (isScreen || project) {
        const badge = document.createElement("span");
        badge.className = "workspace-tree-badge";
        badge.textContent = entry.kind === "programa" ? "programa"
          : entry.kind === "project" ? workspaceProjectBadge(entry.info) : project ? "projeto" : "tela";
        badge.setAttribute("aria-hidden", "true");
        button.append(badge);
      }
      if (project) button.setAttribute("aria-selected", String(selectedWorkspacePath === project.path));
      const row = document.createElement("div");
      row.className = "workspace-tree-row";
      let projectActions: HTMLDivElement | null = null;
      if (project) {
        // O .projeto não aparece como arquivo: abre pelas propriedades do projeto.
        const actions = document.createElement("div");
        actions.className = "workspace-file-actions";
        const properties = document.createElement("button");
        properties.type = "button";
        properties.textContent = "⚙";
        properties.title = `Propriedades do ${entry.kind === "programa" ? "programa" : "projeto"} (${project.name})`;
        properties.setAttribute("aria-label", properties.title);
        properties.dataset.action = "workspace-project-properties";
        properties.onclick = (event) => {
          event.stopPropagation();
          selectedWorkspacePath = project.path;
          renderWorkspaceExplorer();
          void openWorkspaceFile(project).catch((error) => setStatus(String(error), "error"));
        };
        actions.append(properties);
        if (entry.kind === "project") actions.append(treeAction("×", workspaceCloseScope(true, entry.info.key),
          async () => { await closeWorkspace(entry.info.key); }));
        if (entry.kind === "programa" && programa?.projects.some((project) => project.isInitial && project.kind === "game")) {
          actions.append(treeAction("↗", "Exportar jogo para WebAssembly", host.exportProgramaWeb));
        }
        projectActions = actions;
      }
      row.style.paddingInlineStart = `${depth * 16}px`;
      row.append(button);
      if (projectActions) row.append(projectActions);
      if (entry.kind === "references" || entry.kind === "reference") {
        const actions = document.createElement("div");
        actions.className = "workspace-file-actions";
        actions.append(entry.kind === "references"
          ? treeAction("＋", `Adicionar referência a ${entry.projectKey}`, () => chooseReference(entry.projectKey))
          : treeAction("−", `Remover referência a ${entry.name}`, () => changeReference(entry.projectKey, entry.name, false)));
        row.append(actions);
      }
      if (entry.kind === "screen") {
        const actions = document.createElement("div");
        actions.className = "workspace-file-actions";
        const rename = document.createElement("button");
        rename.type = "button";
        rename.textContent = "✎";
        rename.title = `Renomear a tela ${entry.name}`;
        rename.setAttribute("aria-label", rename.title);
        rename.dataset.action = "workspace-rename-screen";
        rename.onclick = (event) => {
          event.stopPropagation();
          openScreenRenameDialog(entry);
        };
        actions.append(rename);
        row.append(actions);
      }
      if (entry.kind === "screen" && !entry.folder) {
        // Tela solta (antes da Emenda 6): oferece pôr os dois arquivos na pasta Nome.tela.
        const actions = row.querySelector<HTMLDivElement>(".workspace-file-actions") ?? document.createElement("div");
        actions.className = "workspace-file-actions";
        const convert = document.createElement("button");
        convert.type = "button";
        convert.textContent = "⇲";
        convert.title = `Pôr a tela ${entry.name} na pasta ${entry.name}.tela`;
        convert.setAttribute("aria-label", convert.title);
        convert.dataset.action = "workspace-convert-screen";
        convert.onclick = (event) => {
          event.stopPropagation();
          void convertScreen(entry);
        };
        actions.append(convert);
        row.append(actions);
      }
      if (entry.kind === "file") {
        const actions = document.createElement("div");
        actions.className = "workspace-file-actions";
        const renameButton = document.createElement("button");
        renameButton.type = "button";
        renameButton.textContent = "✎";
        renameButton.title = `Renomear ${entry.name}`;
        renameButton.setAttribute("aria-label", `Renomear ${entry.name}`);
        renameButton.dataset.action = "workspace-rename-file";
        renameButton.onclick = (event) => {
          event.stopPropagation();
          openWorkspaceRenameDialog(entry);
        };
        actions.append(renameButton);
        const deleteButton = document.createElement("button");
        deleteButton.type = "button";
        deleteButton.textContent = "🗑";
        deleteButton.title = `Excluir ${entry.name}`;
        deleteButton.setAttribute("aria-label", `Excluir ${entry.name}`);
        deleteButton.dataset.action = "workspace-delete-file";
        deleteButton.onclick = (event) => {
          event.stopPropagation();
          openWorkspaceDeleteDialog(entry);
        };
        actions.append(deleteButton);
        actions.dataset.testid = "file-actions";
        row.append(actions);
      }
      item.append(row);
      return item;
    });
    tree.replaceChildren(...items);
    tree.hidden = rows.length === 0;

    if (workspaceLoading) {
      message.textContent = "Abrindo pasta…";
      message.hidden = false;
    } else if (workspaceError) {
      message.textContent = workspaceError;
      message.hidden = false;
    } else if (!workspaceState) {
      message.textContent = "Nenhum projeto aberto.";
      message.hidden = false;
    } else if (rows.length === 0) {
      message.textContent = `Esta pasta não contém arquivos ${describeExtensions(ALL_FILE_KINDS, "ou")}.`;
      message.hidden = false;
    } else {
      message.textContent = "";
      message.hidden = true;
    }

    const guidance = $("workspace-tree-guidance");
    const guidanceLevel = host.contextualGuidance.level();
    const showGuidance = !workspaceLoading && !workspaceError && !workspaceState &&
      guidanceLevel !== "off" && !host.contextualGuidance.isDismissed("explorer-empty");
    guidance.hidden = !showGuidance;
    $("workspace-tree-guidance-summary").textContent = guidanceLevel === "complete"
      ? "Abra uma pasta para ver os arquivos e as telas do projeto aqui."
      : "Abra uma pasta para ver os arquivos do projeto.";
    $("workspace-tree-guidance-tip").hidden = !showGuidance || guidanceLevel !== "complete";
  }

  $("workspace-tree-guidance-dismiss").addEventListener("click", () => {
    host.contextualGuidance.dismiss("explorer-empty");
    renderWorkspaceExplorer();
  });

  /** Abre o projeto pelo `.projeto` e já abre a tela ou o programa principal dele. */
  function treeAction(text: string, label: string, action: () => void | Promise<void>) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = text;
    button.title = label;
    button.setAttribute("aria-label", label);
    button.onclick = (event) => {
      event.stopPropagation();
      void action();
    };
    return button;
  }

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
    if (project.closed && !await updatePrograma((id) => api.showProgramaProject(id, key))) return;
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
    const candidates = (programa?.projects ?? []).filter((item) =>
      item.key !== projectKey && !project.references.includes(item.key)
      && (project.kind !== "library" || item.kind === "library")
      && (project.purpose !== "logic" || item.purpose !== "game")
      && (project.purpose !== "resources" || item.purpose === "logic"));
    if (!candidates.length) {
      setStatus("Não há outro projeto elegível para referenciar.", "error");
      return;
    }
    referenceTarget = projectKey;
    const select = $<HTMLSelectElement>("programa-reference-target");
    selectOptions(select, candidates.map((item) => ({ value: item.key, label: `${item.key} — ${item.displayName}` })), candidates[0].key);
    $<HTMLDialogElement>("programa-reference-dialog").showModal();
    select.focus();
  }

  async function changeReference(projectKey: string, reference: string, add: boolean) {
    const manifestPath = programa?.projects.find((item) => item.key === projectKey)?.manifestPath;
    if (!manifestPath) return;
    await updatePrograma(async (id) => {
      const root = await api.workspaceRootPath(id);
      const target = { workspaceId: id, workspacePath: manifestPath, path: `${root.replace(/[\\/]$/, "")}/${manifestPath}` };
      return host.fileEdits.editManifest(target, {
        tabs: host.tabs,
        isDirty: host.isDirty,
        mutate: () => add
          ? api.addProgramaReference(id, projectKey, reference, target.workspacePath)
          : api.removeProgramaReference(id, projectKey, reference, target.workspacePath),
        refresh: host.reloadManifestTab,
        resumeAutoSave: (tab) => host.scheduleAutoSave(tab.id),
      });
    });
  }

  function closeScope() {
    if (!workspaceState) return null;
    return workspaceCloseScope(hasProgramaManifest(workspaceState.entries), undefined, workspaceHasManifest(workspaceState.entries));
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

  /** Projeto de exemplo escolhido na lista de exemplos (`null` para o modelo vazio). */
  let desktopProjectExample: string | null = null;

  /** Diálogo "Novo projeto": tipo e nome, depois o local no seletor do sistema. */
  function openDesktopProjectDialog(example: { id: string; name: string; kind?: api.ProjectKind } | null = null) {
    const dialog = $<HTMLDialogElement>("desktop-project-dialog");
    if (desktopProjectCreationPending || dialog.open) return;
    $<HTMLFormElement>("desktop-project-form").reset();
    programaNameEdited = false;
    desktopProjectExample = example?.id ?? null;
    // O tipo de um projeto de exemplo já está decidido (aplicativo ou jogo).
    $("desktop-project-kind").hidden = Boolean(example);
    if (example) {
      $<HTMLInputElement>("desktop-project-name").value = example.name;
      const kind = example.kind ?? "janelas";
      const radio = document.querySelector<HTMLInputElement>(`input[name="project-kind"][value="${kind}"]`);
      if (radio) radio.checked = true;
    }
    syncDesktopProjectKind();
    showDesktopProjectError(null);
    $<HTMLInputElement>("desktop-project-name").setAttribute("aria-invalid", "false");
    $<HTMLInputElement>("desktop-programa-name").setAttribute("aria-invalid", "false");
    captureDialogOpener(dialog);
    dialog.showModal();
    $<HTMLInputElement>("desktop-project-name").focus();
  }

  /** O nome do programa acompanha o do projeto até a pessoa mudá-lo (como no Visual Studio). */
  let programaNameEdited = false;

  function chosenProjectKind(): "programa" | "console" | "janelas" | "jogo" {
    const chosen = document.querySelector<HTMLInputElement>('input[name="project-kind"]:checked')?.value;
    return chosen === "programa" || chosen === "jogo" || chosen === "console" ? chosen : "janelas";
  }

  /** Aplicativo e jogo nascem num programa: nome do programa e bibliotecas (o jogo já com as duas). */
  function syncDesktopProjectKind() {
    const kind = chosenProjectKind();
    const inPrograma = !desktopProjectExample && kind !== "programa";
    $("desktop-programa-options").hidden = !inPrograma;
    const libraries = desktopProjectLibraryChoices(kind);
    $("desktop-programa-logic-label").hidden = !libraries.logicVisible;
    $<HTMLInputElement>("desktop-programa-logic").checked = libraries.logic;
    $("desktop-programa-resources-label").hidden = !libraries.resourcesVisible;
    $<HTMLInputElement>("desktop-programa-resources").checked = libraries.resources;
    $("desktop-programa-resources-detail").hidden = !libraries.resourcesDetailVisible;
    if (!programaNameEdited) {
      $<HTMLInputElement>("desktop-programa-name").value = $<HTMLInputElement>("desktop-project-name").value;
    }
  }

  function showDesktopProjectError(message: string | null) {
    const error = $("desktop-project-error");
    error.textContent = message ?? "";
    error.hidden = !message;
  }

  async function submitDesktopProjectDialog(event: SubmitEvent) {
    event.preventDefault();
    if (workspaceLoading || desktopProjectCreationPending) return;
    const nameInput = $<HTMLInputElement>("desktop-project-name");
    const programNameInput = $<HTMLInputElement>("desktop-programa-name");
    const name = nameInput.value.trim();
    const kind = chosenProjectKind();
    const inPrograma = !desktopProjectExample && kind !== "programa";
    const programName = programNameInput.value.trim() || name;
    const projectError = validateDesktopProjectName(name);
    const programError = inPrograma ? validateDesktopProjectName(programName) : null;
    nameInput.setAttribute("aria-invalid", String(Boolean(projectError)));
    programNameInput.setAttribute("aria-invalid", String(Boolean(programError)));
    if (projectError || programError) {
      showDesktopProjectError(projectError ?? programError);
      (projectError ? nameInput : programNameInput).focus();
      return;
    }
    const submit = $<HTMLButtonElement>("desktop-project-submit");
    const cancel = $<HTMLButtonElement>("desktop-project-cancel");
    const dialog = $<HTMLDialogElement>("desktop-project-dialog");
    const request = ++workspaceRequest;
    desktopProjectCreationPending = true;
    submit.disabled = true;
    cancel.disabled = true;
    dialog.setAttribute("aria-busy", "true");
    showDesktopProjectError(null);
    let created: Awaited<ReturnType<typeof api.createDesktopProject>> | null;
    try {
      // Aplicativo e jogo: o programa com o nome dele e as bibliotecas escolhidas.
      const options = !desktopProjectExample && kind !== "programa" ? {
        game: kind === "jogo",
        console: kind === "console",
        logic: $<HTMLInputElement>("desktop-programa-logic").checked,
        resources: $<HTMLInputElement>("desktop-programa-resources").checked,
        programaName: programName,
      } : undefined;
      created = await api.createDesktopProject(name, desktopProjectExample, kind, options);
    } catch (message) {
      if (request === workspaceRequest) {
        const errorMessage = typeof message === "string" ? message : String(message);
        showDesktopProjectError(errorMessage);
        $("desktop-project-error").focus();
      }
      desktopProjectCreationPending = false;
      dialog.removeAttribute("aria-busy");
      submit.disabled = false;
      cancel.disabled = false;
      return;
    }
    if (request !== workspaceRequest || !created) {
      desktopProjectCreationPending = false;
      dialog.removeAttribute("aria-busy");
      submit.disabled = false;
      cancel.disabled = false;
      return;
    }

    dialog.close("created");
    workspaceState = created.listing;
    workspaceError = null;
    adoptPrograma(null);
    selectedWorkspacePath = created.openPath;
    selectedWorkspaceFolder = null;
    expandedWorkspaceFolders.clear();
    host.setExplorerVisible(true);
    renderWorkspaceExplorer();
    try {
      const graph = await loadPrograma(created.listing);
      if (request !== workspaceRequest) return;
      adoptPrograma(graph);
      renderWorkspaceExplorer();
      const rootPath = await api.workspaceRootPath(created.listing.id);
      host.recentWorkspaces.remember(rootPath, workspaceHasManifest(created.listing.entries) ? "project" : "folder");
      await openWorkspaceFile({
        kind: "file",
        name: created.openPath.split("/").pop() ?? created.openPath,
        path: created.openPath,
      });
      setStatus(`Projeto criado: ${created.listing.name}`, "ok");
    } catch (error) {
      if (request === workspaceRequest) {
        setStatus(`Projeto criado, mas não foi possível abri-lo: ${String(error).replace(/^Error: /, "")}`, "error");
      }
    } finally {
      desktopProjectCreationPending = false;
      dialog.removeAttribute("aria-busy");
      submit.disabled = false;
      cancel.disabled = false;
    }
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
        tabs: host.tabs, workspaceId: selected.id, projectKey, isDirty: host.isDirty,
        save: async (tab) => {
          if (!await host.flushAutoSave(tab.id)) return false;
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
      setStatus(projectKey === undefined ? `Trabalho fechado: ${selected.name}` : `Projeto fechado: ${projectKey}`, "ok");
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
    const tab = host.tabs().find((candidate) => candidate.workspaceId === workspaceState?.id && candidate.workspacePath === path);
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
    const row = $("workspace-tree").querySelector<HTMLButtonElement>(`[data-path="${CSS.escape(path)}"]`)
      ?? $("workspace-tree").querySelector<HTMLButtonElement>(".is-selected, [aria-selected=\"true\"]");
    row?.scrollIntoView({ block: "nearest" });
    row?.focus();
  }

  async function openWorkspaceFile(entry: WorkspaceFile, options: { preview?: boolean } = {}) {
    if (!workspaceState || workspaceState.id === closingRootId) return;
    await host.fileEdits.run({ workspaceId: workspaceState.id, workspacePath: entry.path },
      () => openAvailableWorkspaceFile(entry, options));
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
      const existingExercise = host.tabs().find((tab) =>
        tab.workspaceId === selected.id && tab.workspaceExercisePath === entry.path,
      );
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
      void api.workspaceCargoProjectAvailable(selected.id, loaded.relativePath).then((available) => {
        tab.cargoProject = available;
        host.cargoProjectDetected(tab, true);
      }).catch((error: unknown) => {
        tab.cargoProject = false;
        console.error("Não foi possível verificar Cargo.toml:", error);
        host.cargoProjectDetected(tab, false);
      });
    }
    setStatus(`Aberto: ${entry.path}`, "ok");
  }

  function showWorkspaceCreateError(message: string | null, invalidField: "name" | "folder" | null = null) {
    const error = $("workspace-create-error");
    error.textContent = message ?? "";
    error.hidden = !message;
    $("workspace-create-name").setAttribute("aria-invalid", String(invalidField === "name"));
    $("workspace-create-folder").setAttribute("aria-invalid", String(invalidField === "folder"));
  }

  function showWorkspaceRenameError(message: string | null) {
    const error = $("workspace-rename-error");
    error.textContent = message ?? "";
    error.hidden = !message;
    $("workspace-rename-name").setAttribute("aria-invalid", String(Boolean(message)));
  }

  function openWorkspaceRenameDialog(entry: WorkspaceFile) {
    if (!workspaceState || workspaceRenamePending) return;
    workspaceRenameTarget = entry;
    const input = $<HTMLInputElement>("workspace-rename-name");
    showWorkspaceRenameError(null);
    $<HTMLFormElement>("workspace-rename-form").reset();
    input.value = entry.name;
    $<HTMLDialogElement>("workspace-rename-dialog").showModal();
    const dot = entry.name.lastIndexOf(".");
    input.setSelectionRange(0, dot > 0 ? dot : entry.name.length);
    input.focus();
  }

  async function submitWorkspaceRenameDialog(event: SubmitEvent) {
    event.preventDefault();
    const workspace = workspaceState;
    const original = workspaceRenameTarget;
    if (!workspace || !original) return;

    const input = $<HTMLInputElement>("workspace-rename-name");
    let newName: string;
    try {
      newName = workspaceRenameFileName(input.value, original.path);
    } catch (error) {
      showWorkspaceRenameError(String(error).replace(/^Error: /, ""));
      input.focus();
      return;
    }
    if (newName === original.name) {
      $<HTMLDialogElement>("workspace-rename-dialog").close();
      workspaceRenameTarget = null;
      return;
    }

    const submit = $<HTMLButtonElement>("workspace-rename-submit");
    const cancel = $<HTMLButtonElement>("workspace-rename-cancel");
    workspaceRenamePending = true;
    submit.disabled = true;
    cancel.disabled = true;
    showWorkspaceRenameError(null);
    try {
      const openTabs = host.tabs().filter((tab) => isOpenIn(tab, workspace.id, original.path));
      const previousActive = host.activeId();
      const preparation = await prepareWorkspaceRename({
        tabs: openTabs,
        sourcePath: original.path,
        isDirty: host.isDirty,
        confirmSave: () => ask(`"${original.name}" tem alterações não salvas. Salvar antes de renomear?`, {
          title: "Renomear arquivo",
          kind: "warning",
          okLabel: "Salvar e renomear",
          cancelLabel: "Cancelar",
        }),
        saveTab,
      });
      host.activate(previousActive);
      if (preparation === "cancelled") return;
      if (preparation === "save-failed") {
        showWorkspaceRenameError("Não foi possível salvar. O arquivo não foi renomeado.");
        return;
      }

      const renamed = await api.renameWorkspaceFile(workspace.id, original.path, newName);
      if (workspaceState?.id !== workspace.id) return;
      applyWorkspaceRenameToTabs(openTabs, original.path, renamed.file);
      workspaceState = renamed.listing;
      workspaceError = null;
      selectedWorkspacePath = renamed.file.relativePath;
      renderWorkspaceExplorer();
      host.renderTabs();
      $<HTMLDialogElement>("workspace-rename-dialog").close();
      $<HTMLFormElement>("workspace-rename-form").reset();
      workspaceRenameTarget = null;
      setStatus(`Renomeado: ${newName}`, "ok");
      queueMicrotask(() => $("workspace-tree").querySelector<HTMLButtonElement>(`[data-path="${CSS.escape(renamed.file.relativePath)}"]`)?.focus());
    } catch (error) {
      const message = String(error).replace(/^Error: /, "");
      showWorkspaceRenameError(message);
      input.focus();
    } finally {
      workspaceRenamePending = false;
      submit.disabled = false;
      cancel.disabled = false;
    }
  }

  function showWorkspaceDeleteError(message: string | null) {
    const error = $("workspace-delete-error");
    error.textContent = message ?? "";
    error.hidden = !message;
  }

  function hasDirtyTabsFor(entry: WorkspaceFile | null, workspaceId: string | undefined) {
    return host.tabs().some((tab) => isOpenIn(tab, workspaceId, entry?.path) && host.isDirty(tab));
  }

  function updateWorkspaceDeleteDialog(entry: WorkspaceFile, workspaceId: string) {
    const dirty = hasDirtyTabsFor(entry, workspaceId);
    $("workspace-delete-title").textContent = `Excluir ${entry.name}?`;
    const warning = $("workspace-delete-warning");
    warning.textContent = dirty
      ? "Há alterações não salvas em abas abertas. Salvar mantém o arquivo; excluir com descarte fecha essas abas."
      : "";
    warning.hidden = !dirty;
    $<HTMLButtonElement>("workspace-delete-save").hidden = !dirty;
    $<HTMLButtonElement>("workspace-delete-submit").textContent = dirty
      ? "Excluir e descartar alterações"
      : "Excluir arquivo";
  }

  function openWorkspaceDeleteDialog(entry: WorkspaceFile) {
    if (!workspaceState || workspaceDeletePending) return;
    workspaceDeleteTarget = entry;
    showWorkspaceDeleteError(null);
    updateWorkspaceDeleteDialog(entry, workspaceState.id);
    $<HTMLDialogElement>("workspace-delete-dialog").showModal();
    $("workspace-delete-cancel").focus();
  }

  async function chooseWorkspaceDeleteAction(choice: "save" | "delete" | "discard") {
    const workspace = workspaceState;
    const target = workspaceDeleteTarget;
    if (!workspace || !target || workspaceDeletePending) return;

    const buttons = [
      $<HTMLButtonElement>("workspace-delete-save"),
      $<HTMLButtonElement>("workspace-delete-submit"),
      $<HTMLButtonElement>("workspace-delete-cancel"),
    ];
    workspaceDeletePending = true;
    buttons.forEach((button) => { button.disabled = true; });
    showWorkspaceDeleteError(null);
    try {
      const previousActive = host.activeId();
      const result = await deleteWorkspaceFileFlow({
        tabs: host.tabs(),
        workspaceId: workspace.id,
        filePath: target.path,
        choice,
        isDirty: host.isDirty,
        saveTab,
        deleteFile: () => api.deleteWorkspaceFile(workspace.id, target.path),
      });
      if (choice === "save") host.activate(previousActive);
      if (result.status === "cancelled") return;
      if (result.status === "save-failed") {
        showWorkspaceDeleteError("Não foi possível salvar todas as alterações. O arquivo foi mantido.");
        updateWorkspaceDeleteDialog(target, workspace.id);
        return;
      }
      if (result.status === "needs-decision") {
        showWorkspaceDeleteError("Há alterações não salvas. Escolha salvar ou descartar antes de excluir.");
        updateWorkspaceDeleteDialog(target, workspace.id);
        return;
      }
      if (result.status === "saved") {
        $<HTMLDialogElement>("workspace-delete-dialog").close();
        workspaceDeleteTarget = null;
        setStatus(`Alterações salvas; arquivo mantido: ${target.name}`, "ok");
        return;
      }

      if (workspaceState?.id !== workspace.id) return;
      const deleted = result.deletion;
      workspaceState = deleted.listing;
      workspaceError = null;
      if (selectedWorkspacePath === target.path) selectedWorkspacePath = null;
      for (const tab of result.deletedTabs) host.cancelAutoSave(tab.id);
      host.replaceTabs(result.remainingTabs);
      const activeWasDeleted = result.deletedTabs.some((tab) => tab.id === host.activeId());
      renderWorkspaceExplorer();
      if (activeWasDeleted) {
        const tabs = host.tabs();
        host.activate(tabs[tabs.length - 1]?.id ?? host.homeId);
      } else {
        host.renderTabs();
      }
      $<HTMLDialogElement>("workspace-delete-dialog").close();
      workspaceDeleteTarget = null;
      setStatus(`Arquivo excluído: ${target.name}`, "ok");
      queueMicrotask(() => {
        const first = $("workspace-tree").querySelector<HTMLButtonElement>("[role=treeitem]");
        if (first) first.focus();
        else $("workspace-new-file").focus();
      });
    } catch (error) {
      const message = String(error).replace(/^Error: /, "");
      showWorkspaceDeleteError(message);
      setStatus(message, "error");
    } finally {
      workspaceDeletePending = false;
      buttons.forEach((button) => { button.disabled = false; });
    }
  }

  /** Pasta onde uma tela nova é criada: a selecionada, mas nunca dentro de outra `Nome.tela`. */
  function screenTargetFolder(): string {
    const parts = (selectedWorkspaceFolder ?? "").split("/").filter(Boolean);
    while (parts.length && screenOfFolder(parts[parts.length - 1])) parts.pop();
    return parts.join("/");
  }

  function showScreenCreateError(message: string | null) {
    const error = $("screen-create-error");
    error.textContent = message ?? "";
    error.hidden = !message;
    $("screen-create-name").setAttribute("aria-invalid", String(Boolean(message)));
  }

  /** Itens da biblioteca de recursos, carregados uma vez. */
  let libraryItems: api.LibraryItem[] | null = null;
  let libraryAudio: HTMLAudioElement | null = null;
  let libraryOperationPending = false;
  let libraryDialogLoading = false;

  function stopLibraryAudio() {
    libraryAudio?.pause();
    libraryAudio = null;
  }

  function setLibraryOperationPending(pending: boolean) {
    libraryOperationPending = pending;
    const dialog = $<HTMLDialogElement>("library-dialog");
    dialog.toggleAttribute("aria-busy", pending);
    $<HTMLButtonElement>("library-submit").disabled = pending;
    $<HTMLButtonElement>("library-import-local").disabled = pending;
    $<HTMLButtonElement>("library-cancel").disabled = pending;
  }

  /** Diálogo *Biblioteca de recursos*: sprites e sons para copiar em `recursos/`. */
  async function openLibraryDialog() {
    if (libraryOperationPending || libraryDialogLoading || $<HTMLDialogElement>("library-dialog").open) return;
    if (!workspaceState) {
      setStatus("Abra ou crie um projeto para usar a biblioteca de recursos.", "error");
      return;
    }
    showLibraryError(null);
    renderLibraryTarget();
    if (!libraryItems) {
      libraryDialogLoading = true;
      try {
        libraryItems = await api.listLibrary();
      } catch (error) {
        setStatus(`Não foi possível carregar a biblioteca: ${error}`, "error");
        return;
      } finally {
        libraryDialogLoading = false;
      }
    }
    const sprites = $("library-sprites");
    const sounds = $("library-sounds");
    sprites.replaceChildren();
    sounds.replaceChildren();
    for (const item of libraryItems) {
      const check = document.createElement("input");
      check.type = "checkbox";
      check.value = item.path;
      check.setAttribute("aria-label", item.name);
      check.setAttribute("aria-describedby", "library-error");
      if (item.kind === "sprite") {
        const card = document.createElement("label");
        card.className = "library-sprite";
        card.title = `${item.description}\n${item.projectPath}`;
        const image = document.createElement("img");
        image.src = item.dataUrl;
        image.alt = "";
        const name = document.createElement("span");
        name.textContent = item.name;
        card.append(image, name, check);
        sprites.append(card);
      } else {
        const row = document.createElement("label");
        row.className = "library-sound";
        row.title = item.projectPath;
        const play = document.createElement("button");
        play.type = "button";
        play.textContent = "▶";
        play.setAttribute("aria-label", `Ouvir ${item.name}`);
        play.onclick = (event) => {
          event.preventDefault();
          libraryAudio?.pause();
          libraryAudio = new Audio(item.dataUrl);
          void libraryAudio.play().catch(() => undefined);
        };
        const text = document.createElement("span");
        const name = document.createElement("b");
        name.textContent = item.name;
        const description = document.createElement("small");
        description.textContent = ` ${item.description}`;
        text.append(name, description);
        row.append(check, play, text);
        sounds.append(row);
      }
    }
    const dialog = $<HTMLDialogElement>("library-dialog");
    captureDialogOpener(dialog);
    dialog.showModal();
  }

  function showLibraryError(message: string | null) {
    const error = $("library-error");
    error.textContent = message ?? "";
    error.hidden = !message;
  }

  /** Bibliotecas de recursos do programa aberto: os itens viram constantes nelas. */
  function resourceLibraries() {
    return programa?.projects.filter((project) => project.kind === "library" && project.purpose === "resources") ?? [];
  }

  /** Num programa com biblioteca de recursos, o destino e o código com a constante. */
  function renderLibraryTarget() {
    const libraries = resourceLibraries();
    const target = $<HTMLSelectElement>("library-target");
    $("library-target-label").hidden = libraries.length === 0;
    selectOptions(target, libraries.map((project) => ({ value: project.key, label: `${project.key} (${project.folder || "raiz"})` })), libraries[0]?.key ?? "");
    const hint = $("library-hint");
    const description = $("library-description");
    if (libraries.length) {
      const key = libraries[0].key;
      description.textContent = "Sprites e sons feitos para o Ferro Studio. Marque os que quiser: eles vão para a biblioteca de recursos do programa e viram constantes para usar no código.";
      hint.replaceChildren("No código: ", Object.assign(document.createElement("code"), { textContent: `Graficos.carregar_imagem(${key}.nave_azul)` }),
        " e ", Object.assign(document.createElement("code"), { textContent: `Sons.carregar_som(${key}.moeda)` }), ".");
    } else {
      description.textContent = "Sprites e sons feitos para o Ferro Studio. Marque os que quiser: eles são copiados para recursos/ do projeto.";
      hint.replaceChildren("No código: ", Object.assign(document.createElement("code"), { textContent: 'Graficos.carregar_imagem("recursos/sprites/nave_azul.png")' }),
        " e ", Object.assign(document.createElement("code"), { textContent: 'Sons.carregar_som("recursos/sons/moeda.wav")' }), ".");
    }
  }

  async function submitLibraryDialog(event: SubmitEvent) {
    event.preventDefault();
    if (libraryOperationPending) return;
    const workspace = workspaceState;
    if (!workspace) return;
    const paths = [...document.querySelectorAll<HTMLInputElement>("#library-form input[type=checkbox]:checked")]
      .map((check) => check.value);
    if (paths.length === 0) {
      const firstItem = document.querySelector<HTMLInputElement>("#library-form input[type=checkbox]");
      if (firstItem) {
        firstItem.setAttribute("aria-invalid", "true");
        showLibraryError("Marque ao menos um recurso.");
        firstItem.focus();
      } else {
        showLibraryError("Não há recursos disponíveis para adicionar.");
        $("library-error").focus();
      }
      return;
    }
    setLibraryOperationPending(true);
    let addedToWorkspace = false;
    try {
      const library = resourceLibraries().length ? $<HTMLSelectElement>("library-target").value : "";
      if (library) {
        // Num programa: a biblioteca de recursos cadastra cada item como constante.
        const usedBy = activeProjectKey() ?? programa?.initial ?? null;
        const result = await api.addLibraryItemsToPrograma(workspace.id, library, paths, usedBy === library ? null : usedBy);
        addedToWorkspace = true;
        stopLibraryAudio();
        $<HTMLDialogElement>("library-dialog").close("added");
        adoptPrograma(result.info);
        const refreshed = await refreshWorkspace();
        if (!refreshed) {
          setStatus("Recursos adicionados, mas não foi possível atualizar o Explorador.", "error");
          return;
        }
        const constants = result.constants.join(", ");
        setStatus(
          `Prontos para usar: ${constants}${result.referenceAdded && usedBy ? ` (${usedBy} passou a referenciar ${library})` : ""}.`,
          "ok",
        );
        return;
      }
      const added = await api.addLibraryItems(workspace.id, paths);
      addedToWorkspace = true;
      stopLibraryAudio();
      $<HTMLDialogElement>("library-dialog").close("added");
      const refreshed = await refreshWorkspace();
      if (!refreshed) {
        setStatus("Recursos adicionados, mas não foi possível atualizar o Explorador.", "error");
        return;
      }
      const skipped = paths.length - added.length;
      setStatus(
        added.length
          ? `${added.length} arquivo(s) em recursos/${skipped ? `; ${skipped} já existia(m)` : ""}.`
          : "Esses arquivos já estavam em recursos/.",
        "ok",
      );
    } catch (error) {
      const message = typeof error === "string" ? error : String(error);
      if ($<HTMLDialogElement>("library-dialog").open) {
        showLibraryError(message);
        $("library-error").focus();
      } else if (addedToWorkspace) {
        setStatus(`Recursos adicionados, mas ocorreu um erro ao atualizar o Explorador: ${message}`, "error");
      } else {
        setStatus(message, "error");
      }
    } finally {
      setLibraryOperationPending(false);
    }
  }

  async function importLocalLibraryFiles() {
    const workspace = workspaceState;
    if (!workspace) return;
    if (libraryOperationPending) return;
    setLibraryOperationPending(true);
    let importedToWorkspace = false;
    try {
      const selected = await openDialog({ multiple: true, filters: [{ name: "Imagens e áudios", extensions: ["png", "wav"] }] });
      if (!selected) return;
      const paths = (Array.isArray(selected) ? selected : [selected]).filter((path): path is string => typeof path === "string");
      if (!paths.length) return;
      const library = resourceLibraries().length ? $<HTMLSelectElement>("library-target").value : "";
      if (library) {
        const usedBy = activeProjectKey() ?? programa?.initial ?? null;
        const result = await api.importLocalResourcesToPrograma(workspace.id, library, paths, usedBy === library ? null : usedBy);
        importedToWorkspace = true;
        stopLibraryAudio();
        $<HTMLDialogElement>("library-dialog").close("added");
        adoptPrograma(result.info);
        const refreshed = await refreshWorkspace();
        if (!refreshed) {
          setStatus("Recursos importados, mas não foi possível atualizar o Explorador.", "error");
          return;
        }
        setStatus(`Recursos adicionados: ${result.constants.join(", ")}.`, "ok");
      } else {
        const added = await api.importLocalResources(workspace.id, paths);
        importedToWorkspace = true;
        stopLibraryAudio();
        $<HTMLDialogElement>("library-dialog").close("added");
        const refreshed = await refreshWorkspace();
        if (!refreshed) {
          setStatus("Recursos importados, mas não foi possível atualizar o Explorador.", "error");
          return;
        }
        setStatus(`${added.length} arquivo(s) importado(s) para recursos/.`, "ok");
      }
    } catch (error) {
      const message = typeof error === "string" ? error : String(error);
      if ($<HTMLDialogElement>("library-dialog").open) {
        showLibraryError(message);
        $("library-error").focus();
      } else if (importedToWorkspace) {
        setStatus(`Recursos importados, mas ocorreu um erro ao atualizar o Explorador: ${message}`, "error");
      } else {
        setStatus(message, "error");
      }
    } finally {
      setLibraryOperationPending(false);
    }
  }

  function openScreenCreateDialog() {
    if (screenCreationPending || $<HTMLDialogElement>("screen-create-dialog").open) return;
    if (!workspaceState) {
      setStatus("Abra ou crie um projeto para adicionar telas.", "error");
      return;
    }
    $<HTMLFormElement>("screen-create-form").reset();
    showScreenCreateError(null);
    const folder = screenTargetFolder();
    $("screen-create-folder").textContent = `Em: ${folder ? `${workspaceState.name}/${folder}` : workspaceState.name}`;
    const dialog = $<HTMLDialogElement>("screen-create-dialog");
    captureDialogOpener(dialog);
    dialog.showModal();
    $("screen-create-name").focus();
  }

  async function submitScreenCreateDialog(event: SubmitEvent) {
    event.preventDefault();
    if (screenCreationPending) return;
    const workspace = workspaceState;
    if (!workspace) return;
    const name = $<HTMLInputElement>("screen-create-name").value.trim();
    const submit = $<HTMLButtonElement>("screen-create-submit");
    const cancel = $<HTMLButtonElement>("screen-create-cancel");
    const dialog = $<HTMLDialogElement>("screen-create-dialog");
    screenCreationPending = true;
    submit.disabled = true;
    cancel.disabled = true;
    dialog.setAttribute("aria-busy", "true");
    showScreenCreateError(null);
    let created: api.WorkspaceScreenResult;
    try {
      created = await api.createWorkspaceScreen(workspace.id, name, screenTargetFolder() || null);
    } catch (error) {
      const message = String(error).replace(/^Error: /, "");
      showScreenCreateError(message);
      $("screen-create-name").focus();
      screenCreationPending = false;
      dialog.removeAttribute("aria-busy");
      submit.disabled = false;
      cancel.disabled = false;
      return;
    }
    if (workspaceState?.id !== workspace.id) {
      screenCreationPending = false;
      dialog.removeAttribute("aria-busy");
      submit.disabled = false;
      cancel.disabled = false;
      return;
    }
    dialog.close("created");
    try {
      await showScreen(created);
      setStatus(`Tela criada: ${name}`, "ok");
    } catch (error) {
      setStatus(`Tela criada, mas não foi possível abri-la: ${String(error).replace(/^Error: /, "")}`, "error");
    } finally {
      screenCreationPending = false;
      dialog.removeAttribute("aria-busy");
      submit.disabled = false;
      cancel.disabled = false;
    }
  }

  /** Mostra a listagem nova e abre a tela no designer. */
  async function showScreen(result: api.WorkspaceScreenResult) {
    workspaceState = result.listing;
    workspaceError = null;
    selectedWorkspacePath = result.designPath;
    host.setExplorerVisible(true);
    renderWorkspaceExplorer();
    await openWorkspaceFile({ kind: "file", name: result.designPath.split("/").pop() ?? result.designPath, path: result.designPath });
    host.screenOpened?.();
  }

  let screenRenameTarget: ScreenEntry | null = null;

  function showScreenRenameError(message: string | null) {
    const error = $("screen-rename-error");
    error.textContent = message ?? "";
    error.hidden = !message;
    $("screen-rename-name").setAttribute("aria-invalid", String(Boolean(message)));
  }

  function openScreenRenameDialog(screen: ScreenEntry) {
    screenRenameTarget = screen;
    $<HTMLFormElement>("screen-rename-form").reset();
    showScreenRenameError(null);
    const input = $<HTMLInputElement>("screen-rename-name");
    input.value = screen.name;
    $<HTMLDialogElement>("screen-rename-dialog").showModal();
    input.select();
  }

  /** Salva as abas alteradas destes arquivos; falso se o usuário cancelar ou a gravação falhar. */
  async function saveOpenFiles(workspaceId: string, paths: readonly string[], question: string, title: string): Promise<boolean> {
    const openTabs = host.tabs().filter((tab) => paths.some((path) => isOpenIn(tab, workspaceId, path)));
    const previousActive = host.activeId();
    let asked = false;
    for (const path of paths) {
      const preparation = await prepareWorkspaceRename({
        tabs: openTabs,
        sourcePath: path,
        isDirty: host.isDirty,
        confirmSave: async () => asked || (asked = await ask(question, { title, kind: "warning", okLabel: "Salvar e continuar", cancelLabel: "Cancelar" })),
        saveTab,
      });
      host.activate(previousActive);
      if (preparation === "cancelled") return false;
      if (preparation === "save-failed") {
        setStatus("Não foi possível salvar. Nada foi alterado.", "error");
        return false;
      }
    }
    return true;
  }

  async function submitScreenRenameDialog(event: SubmitEvent) {
    event.preventDefault();
    const workspace = workspaceState;
    const screen = screenRenameTarget;
    if (!workspace || !screen) return;
    const newName = $<HTMLInputElement>("screen-rename-name").value.trim();
    if (newName === screen.name) {
      $<HTMLDialogElement>("screen-rename-dialog").close();
      return;
    }
    // O nome também muda no código das outras telas e no .projeto: tudo salvo antes.
    const projectFiles = collectWorkspaceFiles(workspace.entries)
      .map((file) => file.path)
      .filter((path) => projectFolderOf(path) === projectFolderOf(screen.design.path));
    const affected = [...new Set([...screen.entries.map((file) => file.path), ...projectFiles])];
    const ready = await saveOpenFiles(workspace.id, affected, `Há arquivos do projeto com alterações não salvas. Salvar antes de renomear a tela ${screen.name}?`, "Renomear tela");
    if (!ready) return;
    const submit = $<HTMLButtonElement>("screen-rename-submit");
    submit.disabled = true;
    showScreenRenameError(null);
    try {
      const renamed = await api.renameWorkspaceScreen(workspace.id, screen.design.path, newName);
      if (workspaceState?.id !== workspace.id) return;
      const tabs = host.tabs().filter((tab) => tab.workspaceId === workspace.id);
      for (const move of renamed.moved) {
        applyWorkspaceRenameToTabs(tabs, move.from, move.to);
      }
      // A janela renomeada e o código das outras telas mudaram no disco: as abas abertas recarregam.
      const reload = [...renamed.moved.map((move) => move.to.relativePath), ...renamed.changed];
      for (const tab of tabs) {
        if (!tab.workspacePath || !reload.includes(tab.workspacePath)) continue;
        const file = await api.readWorkspaceFile(workspace.id, tab.workspacePath);
        host.reloadTab(tab, file.source);
      }
      host.renderTabs();
      $<HTMLDialogElement>("screen-rename-dialog").close();
      screenRenameTarget = null;
      workspaceState = renamed.listing;
      selectedWorkspacePath = renamed.designPath;
      renderWorkspaceExplorer();
      setStatus(`Tela renomeada: ${screen.name} → ${newName}`, "ok");
    } catch (error) {
      showScreenRenameError(String(error).replace(/^Error: /, ""));
    } finally {
      submit.disabled = false;
    }
  }

  /** Converte uma tela solta para a pasta `Nome.tela`; as abas abertas seguem os arquivos. */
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
        confirmSave: () => ask(`A tela ${screen.name} tem alterações não salvas. Salvar antes de mover os arquivos?`, {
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

  function openWorkspaceCreateDialog() {
    const dialog = $<HTMLDialogElement>("workspace-create-dialog");
    if (!workspaceState || workspaceFileCreationPending || dialog.open) return;
    showWorkspaceCreateError(null);
    $<HTMLFormElement>("workspace-create-form").reset();
    const folderInput = $<HTMLInputElement>("workspace-create-folder");
    folderInput.value = selectedWorkspaceFolder ?? "";
    const project = workspaceProjectForFolder(programa, selectedWorkspaceFolder);
    selectOptions($<HTMLSelectElement>("workspace-create-language"), workspaceCreateFileOptions(project?.kind), "source");
    captureDialogOpener(dialog);
    dialog.showModal();
    $("workspace-create-name").focus();
  }

  function updateWorkspaceExportSelection() {
    const selectedCount = document.querySelectorAll<HTMLInputElement>("#workspace-export-files input:checked").length;
    document.querySelectorAll<HTMLInputElement>("#workspace-export-files input").forEach((input) => {
      input.disabled = workspaceExportPending;
    });
    const submit = $<HTMLButtonElement>("workspace-export-submit");
    submit.disabled = workspaceExportPending || selectedCount === 0;
    $<HTMLButtonElement>("workspace-export-select-all").disabled = workspaceExportPending;
    $<HTMLButtonElement>("workspace-export-select-none").disabled = workspaceExportPending;
    $<HTMLButtonElement>("workspace-export-cancel").disabled = workspaceExportPending;
    if (!workspaceExportPending) $("workspace-export-status").textContent = workspaceExportStatus(selectedCount);
  }

  function renderWorkspaceExportSelection() {
    const files = collectWorkspaceFiles(workspaceState?.entries ?? []);
    const list = $("workspace-export-files");
    list.replaceChildren();
    for (const [index, entry] of files.entries()) {
      const label = document.createElement("label");
      label.className = "workspace-export-file";
      const checkbox = document.createElement("input");
      checkbox.type = "checkbox";
      checkbox.value = entry.path;
      checkbox.checked = true;
      checkbox.id = `workspace-export-file-${index}`;
      checkbox.addEventListener("change", updateWorkspaceExportSelection);
      const name = document.createElement("span");
      name.textContent = entry.path;
      label.htmlFor = checkbox.id;
      label.append(checkbox, name);
      list.append(label);
    }
    $("workspace-export-empty").hidden = files.length > 0;
    $<HTMLButtonElement>("workspace-export-select-all").hidden = files.length === 0;
    $<HTMLButtonElement>("workspace-export-select-none").hidden = files.length === 0;
    updateWorkspaceExportSelection();
  }

  function openWorkspaceExportDialog() {
    if (!workspaceState || workspaceExportPending) return;
    $("workspace-export-error").hidden = true;
    $("workspace-export-error").textContent = "";
    renderWorkspaceExportSelection();
    const dialog = $<HTMLDialogElement>("workspace-export-dialog");
    dialog.showModal();
    document.querySelector<HTMLInputElement>("#workspace-export-files input")?.focus();
  }

  async function submitWorkspaceExport() {
    const workspace = workspaceState;
    if (!workspace || workspaceExportPending) return;
    const relativePaths = [...document.querySelectorAll<HTMLInputElement>("#workspace-export-files input:checked")]
      .map((input) => input.value);
    const error = $("workspace-export-error");
    error.hidden = true;
    error.textContent = "";
    if (relativePaths.length === 0) {
      error.textContent = "Selecione ao menos um arquivo para exportar.";
      error.hidden = false;
      return;
    }

    workspaceExportPending = true;
    $("workspace-export-dialog").setAttribute("aria-busy", "true");
    $("workspace-export-status").textContent = "Escolha uma pasta de destino no seletor do sistema…";
    updateWorkspaceExportSelection();
    renderWorkspaceExplorer();
    let cancelled = false;
    try {
      const result = await api.exportWorkspaceFiles(workspace.id, relativePaths);
      if (!result) {
        cancelled = true;
        return;
      }
      $<HTMLDialogElement>("workspace-export-dialog").close();
      setStatus(`${result.fileCount} ${result.fileCount === 1 ? "arquivo copiado" : "arquivos copiados"} para a pasta “${result.projectName}”.`, "ok");
    } catch (message) {
      error.textContent = typeof message === "string" ? message : String(message);
      error.hidden = false;
    } finally {
      workspaceExportPending = false;
      $("workspace-export-dialog").removeAttribute("aria-busy");
      updateWorkspaceExportSelection();
      if (cancelled) {
        const selectedCount = document.querySelectorAll<HTMLInputElement>("#workspace-export-files input:checked").length;
        $("workspace-export-status").textContent = workspaceExportStatus(selectedCount, "cancelled");
      }
      renderWorkspaceExplorer();
    }
  }

  async function submitWorkspaceCreateDialog(event: SubmitEvent) {
    event.preventDefault();
    if (workspaceFileCreationPending) return;
    const selected = workspaceState;
    if (!selected) return;

    const name = $<HTMLInputElement>("workspace-create-name");
    const folderInput = $<HTMLInputElement>("workspace-create-folder");
    const language = $<HTMLSelectElement>("workspace-create-language").value as "source" | "scene";
    let fileName: string;
    let folder: string;
    try {
      fileName = workspaceSourceFileName(name.value, language);
    } catch (error) {
      showWorkspaceCreateError(String(error).replace(/^Error: /, ""), "name");
      if (folderInput.value.trim() && /[\\/]|\.\./.test(folderInput.value)) folderInput.focus();
      else name.focus();
      return;
    }

    try {
      folder = workspaceSubfolderPath(folderInput.value);
    } catch (error) {
      showWorkspaceCreateError(String(error).replace(/^Error: /, ""), "folder");
      folderInput.focus();
      return;
    }
    const submit = $<HTMLButtonElement>("workspace-create-submit");
    const cancel = $<HTMLButtonElement>("workspace-create-cancel");
    workspaceFileCreationPending = true;
    submit.disabled = true;
    cancel.disabled = true;
    showWorkspaceCreateError(null);
    try {
      const refreshed = await api.createWorkspaceFile(selected.id, fileName, folder || undefined);
      if (workspaceState?.id !== selected.id) return;
      const createdPath = folder ? `${folder}/${fileName}` : fileName;
      workspaceState = refreshed;
      workspaceError = null;
      selectedWorkspacePath = createdPath;
      selectedWorkspaceFolder = folder || null;
      for (const parent of workspaceParentFolders(createdPath)) {
        expandedWorkspaceFolders.add(parent);
      }
      host.setExplorerVisible(true);
      renderWorkspaceExplorer();
      $<HTMLDialogElement>("workspace-create-dialog").close("created");
      $<HTMLFormElement>("workspace-create-form").reset();
      const created = collectWorkspaceFiles(refreshed.entries).find((entry) => entry.path === createdPath);
      if (created) await openWorkspaceFile(created);
      else setStatus(`Arquivo criado: ${createdPath}`, "ok");
    } catch (error) {
      const message = String(error).replace(/^Error: /, "");
      if ($<HTMLDialogElement>("workspace-create-dialog").open) {
        showWorkspaceCreateError(message, "name");
        name.focus();
      } else {
        workspaceError = message;
        renderWorkspaceExplorer();
        setStatus(message, "error");
      }
    } finally {
      workspaceFileCreationPending = false;
      submit.disabled = false;
      cancel.disabled = false;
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
  $("desktop-project-kind").onchange = syncDesktopProjectKind;
  $("desktop-project-name").addEventListener("input", () => {
    $<HTMLInputElement>("desktop-project-name").setAttribute("aria-invalid", "false");
    showDesktopProjectError(null);
    if (!programaNameEdited) {
      $<HTMLInputElement>("desktop-programa-name").value = $<HTMLInputElement>("desktop-project-name").value;
      $<HTMLInputElement>("desktop-programa-name").setAttribute("aria-invalid", "false");
    }
  });
  $("desktop-programa-name").addEventListener("input", () => {
    programaNameEdited = true;
    $<HTMLInputElement>("desktop-programa-name").setAttribute("aria-invalid", "false");
    showDesktopProjectError(null);
  });
  $("screen-create-name").addEventListener("input", () => showScreenCreateError(null));
  $("workspace-create-name").addEventListener("input", () => showWorkspaceCreateError(null));
  $("workspace-create-folder").addEventListener("input", () => showWorkspaceCreateError(null));
  $("library-form").addEventListener("change", (event) => {
    if (!(event.target instanceof HTMLInputElement) || event.target.type !== "checkbox") return;
    document.querySelectorAll<HTMLInputElement>("#library-form input[type=checkbox]").forEach((input) => {
      input.setAttribute("aria-invalid", "false");
    });
    showLibraryError(null);
  });
  $("home-new-project").onclick = () => openDesktopProjectDialog();
  $("workspace-new-project").onclick = () => openDesktopProjectDialog();
  $("btn-new-project").onclick = () => openDesktopProjectDialog();
  $("desktop-project-form").addEventListener("submit", (event) => void submitDesktopProjectDialog(event as SubmitEvent));
  $("desktop-project-dialog").addEventListener("cancel", (event) => {
    if (desktopProjectCreationPending) event.preventDefault();
  });
  $<HTMLDialogElement>("desktop-project-dialog").addEventListener("close", (event) => {
    restoreDialogOpener(event.currentTarget as HTMLDialogElement, "created");
  });
  $<HTMLButtonElement>("desktop-project-cancel").onclick = () => {
    if (!desktopProjectCreationPending) $<HTMLDialogElement>("desktop-project-dialog").close("cancelled");
  };
  $("workspace-open-folder").onclick = () => void openWorkspaceFolder();
  $("workspace-refresh").onclick = () => void refreshWorkspace();
  $("workspace-export").onclick = openWorkspaceExportDialog;
  $("workspace-export-select-all").onclick = () => {
    document.querySelectorAll<HTMLInputElement>("#workspace-export-files input").forEach((input) => { input.checked = true; });
    updateWorkspaceExportSelection();
  };
  $("workspace-export-select-none").onclick = () => {
    document.querySelectorAll<HTMLInputElement>("#workspace-export-files input").forEach((input) => { input.checked = false; });
    updateWorkspaceExportSelection();
  };
  $("workspace-export-submit").onclick = () => void submitWorkspaceExport();
  $<HTMLButtonElement>("workspace-export-cancel").onclick = () => $<HTMLDialogElement>("workspace-export-dialog").close();
  $<HTMLDialogElement>("workspace-export-dialog").addEventListener("cancel", (event) => {
    if (workspaceExportPending) event.preventDefault();
  });
  $("workspace-new-file").onclick = openWorkspaceCreateDialog;
  $("workspace-new-screen").onclick = openScreenCreateDialog;
  $("workspace-library").onclick = () => void openLibraryDialog();
  $<HTMLFormElement>("library-form").addEventListener("submit", (event) => void submitLibraryDialog(event));
  $("library-import-local").addEventListener("click", () => void importLocalLibraryFiles());
  $("library-cancel").onclick = () => {
    if (libraryOperationPending) return;
    stopLibraryAudio();
    $<HTMLDialogElement>("library-dialog").close("cancelled");
  };
  $<HTMLDialogElement>("library-dialog").addEventListener("cancel", (event) => {
    if (libraryOperationPending) {
      event.preventDefault();
      return;
    }
    stopLibraryAudio();
  });
  $<HTMLDialogElement>("library-dialog").addEventListener("close", (event) => {
    const dialog = event.currentTarget as HTMLDialogElement;
    stopLibraryAudio();
    restoreDialogOpener(dialog, "added");
  });
  $("screen-rename-form").addEventListener("submit", (event) => void submitScreenRenameDialog(event as SubmitEvent));
  $<HTMLButtonElement>("screen-rename-cancel").onclick = () => $<HTMLDialogElement>("screen-rename-dialog").close();
  $("screen-create-form").addEventListener("submit", (event) => void submitScreenCreateDialog(event as SubmitEvent));
  $("screen-create-dialog").addEventListener("cancel", (event) => {
    if (screenCreationPending) event.preventDefault();
  });
  $<HTMLDialogElement>("screen-create-dialog").addEventListener("close", (event) => {
    const dialog = event.currentTarget as HTMLDialogElement;
    restoreDialogOpener(dialog, "created");
    if (dialog.returnValue !== "created") {
      $<HTMLFormElement>("screen-create-form").reset();
      showScreenCreateError(null);
    }
  });
  $<HTMLButtonElement>("screen-create-cancel").onclick = () => {
    if (!screenCreationPending) $<HTMLDialogElement>("screen-create-dialog").close("cancelled");
  };
  $("workspace-create-form").addEventListener("submit", (event) => void submitWorkspaceCreateDialog(event as SubmitEvent));
  $("workspace-create-dialog").addEventListener("cancel", (event) => {
    if (workspaceFileCreationPending) event.preventDefault();
  });
  $<HTMLDialogElement>("workspace-create-dialog").addEventListener("close", (event) => {
    const dialog = event.currentTarget as HTMLDialogElement;
    restoreDialogOpener(dialog, "created");
    if (dialog.returnValue !== "created") {
      $<HTMLFormElement>("workspace-create-form").reset();
      showWorkspaceCreateError(null);
    }
  });
  $("workspace-create-cancel").onclick = () => {
    if (workspaceFileCreationPending) return;
    $<HTMLDialogElement>("workspace-create-dialog").close("cancelled");
  };
  $("workspace-rename-form").addEventListener("submit", (event) => void submitWorkspaceRenameDialog(event as SubmitEvent));
  $("workspace-rename-dialog").addEventListener("cancel", (event) => {
    if (workspaceRenamePending) event.preventDefault();
  });
  $("workspace-rename-cancel").onclick = () => {
    $<HTMLDialogElement>("workspace-rename-dialog").close();
    $<HTMLFormElement>("workspace-rename-form").reset();
    workspaceRenameTarget = null;
    showWorkspaceRenameError(null);
  };
  $<HTMLButtonElement>("workspace-delete-save").onclick = () => void chooseWorkspaceDeleteAction("save");
  $<HTMLButtonElement>("workspace-delete-submit").onclick = () => {
    const choice = hasDirtyTabsFor(workspaceDeleteTarget, workspaceState?.id) ? "discard" : "delete";
    void chooseWorkspaceDeleteAction(choice);
  };
  $("workspace-delete-dialog").addEventListener("cancel", (event) => {
    if (workspaceDeletePending) event.preventDefault();
    else workspaceDeleteTarget = null;
  });
  $<HTMLButtonElement>("workspace-delete-cancel").onclick = () => {
    if (workspaceDeletePending) return;
    $<HTMLDialogElement>("workspace-delete-dialog").close();
    workspaceDeleteTarget = null;
    showWorkspaceDeleteError(null);
  };
  $("btn-explorer").onclick = toggleExplorer;
  const titlebarWorkspace = document.querySelector<HTMLButtonElement>("#titlebar-workspace");
  if (titlebarWorkspace) titlebarWorkspace.onclick = toggleExplorer;

  $("workspace-tree").addEventListener("keydown", (event) => {
    if (!(event instanceof KeyboardEvent)) return;
    const current = event.target instanceof HTMLButtonElement ? event.target : null;
    if (!current?.matches("[role=treeitem]")) return;
    const items = [...$("workspace-tree").querySelectorAll<HTMLButtonElement>("[role=treeitem]")];
    const index = items.indexOf(current);
    const focus = (item?: HTMLButtonElement) => {
      if (item) {
        event.preventDefault();
        item.focus();
      }
    };
    if (event.key === "ArrowDown") focus(items[index + 1]);
    else if (event.key === "ArrowUp") focus(items[index - 1]);
    else if (event.key === "Home") focus(items[0]);
    else if (event.key === "End") focus(items[items.length - 1]);
    else if (event.key === "ArrowRight" && current.classList.contains("is-folder")) {
      const path = current.dataset.path!;
      if (current.getAttribute("aria-expanded") === "false") {
        event.preventDefault();
        if (path === PROJECT_ROOT_PATH || path === PROGRAMA_ROOT_PATH) rootProjectCollapsed = false;
        else expandedWorkspaceFolders.add(path);
        renderWorkspaceExplorer();
        $("workspace-tree").querySelector<HTMLButtonElement>(`[data-path="${CSS.escape(path)}"]`)?.focus();
      } else if (items[index + 1]?.dataset.depth === String(Number(current.dataset.depth) + 1)) {
        focus(items[index + 1]);
      }
    } else if (event.key === "ArrowLeft") {
      const path = current.dataset.path!;
      if (current.getAttribute("aria-expanded") === "true") {
        event.preventDefault();
        if (path === PROJECT_ROOT_PATH || path === PROGRAMA_ROOT_PATH) rootProjectCollapsed = true;
        else expandedWorkspaceFolders.delete(path);
        renderWorkspaceExplorer();
        $("workspace-tree").querySelector<HTMLButtonElement>(`[data-path="${CSS.escape(path)}"]`)?.focus();
      } else {
        const depth = Number(current.dataset.depth);
        focus(items.slice(0, index).reverse().find((item) => Number(item.dataset.depth) === depth - 1));
      }
    }
  });

  return {
    render: renderWorkspaceExplorer,
    renderProgramaControls,
    activeProjectKey,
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
      return Boolean(tab.projectKey || tab.workspacePath?.toLowerCase().endsWith(".programa")
        || (tab.workspaceId === workspaceState?.id && tab.workspacePath && programaProjectForPath(programa, tab.workspacePath)));
    },
    inspectPrograma(tab: Tab | undefined, source: string) {
      if (!tab?.workspaceId || !tab.workspacePath) return Promise.resolve(null);
      if (!tab.projectKey && !tab.workspacePath.toLowerCase().endsWith(".programa")
        && (tab.workspaceId !== workspaceState?.id || !hasProgramaManifest(workspaceState.entries))) return Promise.resolve(null);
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
    newScreen: openScreenCreateDialog,
    /** Abre o diálogo "Novo projeto desktop" já com um projeto de exemplo. */
    newDesktopProject(example: { id: string; name: string; kind?: api.ProjectKind }) {
      openDesktopProjectDialog(example);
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
      return workspaceId === workspaceState?.id
        && collectWorkspaceFiles(workspaceState?.entries ?? []).some((file) => file.path === path);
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
      for (const screen of screensContaining(groupScreens(refreshed.entries), relativePath)) expandedWorkspaceFolders.add(screen);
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
      if (project?.closed && !await updatePrograma((id) => api.showProgramaProject(id, project.key))) return false;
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
