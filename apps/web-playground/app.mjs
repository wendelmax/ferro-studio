import {
  PLAYGROUND_EXAMPLES,
  PLAYGROUND_SCREEN_EXAMPLES,
  decodeSharedCode,
  decodeSharedScreen,
  encodeSharedCode,
  encodeSharedScreen,
  loadPlaygroundRuntime,
} from "./playground-core.mjs";
import { FERRO_SYNTAX_ENTRIES, completeFerro, wordRangeAt } from "./ferro-language.mjs";
import { pointToInstaller } from "./desktop-download.mjs";
import { openFerFile, saveFerFile } from "./file-system.mjs";
import { LESSONS, checkLesson } from "./lessons.mjs";
import { icon } from "./icons.mjs";

const byId = (id) => document.getElementById(id);

const statusEl = byId("pg-status");
const statusTextEl = byId("pg-status-text");
const themeButton = byId("pg-theme");
const editorEl = byId("pg-editor");
const completionsEl = byId("pg-completions");
const highlightEl = byId("pg-highlight");
const fileListEl = byId("pg-file-list");
const exampleListEl = byId("pg-example-list");
const lessonListEl = byId("pg-lesson-list");
const lessonProgressEl = byId("pg-lesson-progress");
const tabsEl = byId("pg-tabs");
const activeFileEl = byId("pg-active-file");
const cursorEl = byId("pg-cursor");
const lessonBarEl = byId("pg-lesson-bar");
const lessonTitleEl = byId("pg-lesson-title");
const lessonPromptEl = byId("pg-lesson-prompt");
const lessonHintEl = byId("pg-lesson-hint");
const lessonCelebrationEl = byId("pg-lesson-celebration");
const lessonCelebrationTextEl = byId("pg-lesson-celebration-text");
const lessonCheckButton = byId("pg-lesson-check");
const newFileButton = byId("pg-new-file");
const addTabButton = byId("pg-add-tab");
const openFileButton = byId("pg-open-file");
const saveFileButton = byId("pg-save-file");
const shareButton = byId("pg-share");
const panelTabsEl = byId("pg-panel-tabs");
const bottomEl = byId("pg-bottom");
const panelSmallerButton = byId("pg-panel-smaller");
const panelLargerButton = byId("pg-panel-larger");
const panelEls = {
  terminal: byId("pg-panel-terminal"),
};
const editorPanesEl = byId("pg-editor-panes");
const designPaneEl = byId("pg-design-pane");
const codePaneHeaderEl = byId("pg-code-pane-header");
const previewPaneEl = byId("pg-preview-pane");
const designEditorEl = byId("pg-design-editor");
const designHighlightEl = byId("pg-design-highlight");
const previewStateEl = byId("pg-preview-state");
const previewErrorEl = byId("pg-preview-error");
const previewRestartButton = byId("pg-preview-restart");
const referenceDrawerEl = byId("pg-reference-drawer");
const referenceToggleButton = byId("pg-reference-toggle");
const referenceCloseButton = byId("pg-reference-close");
const syntaxSearchEl = byId("pg-syntax-search");
const syntaxListEl = byId("pg-syntax-list");
const syntaxEmptyEl = byId("pg-syntax-empty");
const stdinEl = byId("pg-stdin");
const terminalHistoryEl = byId("pg-terminal-history");
const terminalBadgeEl = byId("pg-terminal-badge");
const btnRun = byId("pg-run");

let runtime = null;
let completionState = null;
let activeTabId = null;
let newFileCounter = 1;
const tabs = [];

const THEME_STORAGE_KEY = "pg-theme";
const LESSONS_STORAGE_KEY = "pg-lessons";
const REFERENCE_STORAGE_KEY = "pg-reference-open";

