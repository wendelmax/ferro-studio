// Diálogos sobre o projeto: Sobre, verificação de atualizações, alertas
// publicados, relato de problema e página para contribuir.

import type * as ApiModule from "../api/index.ts";
import { $ } from "../dom.ts";

async function loadApi(): Promise<typeof ApiModule> {
  return await import("../api/index.ts");
}

function createCloseForm(): HTMLFormElement {
  const form = document.createElement("form");
  form.method = "dialog";
  const close = document.createElement("button");
  close.textContent = "Fechar";
  form.append(close);
  return form;
}

export function createAlertsDialog(parent: HTMLElement = document.body) {
  const dialog = document.createElement("dialog");
  dialog.id = "alerts";
  dialog.className = "alerts-dialog";
  dialog.setAttribute("aria-labelledby", "alerts-title");

  const title = document.createElement("h2");
  title.id = "alerts-title";
  title.textContent = "Alertas";

  const status = document.createElement("p");
  status.id = "alerts-status";
  status.setAttribute("role", "status");

  const list = document.createElement("div");
  list.id = "alerts-list";
  list.className = "alerts-list";
  list.hidden = true;

  dialog.append(title, status, list, createCloseForm());
  parent.append(dialog);
  return { dialog, status, list };
}

export function createReportDialog(parent: HTMLElement = document.body) {
  const dialog = document.createElement("dialog");
  dialog.id = "report";
  dialog.className = "report-dialog";
  dialog.setAttribute("aria-labelledby", "report-title");

  const title = document.createElement("h2");
  title.id = "report-title";
  title.textContent = "Houve algum problema?";

  const description = document.createElement("p");
  description.textContent = "No GitHub, inclua a versão, os passos para reproduzir o problema e o que aconteceu.";

  const error = document.createElement("p");
  error.id = "report-error";
  error.setAttribute("role", "status");
  error.hidden = true;

  const actions = document.createElement("div");
  actions.className = "dialog-actions";
  const openButton = document.createElement("button");
  openButton.id = "report-open";
  openButton.textContent = "Reportar erro";
  actions.append(openButton, createCloseForm());

  dialog.append(title, description, error, actions);
  parent.append(dialog);
  return { dialog, error, openButton };
}

export function createUpdatesDialog(parent: HTMLElement = document.body) {
  const dialog = document.createElement("dialog");
  dialog.id = "updates";
  dialog.className = "updates-dialog";
  dialog.setAttribute("aria-labelledby", "update-title");

  const title = document.createElement("h2");
  title.id = "update-title";
  title.textContent = "Atualizações";

  const status = document.createElement("p");
  status.id = "update-status";
  status.setAttribute("role", "status");

  const notes = document.createElement("pre");
  notes.id = "update-notes";
  notes.className = "update-notes";
  notes.hidden = true;

  const error = document.createElement("p");
  error.id = "update-error";
  error.setAttribute("role", "status");
  error.hidden = true;
  error.textContent = "Não foi possível abrir o navegador. Use github.com/wendelmax/ferro-studio/releases.";

  const actions = document.createElement("div");
  actions.className = "dialog-actions";
  const downloadButton = document.createElement("button");
  downloadButton.id = "update-download";
  downloadButton.textContent = "Ver versões no GitHub";
  actions.append(downloadButton, createCloseForm());

  dialog.append(title, status, notes, error, actions);
  parent.append(dialog);
  return { dialog, status, notes, error, downloadButton };
}

export function createAboutDialog(parent: HTMLElement = document.body) {
  const dialog = document.createElement("dialog");
  dialog.id = "about";
  dialog.className = "about-dialog";
  dialog.setAttribute("aria-labelledby", "about-title");

  const title = document.createElement("h2");
  title.id = "about-title";
  title.textContent = "Sobre o Ferro Studio";

  const version = document.createElement("p");
  version.id = "about-version";

  const summaryText = document.createElement("p");
  summaryText.textContent =
    "Ferro Studio: ambiente de desenvolvimento educacional em português para aprender programação e criar apps desktop e jogos 2D com a linguagem Ferro.";

  const author = document.createElement("p");
  author.id = "about-author";
  author.textContent =
    "Idealizado e mantido por Jackson Wendel Santos Sá — Professor do Centro Paula Souza (jackson.sa@cps.sp.gov.br).";

  const details = document.createElement("details");
  const summary = document.createElement("summary");
  summary.textContent = "Licença LGPL-3.0";
  const license = document.createElement("pre");
  license.id = "about-license";
  details.append(summary, license);

  const actions = document.createElement("div");
  actions.className = "dialog-actions";
  const updatesButton = document.createElement("button");
  updatesButton.id = "about-updates";
  updatesButton.textContent = "Verificar atualizações";
  const reportButton = document.createElement("button");
  reportButton.id = "about-report";
  reportButton.textContent = "Relatar bug";
  actions.append(updatesButton, reportButton, createCloseForm());

  dialog.append(title, version, summaryText, author, details, actions);
  parent.append(dialog);
  return { dialog, version, author, license, updatesButton, reportButton };
}

