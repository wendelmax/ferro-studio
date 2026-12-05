// Renderização e navegação por teclado da árvore do Explorador de workspace.

import type * as api from "../api/index.ts";
import { $ } from "../dom.ts";
import { ALL_FILE_KINDS, describeExtensions } from "../files/file-formats.ts";
import type { ContextualHelpLevel } from "../help/contextual-guidance.ts";
import { icon } from "../icons.ts";
import {
  type ExplorerEntry,
  type ExplorerView,
  explorerFolderTree,
  explorerIconName,
  explorerIconTone,
  explorerTree,
  flattenWorkspaceEntries,
  isExplorerBranch,
  PROGRAMA_ROOT_PATH,
  PROJECT_ROOT_PATH,
  type ProgramaInfo,
  type ScreenEntry,
  screensContaining,
  type WorkspaceEntry,
  workspaceCloseScope,
  workspaceProjectBadge,
} from "./workspace-explorer.ts";

type WorkspaceFile = Extract<WorkspaceEntry, { kind: "file" }>;

export interface WorkspaceTreeRenderOptions {
  workspaceState: api.WorkspaceListing | null;
  programa: ProgramaInfo | null;
  explorerView: ExplorerView;
  workspaceLoading: boolean;
  workspaceError: string | null;
  workspaceExportPending: boolean;
  selectedWorkspacePath: string | null;
  expandedWorkspaceFolders: Set<string>;
  rootProjectCollapsed: boolean;
  contextualGuidance: {
    level(): ContextualHelpLevel;
    isDismissed(id: string): boolean;
  };
  renderExpandIcon: (isExpanded: boolean) => HTMLElement;
  onBindContextMenu: (
    button: HTMLButtonElement,
    entry: ExplorerEntry,
    tree: HTMLUListElement,
  ) => void;
  onSelectScreen: (screen: ScreenEntry) => void;
  onToggleRoot: (path: string, tree: HTMLUListElement) => void;
  onToggleBranch: (entry: ExplorerEntry, tree: HTMLUListElement) => void;
  onOpenReference: (name: string) => void;
  onSelectFile: (entry: WorkspaceFile) => void;
  onKeepOpen: (path: string) => void;
  onOpenProperties: (project: WorkspaceFile) => void;
  onCloseProject: (key: string) => Promise<void>;
  onExportProgramaWeb: () => Promise<void>;
  onAddReference: (projectKey: string) => void;
  onRemoveReference: (projectKey: string, name: string) => Promise<void>;
  onRenameScreen: (screen: ScreenEntry) => void;
  onConvertScreen: (screen: ScreenEntry) => Promise<void>;
  onRenameFile: (entry: WorkspaceFile) => void;
  onDeleteFile: (entry: WorkspaceFile) => void;
  renderProgramaControls: () => void;
}