const PANEL_NAMES = ["terminal"];
const screenStageEl = byId("pg-screen-stage");
const TOKEN_NAMES = ["comment", "string", "interpolation", "number", "keyword", "type", "builtin"];
const FERRO_TOKEN_RE =
  /(?<comment>\/\/[^\n]*|\/\*[\s\S]*?\*\/)|(?<string>"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*')|(?<number>\b\d+(?:\.\d+)?\b)|(?<keyword>\b(?:funcao|inicio|retorne|se|senao|seja|mutavel|enquanto|faca|para|pare|continue|escolha|caso|registro|enum|contrato|implemente|verdadeiro|falso)\b)|(?<type>\b(?:inteiro|real|logico|cadeia|caracter|vetor|Resultado|Opcao)\b)|(?<builtin>\b(?:Matematica|Texto|Tipos|Util|Calendario|Arquivos|Json|Internet|Graficos|Teclado|Mouse|Sons|Dialogo|AreaTransferencia|Notificacao|Telas|escreva|escreval|leia|adicionar|remover|obter|tamanho)\b)/g;

function completedLessonIds() {
  try {
    const stored = JSON.parse(localStorage.getItem(LESSONS_STORAGE_KEY) ?? "[]");
    return new Set(Array.isArray(stored) ? stored.filter((id) => LESSONS.some((lesson) => lesson.id === id)) : []);
  } catch {
    return new Set();
  }
}

const completedLessons = completedLessonIds();

function setStatus(message, tone = "info") {
  statusTextEl.textContent = message;
  statusEl.dataset.tone = tone;
}

function applyTheme(theme, persist = true) {
  const resolved = theme === "dark" ? "dark" : "light";
  const usingDark = resolved === "dark";
  document.documentElement.dataset.theme = resolved;
  themeButton.setAttribute("aria-label", usingDark ? "Ativar tema claro" : "Ativar tema escuro");
  themeButton.setAttribute("aria-pressed", String(usingDark));
  if (persist) {
    try {
      localStorage.setItem(THEME_STORAGE_KEY, resolved);
    } catch {
      // Ambientes com armazenamento bloqueado continuam usando o tema da sessão.
    }
  }
}

function appendToken(fragment, name, text) {
  if (!text) return;
  const span = document.createElement("span");
  span.className = `pg-tok-${name}`;
  span.textContent = text;
  fragment.append(span);
}

/** Índice do `}` que fecha a interpolação, ou -1 quando o trecho é literal. */
function interpolationEnd(literal, from) {
  const quote = literal[0];
  for (let i = from; i < literal.length - 1; i += 1) {
    const ch = literal[i];
    if (ch === "\\") {
      i += 1;
      continue;
    }
    if (ch === quote) return -1;
    if (ch === "}") return i > from ? i : -1;
  }
  return -1;
}

function appendStringTokens(fragment, literal) {
  let cursor = 0;
  for (let i = 1; i < literal.length - 1; ) {
    if (literal[i] === "\\") {
      i += 2;
      continue;
    }
    if (literal[i] === "{") {
      const end = interpolationEnd(literal, i + 1);
      if (end >= 0) {
        appendToken(fragment, "string", literal.slice(cursor, i));
        appendToken(fragment, "interpolation", literal.slice(i, end + 1));
        cursor = end + 1;
        i = end + 1;
        continue;
      }
    }
    i += 1;
  }
  appendToken(fragment, "string", literal.slice(cursor));
}

function renderHighlight(source) {
  const fragment = document.createDocumentFragment();
  let cursor = 0;
  for (const match of source.matchAll(FERRO_TOKEN_RE)) {
    if (match.index > cursor) {
      fragment.append(document.createTextNode(source.slice(cursor, match.index)));
    }
    const token = TOKEN_NAMES.find((name) => match.groups?.[name]);
    if (token === "string") appendStringTokens(fragment, match[0]);
    else appendToken(fragment, token, match[0]);
    cursor = match.index + match[0].length;
  }
  fragment.append(document.createTextNode(source.slice(cursor)));
  highlightEl.replaceChildren(fragment);
  syncEditorSelectionHighlight();
  syncHighlightScroll();
}

// Destaque do `.design` (pseudo-XAML): comentários, nomes de controle,
// atributos, valores e as ligações `{dados.x}` dentro dos valores.
const DESIGN_TOKEN_RE =
  /(?<comment><!--[\s\S]*?(?:-->|$))|(?<tag><\/?[A-Za-zÀ-ú][\w.À-ú]*|\/?>)|(?<attr>[A-Za-zÀ-ú][\w.À-ú]*(?==))|(?<string>"[^"]*"?)/g;

function appendDesignValue(fragment, literal) {
  let cursor = 0;
  for (const match of literal.matchAll(/\{[^{}"]*\}/g)) {
    if (match.index > cursor) appendToken(fragment, "string", literal.slice(cursor, match.index));
    appendToken(fragment, "interpolation", match[0]);
    cursor = match.index + match[0].length;
  }
  if (cursor < literal.length) appendToken(fragment, "string", literal.slice(cursor));
}

function renderDesignHighlight(source) {
  const fragment = document.createDocumentFragment();
  let cursor = 0;
  for (const match of source.matchAll(DESIGN_TOKEN_RE)) {
    if (match.index > cursor) fragment.append(document.createTextNode(source.slice(cursor, match.index)));
    if (match.groups?.comment) appendToken(fragment, "comment", match[0]);
    else if (match.groups?.tag) appendToken(fragment, "keyword", match[0]);
    else if (match.groups?.attr) appendToken(fragment, "type", match[0]);
    else appendDesignValue(fragment, match[0]);
    cursor = match.index + match[0].length;
  }
  fragment.append(document.createTextNode(source.slice(cursor)));
  designHighlightEl.replaceChildren(fragment);
  syncDesignHighlightScroll();
}

function syncDesignHighlightScroll() {
  designHighlightEl.scrollTop = designEditorEl.scrollTop;
  designHighlightEl.scrollLeft = designEditorEl.scrollLeft;
}

function setDesignValue(value) {
  designEditorEl.value = value;
  renderDesignHighlight(value);
}

// A seleção do `<textarea>` é transparente: pintar `::selection` sobre ele
// esconderia o texto colorido do `<pre>`. O destaque é pintado atrás do texto
// do realce via CSS Custom Highlight API, sincronizado com a seleção real.
const EDITOR_SELECTION_HIGHLIGHT = "pg-editor-selection";

function supportsEditorSelectionHighlight() {
  return (
    typeof CSS !== "undefined" &&
    CSS.highlights &&
    typeof CSS.highlights.set === "function" &&
    typeof CSS.highlights.delete === "function" &&
    typeof Highlight === "function" &&
    typeof document.createTreeWalker === "function"
  );
}

function clearEditorSelectionHighlight() {
  if (typeof CSS !== "undefined" && CSS.highlights && typeof CSS.highlights.delete === "function") {
    CSS.highlights.delete(EDITOR_SELECTION_HIGHLIGHT);
  }
}

function syncEditorSelectionHighlight() {
  if (!supportsEditorSelectionHighlight()) return;
  const start = editorEl.selectionStart ?? 0;
  const end = editorEl.selectionEnd ?? 0;
  if (end <= start) {
    clearEditorSelectionHighlight();
    return;
  }
  const walker = document.createTreeWalker(highlightEl, NodeFilter.SHOW_TEXT);
  let offset = 0;
  let from = null;
  let to = null;
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const length = node.textContent.length;
    if (!from && start < offset + length) from = { node, offset: start - offset };
    if (start === offset && length > 0) from = { node, offset: 0 };
    if (from && end > offset && end <= offset + length) {
      to = { node, offset: end - offset };
      break;
    }
    offset += length;
  }
  if (!from || !to) {
    clearEditorSelectionHighlight();
    return;
  }
  try {
    const range = document.createRange();
    range.setStart(from.node, from.offset);
    range.setEnd(to.node, to.offset);
    CSS.highlights.set(EDITOR_SELECTION_HIGHLIGHT, new Highlight(range));
  } catch {
    clearEditorSelectionHighlight();
  }
}

function syncHighlightScroll() {
  highlightEl.scrollTop = editorEl.scrollTop;
  highlightEl.scrollLeft = editorEl.scrollLeft;
}

function updateCursor(event) {
  const source = event?.target === designEditorEl ? designEditorEl : editorEl;
  const caret = source.selectionStart ?? source.value.length;
  const before = source.value.slice(0, caret);
  const line = before.split("\n").length;
  const column = before.length - before.lastIndexOf("\n");
  cursorEl.textContent = `linha ${line} · coluna ${column}`;
}

function setEditorValue(value) {
  editorEl.value = value;
  renderHighlight(value);
}

function closeCompletions() {
  completionState = null;
  completionsEl.replaceChildren();
  completionsEl.hidden = true;
  editorEl.setAttribute("aria-expanded", "false");
  editorEl.removeAttribute?.("aria-activedescendant");
}

function renderCompletions(entries, activeIndex, range) {
  completionState = { entries, activeIndex, range };
  const fragment = document.createDocumentFragment();
  let activeId = "";
  entries.forEach((entry, index) => {
    const item = document.createElement("li");
    const itemId = `pg-completion-${index}`;
    item.id = itemId;
    item.className = "pg-completion-item";
    item.setAttribute("role", "option");
    item.setAttribute("aria-selected", String(index === activeIndex));
    if (index === activeIndex) activeId = itemId;
    item.textContent = entry.label;
    item.addEventListener("mousedown", (event) => event.preventDefault());
    item.addEventListener("click", () => applyCompletion(index));
    fragment.append(item);
  });
  completionsEl.replaceChildren(fragment);
  completionsEl.hidden = false;
  editorEl.setAttribute("aria-expanded", "true");
  if (activeId) editorEl.setAttribute("aria-activedescendant", activeId);
}

function applyCompletion(index) {
  const state = completionState;
  const entry = state?.entries[index];
  if (!entry) return;
  const { start, end } = state.range;
  const caret = start + entry.insertText.length;
  setEditorValue(`${editorEl.value.slice(0, start)}${entry.insertText}${editorEl.value.slice(end)}`);
  editorEl.selectionStart = editorEl.selectionEnd = caret;
  commitEditorChange();
  closeCompletions();
  editorEl.focus();
}

function updateCompletions() {
  const caret = editorEl.selectionStart ?? editorEl.value.length;
  const entries = completeFerro(editorEl.value, caret);
  if (entries.length === 0) {
    closeCompletions();
    return;
  }
  renderCompletions(entries, 0, wordRangeAt(editorEl.value, caret));
}

function commitEditorChange() {
  const tab = activeTab();
  if (!tab) return;
  tab.source = editorEl.value;
  tab.dirty = true;
  updateCursor();
  renderTabs();
  renderFileList();
  scheduleLivePreview();
}

function insertSyntaxEntry(entry) {
  const caret = editorEl.selectionStart ?? editorEl.value.length;
  const { start, end } = wordRangeAt(editorEl.value, caret);
  const nextCaret = start + entry.insertText.length;
  setEditorValue(`${editorEl.value.slice(0, start)}${entry.insertText}${editorEl.value.slice(end)}`);
  editorEl.selectionStart = editorEl.selectionEnd = nextCaret;
  commitEditorChange();
  closeCompletions();
  editorEl.focus();
}

function renderSyntaxPanel(filter = "") {
  const query = filter.trim().toLocaleLowerCase("pt-BR");
  const hasQuery = query.length > 0;
  const matching = hasQuery
    ? FERRO_SYNTAX_ENTRIES.filter((entry) =>
        `${entry.label} ${entry.group} ${entry.signature} ${entry.description}`
          .toLocaleLowerCase("pt-BR")
          .includes(query),
      )
    : FERRO_SYNTAX_ENTRIES;
  const groups = new Map();
  for (const entry of matching) {
    if (!groups.has(entry.group)) groups.set(entry.group, []);
    groups.get(entry.group).push(entry);
  }
  syntaxListEl.replaceChildren();
  syntaxEmptyEl.hidden = matching.length > 0;
  const expandCards = hasQuery && matching.length <= 5;
  for (const [name, entries] of groups) {
    const group = document.createElement("details");
    group.className = "pg-syntax-group";
    group.open = hasQuery;
    const summary = document.createElement("summary");
    summary.className = "pg-syntax-group-summary";
    summary.textContent = `${name} (${entries.length})`;
    group.append(summary);
    for (const entry of entries) {
      const card = document.createElement("details");
      card.className = "pg-syntax-card";
      card.open = expandCards;

      const cardSummary = document.createElement("summary");
      cardSummary.className = "pg-syntax-card-summary";
      const label = document.createElement("span");
      label.className = "pg-syntax-label";
      label.textContent = entry.label;
      const signature = document.createElement("span");
      signature.className = "pg-syntax-signature";
      signature.textContent = entry.signature;
      cardSummary.append(label, signature);

      const body = document.createElement("div");
      body.className = "pg-syntax-card-body";
      const description = document.createElement("p");
      description.className = "pg-syntax-description";
      description.textContent = entry.description;
      const example = document.createElement("pre");
      example.className = "pg-syntax-example";
      example.textContent = entry.example;
      const insertButton = document.createElement("button");
      insertButton.type = "button";
      insertButton.className = "pg-syntax-insert";
      insertButton.textContent = "Inserir";
      insertButton.addEventListener("click", () => insertSyntaxEntry(entry));

      body.append(description, example, insertButton);
      card.append(cardSummary, body);
      group.append(card);
    }
    syntaxListEl.append(group);
  }
}

function terminalLines(value) {
  if (!value) return [];
  const lines = String(value).split("\n");
  if (lines.length > 1 && lines.at(-1) === "") lines.pop();
  return lines;
}

function renderTerminal(stdin, stdout, diagnostics) {
  const entries = [
    ["input", terminalLines(stdin)],
    ["output", terminalLines(stdout)],
    ["error", (diagnostics ?? []).map((diag) => `[${diag.code}] ${diag.message}`)],
  ];
  terminalHistoryEl.replaceChildren();
  for (const [kind, lines] of entries) {
    for (const text of lines) {
      const line = document.createElement("div");
      line.className = "pg-terminal-line";
      line.dataset.kind = kind;
      line.textContent = text;
      terminalHistoryEl.append(line);
    }
  }
  if (terminalHistoryEl.children.length === 0) {
    const line = document.createElement("div");
    line.className = "pg-terminal-line";
    line.dataset.kind = "empty";
    line.textContent = "Execute para ver entrada e saída aqui.";
    terminalHistoryEl.append(line);
  }
  const count = diagnostics?.length ?? 0;
  terminalBadgeEl.textContent = count > 0 ? `${count} diagnóstico${count === 1 ? "" : "s"}` : "Terminal";
  terminalBadgeEl.dataset.tone = count > 0 ? "error" : "info";
}

function setControlsEnabled(enabled) {
  btnRun.disabled = !enabled;
  for (const key of ["file", "edit", "run", "view"]) {
    const trigger = byId(`pg-menu-${key}`);
    if (trigger) trigger.disabled = !enabled;
  }
}

function activatePanel(name) {
  for (const button of panelTabsEl.children) {
    button.setAttribute("aria-selected", String(button.dataset.panel === name));
  }
  for (const panel of PANEL_NAMES) panelEls[panel].hidden = panel !== name;
}

function renderPanelTabs() {
  panelTabsEl.replaceChildren();
  for (const [name, label] of [["terminal", "Terminal"]]) {
    const button = document.createElement("button");
    button.type = "button";
    button.dataset.panel = name;
    button.append(icon("terminal"), label);
    button.setAttribute("role", "tab");
    button.setAttribute("aria-selected", "false");
    button.addEventListener("click", () => activatePanel(name));
    panelTabsEl.append(button);
  }
}

function activeTab() {
  return tabs.find((tab) => tab.id === activeTabId) ?? null;
}

function createTab({
  id,
  name,
  source,
  design = null,
  stdin = "",
  mode = "console",
  handle = null,
  lessonId = null,
  dirty = false,
}) {
  return { id, name, source, design, stdin, mode, handle, lessonId, dirty };
}

/** Uma aba `.tela` reúne o design (`.design`) e o código (`.fer`) da mesma tela. */
function isScreenTab(tab) {
  return tab?.mode === "tela" && typeof tab.design === "string";
}

const tabIcon = (tab) => icon(isScreenTab(tab) ? "screen" : "file-code");

/** Mostra Design | Código | Prévia lado a lado nas abas `.tela`, só o código nas outras. */
function applyEditorLayout(tab) {
  const screen = isScreenTab(tab);
  editorPanesEl.dataset.layout = screen ? "tela" : "codigo";
  designPaneEl.hidden = !screen;
  codePaneHeaderEl.hidden = !screen;
  previewPaneEl.hidden = !screen;
  setDesignValue(screen ? tab.design : "");
}

function renderTabs() {
  tabsEl.replaceChildren();
  for (const tab of tabs) {
    const item = document.createElement("div");
    item.className = "pg-tab-item";
    item.dataset.selected = String(tab.id === activeTabId);
    const button = document.createElement("button");
    button.type = "button";
    button.className = "pg-tab";
    button.dataset.tabId = tab.id;
    if (tab.dirty) button.append("*");
    button.append(tabIcon(tab));
    button.append(tab.name);
    button.setAttribute("role", "tab");
    button.setAttribute("aria-selected", String(tab.id === activeTabId));
    button.addEventListener("click", () => activateTab(tab.id));
    const close = document.createElement("button");
    close.type = "button";
    close.className = "pg-tab-close";
    close.dataset.closeTabId = tab.id;
    close.append(icon("close"));
    close.setAttribute("aria-label", `Fechar ${tab.name}`);
    close.addEventListener("click", (event) => {
      event.stopPropagation();
      closeTab(tab.id);
    });
    item.append(button, close);
    tabsEl.append(item);
  }
}

function renderFileList() {
  fileListEl.replaceChildren();
  for (const tab of tabs) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "pg-sidebar-item";
    button.dataset.fileTabId = tab.id;
    if (tab.dirty) button.append("*");
    button.append(tabIcon(tab));
    button.append(tab.name);
    button.setAttribute("role", "tab");
    button.setAttribute("aria-selected", String(tab.id === activeTabId));
    button.addEventListener("click", () => activateTab(tab.id));
    fileListEl.append(button);
  }
}

function renderExampleList() {
  exampleListEl.replaceChildren();
  const groups = new Map();
  for (const example of [...PLAYGROUND_EXAMPLES, ...PLAYGROUND_SCREEN_EXAMPLES]) {
    if (!groups.has(example.group)) groups.set(example.group, []);
    groups.get(example.group).push(example);
  }
  for (const [groupName, examples] of groups) {
    const heading = document.createElement("h3");
    heading.className = "pg-sidebar-heading";
    heading.textContent = groupName;
    exampleListEl.append(heading);
    for (const example of examples) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "pg-sidebar-item";
      button.dataset.exampleId = example.id;
      button.append(icon("tree-fer"), example.title);
      button.addEventListener("click", () => openExample(example.id));
      exampleListEl.append(button);
    }
  }
}

function renderLessonList() {
  lessonListEl.replaceChildren();
  for (const lesson of LESSONS) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "pg-sidebar-item";
    button.dataset.lessonId = lesson.id;
    if (completedLessons.has(lesson.id)) button.append(icon("check"));
    button.append(lesson.title);
    button.setAttribute("aria-selected", String(activeTab()?.lessonId === lesson.id));
    button.addEventListener("click", () => startLesson(lesson.id));
    lessonListEl.append(button);
  }
  const done = LESSONS.filter((lesson) => completedLessons.has(lesson.id)).length;
  lessonProgressEl.textContent = `${done} de ${LESSONS.length} lições concluídas.`;
}

