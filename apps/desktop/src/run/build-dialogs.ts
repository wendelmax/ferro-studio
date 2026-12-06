// Factories dos diálogos de compilação e lançamento de release.

import {
  createButton,
  createDialogElement,
  createInput,
  createLabeledControl,
  createMessageParagraph,
  el,
} from "../shell/dialog-dom.ts";

export interface BuildDialogsDom {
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
}

export function createReleaseDialog(parent: HTMLElement = document.body) {
  const existing = document.getElementById("release-dialog");
  if (existing instanceof HTMLDialogElement) {
    return {
      releaseDialog: existing,
      releaseForm: existing.querySelector("#release-form") as HTMLFormElement,
      releaseVersion: existing.querySelector("#release-version") as HTMLInputElement,
      releaseTargets: existing.querySelector("#release-targets") as HTMLElement,
      releaseError: existing.querySelector("#release-error") as HTMLElement,
      releaseSubmit: existing.querySelector("#release-submit") as HTMLButtonElement,
      releaseCancel: existing.querySelector("#release-cancel") as HTMLButtonElement,
    };
  }

  const releaseDialog = createDialogElement({
    id: "release-dialog",
    labelledBy: "release-title",
    describedBy: "release-description",
  });
  const title = el("h2", { id: "release-title", text: "Lançar release" });
  const description = el(
    "p",
    { id: "release-description" },
    "Gera uma pasta em ",
    el("code", { text: "dist/" }),
    " com um executável e um ",
    el("code", { text: ".zip" }),
    " por sistema. Quem recebe não precisa instalar nada: é só abrir.",
  );

  const releaseForm = el("form", { id: "release-form" });
  const versionLabel = createLabeledControl("Versão", undefined, { htmlFor: "release-version" });
  const releaseVersion = createInput({
    id: "release-version",
    required: true,
    maxLength: 40,
    autocomplete: "off",
    spellcheck: false,
    value: "1.0.0",
    describedBy: "release-error",
  });
  const releaseTargets = el(
    "fieldset",
    { id: "release-targets", className: "release-targets" },
    el("legend", { text: "Sistemas" }),
  );
  const releaseError = createMessageParagraph("release-error", "alert", { live: "assertive", hidden: true });
  const releaseSubmit = createButton("Gerar release", { id: "release-submit", type: "submit" });
  const releaseCancel = createButton("Cancelar", { id: "release-cancel" });
  const actions = el("div", { className: "dialog-actions" }, releaseSubmit, releaseCancel);

  releaseForm.append(versionLabel, releaseVersion, releaseTargets, releaseError, actions);
  releaseDialog.append(title, description, releaseForm);
  parent.append(releaseDialog);

  return {
    releaseDialog,
    releaseForm,
    releaseVersion,
    releaseTargets,
    releaseError,
    releaseSubmit,
    releaseCancel,
  };
}

export function createBuildResultDialog(parent: HTMLElement = document.body) {
  const existing = document.getElementById("build-result-dialog");
  if (existing instanceof HTMLDialogElement) {
    return {
      resultDialog: existing,
      resultTitle: existing.querySelector("#build-result-title") as HTMLElement,
      resultDetail: existing.querySelector("#build-result-detail") as HTMLElement,
      resultFiles: existing.querySelector("#build-result-files") as HTMLUListElement,
      resultOpen: existing.querySelector("#build-result-open") as HTMLButtonElement,
      resultClose: existing.querySelector("#build-result-close") as HTMLButtonElement,
    };
  }

  const resultDialog = createDialogElement({
    id: "build-result-dialog",
    labelledBy: "build-result-title",
    describedBy: "build-result-detail",
  });
  const resultTitle = el("h2", { id: "build-result-title", text: "Executável pronto" });
  const resultDetail = el("p", { id: "build-result-detail" });
  const resultFiles = el("ul", { id: "build-result-files", className: "build-result-files" });
  const resultOpen = createButton("Abrir pasta", { id: "build-result-open" });
  const resultClose = createButton("Fechar", { id: "build-result-close" });
  const actions = el("div", { className: "dialog-actions" }, resultOpen, resultClose);

  resultDialog.append(resultTitle, resultDetail, resultFiles, actions);
  parent.append(resultDialog);

  return {
    resultDialog,
    resultTitle,
    resultDetail,
    resultFiles,
    resultOpen,
    resultClose,
  };
}

/** Monta os diálogos de build/release e retorna suas referências DOM tipadas. */
export function mountBuildDialogs(parent: HTMLElement = document.body): BuildDialogsDom {
  return {
    ...createReleaseDialog(parent),
    ...createBuildResultDialog(parent),
  };
}
