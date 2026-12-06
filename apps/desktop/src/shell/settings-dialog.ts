// Factory do diálogo de Configurações da IDE.

import {
  createButton,
  createCloseDialogForm,
  createDialogElement,
  createInput,
  createLabeledControl,
  createMessageParagraph,
  createOption,
  el,
} from "./dialog-dom.ts";

const THEME_OPTGROUPS: { label: string; options: [string, string][] }[] = [
  {
    label: "Padrão (VS Code Modern)",
    options: [
      ["system", "Sistema"],
      ["light", "Claro padrão"],
      ["dark", "Escuro padrão"],
    ],
  },
  {
    label: "IntelliJ / RustRover",
    options: [
      ["preset:intellij-rust-dark", "IntelliJ Rust Dark"],
      ["preset:intellij-rust-light", "IntelliJ Rust Light"],
    ],
  },
  {
    label: "VS Code — Escuros",
    options: [
      ["preset:vscode-dark-modern", "VS Code Dark Modern"],
      ["preset:github-dark", "GitHub Dark"],
      ["preset:one-dark-pro", "One Dark Pro"],
      ["preset:dracula", "Dracula"],
      ["preset:catppuccin-mocha", "Catppuccin Mocha"],
      ["preset:night-owl", "Night Owl"],
    ],
  },
  {
    label: "VS Code — Claros",
    options: [
      ["preset:vscode-light-modern", "VS Code Light Modern"],
      ["preset:github-light", "GitHub Light"],
    ],
  },
  {
    label: "Acessibilidade",
    options: [["preset:high-contrast", "Alto contraste"]],
  },
];

function createSettingsSection(headingId: string, headingText: string, ...children: Node[]): HTMLElement {
  return el(
    "section",
    { className: "settings-section", attrs: { "aria-labelledby": headingId } },
    el("h3", { id: headingId, text: headingText }),
    ...children,
  );
}

export function createSettingsDialog(parent: HTMLElement = document.body): HTMLDialogElement {
  const existing = document.getElementById("settings-dialog");
  if (existing instanceof HTMLDialogElement) return existing;

  const dialog = createDialogElement({
    id: "settings-dialog",
    labelledBy: "settings-title",
    testId: "settings-view",
  });

  const header = el(
    "header",
    { className: "settings-header" },
    el(
      "div",
      undefined,
      el("h2", { id: "settings-title", text: "Configurações" }),
      el("p", {
        className: "settings-subtitle",
        text: "Aparência, aprendizagem, execução e layout dos painéis da IDE.",
      }),
    ),
  );

  const themeSelect = el("select", { id: "theme" });
  for (const group of THEME_OPTGROUPS) {
    const optgroup = el("optgroup", { attrs: { label: group.label } });
    for (const [value, label] of group.options) {
      optgroup.append(createOption(value, label));
    }
    themeSelect.append(optgroup);
  }

  const editorFontInput = createInput({ id: "editor-font", type: "number", min: "10", max: "50", value: "12" });
  const consoleFontInput = createInput({
    id: "settings-console-font",
    type: "number",
    min: "10",
    max: "50",
    value: "12",
  });
  const tabSizeSelect = el(
    "select",
    { id: "editor-tab-size" },
    createOption("2", "2 espaços"),
    createOption("4", "4 espaços", true),
    createOption("8", "8 espaços"),
  );
  const wordWrapInput = createInput({ id: "editor-word-wrap", type: "checkbox" });
  const tipsStartupInput = createInput({ id: "settings-tips-startup", type: "checkbox" });
  const guidanceSelect = el(
    "select",
    { id: "settings-guidance-level" },
    createOption("complete", "Completa"),
    createOption("reduced", "Reduzida"),
    createOption("off", "Desativada"),
  );

  const appearanceSection = createSettingsSection(
    "settings-appearance-heading",
    "Aparência e editor",
    createLabeledControl("Tema", themeSelect, { className: "theme", htmlFor: "theme" }),
    createLabeledControl("Tamanho da fonte do editor", editorFontInput, {
      className: "font-size",
      htmlFor: "editor-font",
    }),
    createLabeledControl("Tamanho da fonte do console", consoleFontInput, {
      className: "font-size",
      htmlFor: "settings-console-font",
    }),
    createLabeledControl("Tamanho da indentação", tabSizeSelect, { htmlFor: "editor-tab-size" }),
    el(
      "label",
      { className: "settings-checkbox", attrs: { for: "editor-word-wrap" } },
      wordWrapInput,
      " Quebra automática de linha",
    ),
    el(
      "label",
      { className: "settings-checkbox", attrs: { for: "settings-tips-startup" } },
      tipsStartupInput,
      " Mostrar dicas ao iniciar",
    ),
    createLabeledControl("Ajuda contextual", guidanceSelect, { htmlFor: "settings-guidance-level" }),
    el("p", {
      className: "settings-hint",
      text: "Controla explicações da interface. Recursos, comandos e diagnósticos continuam disponíveis.",
    }),
    createButton("Restaurar dicas e adaptações", { id: "settings-guidance-reset" }),
    createButton("Editar temas personalizados…", { id: "editor-themes" }),
  );

  const learningSection = createSettingsSection(
    "settings-learning-heading",
    "Aprendizagem",
    el("p", {
      className: "learning-mode-help",
      text: "O painel Aprender acompanha o arquivo Ferro aberto e mostra conceitos e exemplos relacionados ao código.",
    }),
    createMessageParagraph("settings-rust-status", "status", {
      className: "learning-mode-help",
      text: "Verificando a toolchain Rust…",
    }),
  );

  const argsInput = createInput({
    id: "args",
    type: "text",
    spellcheck: false,
    placeholder: 'ex.: 42 "João Silva"',
  });
  const runSection = createSettingsSection(
    "settings-run-heading",
    "Execução",
    createLabeledControl("Parâmetros de execução", argsInput, { className: "args", htmlFor: "args" }),
  );

  const layoutSection = createSettingsSection(
    "settings-layout-heading",
    "Layout dos painéis",
    el("p", {
      className: "settings-hint",
      text: "Os tamanhos do explorador, painel inferior e inspetor são salvos automaticamente.",
    }),
    createButton("Restaurar layout padrão", {
      id: "settings-reset-layout",
      attrs: { "data-testid": "reset-layout" },
    }),
  );

  const grid = el("div", { className: "settings-grid" }, appearanceSection, learningSection, runSection, layoutSection);
  dialog.append(header, grid, createCloseDialogForm("Concluir", "dialog-actions"));
  parent.append(dialog);
  return dialog;
}