function lessonCelebrationMessage(allDone) {
  if (allDone) {
    return "Parabéns! Você concluiu todas as lições web. Na IDE Desktop você desbloqueia Depurador, Designer Visual, Jogos 2D e Gerar Executável.";
  }
  return "Lição concluída! Na IDE Desktop você também desbloqueia Depurador, Designer Visual, Jogos 2D e Gerar Executável.";
}

function updateLessonCelebration(completed) {
  if (!lessonCelebrationEl || !lessonCelebrationTextEl) return;
  if (!completed) {
    lessonCelebrationEl.hidden = true;
    lessonCelebrationTextEl.textContent = "";
    delete lessonBarEl.dataset.completed;
    return;
  }
  const allDone = LESSONS.every((item) => completedLessons.has(item.id));
  lessonCelebrationTextEl.textContent = lessonCelebrationMessage(allDone);
  lessonCelebrationEl.hidden = false;
  lessonBarEl.dataset.completed = "true";
}

function updateLessonBar(tab) {
  const lesson = tab?.lessonId ? LESSONS.find((item) => item.id === tab.lessonId) : null;
  stdinEl.disabled = Boolean(lesson);
  if (!lesson) {
    lessonBarEl.hidden = true;
    updateLessonCelebration(false);
    return;
  }
  lessonTitleEl.textContent = lesson.title;
  lessonPromptEl.textContent = lesson.prompt;
  lessonHintEl.textContent = lesson.hint;
  updateLessonCelebration(completedLessons.has(lesson.id));
  lessonBarEl.hidden = false;
}

