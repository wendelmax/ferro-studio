// Diálogos do Explorador: novo projeto, novo arquivo, renomear, excluir,
// nova/renomear tela, biblioteca de recursos e exportação de arquivos.

import { ask, open as openDialog } from "@tauri-apps/plugin-dialog";
import * as api from "../api/index.ts";
import { projectFolderOf } from "../designer/screen-files.ts";
import { $ } from "../dom.ts";
import type { RecentWorkspaceKind } from "../files/recent-workspaces.ts";
import { setStatus } from "../shell/status.ts";
import type { Tab } from "../state/tab.ts";
import {
  collectWorkspaceFiles,
  desktopProjectLibraryChoices,
  groupScreens,
  type ProgramaInfo,
  type ScreenEntry,
  screenOfFolder,
  screensContaining,
  validateDesktopProjectName,
  type WorkspaceEntry,
  workspaceParentFolders,
  workspaceRenameFileName,
  workspaceSourceFileName,
  workspaceSubfolderPath,
} from "./workspace-explorer.ts";
import { workspaceExportStatus } from "./workspace-export-state.ts";
import {
  applyWorkspaceRenameToTabs,
  deleteWorkspaceFileFlow,
  prepareWorkspaceRename,
} from "./workspace-file-actions.ts";

type WorkspaceFile = Extract<WorkspaceEntry, { kind: "file" }>;

function selectOptions(
  select: HTMLSelectElement,
  options: { value: string; label: string }[],
  value: string,
) {
  select.replaceChildren(
    ...options.map((option) =>
      Object.assign(document.createElement("option"), {
        value: option.value,
        textContent: option.label,
      }),
    ),
  );
  select.value = options.some((option) => option.value === value)
    ? value
    : (options[0]?.value ?? "");
}

function isOpenIn(tab: Tab, workspaceId: string | undefined, path: string | undefined): boolean {
  return Boolean(
    workspaceId && path && tab.workspaceId === workspaceId && tab.workspacePath === path,
  );
}

export interface WorkspaceDialogsDeps {
  getWorkspaceState: () => api.WorkspaceListing | null;
  setWorkspaceState: (next: api.WorkspaceListing | null) => void;
  getPrograma: () => ProgramaInfo | null;
  adoptPrograma: (graph: ProgramaInfo | null) => void;
  getWorkspaceLoading: () => boolean;
  getSelectedWorkspacePath: () => string | null;
  setSelectedWorkspacePath: (path: string | null) => void;
  getSelectedWorkspaceFolder: () => string | null;
  setSelectedWorkspaceFolder: (folder: string | null) => void;
  clearExpandedFolders: () => void;
  addExpandedFolder: (folder: string) => void;
  setWorkspaceError: (error: string | null) => void;
  nextRequest: () => number;
  isCurrentRequest: (request: number) => boolean;
  setExportPending: (pending: boolean) => void;
  isExportPending: () => boolean;
  renderExplorer: () => void;
  setExplorerVisible: (visible: boolean) => void;
  loadPrograma: (listing: api.WorkspaceListing) => Promise<ProgramaInfo | null>;
  refreshWorkspace: () => Promise<boolean>;
  workspaceHasManifest: (entries: api.WorkspaceListing["entries"]) => boolean;
  rememberRecent: (path: string, kind: RecentWorkspaceKind) => void;
  openWorkspaceFile: (entry: WorkspaceFile, options?: { preview?: boolean }) => Promise<void>;
  screenOpened?: () => void;
  activeProjectKey: () => string | undefined;
  createFileOptions: () => { value: string; label: string }[];
  tabs: () => Tab[];
  replaceTabs: (tabs: Tab[]) => void;
  activeId: () => number;
  homeId: number;
  activate: (id: number) => void;
  isDirty: (tab: Tab) => boolean;
  saveTab: (tab: Tab) => Promise<boolean>;
  reloadTab: (tab: Tab, text: string) => void;
  cancelAutoSave: (tabId: number) => void;
  renderTabs: () => void;
}

