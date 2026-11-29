// Compilar: o executável do programa (Ctrl+Shift+B), a release para vários
// sistemas e a exportação para Rust (Cargo), todos no botão Compilar da barra.
//
// O executável é a VM Ferro com o programa gravado dentro: roda em qualquer
// computador do sistema escolhido, sem a IDE e sem Rust instalado.

import type { ContextMenuEntry } from "../shell/context-menu";
import type { Tab } from "../state/tab";

export interface ProgramLocation {
  workspaceId?: string;
  filePath?: string;
}

export interface ExecutableTarget {
  id: string;
  label: string;
  available: boolean;
  host: boolean;
}

export interface BuildApi {
  executableTargets: () => Promise<ExecutableTarget[]>;
  buildExecutable: (source: string, name: string, location: ProgramLocation) =>
    Promise<{ path: string; folder: string; target: string } | null>;
  releaseProgram: (source: string, name: string, version: string, targets: string[], location: ProgramLocation) =>
    Promise<{ folder: string; archives: string[] } | null>;
  executableProjectInfo: (workspaceId: string) => Promise<{ name: string; version: string } | null>;
  revealFolder: (path: string) => Promise<void>;
}

/** O executável vai para `dist/` do projeto ou ao lado do arquivo salvo. */
export function programLocation(tab: Pick<Tab, "workspaceId" | "path">): ProgramLocation {
  if (tab.workspaceId) return { workspaceId: tab.workspaceId };
  if (tab.path) return { filePath: tab.path };
  return {};
}

/** Nome do arquivo do programa, que dá nome ao executável. */
export function programFileName(tab: Pick<Tab, "workspacePath" | "path" | "exampleName">): string {
  const path = tab.workspacePath ?? tab.path ?? tab.exampleName ?? "programa.fer";
  return path.split(/[\\/]/).pop() || "programa.fer";
}

export type CompileKind = "program" | "screen" | "none";

export function compileMenuEntries(
  kind: CompileKind,
  busy: boolean,
  actions: { build: () => unknown; release: () => unknown; exportCargo: () => unknown },
): ContextMenuEntry[] {
  const program = kind === "program" && !busy;
  // Uma tela solta (fora de um projeto) não vira app: o menu diz por quê.
  const why = kind === "screen" ? " (abra a pasta do projeto da tela)" : "";
  return [
    { label: `Gerar executável${why}`, shortcut: "Ctrl+Shift+B", action: actions.build, disabled: !program },
    { label: `Lançar release…${why}`, action: actions.release, disabled: !program },
    "separator",
    { label: "Exportar para Rust (Cargo)", action: actions.exportCargo, disabled: kind === "none" || busy },
  ];
}

const errorText = (error: unknown) => String(error).replace(/^Error: /, "");

export interface BuildActionsDependencies {
  api: BuildApi;
  activeTab: () => Tab | undefined;
  currentSource: () => string;
  kind: (tab: Tab | undefined) => CompileKind;
  /** Há arquivos não salvos no projeto da aba: o app leva os arquivos do disco. */
  unsavedInProject: (tab: Tab) => boolean;
  busy: () => boolean;
  exportCargo: () => Promise<void>;
  showMenu: (entries: ContextMenuEntry[], x: number, y: number, label: string) => void;
  setStatus: (message: string, kind?: "error" | "ok") => void;
  dom: {
    releaseDialog: HTMLDialogElement;
    releaseForm: HTMLFormElement;
    releaseVersion: HTMLInputElement;
    releaseTargets: HTMLElement;
    releaseError: HTMLElement;
    releaseSubmit: HTMLButtonElement;
    releaseCancel: HTMLButtonElement;
    resultDialog: HTMLDialogElement;
    resultTitle: HTMLElement;
    resultDetail: HTMLElement;
    resultFiles: HTMLUListElement;
    resultOpen: HTMLButtonElement;
    resultClose: HTMLButtonElement;
  };
}