function activateTab(id, { run = true } = {}) {
  const previous = activeTab();
  if (previous && previous.id !== id) {
    previous.source = editorEl.value;
    previous.stdin = stdinEl.value;
    if (isScreenTab(previous)) previous.design = designEditorEl.value;
  }
  const tab = tabs.find((item) => item.id === id);
  if (!tab) return;
  closeCompletions();
  activatePanel("terminal");
  cancelLivePreview();
  if (!isScreenTab(tab)) stopScreens();
  activeTabId = id;
  setEditorValue(tab.source);
  applyEditorLayout(tab);
  stdinEl.value = tab.stdin;
  activeFileEl.textContent = tab.name;
  updateLessonBar(tab);
  updateCursor();
  renderTerminal(tab.stdin, "", []);
  renderTabs();
  renderFileList();
  renderLessonList();
  if (run && runtime) {
    runActive();
  }
}

function openTab(tab) {
  if (tabs.some((item) => item.id === tab.id)) {
    activateTab(tab.id);
    return;
  }
  tabs.push(createTab(tab));
  activateTab(tab.id);
}

function closeTab(id) {
  const index = tabs.findIndex((tab) => tab.id === id);
  if (index < 0) return;
  tabs.splice(index, 1);
  if (activeTabId !== id) {
    renderTabs();
    renderFileList();
    return;
  }
  activeTabId = null;
  const next = tabs[index] ?? tabs[index - 1];
  if (next) {
    activateTab(next.id);
    return;
  }
  const name = `sem-titulo-${newFileCounter}.fer`;
  newFileCounter += 1;
  tabs.push(createTab({ id: name, name, source: "" }));
  activateTab(name, { run: false });
  setStatus("Nenhum programa carregado.");
}

function openExample(id) {
  const screen = PLAYGROUND_SCREEN_EXAMPLES.find((item) => item.id === id);
  if (screen) {
    openScreenExample(screen);
    return;
  }
  const example = PLAYGROUND_EXAMPLES.find((item) => item.id === id) ?? PLAYGROUND_EXAMPLES[0];
  if (!example) return;
  openTab(
    createTab({
      id: example.file,
      name: example.file,
      source: example.source,
      stdin: example.input,
      mode: example.mode,
    }),
  );
}

async function openFile() {
  try {
    const opened = await openFerFile(window);
    if (!opened) return;
    openTab(
      createTab({
        id: opened.name,
        name: opened.name,
        source: opened.content,
        handle: opened.handle,
      }),
    );
    setStatus(`Arquivo ${opened.name} aberto.`, "ok");
  } catch (error) {
    setStatus(`Falha ao abrir: ${error instanceof Error ? error.message : String(error)}`, "error");
  }
}

const NEW_SCREEN_DESIGN = (name) =>
  `<Janela\n    Nome="${name}"\n    Titulo="${name}"\n    Largura="320"\n    Altura="160"\n    Dados="Estado"\n    Formato="1">\n    <Pilha Margem="16" Espaco="12">\n        <Rotulo Nome="lblMensagem" Texto="Mensagem: {dados.mensagem}" />\n        <Botao Nome="btnOla" Texto="Dizer olá" AoClicar="btnOla_clicar" />\n    </Pilha>\n    <DadosExemplo mensagem="Clique no botão" />\n</Janela>\n`;

const NEW_SCREEN_CODE = (name) =>
  `registro Estado {\n    mensagem: cadeia\n}\n\nfuncao btnOla_clicar(tela: ${name}) -> ${name} {\n    seja mutavel t: ${name} = tela;\n    t.dados.mensagem = "Olá!";\n    retorne t;\n}\n`;

function newScreen() {
  let name = "MinhaTela";
  for (let n = 2; tabs.some((tab) => tab.id === `${name}${SCREEN_EXTENSION}`); n += 1) name = `MinhaTela${n}`;
  openTab(screenTab(name, NEW_SCREEN_DESIGN(name), NEW_SCREEN_CODE(name)));
  setStatus(`${name}${SCREEN_EXTENSION} criada: edite o design ou o código e veja a prévia ao lado.`, "ok");
}

function newFile() {
  const name = `sem-titulo-${newFileCounter}.fer`;
  newFileCounter += 1;
  openTab(createTab({ id: name, name, source: "" }));
  setStatus(`${name} criado.`, "ok");
}