/** Botão compacto de ação inline numa linha da árvore do Explorador. */
export function treeAction(text: string, label: string, action: () => void | Promise<void>) {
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

/** Atualiza o estado visual da árvore do Explorador e suas mensagens de apoio. */
export function renderWorkspaceTree(options: WorkspaceTreeRenderOptions) {
  const {
    workspaceState,
    programa,
    explorerView,
    workspaceLoading,
    workspaceError,
    workspaceExportPending,
    selectedWorkspacePath,
    expandedWorkspaceFolders,
    rootProjectCollapsed,
    contextualGuidance,
  } = options;

  $("workspace-explorer").setAttribute("aria-busy", String(workspaceLoading));
  const tree = $<HTMLUListElement>("workspace-tree");
  const message = $("workspace-tree-state");
  const name = $("workspace-name");
  const openButtons = [
    $<HTMLButtonElement>("home-open-project"),
    $<HTMLButtonElement>("home-open-folder"),
    $<HTMLButtonElement>("workspace-open-folder"),
  ];
  openButtons.forEach((button) => {
    button.disabled = workspaceLoading;
  });
  $<HTMLButtonElement>("workspace-refresh").disabled = !workspaceState || workspaceLoading;
  $<HTMLButtonElement>("workspace-export").disabled =
    !workspaceState || workspaceLoading || workspaceExportPending;
  $<HTMLButtonElement>("workspace-new-file").disabled = !workspaceState || workspaceLoading;
  $<HTMLButtonElement>("workspace-new-screen").disabled = !workspaceState || workspaceLoading;
  $<HTMLButtonElement>("workspace-library").disabled = !workspaceState || workspaceLoading;
  name.hidden = !workspaceState;
  name.textContent = workspaceState?.name ?? "";
  const titlebarWorkspaceName = document.querySelector<HTMLElement>("#titlebar-workspace-name");
  if (titlebarWorkspaceName)
    titlebarWorkspaceName.textContent = workspaceState?.name ?? "Sem projeto";
  const titlebarWorkspaceBtn = document.querySelector<HTMLButtonElement>("#titlebar-workspace");
  if (titlebarWorkspaceBtn) {
    titlebarWorkspaceBtn.title = workspaceState
      ? `Projeto aberto: ${workspaceState.name} (clique para alternar o Explorador)`
      : "Abrir pasta de projeto ou alternar o Explorador (Ctrl+Shift+E)";
  }

  options.renderProgramaControls();
  $("workspace-view").hidden = !workspaceState;
  $("workspace-view-programa").setAttribute("aria-pressed", String(explorerView === "programa"));
  $("workspace-view-pastas").setAttribute("aria-pressed", String(explorerView === "pastas"));
  const explorerEntries =
    explorerView === "pastas"
      ? explorerFolderTree(workspaceState?.entries ?? [])
      : explorerTree(workspaceState?.name ?? "", workspaceState?.entries ?? [], programa);
  if (selectedWorkspacePath) {
    for (const screen of screensContaining(explorerEntries, selectedWorkspacePath))
      expandedWorkspaceFolders.add(screen);
  }
  // O nó do projeto da pasta aberta começa aberto, como no Visual Studio.
  const expanded = new Set(expandedWorkspaceFolders);
  if (!rootProjectCollapsed) expanded.add(programa ? PROGRAMA_ROOT_PATH : PROJECT_ROOT_PATH);
  const rows = flattenWorkspaceEntries(explorerEntries, expanded);
  tree.setAttribute(
    "aria-label",
    workspaceState ? `Arquivos em ${workspaceState.name}` : "Arquivos do projeto",
  );

  const items = rows.map(({ entry, depth, position, setSize }) => {
    const item = document.createElement("li");
    item.setAttribute("role", "none");
    const button = document.createElement("button");
    const isScreen = entry.kind === "screen";
    const isFolder = isExplorerBranch(entry);
    const isExpanded = isFolder && expanded.has(entry.path);
    const project =
      entry.kind === "folder" || entry.kind === "project"
        ? entry.project
        : entry.kind === "programa"
          ? entry.manifest
          : undefined;
    const marker = document.createElement("span");
    marker.className = "workspace-tree-marker";
    marker.setAttribute("aria-hidden", "true");
    // A seta de abrir e fechar fica antes do ícone, como no Solution Explorer.
    if (isFolder) marker.replaceChildren(options.renderExpandIcon(isExpanded));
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
    button.setAttribute(
      "aria-selected",
      String(
        isScreen
          ? selectedWorkspacePath === entry.design.path
          : !isFolder && selectedWorkspacePath === entry.path,
      ),
    );
    button.style.paddingInlineStart = "8px";
    if (entry.kind === "screen") {
      // Nó de tela: abre o desenho e mostra o .design e o .fer dentro dele.
      const screen = entry;
      button.setAttribute("aria-expanded", String(isExpanded));
      button.setAttribute(
        "aria-label",
        `${screen.name}, tela${screen.code ? " com código" : " sem código"}${isExpanded ? ", expandida" : ", recolhida"}`,
      );
      button.title = screen.code
        ? `Tela ${screen.name}: ${screen.design.name} (desenho) e ${screen.code.name} (código)`
        : `Tela ${screen.name}: ${screen.design.name} (desenho); o código é criado no primeiro evento`;
      if (screen.folder) button.title += ` · pasta ${screen.folder.split("/").pop()}`;
      button.onclick = () => options.onSelectScreen(screen);
    } else if (isFolder) {
      button.setAttribute("aria-expanded", String(isExpanded));
      const labelKind =
        entry.kind === "programa"
          ? "programa"
          : entry.kind === "references"
            ? "referências"
            : project
              ? "projeto"
              : "pasta";
      button.setAttribute(
        "aria-label",
        `${entry.name}, ${labelKind}${isExpanded ? ", expandido" : ", recolhido"}`,
      );
      if (entry.kind === "project")
        button.title = `${entry.info.displayName} (${entry.info.manifestPath})`;
      else if (project) button.title = `${labelKind} ${entry.name} (${project.name})`;
      button.onclick = () => {
        if (entry.path === PROJECT_ROOT_PATH || entry.path === PROGRAMA_ROOT_PATH) {
          options.onToggleRoot(entry.path, tree);
          return;
        }
        options.onToggleBranch(entry, tree);
      };
    } else if (entry.kind === "reference") {
      button.setAttribute("aria-label", `${entry.name}, projeto referenciado`);
      button.onclick = () => options.onOpenReference(entry.name);
    } else {
      button.setAttribute("aria-label", `${entry.name}, arquivo`);
      button.onclick = () => options.onSelectFile(entry);
    }
    // Clique simples abre em visualização; dois cliques mantêm a aba (VS Code).
    const keepPath =
      entry.kind === "screen" ? entry.design.path : entry.kind === "file" ? entry.path : null;
    if (keepPath) button.ondblclick = () => options.onKeepOpen(keepPath);
    options.onBindContextMenu(button, entry, tree);
    button.append(marker, glyph, label);
    if (isScreen || project) {
      const badge = document.createElement("span");
      badge.className = "workspace-tree-badge";
      badge.textContent =
        entry.kind === "programa"
          ? "programa"
          : entry.kind === "project"
            ? workspaceProjectBadge(entry.info)
            : project
              ? "projeto"
              : "tela";
      badge.setAttribute("aria-hidden", "true");
      button.append(badge);
    }
    if (project)
      button.setAttribute("aria-selected", String(selectedWorkspacePath === project.path));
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
        options.onOpenProperties(project);
      };
      actions.append(properties);
      if (entry.kind === "project")
        actions.append(
          treeAction("×", workspaceCloseScope(true, entry.info.key), () =>
            options.onCloseProject(entry.info.key),
          ),
        );
      if (
        entry.kind === "programa" &&
        programa?.projects.some((p) => p.isInitial && p.kind === "game")
      ) {
        actions.append(
          treeAction("↗", "Exportar jogo para WebAssembly", options.onExportProgramaWeb),
        );
      }
      projectActions = actions;
    }
    row.style.paddingInlineStart = `${depth * 16}px`;
    row.append(button);
    if (projectActions) row.append(projectActions);
    if (entry.kind === "references" || entry.kind === "reference") {
      const actions = document.createElement("div");
      actions.className = "workspace-file-actions";
      actions.append(
        entry.kind === "references"
          ? treeAction("＋", `Adicionar referência a ${entry.projectKey}`, () =>
              options.onAddReference(entry.projectKey),
            )
          : treeAction("−", `Remover referência a ${entry.name}`, () =>
              options.onRemoveReference(entry.projectKey, entry.name),
            ),
      );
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
        options.onRenameScreen(entry);
      };
      actions.append(rename);
      row.append(actions);
    }
    if (entry.kind === "screen" && !entry.folder) {
      // Tela solta (antes da Emenda 6): oferece pôr os dois arquivos na pasta Nome.tela.
      const actions =
        row.querySelector<HTMLDivElement>(".workspace-file-actions") ??
        document.createElement("div");
      actions.className = "workspace-file-actions";
      const convert = document.createElement("button");
      convert.type = "button";
      convert.textContent = "⇲";
      convert.title = `Pôr a tela ${entry.name} na pasta ${entry.name}.tela`;
      convert.setAttribute("aria-label", convert.title);
      convert.dataset.action = "workspace-convert-screen";
      convert.onclick = (event) => {
        event.stopPropagation();
        void options.onConvertScreen(entry);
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
        options.onRenameFile(entry);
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
        options.onDeleteFile(entry);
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
  const guidanceLevel = contextualGuidance.level();
  const showGuidance =
    !workspaceLoading &&
    !workspaceError &&
    !workspaceState &&
    guidanceLevel !== "off" &&
    !contextualGuidance.isDismissed("explorer-empty");
  guidance.hidden = !showGuidance;
  $("workspace-tree-guidance-summary").textContent =
    guidanceLevel === "complete"
      ? "Abra uma pasta para ver os arquivos e as telas do projeto aqui."
      : "Abra uma pasta para ver os arquivos do projeto.";
  $("workspace-tree-guidance-tip").hidden = !showGuidance || guidanceLevel !== "complete";
}

/** Liga navegação por setas e expandir/recolher via teclado na árvore do Explorador. */
export function bindWorkspaceTreeKeyboard(
  tree: HTMLElement,
  onSetRootCollapsed: (collapsed: boolean) => void,
  onSetFolderExpanded: (path: string, expanded: boolean) => void,
  onRender: () => void,
) {
  tree.addEventListener("keydown", (event) => {
    if (!(event instanceof KeyboardEvent)) return;
    const current = event.target instanceof HTMLButtonElement ? event.target : null;
    if (!current?.matches("[role=treeitem]")) return;
    const items = [...tree.querySelectorAll<HTMLButtonElement>("[role=treeitem]")];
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
        if (path === PROJECT_ROOT_PATH || path === PROGRAMA_ROOT_PATH) onSetRootCollapsed(false);
        else onSetFolderExpanded(path, true);
        onRender();
        tree.querySelector<HTMLButtonElement>(`[data-path="${CSS.escape(path)}"]`)?.focus();
      } else if (items[index + 1]?.dataset.depth === String(Number(current.dataset.depth) + 1)) {
        focus(items[index + 1]);
      }
    } else if (event.key === "ArrowLeft") {
      const path = current.dataset.path!;
      if (current.getAttribute("aria-expanded") === "true") {
        event.preventDefault();
        if (path === PROJECT_ROOT_PATH || path === PROGRAMA_ROOT_PATH) onSetRootCollapsed(true);
        else onSetFolderExpanded(path, false);
        onRender();
        tree.querySelector<HTMLButtonElement>(`[data-path="${CSS.escape(path)}"]`)?.focus();
      } else {
        const depth = Number(current.dataset.depth);
        focus(
          items
            .slice(0, index)
            .reverse()
            .find((item) => Number(item.dataset.depth) === depth - 1),
        );
      }
    }
  });
}