export function createBuildActions(dependencies: BuildActionsDependencies) {
  const { api, dom } = dependencies;
  let working = false;
  let resultFolder = "";

  function showResult(title: string, detail: string, folder: string, files: string[]) {
    resultFolder = folder;
    dom.resultTitle.textContent = title;
    dom.resultDetail.textContent = detail;
    dom.resultFiles.replaceChildren(...files.map((file) => {
      const item = document.createElement("li");
      item.textContent = file.split(/[\\/]/).pop() ?? file;
      item.title = file;
      return item;
    }));
    dom.resultFiles.hidden = files.length === 0;
    if (!dom.resultDialog.open) dom.resultDialog.showModal();
    dom.resultOpen.focus();
  }

  /** Gera o executável do programa para este sistema (Ctrl+Shift+B). */
  async function build() {
    const tab = dependencies.activeTab();
    const kind = dependencies.kind(tab);
    if (!tab || kind === "none") return;
    if (kind === "screen") {
      dependencies.setStatus("Para virar app, a tela precisa estar num projeto: abra a pasta do projeto (Abrir Projeto).", "error");
      return;
    }
    if (working || dependencies.busy()) return;
    if (dependencies.unsavedInProject(tab)) {
      dependencies.setStatus("Salve os arquivos do projeto antes de gerar o app (Ctrl+S).", "error");
      return;
    }
    working = true;
    dependencies.setStatus("Gerando o executável…");
    try {
      const built = await api.buildExecutable(dependencies.currentSource(), programFileName(tab), programLocation(tab));
      if (!built) {
        dependencies.setStatus("Geração do executável cancelada.");
        return;
      }
      dependencies.setStatus(`Executável gerado: ${built.path}`, "ok");
      showResult(
        "Executável pronto",
        `Para ${built.target}. Ele roda sem a IDE e sem instalar nada; para outros sistemas, use Compilar ▾ → Lançar release.`,
        built.folder,
        [built.path],
      );
    } catch (error) {
      dependencies.setStatus(`Não foi possível gerar o executável: ${errorText(error)}`, "error");
    } finally {
      working = false;
    }
  }

  async function openRelease() {
    const tab = dependencies.activeTab();
    if (!tab || dependencies.kind(tab) !== "program" || working) return;
    if (dependencies.unsavedInProject(tab)) {
      dependencies.setStatus("Salve os arquivos do projeto antes de lançar a release (Ctrl+S).", "error");
      return;
    }
    dom.releaseError.hidden = true;
    dom.releaseSubmit.disabled = true;
    dom.releaseTargets.querySelectorAll("label, p").forEach((node) => node.remove());
    if (!dom.releaseDialog.open) dom.releaseDialog.showModal();
    if (tab.workspaceId) {
      const project = await api.executableProjectInfo(tab.workspaceId).catch(() => null);
      if (project?.version) dom.releaseVersion.value = project.version;
    }
    let targets: ExecutableTarget[] = [];
    try {
      targets = await api.executableTargets();
    } catch (error) {
      dom.releaseError.textContent = errorText(error);
      dom.releaseError.hidden = false;
      return;
    }
    for (const target of targets) {
      const label = document.createElement("label");
      const input = document.createElement("input");
      input.type = "checkbox";
      input.value = target.id;
      input.checked = target.available;
      input.disabled = !target.available;
      const text = document.createElement("span");
      text.textContent = target.host ? `${target.label} — este computador` : target.label;
      label.append(input, text);
      if (!target.available) label.title = "Esta instalação da IDE não tem o executor deste sistema. Os instaladores oficiais trazem todos.";
      label.classList.toggle("is-unavailable", !target.available);
      dom.releaseTargets.append(label);
    }
    if (!targets.some((target) => target.available)) {
      const note = document.createElement("p");
      note.className = "release-note";
      note.textContent = "Nenhum executor disponível nesta instalação. Em desenvolvimento, rode cargo build --profile executor -p ferro-executor.";
      dom.releaseTargets.append(note);
    }
    dom.releaseSubmit.disabled = !targets.some((target) => target.available);
    dom.releaseVersion.focus();
    dom.releaseVersion.select();
  }

  async function submitRelease(event: SubmitEvent) {
    event.preventDefault();
    const tab = dependencies.activeTab();
    if (!tab || working) return;
    const targets = [...dom.releaseTargets.querySelectorAll<HTMLInputElement>("input:checked")].map((input) => input.value);
    if (!targets.length) {
      dom.releaseError.textContent = "Escolha ao menos um sistema.";
      dom.releaseError.hidden = false;
      return;
    }
    working = true;
    dom.releaseSubmit.disabled = true;
    dom.releaseError.hidden = true;
    dependencies.setStatus("Gerando a release…");
    try {
      const released = await api.releaseProgram(
        dependencies.currentSource(),
        programFileName(tab),
        dom.releaseVersion.value,
        targets,
        programLocation(tab),
      );
      if (!released) {
        dependencies.setStatus("Release cancelada.");
        return;
      }
      dom.releaseDialog.close();
      dependencies.setStatus(`Release gerada em ${released.folder}`, "ok");
      showResult(
        "Release pronta",
        `Um .zip por sistema, com o executável e um LEIA-ME. Envie o zip de cada sistema para quem vai usar.`,
        released.folder,
        released.archives,
      );
    } catch (error) {
      dom.releaseError.textContent = errorText(error);
      dom.releaseError.hidden = false;
      dependencies.setStatus("A release não foi gerada.", "error");
    } finally {
      working = false;
      dom.releaseSubmit.disabled = false;
    }
  }

  function showMenu(anchor: HTMLElement) {
    const rect = anchor.getBoundingClientRect();
    dependencies.showMenu(
      compileMenuEntries(dependencies.kind(dependencies.activeTab()), dependencies.busy() || working, {
        build: () => void build(),
        release: () => void openRelease(),
        exportCargo: () => void dependencies.exportCargo(),
      }),
      rect.left,
      rect.bottom + 4,
      "Compilar",
    );
  }

  dom.releaseForm.addEventListener("submit", (event) => void submitRelease(event as SubmitEvent));
  dom.releaseCancel.onclick = () => dom.releaseDialog.close();
  dom.resultClose.onclick = () => dom.resultDialog.close();
  dom.resultOpen.onclick = () => {
    void api.revealFolder(resultFolder).catch((error) => dependencies.setStatus(errorText(error), "error"));
    dom.resultDialog.close();
  };

  return { build, openRelease, showMenu };
}