async function saveScreen(tab) {
  const name = screenNameOf(tab);
  tab.design = designEditorEl.value;
  tab.source = editorEl.value;
  try {
    for (const [file, content] of [
      [`${name}.design`, tab.design],
      [`${name}.fer`, tab.source],
    ]) {
      const saved = await saveFerFile(window, { name: file, content });
      if (!saved) return;
    }
    tab.dirty = false;
    renderTabs();
    renderFileList();
    setStatus(`Tela ${name} salva como ${name}.design e ${name}.fer.`, "ok");
  } catch (error) {
    setStatus(`Falha ao salvar: ${error instanceof Error ? error.message : String(error)}`, "error");
  }
}

async function saveFile() {
  const tab = activeTab();
  if (!tab) return;
  if (isScreenTab(tab)) {
    await saveScreen(tab);
    return;
  }
  try {
    const saved = await saveFerFile(window, { name: tab.name, content: editorEl.value, handle: tab.handle });
    if (!saved) return;
    tab.name = saved.name;
    tab.handle = saved.handle;
    tab.dirty = false;
    activeFileEl.textContent = tab.name;
    renderTabs();
    renderFileList();
    setStatus(saved.downloaded ? `${saved.name} baixado.` : `${saved.name} salvo.`, "ok");
  } catch (error) {
    setStatus(`Falha ao salvar: ${error instanceof Error ? error.message : String(error)}`, "error");
  }
}

async function shareCode() {
  const tab = activeTab();
  let nextHash;
  try {
    nextHash = isScreenTab(tab)
      ? `#tela=${encodeSharedScreen({ name: screenNameOf(tab), design: designEditorEl.value, code: editorEl.value })}`
      : `#code=${encodeSharedCode(editorEl.value ?? "")}`;
  } catch (error) {
    setStatus(`Falha ao compartilhar: ${error instanceof Error ? error.message : String(error)}`, "error");
    return;
  }
  const loc = globalThis.location;
  if (loc) {
    loc.hash = nextHash;
  }
  const shareUrl = loc?.href ? `${String(loc.href).split("#")[0]}${nextHash}` : nextHash;
  if (typeof navigator !== "undefined" && navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(shareUrl);
      setStatus("Link de compartilhamento copiado para a área de transferência.", "ok");
      return;
    } catch {
      // Fallback quando a área de transferência estiver indisponível no navegador.
    }
  }
  setStatus("URL atualizada na barra de endereços para compartilhamento.", "ok");
}

function restoreSharedCodeFromHash() {
  const hash = globalThis.location?.hash ?? "";
  if (!hash) return false;
  if (/^#tela=/.test(hash)) {
    const screen = decodeSharedScreen(hash);
    if (!screen) {
      setStatus("Link compartilhado inválido ou corrompido.", "error");
      return false;
    }
    openTab(screenTab(screen.name, screen.design, screen.code));
    setStatus(`Tela ${screen.name} restaurada a partir do link compartilhado.`, "ok");
    return true;
  }
  const decoded = decodeSharedCode(hash);
  if (decoded === null) {
    if (hash.startsWith("#code=")) {
      setStatus("Link compartilhado inválido ou corrompido.", "error");
    }
    return false;
  }
  const name = "compartilhado.fer";
  openTab(createTab({ id: name, name, source: decoded }));
  setStatus("Código restaurado a partir do link compartilhado.", "ok");
  return true;
}

function startLesson(id) {
  const lesson = LESSONS.find((item) => item.id === id);
  if (!lesson) return;
  const file = `licao-${id}.fer`;
  openTab(createTab({ id: file, name: file, source: lesson.starter, stdin: lesson.stdin, lessonId: id }));
  setStatus(`${lesson.title}: ${lesson.prompt}`);
}

function checkCurrentLesson() {
  const tab = activeTab();
  if (!runtime || !tab?.lessonId) return;
  const lesson = LESSONS.find((item) => item.id === tab.lessonId);
  if (!lesson) return;
  let result;
  try {
    result = checkLesson(runtime, lesson, editorEl.value);
  } catch (error) {
    setStatus(`Falha ao verificar: ${error instanceof Error ? error.message : String(error)}`, "error");
    return;
  }
  renderTerminal(tab.stdin, result.actual.join("\n"), result.diagnostics);
  if (result.ok) {
    completedLessons.add(lesson.id);
    try {
      localStorage.setItem(LESSONS_STORAGE_KEY, JSON.stringify([...completedLessons]));
    } catch {
      // Progresso não persistido ainda assim vale para a sessão.
    }
    renderLessonList();
    updateLessonCelebration(true);
    const allDone = LESSONS.every((item) => completedLessons.has(item.id));
    setStatus(lessonCelebrationMessage(allDone), "ok");
  } else {
    setStatus(`Ainda não: esperado ${result.expected.join(" | ")}.`, "error");
  }
}

function runValidate() {
  if (!runtime) return;
  const tab = activeTab();
  if (!tab) return;
  activatePanel("terminal");
  const result = runtime.validate(editorEl.value);
  renderTerminal(stdinEl.value, "", result.diagnostics);
  if (result.ok) {
    setStatus("Código .fer válido sem diagnósticos.", "ok");
  } else {
    setStatus(`Encontrados ${result.diagnostics.length} diagnóstico(s).`, "error");
  }
}

function runFormat() {
  if (!runtime) return;
  const tab = activeTab();
  if (!tab) return;
  closeCompletions();
  const result = runtime.format(editorEl.value);
  if (result.ok) {
    setEditorValue(result.formatted);
    tab.source = result.formatted;
    tab.dirty = true;
    renderTabs();
    activatePanel("terminal");
    renderTerminal(stdinEl.value, "", []);
    setStatus(result.changed ? "Código formatado." : "O código já está formatado.", "ok");
  } else {
    activatePanel("terminal");
    renderTerminal(stdinEl.value, "", result.diagnostics ?? []);
    setStatus(result.error, "error");
  }
}

function runConsole() {
  if (!runtime) return;
  const tab = activeTab();
  if (!tab) return;
  activatePanel("terminal");
  tab.stdin = stdinEl.value;
  const result = runtime.run(tab.source, stdinEl.value);
  renderTerminal(stdinEl.value, result.stdout ?? "", result.diagnostics ?? []);
  if (result.ok) {
    setStatus("Execução concluída na VM WebAssembly.", "ok");
  } else {
    setStatus(result.error, "error");
  }
}

// Telas (ADR 0018/0021): cada tela é uma aba `.tela` com o design e o código
// juntos, lado a lado com a prévia. A prévia roda na VM WASM e se refaz
// sozinha enquanto o aluno escreve; `Telas.abrir` empilha outra aba `.tela`.

const SCREEN_EXTENSION = ".tela";
const LIVE_PREVIEW_DELAY_MS = 450;
let livePreviewTimer = null;

function screenNameOf(tab) {
  return tab.name.endsWith(SCREEN_EXTENSION) ? tab.name.slice(0, -SCREEN_EXTENSION.length) : tab.name;
}

function screenTab(name, design, code) {
  const file = `${name}${SCREEN_EXTENSION}`;
  return createTab({ id: file, name: file, source: code, design, mode: "tela" });
}

/** Design e código da tela `name`, lidos da aba `.tela` (a ativa vem dos editores). */
function screenSources(name) {
  const tab = tabs.find((item) => isScreenTab(item) && screenNameOf(item) === name);
  if (!tab) return null;
  if (tab.id === activeTabId) return { design: designEditorEl.value, code: editorEl.value };
  return { design: tab.design, code: tab.source };
}