export interface ProjectDialogsDeps {
  checkUpdates?: typeof ApiModule.checkUpdates;
  openProjectPage?: typeof ApiModule.openProjectPage;
  projectAlerts?: typeof ApiModule.projectAlerts;
  parent?: HTMLElement;
}

export function mountProjectDialogs(info: { version: string; license: string }, deps: ProjectDialogsDeps = {}) {
  const parent = deps.parent ?? document.body;
  const checkUpdatesFn = deps.checkUpdates ?? (async () => (await loadApi()).checkUpdates());
  const openProjectPageFn = deps.openProjectPage ?? (async (page) => (await loadApi()).openProjectPage(page));
  const projectAlertsFn = deps.projectAlerts ?? (async () => (await loadApi()).projectAlerts());

  const about = createAboutDialog(parent);
  const report = createReportDialog(parent);
  const updates = createUpdatesDialog(parent);
  const alerts = createAlertsDialog(parent);

  let updateRequest = 0;
  let alertRequest = 0;

  $("home-version").textContent = `v${info.version}`;
  about.version.textContent = `Versão ${info.version}`;
  about.license.textContent = info.license;
  $("home-about").onclick = () => about.dialog.showModal();

  about.updatesButton.onclick = async () => {
    const request = ++updateRequest;
    updates.notes.hidden = true;
    updates.downloadButton.textContent = "Ver versões no GitHub";
    updates.status.textContent = "Verificando atualizações…";
    updates.error.hidden = true;
    updates.dialog.showModal();
    try {
      const result = await checkUpdatesFn();
      if (request !== updateRequest) return;
      if (result.status === "available") {
        updates.status.textContent = `Versão ${result.latest} disponível. Versão instalada ${result.current}.`;
        updates.notes.textContent = result.notes;
        updates.notes.hidden = !result.notes;
        updates.downloadButton.textContent = "Ver versões no GitHub";
      } else if (result.status === "current") {
        updates.status.textContent = `O Ferro Studio ${result.current} está atualizado.`;
      } else {
        updates.status.textContent = "Ainda não há uma versão estável publicada no GitHub.";
      }
    } catch (message) {
      if (request === updateRequest) {
        updates.status.textContent = typeof message === "string" ? message : "Não foi possível verificar atualizações.";
      }
    }
  };

  updates.downloadButton.onclick = async () => {
    updates.downloadButton.disabled = true;
    updates.error.hidden = true;
    try {
      await openProjectPageFn("releases");
    } catch {
      updates.error.hidden = false;
    } finally {
      updates.downloadButton.disabled = false;
    }
  };

  $("home-alerts").onclick = async () => {
    const request = ++alertRequest;
    alerts.status.hidden = false;
    alerts.status.textContent = "Consultando alertas…";
    alerts.list.hidden = true;
    alerts.list.replaceChildren();
    alerts.dialog.showModal();
    try {
      const items = await projectAlertsFn();
      if (request !== alertRequest) return;
      if (!items.length) {
        alerts.status.textContent = "Não há alertas ou avisos.";
        return;
      }
      for (const alert of items) {
        const article = document.createElement("article");
        const title = document.createElement("h3");
        title.textContent = alert.title;
        const message = document.createElement("p");
        message.textContent = alert.message;
        article.append(title, message);
        alerts.list.append(article);
      }
      alerts.status.hidden = true;
      alerts.list.hidden = false;
    } catch (message) {
      if (request === alertRequest) {
        alerts.status.textContent = typeof message === "string" ? message : "Não foi possível consultar os alertas.";
      }
    }
  };

  $("home-report").onclick = about.reportButton.onclick = () => {
    report.error.hidden = true;
    report.dialog.showModal();
  };

  $("home-contribute").onclick = async () => {
    const button = $<HTMLButtonElement>("home-contribute");
    const error = $("home-contribute-error");
    const originalText = button.textContent;
    button.disabled = true;
    button.textContent = "Abrindo…";
    error.hidden = true;
    try {
      await openProjectPageFn("contribute");
    } catch {
      error.textContent =
        "Não foi possível abrir o navegador. Consulte github.com/wendelmax/ferro-studio/blob/main/CONTRIBUTING.md para contribuir.";
      error.hidden = false;
    } finally {
      button.disabled = false;
      button.textContent = originalText;
    }
  };

  report.openButton.onclick = async () => {
    report.openButton.disabled = true;
    report.error.hidden = true;
    try {
      await openProjectPageFn("bug_report");
      report.dialog.close();
    } catch {
      report.error.textContent =
        "Não foi possível abrir o navegador. Use github.com/wendelmax/ferro-studio/issues/new.";
      report.error.hidden = false;
    } finally {
      report.openButton.disabled = false;
    }
  };

  return {
    showAbout: () => about.dialog.showModal(),
  };
}