/** Monta e liga todos os diálogos modais gerenciados pelo Explorador. */
export function createWorkspaceDialogs(deps: WorkspaceDialogsDeps) {
  const { openWorkspaceFile, refreshWorkspace } = deps;
  let workspaceFileCreationPending = false;
  let desktopProjectCreationPending = false;
  let desktopProjectExample: string | null = null;
  let screenCreationPending = false;
  let workspaceRenameTarget: WorkspaceFile | null = null;
  let workspaceRenamePending = false;
  let workspaceDeleteTarget: WorkspaceFile | null = null;
  let workspaceDeletePending = false;
  /** O nome do programa acompanha o do projeto até a pessoa mudá-lo (como no Visual Studio). */
  let programaNameEdited = false;
  let screenRenameTarget: ScreenEntry | null = null;

  /** Itens da biblioteca de recursos, carregados uma vez. */
  let libraryItems: api.LibraryItem[] | null = null;
  let libraryAudio: HTMLAudioElement | null = null;
  let libraryOperationPending = false;
  let libraryDialogLoading = false;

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

  function chosenProjectKind(): "programa" | "console" | "janelas" | "jogo" {
    const chosen = document.querySelector<HTMLInputElement>(
      'input[name="project-kind"]:checked',
    )?.value;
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
      $<HTMLInputElement>("desktop-programa-name").value =
        $<HTMLInputElement>("desktop-project-name").value;
    }
  }

  function showDesktopProjectError(message: string | null) {
    const error = $("desktop-project-error");
    error.textContent = message ?? "";
    error.hidden = !message;
  }

  /** Diálogo "Novo projeto": tipo e nome, depois o local no seletor do sistema. */
  function openDesktopProjectDialog(
    example: { id: string; name: string; kind?: api.ProjectKind } | null = null,
  ) {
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
      const radio = document.querySelector<HTMLInputElement>(
        `input[name="project-kind"][value="${kind}"]`,
      );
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

  async function submitDesktopProjectDialog(event: SubmitEvent) {
    event.preventDefault();
    if (deps.getWorkspaceLoading() || desktopProjectCreationPending) return;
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
    const request = deps.nextRequest();
    desktopProjectCreationPending = true;
    submit.disabled = true;
    cancel.disabled = true;
    dialog.setAttribute("aria-busy", "true");
    showDesktopProjectError(null);
    let created: Awaited<ReturnType<typeof api.createDesktopProject>> | null;
    try {
      // Aplicativo e jogo: o programa com o nome dele e as bibliotecas escolhidas.
      const options =
        !desktopProjectExample && kind !== "programa"
          ? {
              game: kind === "jogo",
              console: kind === "console",
              logic: $<HTMLInputElement>("desktop-programa-logic").checked,
              resources: $<HTMLInputElement>("desktop-programa-resources").checked,
              programaName: programName,
            }
          : undefined;
      created = await api.createDesktopProject(name, desktopProjectExample, kind, options);
    } catch (message) {
      if (deps.isCurrentRequest(request)) {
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
    if (!deps.isCurrentRequest(request) || !created) {
      desktopProjectCreationPending = false;
      dialog.removeAttribute("aria-busy");
      submit.disabled = false;
      cancel.disabled = false;
      return;
    }

    dialog.close("created");
    deps.setWorkspaceState(created.listing);
    deps.setWorkspaceError(null);
    deps.adoptPrograma(null);
    deps.setSelectedWorkspacePath(created.openPath);
    deps.setSelectedWorkspaceFolder(null);
    deps.clearExpandedFolders();
    deps.setExplorerVisible(true);
    deps.renderExplorer();
    try {
      const graph = await deps.loadPrograma(created.listing);
      if (!deps.isCurrentRequest(request)) return;
      deps.adoptPrograma(graph);
      deps.renderExplorer();
      const rootPath = await api.workspaceRootPath(created.listing.id);
      deps.rememberRecent(
        rootPath,
        deps.workspaceHasManifest(created.listing.entries) ? "project" : "folder",
      );
      await openWorkspaceFile({
        kind: "file",
        name: created.openPath.split("/").pop() ?? created.openPath,
        path: created.openPath,
      });
      setStatus(`Projeto criado: ${created.listing.name}`, "ok");
    } catch (error) {
      if (deps.isCurrentRequest(request)) {
        setStatus(
          `Projeto criado, mas não foi possível abri-lo: ${String(error).replace(/^Error: /, "")}`,
          "error",
        );
      }
    } finally {
      desktopProjectCreationPending = false;
      dialog.removeAttribute("aria-busy");
      submit.disabled = false;
      cancel.disabled = false;
    }
  }

  function showWorkspaceCreateError(
    message: string | null,
    invalidField: "name" | "folder" | null = null,
  ) {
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
    if (!deps.getWorkspaceState() || workspaceRenamePending) return;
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
    const workspace = deps.getWorkspaceState();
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
      const openTabs = deps.tabs().filter((tab) => isOpenIn(tab, workspace.id, original.path));
      const previousActive = deps.activeId();
      const preparation = await prepareWorkspaceRename({
        tabs: openTabs,
        sourcePath: original.path,
        isDirty: deps.isDirty,
        confirmSave: () =>
          ask(`"${original.name}" tem alterações não salvas. Salvar antes de renomear?`, {
            title: "Renomear arquivo",
            kind: "warning",
            okLabel: "Salvar e renomear",
            cancelLabel: "Cancelar",
          }),
        saveTab: deps.saveTab,
      });
      deps.activate(previousActive);
      if (preparation === "cancelled") return;
      if (preparation === "save-failed") {
        showWorkspaceRenameError("Não foi possível salvar. O arquivo não foi renomeado.");
        return;
      }

      const renamed = await api.renameWorkspaceFile(workspace.id, original.path, newName);
      if (deps.getWorkspaceState()?.id !== workspace.id) return;
      applyWorkspaceRenameToTabs(openTabs, original.path, renamed.file);
      deps.setWorkspaceState(renamed.listing);
      deps.setWorkspaceError(null);
      deps.setSelectedWorkspacePath(renamed.file.relativePath);
      deps.renderExplorer();
      deps.renderTabs();
      $<HTMLDialogElement>("workspace-rename-dialog").close();
      $<HTMLFormElement>("workspace-rename-form").reset();
      workspaceRenameTarget = null;
      setStatus(`Renomeado: ${newName}`, "ok");
      queueMicrotask(() =>
        $("workspace-tree")
          .querySelector<HTMLButtonElement>(
            `[data-path="${CSS.escape(renamed.file.relativePath)}"]`,
          )
          ?.focus(),
      );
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
    return deps.tabs().some((tab) => isOpenIn(tab, workspaceId, entry?.path) && deps.isDirty(tab));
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
    const workspace = deps.getWorkspaceState();
    if (!workspace || workspaceDeletePending) return;
    workspaceDeleteTarget = entry;
    showWorkspaceDeleteError(null);
    updateWorkspaceDeleteDialog(entry, workspace.id);
    $<HTMLDialogElement>("workspace-delete-dialog").showModal();
    $("workspace-delete-cancel").focus();
  }

  async function chooseWorkspaceDeleteAction(choice: "save" | "delete" | "discard") {
    const workspace = deps.getWorkspaceState();
    const target = workspaceDeleteTarget;
    if (!workspace || !target || workspaceDeletePending) return;

    const buttons = [
      $<HTMLButtonElement>("workspace-delete-save"),
      $<HTMLButtonElement>("workspace-delete-submit"),
      $<HTMLButtonElement>("workspace-delete-cancel"),
    ];
    workspaceDeletePending = true;
    buttons.forEach((button) => {
      button.disabled = true;
    });
    showWorkspaceDeleteError(null);
    try {
      const previousActive = deps.activeId();
      const result = await deleteWorkspaceFileFlow({
        tabs: deps.tabs(),
        workspaceId: workspace.id,
        filePath: target.path,
        choice,
        isDirty: deps.isDirty,
        saveTab: deps.saveTab,
        deleteFile: () => api.deleteWorkspaceFile(workspace.id, target.path),
      });
      if (choice === "save") deps.activate(previousActive);
      if (result.status === "cancelled") return;
      if (result.status === "save-failed") {
        showWorkspaceDeleteError(
          "Não foi possível salvar todas as alterações. O arquivo foi mantido.",
        );
        updateWorkspaceDeleteDialog(target, workspace.id);
        return;
      }
      if (result.status === "needs-decision") {
        showWorkspaceDeleteError(
          "Há alterações não salvas. Escolha salvar ou descartar antes de excluir.",
        );
        updateWorkspaceDeleteDialog(target, workspace.id);
        return;
      }
      if (result.status === "saved") {
        $<HTMLDialogElement>("workspace-delete-dialog").close();
        workspaceDeleteTarget = null;
        setStatus(`Alterações salvas; arquivo mantido: ${target.name}`, "ok");
        return;
      }

      if (deps.getWorkspaceState()?.id !== workspace.id) return;
      const deleted = result.deletion;
      deps.setWorkspaceState(deleted.listing);
      deps.setWorkspaceError(null);
      if (deps.getSelectedWorkspacePath() === target.path) deps.setSelectedWorkspacePath(null);
      for (const tab of result.deletedTabs) deps.cancelAutoSave(tab.id);
      deps.replaceTabs(result.remainingTabs);
      const activeWasDeleted = result.deletedTabs.some((tab) => tab.id === deps.activeId());
      deps.renderExplorer();
      if (activeWasDeleted) {
        const tabs = deps.tabs();
        deps.activate(tabs[tabs.length - 1]?.id ?? deps.homeId);
      } else {
        deps.renderTabs();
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
      buttons.forEach((button) => {
        button.disabled = false;
      });
    }
  }

  /** Pasta onde uma tela nova é criada: a selecionada, mas nunca dentro de outra `Nome.tela`. */
  function screenTargetFolder(): string {
    const parts = (deps.getSelectedWorkspaceFolder() ?? "").split("/").filter(Boolean);
    while (parts.length && screenOfFolder(parts[parts.length - 1])) parts.pop();
    return parts.join("/");
  }

  function showScreenCreateError(message: string | null) {
    const error = $("screen-create-error");
    error.textContent = message ?? "";
    error.hidden = !message;
    $("screen-create-name").setAttribute("aria-invalid", String(Boolean(message)));
  }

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

  function showLibraryError(message: string | null) {
    const error = $("library-error");
    error.textContent = message ?? "";
    error.hidden = !message;
  }

  /** Bibliotecas de recursos do programa aberto: os itens viram constantes nelas. */
  function resourceLibraries() {
    return (
      deps
        .getPrograma()
        ?.projects.filter(
          (project) => project.kind === "library" && project.purpose === "resources",
        ) ?? []
    );
  }

  /** Num programa com biblioteca de recursos, o destino e o código com a constante. */
  function renderLibraryTarget() {
    const libraries = resourceLibraries();
    const target = $<HTMLSelectElement>("library-target");
    $("library-target-label").hidden = libraries.length === 0;
    selectOptions(
      target,
      libraries.map((project) => ({
        value: project.key,
        label: `${project.key} (${project.folder || "raiz"})`,
      })),
      libraries[0]?.key ?? "",
    );
    const hint = $("library-hint");
    const description = $("library-description");
    if (libraries.length) {
      const key = libraries[0].key;
      description.textContent =
        "Sprites e sons feitos para o Ferro Studio. Marque os que quiser: eles vão para a biblioteca de recursos do programa e viram constantes para usar no código.";
      hint.replaceChildren(
        "No código: ",
        Object.assign(document.createElement("code"), {
          textContent: `Graficos.carregar_imagem(${key}.nave_azul)`,
        }),
        " e ",
        Object.assign(document.createElement("code"), {
          textContent: `Sons.carregar_som(${key}.moeda)`,
        }),
        ".",
      );
    } else {
      description.textContent =
        "Sprites e sons feitos para o Ferro Studio. Marque os que quiser: eles são copiados para recursos/ do projeto.";
      hint.replaceChildren(
        "No código: ",
        Object.assign(document.createElement("code"), {
          textContent: 'Graficos.carregar_imagem("recursos/sprites/nave_azul.png")',
        }),
        " e ",
        Object.assign(document.createElement("code"), {
          textContent: 'Sons.carregar_som("recursos/sons/moeda.wav")',
        }),
        ".",
      );
    }
  }

  /** Diálogo *Biblioteca de recursos*: sprites e sons para copiar em `recursos/`. */
  async function openLibraryDialog() {
    if (
      libraryOperationPending ||
      libraryDialogLoading ||
      $<HTMLDialogElement>("library-dialog").open
    )
      return;
    if (!deps.getWorkspaceState()) {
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

  async function submitLibraryDialog(event: SubmitEvent) {
    event.preventDefault();
    if (libraryOperationPending) return;
    const workspace = deps.getWorkspaceState();
    if (!workspace) return;
    const paths = [
      ...document.querySelectorAll<HTMLInputElement>("#library-form input[type=checkbox]:checked"),
    ].map((check) => check.value);
    if (paths.length === 0) {
      const firstItem = document.querySelector<HTMLInputElement>(
        "#library-form input[type=checkbox]",
      );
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
      const library = resourceLibraries().length
        ? $<HTMLSelectElement>("library-target").value
        : "";
      if (library) {
        // Num programa: a biblioteca de recursos cadastra cada item como constante.
        const usedBy = deps.activeProjectKey() ?? deps.getPrograma()?.initial ?? null;
        const result = await api.addLibraryItemsToPrograma(
          workspace.id,
          library,
          paths,
          usedBy === library ? null : usedBy,
        );
        addedToWorkspace = true;
        stopLibraryAudio();
        $<HTMLDialogElement>("library-dialog").close("added");
        deps.adoptPrograma(result.info);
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
      const refreshed = await deps.refreshWorkspace();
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
        setStatus(
          `Recursos adicionados, mas ocorreu um erro ao atualizar o Explorador: ${message}`,
          "error",
        );
      } else {
        setStatus(message, "error");
      }
    } finally {
      setLibraryOperationPending(false);
    }
  }

  async function importLocalLibraryFiles() {
    const workspace = deps.getWorkspaceState();
    if (!workspace) return;
    if (libraryOperationPending) return;
    setLibraryOperationPending(true);
    let importedToWorkspace = false;
    try {
      const selected = await openDialog({
        multiple: true,
        filters: [{ name: "Imagens e áudios", extensions: ["png", "wav"] }],
      });
      if (!selected) return;
      const paths = (Array.isArray(selected) ? selected : [selected]).filter(
        (path): path is string => typeof path === "string",
      );
      if (!paths.length) return;
      const library = resourceLibraries().length
        ? $<HTMLSelectElement>("library-target").value
        : "";
      if (library) {
        const usedBy = deps.activeProjectKey() ?? deps.getPrograma()?.initial ?? null;
        const result = await api.importLocalResourcesToPrograma(
          workspace.id,
          library,
          paths,
          usedBy === library ? null : usedBy,
        );
        importedToWorkspace = true;
        stopLibraryAudio();
        $<HTMLDialogElement>("library-dialog").close("added");
        deps.adoptPrograma(result.info);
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
        setStatus(
          `Recursos importados, mas ocorreu um erro ao atualizar o Explorador: ${message}`,
          "error",
        );
      } else {
        setStatus(message, "error");
      }
    } finally {
      setLibraryOperationPending(false);
    }
  }

  /** Mostra a listagem nova e abre a tela no designer. */
  async function showScreen(result: api.WorkspaceScreenResult) {
    deps.setWorkspaceState(result.listing);
    deps.setWorkspaceError(null);
    deps.setSelectedWorkspacePath(result.designPath);
    deps.setExplorerVisible(true);
    deps.renderExplorer();
    await openWorkspaceFile({
      kind: "file",
      name: result.designPath.split("/").pop() ?? result.designPath,
      path: result.designPath,
    });
    deps.screenOpened?.();
  }

  function openScreenCreateDialog() {
    const workspace = deps.getWorkspaceState();
    if (screenCreationPending || $<HTMLDialogElement>("screen-create-dialog").open) return;
    if (!workspace) {
      setStatus("Abra ou crie um projeto para adicionar telas.", "error");
      return;
    }
    $<HTMLFormElement>("screen-create-form").reset();
    showScreenCreateError(null);
    const folder = screenTargetFolder();
    $("screen-create-folder").textContent =
      `Em: ${folder ? `${workspace.name}/${folder}` : workspace.name}`;
    const dialog = $<HTMLDialogElement>("screen-create-dialog");
    captureDialogOpener(dialog);
    dialog.showModal();
    $("screen-create-name").focus();
  }

  async function submitScreenCreateDialog(event: SubmitEvent) {
    event.preventDefault();
    if (screenCreationPending) return;
    const workspace = deps.getWorkspaceState();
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
    if (deps.getWorkspaceState()?.id !== workspace.id) {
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
      setStatus(
        `Tela criada, mas não foi possível abri-la: ${String(error).replace(/^Error: /, "")}`,
        "error",
      );
    } finally {
      screenCreationPending = false;
      dialog.removeAttribute("aria-busy");
      submit.disabled = false;
      cancel.disabled = false;
    }
  }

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
  async function saveOpenFiles(
    workspaceId: string,
    paths: readonly string[],
    question: string,
    title: string,
  ): Promise<boolean> {
    const openTabs = deps
      .tabs()
      .filter((tab) => paths.some((path) => isOpenIn(tab, workspaceId, path)));
    const previousActive = deps.activeId();
    let asked = false;
    for (const path of paths) {
      const preparation = await prepareWorkspaceRename({
        tabs: openTabs,
        sourcePath: path,
        isDirty: deps.isDirty,
        confirmSave: async () => {
          if (!asked) {
            asked = await ask(question, {
              title,
              kind: "warning",
              okLabel: "Salvar e continuar",
              cancelLabel: "Cancelar",
            });
          }
          return asked;
        },
        saveTab: deps.saveTab,
      });
      deps.activate(previousActive);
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
    const workspace = deps.getWorkspaceState();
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
    const ready = await saveOpenFiles(
      workspace.id,
      affected,
      `Há arquivos do projeto com alterações não salvas. Salvar antes de renomear a tela ${screen.name}?`,
      "Renomear tela",
    );
    if (!ready) return;
    const submit = $<HTMLButtonElement>("screen-rename-submit");
    submit.disabled = true;
    showScreenRenameError(null);
    try {
      const renamed = await api.renameWorkspaceScreen(workspace.id, screen.design.path, newName);
      if (deps.getWorkspaceState()?.id !== workspace.id) return;
      const tabs = deps.tabs().filter((tab) => tab.workspaceId === workspace.id);
      for (const move of renamed.moved) {
        applyWorkspaceRenameToTabs(tabs, move.from, move.to);
      }
      // A janela renomeada e o código das outras telas mudaram no disco: as abas abertas recarregam.
      const reload = [...renamed.moved.map((move) => move.to.relativePath), ...renamed.changed];
      for (const tab of tabs) {
        if (!tab.workspacePath || !reload.includes(tab.workspacePath)) continue;
        const file = await api.readWorkspaceFile(workspace.id, tab.workspacePath);
        deps.reloadTab(tab, file.source);
      }
      deps.renderTabs();
      $<HTMLDialogElement>("screen-rename-dialog").close();
      screenRenameTarget = null;
      deps.setWorkspaceState(renamed.listing);
      deps.setSelectedWorkspacePath(renamed.designPath);
      deps.renderExplorer();
      setStatus(`Tela renomeada: ${screen.name} → ${newName}`, "ok");
    } catch (error) {
      showScreenRenameError(String(error).replace(/^Error: /, ""));
    } finally {
      submit.disabled = false;
    }
  }

  function openWorkspaceCreateDialog() {
    const dialog = $<HTMLDialogElement>("workspace-create-dialog");
    if (!deps.getWorkspaceState() || workspaceFileCreationPending || dialog.open) return;
    showWorkspaceCreateError(null);
    $<HTMLFormElement>("workspace-create-form").reset();
    const folderInput = $<HTMLInputElement>("workspace-create-folder");
    folderInput.value = deps.getSelectedWorkspaceFolder() ?? "";
    selectOptions(
      $<HTMLSelectElement>("workspace-create-language"),
      deps.createFileOptions(),
      "source",
    );
    captureDialogOpener(dialog);
    dialog.showModal();
    $("workspace-create-name").focus();
  }

  function updateWorkspaceExportSelection() {
    const exportPending = deps.isExportPending();
    const selectedCount = document.querySelectorAll<HTMLInputElement>(
      "#workspace-export-files input:checked",
    ).length;
    document
      .querySelectorAll<HTMLInputElement>("#workspace-export-files input")
      .forEach((input) => {
        input.disabled = exportPending;
      });
    const submit = $<HTMLButtonElement>("workspace-export-submit");
    submit.disabled = exportPending || selectedCount === 0;
    $<HTMLButtonElement>("workspace-export-select-all").disabled = exportPending;
    $<HTMLButtonElement>("workspace-export-select-none").disabled = exportPending;
    $<HTMLButtonElement>("workspace-export-cancel").disabled = exportPending;
    if (!exportPending)
      $("workspace-export-status").textContent = workspaceExportStatus(selectedCount);
  }

  function renderWorkspaceExportSelection() {
    const files = collectWorkspaceFiles(deps.getWorkspaceState()?.entries ?? []);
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
    if (!deps.getWorkspaceState() || deps.isExportPending()) return;
    $("workspace-export-error").hidden = true;
    $("workspace-export-error").textContent = "";
    renderWorkspaceExportSelection();
    const dialog = $<HTMLDialogElement>("workspace-export-dialog");
    dialog.showModal();
    document.querySelector<HTMLInputElement>("#workspace-export-files input")?.focus();
  }

  async function submitWorkspaceExport() {
    const workspace = deps.getWorkspaceState();
    if (!workspace || deps.isExportPending()) return;
    const relativePaths = [
      ...document.querySelectorAll<HTMLInputElement>("#workspace-export-files input:checked"),
    ].map((input) => input.value);
    const error = $("workspace-export-error");
    error.hidden = true;
    error.textContent = "";
    if (relativePaths.length === 0) {
      error.textContent = "Selecione ao menos um arquivo para exportar.";
      error.hidden = false;
      return;
    }

    deps.setExportPending(true);
    $("workspace-export-dialog").setAttribute("aria-busy", "true");
    $("workspace-export-status").textContent =
      "Escolha uma pasta de destino no seletor do sistema…";
    updateWorkspaceExportSelection();
    deps.renderExplorer();
    let cancelled = false;
    try {
      const result = await api.exportWorkspaceFiles(workspace.id, relativePaths);
      if (!result) {
        cancelled = true;
        return;
      }
      $<HTMLDialogElement>("workspace-export-dialog").close();
      setStatus(
        `${result.fileCount} ${result.fileCount === 1 ? "arquivo copiado" : "arquivos copiados"} para a pasta “${result.projectName}”.`,
        "ok",
      );
    } catch (message) {
      error.textContent = typeof message === "string" ? message : String(message);
      error.hidden = false;
    } finally {
      deps.setExportPending(false);
      $("workspace-export-dialog").removeAttribute("aria-busy");
      updateWorkspaceExportSelection();
      if (cancelled) {
        const selectedCount = document.querySelectorAll<HTMLInputElement>(
          "#workspace-export-files input:checked",
        ).length;
        $("workspace-export-status").textContent = workspaceExportStatus(
          selectedCount,
          "cancelled",
        );
      }
      deps.renderExplorer();
    }
  }

  async function submitWorkspaceCreateDialog(event: SubmitEvent) {
    event.preventDefault();
    if (workspaceFileCreationPending) return;
    const selected = deps.getWorkspaceState();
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
      if (deps.getWorkspaceState()?.id !== selected.id) return;
      const createdPath = folder ? `${folder}/${fileName}` : fileName;
      deps.setWorkspaceState(refreshed);
      deps.setWorkspaceError(null);
      deps.setSelectedWorkspacePath(createdPath);
      deps.setSelectedWorkspaceFolder(folder || null);
      for (const parent of workspaceParentFolders(createdPath)) {
        deps.addExpandedFolder(parent);
      }
      for (const screen of screensContaining(groupScreens(refreshed.entries), createdPath)) {
        deps.addExpandedFolder(screen);
      }
      deps.setExplorerVisible(true);
      deps.renderExplorer();
      $<HTMLDialogElement>("workspace-create-dialog").close("created");
      $<HTMLFormElement>("workspace-create-form").reset();
      const created = collectWorkspaceFiles(refreshed.entries).find(
        (entry) => entry.path === createdPath,
      );
      if (created) await openWorkspaceFile(created);
      else setStatus(`Arquivo criado: ${createdPath}`, "ok");
    } catch (error) {
      const message = String(error).replace(/^Error: /, "");
      if ($<HTMLDialogElement>("workspace-create-dialog").open) {
        showWorkspaceCreateError(message, "name");
        name.focus();
      } else {
        deps.setWorkspaceError(message);
        deps.renderExplorer();
        setStatus(message, "error");
      }
    } finally {
      workspaceFileCreationPending = false;
      submit.disabled = false;
      cancel.disabled = false;
    }
  }

  // Ligação dos eventos de formulário, cancelamento e fechamento dos diálogos.
  $("desktop-project-kind").addEventListener("change", syncDesktopProjectKind);
  $("desktop-project-name").addEventListener("input", () => {
    $<HTMLInputElement>("desktop-project-name").setAttribute("aria-invalid", "false");
    showDesktopProjectError(null);
    if (!programaNameEdited) {
      $<HTMLInputElement>("desktop-programa-name").value =
        $<HTMLInputElement>("desktop-project-name").value;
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
    document
      .querySelectorAll<HTMLInputElement>("#library-form input[type=checkbox]")
      .forEach((input) => {
        input.setAttribute("aria-invalid", "false");
      });
    showLibraryError(null);
  });
  $("home-new-project").onclick = () => openDesktopProjectDialog();
  $("workspace-new-project").onclick = () => openDesktopProjectDialog();
  $("btn-new-project").onclick = () => openDesktopProjectDialog();
  $("desktop-project-form").addEventListener(
    "submit",
    (event) => void submitDesktopProjectDialog(event as SubmitEvent),
  );
  $("desktop-project-dialog").addEventListener("cancel", (event) => {
    if (desktopProjectCreationPending) event.preventDefault();
  });
  $<HTMLDialogElement>("desktop-project-dialog").addEventListener("close", (event) => {
    restoreDialogOpener(event.currentTarget as HTMLDialogElement, "created");
  });
  $<HTMLButtonElement>("desktop-project-cancel").onclick = () => {
    if (!desktopProjectCreationPending)
      $<HTMLDialogElement>("desktop-project-dialog").close("cancelled");
  };

  $("workspace-export").onclick = openWorkspaceExportDialog;
  $("workspace-export-select-all").onclick = () => {
    document
      .querySelectorAll<HTMLInputElement>("#workspace-export-files input")
      .forEach((input) => {
        input.checked = true;
      });
    updateWorkspaceExportSelection();
  };
  $("workspace-export-select-none").onclick = () => {
    document
      .querySelectorAll<HTMLInputElement>("#workspace-export-files input")
      .forEach((input) => {
        input.checked = false;
      });
    updateWorkspaceExportSelection();
  };
  $("workspace-export-submit").onclick = () => void submitWorkspaceExport();
  $<HTMLButtonElement>("workspace-export-cancel").onclick = () =>
    $<HTMLDialogElement>("workspace-export-dialog").close();
  $<HTMLDialogElement>("workspace-export-dialog").addEventListener("cancel", (event) => {
    if (deps.isExportPending()) event.preventDefault();
  });

  $("workspace-new-file").onclick = openWorkspaceCreateDialog;
  $("workspace-new-screen").onclick = openScreenCreateDialog;
  $("workspace-library").onclick = () => void openLibraryDialog();
  $<HTMLFormElement>("library-form").addEventListener(
    "submit",
    (event) => void submitLibraryDialog(event),
  );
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

  $("screen-rename-form").addEventListener(
    "submit",
    (event) => void submitScreenRenameDialog(event as SubmitEvent),
  );
  $<HTMLButtonElement>("screen-rename-cancel").onclick = () =>
    $<HTMLDialogElement>("screen-rename-dialog").close();
  $("screen-create-form").addEventListener(
    "submit",
    (event) => void submitScreenCreateDialog(event as SubmitEvent),
  );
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

  $("workspace-create-form").addEventListener(
    "submit",
    (event) => void submitWorkspaceCreateDialog(event as SubmitEvent),
  );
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

  $("workspace-rename-form").addEventListener(
    "submit",
    (event) => void submitWorkspaceRenameDialog(event as SubmitEvent),
  );
  $("workspace-rename-dialog").addEventListener("cancel", (event) => {
    if (workspaceRenamePending) event.preventDefault();
  });
  $("workspace-rename-cancel").onclick = () => {
    $<HTMLDialogElement>("workspace-rename-dialog").close();
    $<HTMLFormElement>("workspace-rename-form").reset();
    workspaceRenameTarget = null;
    showWorkspaceRenameError(null);
  };

  $<HTMLButtonElement>("workspace-delete-save").onclick = () =>
    void chooseWorkspaceDeleteAction("save");
  $<HTMLButtonElement>("workspace-delete-submit").onclick = () => {
    const choice = hasDirtyTabsFor(workspaceDeleteTarget, deps.getWorkspaceState()?.id)
      ? "discard"
      : "delete";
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

  return {
    openDesktopProjectDialog,
    openWorkspaceCreateDialog,
    openWorkspaceRenameDialog,
    openWorkspaceDeleteDialog,
    openScreenCreateDialog,
    openScreenRenameDialog,
    openLibraryDialog,
    openWorkspaceExportDialog,
  };
}