function runActive() {
  const tab = activeTab();
  if (isScreenTab(tab)) {
    void runScreen(screenNameOf(tab));
  } else {
    runConsole();
  }
}

function cancelLivePreview() {
  if (livePreviewTimer !== null) globalThis.clearTimeout(livePreviewTimer);
  livePreviewTimer = null;
}

/** Refaz a prévia pouco depois da última tecla, sem esperar o Executar. */
function scheduleLivePreview() {
  const tab = activeTab();
  if (!isScreenTab(tab) || !runtime) return;
  cancelLivePreview();
  previewStateEl.textContent = "atualizando…";
  previewStateEl.dataset.tone = "info";
  livePreviewTimer = globalThis.setTimeout(() => {
    livePreviewTimer = null;
    if (activeTab() === tab) void runScreen(screenNameOf(tab), { live: true });
  }, LIVE_PREVIEW_DELAY_MS);
}

function commitDesignChange() {
  const tab = activeTab();
  if (!isScreenTab(tab)) return;
  tab.design = designEditorEl.value;
  tab.dirty = true;
  renderDesignHighlight(designEditorEl.value);
  updateCursor({ target: designEditorEl });
  renderTabs();
  renderFileList();
  scheduleLivePreview();
}

function openScreenExample(example) {
  const names = new Set(example.files.map((file) => file.file.replace(/\.(design|fer)$/, "")));
  for (const name of names) {
    if (tabs.some((tab) => tab.id === `${name}${SCREEN_EXTENSION}`)) continue;
    const source = (ext) => example.files.find((file) => file.file === `${name}.${ext}`)?.source ?? "";
    tabs.push(screenTab(name, source("design"), source("fer")));
  }
  activateTab(`${example.start}${SCREEN_EXTENSION}`);
}

let designer = null;
let screenStack = [];
let screenOutput = "";
let screenErrors = [];

async function loadDesigner() {
  if (!designer) {
    const [canvas, tree, live, timers] = await Promise.all([
      import("./designer/canvas-model.mjs"),
      import("./designer/live-tree.mjs"),
      import("./designer/live-dom.mjs"),
      import("./designer/timers.mjs"),
    ]);
    designer = { ...canvas, ...tree, ...live, ...timers };
  }
  return designer;
}

function screenError(message) {
  screenErrors.push({ code: "tela", message });
  setStatus(message, "error");
}

function stopScreens() {
  for (const entry of screenStack) entry.timers?.stopAll();
  screenStack = [];
  runtime?.screens?.reset();
}

function pushScreen(opened) {
  const entry = { session: opened.session, tree: opened.tree, snapshot: null, timers: null };
  entry.timers = designer.createTimers(
    {
      setInterval: (callback, ms) => window.setInterval(callback, ms),
      clearInterval: (handle) => window.clearInterval(handle),
    },
    (name) => Promise.resolve(dispatchScreen(entry, { control: name, event: "AoDisparar" })),
  );
  screenStack.push(entry);
  return entry;
}

/** Guarda o estado novo e atende os pedidos de `Telas` do passo. */
function handleScreenStep(entry, step) {
  entry.snapshot = step.snapshot;
  if (step.output) screenOutput += step.output;
  if (step.open) {
    const name = step.open.screen;
    const sources = screenSources(name);
    if (sources === null) {
      screenError(`\`Telas.abrir("${name}")\`: abra a tela ${name}${SCREEN_EXTENSION} para empilhá-la.`);
      return;
    }
    const opened = runtime.screens.open(entry.session, sources.design, sources.code);
    if (!opened.ok) {
      screenError(opened.error);
      return;
    }
    handleScreenStep(pushScreen(opened), opened.step);
  } else if (step.close !== undefined) {
    closeScreen(entry, step.close);
  }
}

function closeScreen(entry, accept) {
  entry.timers?.stopAll();
  const closed = runtime.screens.close(entry.session, accept);
  screenStack = screenStack.filter((item) => item !== entry);
  if (closed.session === null || closed.session === undefined) return;
  const below = screenStack.find((item) => item.session === closed.session);
  if (!below) return;
  if (closed.ok) {
    handleScreenStep(below, closed.step);
  } else {
    screenError(closed.error);
  }
}

function dispatchScreen(entry, event) {
  if (!screenStack.includes(entry)) return;
  const result = runtime.screens.dispatch(entry.session, event);
  if (result.ok) {
    handleScreenStep(entry, result.step);
  } else {
    screenError(result.error);
  }
  renderScreens();
}

function renderScreens() {
  const focus = designer.captureFocus(screenStageEl);
  screenStageEl.replaceChildren();
  if (screenStack.length === 0) {
    const empty = document.createElement("div");
    empty.className = "pg-screen-empty";
    const text = document.createElement("p");
    text.textContent = "A tela foi fechada. Use Reiniciar para abrir de novo.";
    empty.append(text);
    screenStageEl.append(empty);
  }
  screenStack.forEach((entry, index) => {
    const top = index === screenStack.length - 1;
    const frame = document.createElement("div");
    frame.className = "pg-screen-window";
    frame.dataset.top = String(top);
    frame.style.setProperty("--pg-screen-offset", `${index * 24}px`);
    if (!top) frame.inert = true;
    const title = document.createElement("div");
    title.className = "pg-screen-title";
    const caption = document.createElement("span");
    caption.textContent = entry.snapshot?.janela?.titulo || "Tela";
    const close = document.createElement("button");
    close.type = "button";
    close.className = "pg-screen-close";
    close.setAttribute("aria-label", `Fechar ${caption.textContent}`);
    close.append(icon("close"));
    close.addEventListener("click", () => {
      closeScreen(entry, false);
      renderScreens();
    });
    title.append(caption, close);
    const body = document.createElement("div");
    body.className = "pg-screen-body";
    const live = designer.applySnapshot(entry.tree, entry.snapshot);
    body.append(
      designer.renderLive(designer.buildCanvasModel(live, {}, false), (event) => dispatchScreen(entry, event)),
    );
    frame.append(title, body);
    screenStageEl.append(frame);
    entry.timers.sync(designer.timerSpecs(entry.tree, entry.snapshot));
  });
  // As janelas ficam por posição absoluta: o palco cresce para caber a maior.
  const height = Math.max(
    240,
    ...screenStack.map((entry, index) => index * 24 + (Number(entry.snapshot?.janela?.altura) || 200) + 64),
  );
  screenStageEl.style.minHeight = `${height}px`;
  designer.restoreFocus(screenStageEl, focus);
  renderTerminal("", screenOutput, screenErrors);
}

function showPreviewState(error) {
  previewErrorEl.hidden = !error;
  previewErrorEl.textContent = error ?? "";
  screenStageEl.dataset.stale = String(Boolean(error));
  screenStageEl.inert = Boolean(error);
  previewStateEl.textContent = error ? "com erro" : "ao vivo";
  previewStateEl.dataset.tone = error ? "error" : "ok";
}

/**
 * Abre a tela na prévia. Se o design ou o código não compilam, a última
 * prévia boa continua visível (esmaecida) com o erro por cima, para o aluno
 * não perder a referência enquanto digita.
 */
async function runScreen(name, { live = false } = {}) {
  const tab = activeTab();
  if (isScreenTab(tab)) {
    tab.source = editorEl.value;
    tab.design = designEditorEl.value;
  }
  if (!runtime?.screens) {
    setStatus("Este módulo WASM não executa telas; gere o bundle de novo.", "error");
    return;
  }
  try {
    await loadDesigner();
  } catch (error) {
    setStatus(
      `Não foi possível carregar o desenho das telas (${error instanceof Error ? error.message : String(error)}).`,
      "error",
    );
    return;
  }
  const sources = screenSources(name);
  if (!sources) return;
  stopScreens();
  screenOutput = "";
  screenErrors = [];
  const started = runtime.screens.start(sources.design, sources.code);
  if (!started.ok) {
    screenError(started.error);
    showPreviewState(started.error);
    renderTerminal("", "", screenErrors);
    return;
  }
  showPreviewState(null);
  handleScreenStep(pushScreen(started), started.step);
  renderScreens();
  if (screenErrors.length === 0) {
    setStatus(live ? `Prévia da tela ${name} atualizada.` : `Tela ${name} em execução na VM WebAssembly.`, "ok");
  }
}

const PANEL_HEIGHT_STEP = 24;
const PANEL_HEIGHT_MIN = 120;
const panelViewportHeight = () => {
  const candidate = globalThis.window?.innerHeight;
  return Number.isFinite(candidate) ? candidate : 900;
};
const panelHeightMax = () => Math.min(480, Math.max(PANEL_HEIGHT_MIN + 40, panelViewportHeight() - 280));

function measuredPanelHeight() {
  const rect = bottomEl?.getBoundingClientRect?.();
  if (rect && Number.isFinite(rect.height) && rect.height > 0) return rect.height;
  return Math.round(Math.min(260, Math.max(180, panelViewportHeight() * 0.28)));
}

let bottomHeight = measuredPanelHeight();

function applyBottomHeight() {
  if (!bottomEl?.style) return;
  const max = panelHeightMax();
  bottomHeight = Math.round(Math.min(max, Math.max(PANEL_HEIGHT_MIN, bottomHeight)));
  bottomEl.style.flexBasis = `${bottomHeight}px`;
  bottomEl.style.height = `${bottomHeight}px`;
  if (panelSmallerButton) panelSmallerButton.disabled = bottomHeight <= PANEL_HEIGHT_MIN;
  if (panelLargerButton) panelLargerButton.disabled = bottomHeight >= max;
}

panelSmallerButton?.addEventListener("click", () => {
  bottomHeight -= PANEL_HEIGHT_STEP;
  applyBottomHeight();
});
panelLargerButton?.addEventListener("click", () => {
  bottomHeight += PANEL_HEIGHT_STEP;
  applyBottomHeight();
});

renderPanelTabs();
applyBottomHeight();

for (const key of ["file", "example", "lesson"]) {
  const section = byId(`pg-section-${key}`);
  const toggle = byId(`pg-section-${key}-toggle`);
  const list = byId(`${key === "lesson" ? "pg-lesson" : `pg-${key}`}-list`);
  toggle?.addEventListener("click", () => {
    const collapsed = section.dataset.collapsed !== "true";
    section.dataset.collapsed = String(collapsed);
    toggle.setAttribute("aria-expanded", String(!collapsed));
    list.hidden = collapsed;
  });
}

renderExampleList();
renderLessonList();

function isReferenceOpen() {
  return Boolean(referenceDrawerEl && !referenceDrawerEl.hidden);
}

function setReferenceOpen(open, persist = true) {
  const next = Boolean(open);
  if (referenceDrawerEl) referenceDrawerEl.hidden = !next;
  if (referenceToggleButton) referenceToggleButton.setAttribute("aria-expanded", String(next));
  document.documentElement.dataset.referenceOpen = String(next);
  if (persist) {
    try {
      localStorage.setItem(REFERENCE_STORAGE_KEY, String(next));
    } catch {
      // Ambientes com armazenamento bloqueado mantêm o estado apenas na sessão.
    }
  }
}

function toggleReferenceDrawer() {
  setReferenceOpen(!isReferenceOpen());
}

let initialReferenceOpen = false;
try {
  initialReferenceOpen = localStorage.getItem(REFERENCE_STORAGE_KEY) === "true";
} catch {
  initialReferenceOpen = false;
}
setReferenceOpen(initialReferenceOpen, false);

referenceToggleButton?.addEventListener("click", toggleReferenceDrawer);
referenceCloseButton?.addEventListener("click", () => setReferenceOpen(false));

applyTheme(document.documentElement.dataset.theme === "dark" ? "dark" : "light", false);
function toggleTheme() {
  const next = document.documentElement.dataset.theme === "dark" ? "light" : "dark";
  applyTheme(next);
}
themeButton.addEventListener("click", toggleTheme);
syntaxSearchEl.addEventListener("input", () => renderSyntaxPanel(syntaxSearchEl.value));

newFileButton.addEventListener("click", newFile);
addTabButton.addEventListener("click", newFile);
openFileButton.addEventListener("click", () => {
  void openFile();
});
saveFileButton.addEventListener("click", () => {
  void saveFile();
});
shareButton?.addEventListener("click", () => {
  void shareCode();
});
lessonCheckButton.addEventListener("click", checkCurrentLesson);
btnRun.addEventListener("click", runActive);
const ACTIONS = {
  new: newFile,
  open: () => {
    void openFile();
  },
  save: () => {
    void saveFile();
  },
  share: () => {
    void shareCode();
  },
  "download-ide": () => {},
  validate: runValidate,
  format: runFormat,
  run: runActive,
  "lesson-check": checkCurrentLesson,
  "new-screen": newScreen,
  "panel:terminal": () => activatePanel("terminal"),
  "panel:syntax": () => toggleReferenceDrawer(),
  theme: toggleTheme,
  "focus-syntax": () => {
    setReferenceOpen(true);
    syntaxSearchEl.focus?.();
  },
  "help-github": () => {},
};

const MENU_DEFINITIONS = [
  {
    key: "file",
    items: [
      { label: "Novo", action: "new" },
      { label: "Nova tela", action: "new-screen" },
      { label: "Abrir .fer…", action: "open" },
      { label: "Salvar", action: "save" },
      { label: "Compartilhar", action: "share" },
      {
        label: "Baixar IDE desktop",
        action: "download-ide",
        href: "https://github.com/wendelmax/ferro-studio/releases/latest",
      },
    ],
  },
  {
    key: "edit",
    items: [
      { label: "Validar", action: "validate" },
      { label: "Formatar", action: "format" },
    ],
  },
  {
    key: "run",
    items: [
      { label: "Executar", action: "run", shortcut: "Ctrl+Enter" },
      { label: "Verificar lição", action: "lesson-check" },
    ],
  },
  {
    key: "view",
    items: [
      { label: "Terminal", action: "panel:terminal" },
      { label: "Referência de sintaxe", action: "panel:syntax" },
      { label: "Alternar tema", action: "theme" },
    ],
  },
  {
    key: "help",
    items: [
      { label: "Referência de sintaxe", action: "focus-syntax" },
      { label: "GitHub", action: "help-github", href: "https://github.com/wendelmax/ferro-studio" },
    ],
  },
];

const MENU_KEYS = MENU_DEFINITIONS.map((menu) => menu.key);
const menuItems = (panel) => Array.from(panel.children ?? []);
let openMenuKey = null;

function populateMenus() {
  for (const menu of MENU_DEFINITIONS) {
    const panel = byId(`pg-menu-${menu.key}-panel`);
    if (!panel) continue;
    for (const entry of menu.items) {
      const item = document.createElement(entry.href ? "a" : "button");
      item.className = "pg-menu-item";
      item.setAttribute("role", "menuitem");
      item.setAttribute("data-action", entry.action);
      item.dataset.action = entry.action;
      item.textContent = entry.shortcut ? `${entry.label}\u2003${entry.shortcut}` : entry.label;
      if (entry.href) {
        item.setAttribute("href", entry.href);
        item.setAttribute("target", "_blank");
        item.setAttribute("rel", "noopener noreferrer");
      } else {
        item.setAttribute("type", "button");
      }
      panel.append(item);
    }
  }
}

function closeMenus() {
  for (const key of MENU_KEYS) {
    const trigger = byId(`pg-menu-${key}`);
    const panel = byId(`pg-menu-${key}-panel`);
    if (!trigger || !panel) continue;
    panel.hidden = true;
    trigger.setAttribute("aria-expanded", "false");
  }
  openMenuKey = null;
}

function openMenu(key) {
  closeMenus();
  const trigger = byId(`pg-menu-${key}`);
  const panel = byId(`pg-menu-${key}-panel`);
  if (!trigger || !panel) return;
  panel.hidden = false;
  trigger.setAttribute("aria-expanded", "true");
  openMenuKey = key;
  const first = menuItems(panel).find((item) => typeof item.focus === "function");
  first?.focus?.();
}

function setupMenus() {
  MENU_KEYS.forEach((key, index) => {
    const trigger = byId(`pg-menu-${key}`);
    const panel = byId(`pg-menu-${key}-panel`);
    if (!trigger || !panel) return;

    trigger.addEventListener("click", () => {
      if (openMenuKey === key) closeMenus();
      else openMenu(key);
    });
    trigger.addEventListener("mouseenter", () => {
      if (openMenuKey && openMenuKey !== key) openMenu(key);
    });
    trigger.addEventListener("keydown", (event) => {
      if (event.key === "Escape") {
        closeMenus();
        event.preventDefault?.();
        return;
      }
      if (event.key === "ArrowDown") {
        openMenu(key);
        event.preventDefault?.();
        return;
      }
      if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
        const delta = event.key === "ArrowRight" ? 1 : -1;
        const next = (index + delta + MENU_KEYS.length) % MENU_KEYS.length;
        openMenu(MENU_KEYS[next]);
        event.preventDefault?.();
      }
    });

    for (const item of menuItems(panel)) {
      const actionName = item.dataset.action;
      if (!actionName) continue;
      item.addEventListener("click", (event) => {
        const action = ACTIONS[actionName];
        closeMenus();
        trigger.focus?.();
        if (action) {
          if (!item.getAttribute?.("href")) event?.preventDefault?.();
          action();
        }
      });
      item.addEventListener("keydown", (event) => {
        if (event.key === "Escape") {
          closeMenus();
          trigger.focus?.();
          event.preventDefault?.();
          return;
        }
        if (event.key === "ArrowDown" || event.key === "ArrowUp") {
          const items = menuItems(panel).filter((node) => typeof node.focus === "function");
          const at = items.indexOf(item);
          const delta = event.key === "ArrowDown" ? 1 : -1;
          items[(at + delta + items.length) % items.length]?.focus?.();
          event.preventDefault?.();
        }
      });
    }
  });

  if (typeof document.addEventListener === "function") {
    document.addEventListener("click", (event) => {
      if (!openMenuKey) return;
      const target = event?.target;
      const insideMenu = MENU_KEYS.some((key) => {
        const trigger = byId(`pg-menu-${key}`);
        const panel = byId(`pg-menu-${key}-panel`);
        return trigger?.contains?.(target) || panel?.contains?.(target);
      });
      if (!insideMenu) closeMenus();
    });
    document.addEventListener("keydown", (event) => {
      if (openMenuKey && (event.key === "Escape" || event.key === "Tab")) {
        const key = openMenuKey;
        closeMenus();
        if (event.key === "Escape") {
          byId(`pg-menu-${key}`)?.focus?.();
          event.preventDefault?.();
        }
        return;
      }
      if (
        (event.ctrlKey || event.metaKey) &&
        event.key === "Enter" &&
        document.activeElement !== editorEl &&
        document.activeElement !== designEditorEl
      ) {
        event.preventDefault?.();
        closeCompletions();
        closeMenus();
        runActive();
      }
    });
  }
}

populateMenus();
setupMenus();
// Os botões de baixar a IDE apontam direto para o instalador do sistema do
// visitante; sem rede ou sem sistema conhecido, seguem na página de releases.
void pointToInstaller([
  byId("pg-desktop-cta"),
  byId("pg-lesson-desktop-cta"),
  document.querySelector?.('#pg-menu-file-panel [data-action="download-ide"]'),
]);
editorEl.addEventListener("input", () => {
  commitEditorChange();
  renderHighlight(editorEl.value);
  updateCompletions();
});
stdinEl.addEventListener("input", () => {
  const tab = activeTab();
  if (tab) tab.stdin = stdinEl.value;
});
designEditorEl.addEventListener("input", commitDesignChange);
designEditorEl.addEventListener("scroll", syncDesignHighlightScroll);
designEditorEl.addEventListener("click", updateCursor);
designEditorEl.addEventListener("keyup", updateCursor);
designEditorEl.addEventListener("keydown", (event) => {
  if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
    event.preventDefault();
    runActive();
  }
});
previewRestartButton.addEventListener("click", () => runActive());
editorEl.addEventListener("click", updateCursor);
editorEl.addEventListener("keyup", updateCursor);
editorEl.addEventListener("select", syncEditorSelectionHighlight);
if (typeof document.addEventListener === "function") {
  document.addEventListener("selectionchange", () => {
    if (document.activeElement === editorEl) syncEditorSelectionHighlight();
  });
}
editorEl.addEventListener("scroll", syncHighlightScroll);
editorEl.addEventListener("blur", closeCompletions);
editorEl.addEventListener("keydown", (event) => {
  if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
    closeCompletions();
    event.preventDefault();
    const tab = activeTab();
    if (!tab) return;
    runActive();
    return;
  }
  const state = completionState;
  if (!state) return;
  if (event.key === "Escape") {
    event.preventDefault();
    closeCompletions();
  } else if (event.key === "ArrowDown") {
    event.preventDefault();
    const next = (state.activeIndex + 1) % state.entries.length;
    renderCompletions(state.entries, next, state.range);
  } else if (event.key === "ArrowUp") {
    event.preventDefault();
    const next = (state.activeIndex - 1 + state.entries.length) % state.entries.length;
    renderCompletions(state.entries, next, state.range);
  } else if (event.key === "Enter" || event.key === "Tab") {
    event.preventDefault();
    applyCompletion(state.activeIndex);
  }
});

setControlsEnabled(false);
activatePanel("terminal");
if (!restoreSharedCodeFromHash()) {
  openExample(PLAYGROUND_EXAMPLES[0].id);
}
renderTerminal("", "", []);
renderSyntaxPanel();

loadPlaygroundRuntime("./ferro_wasm.wasm")
  .then((loaded) => {
    runtime = loaded;
    setControlsEnabled(true);
    setStatus("VM WebAssembly Ferro pronta.", "ok");
    runActive();
  })
  .catch((error) => {
    setStatus(
      `Módulo ./ferro_wasm.wasm indisponível (${error instanceof Error ? error.message : String(error)}). Execute scripts/build-web-playground.sh para gerar o bundle WASM.`,
      "error",
    );
  });
