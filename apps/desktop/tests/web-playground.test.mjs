import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { PLAYGROUND_EXAMPLES, createPlaygroundRuntime } from "../../web-playground/playground-core.mjs";
import { LESSON_SOLUTIONS } from "../../web-playground/lessons.mjs";

test("web playground ships ten curated .fer examples without innerHTML", () => {
  assert.equal(PLAYGROUND_EXAMPLES.length, 10);
  for (const example of PLAYGROUND_EXAMPLES) {
    for (const field of ["id", "title", "file", "group", "mode", "input", "source"]) {
      assert.equal(typeof example[field], "string", `${example.id}: campo ${field} ausente`);
    }
    assert.equal(example.mode, "console", `${example.id}: modo inválido`);
    assert.ok(!/\bUI\./.test(example.source), `${example.id}: UI.* saiu da linguagem`);
    assert.ok(example.source.trim().length > 0, `${example.id}: fonte vazia`);
  }
  assert.deepEqual(
    [...new Set(PLAYGROUND_EXAMPLES.map((example) => example.group))],
    ["Fundamentos", "Controle e Funções", "Coleções e Tipos", "Erros e Bibliotecas"],
  );
  assert.equal(
    PLAYGROUND_EXAMPLES.some((example) => example.id === "exercicio"),
    false,
  );
  const byId = Object.fromEntries(PLAYGROUND_EXAMPLES.map((example) => [example.id, example]));
  assert.equal(byId.ola.file, "ola.fer");
  assert.match(byId.ola.source, /escreval\(".*\{nome\}.*"\)/);
  assert.match(byId.vetores.source, /adicionar\(/);
  assert.match(byId.vetores.source, /obter\(/);
  assert.match(byId.vetores.source, /tamanho\(/);
  assert.match(byId.valores.source, /Opcao</);
  assert.match(byId.valores.source, /Resultado</);
  assert.match(byId.valores.source, /\?;/);
  assert.match(byId.bibliotecas.source, /Calendario\./);
  assert.match(byId.bibliotecas.source, /Texto\./);
  assert.match(byId.bibliotecas.source, /Matematica\./);
  assert.match(byId.bibliotecas.source, /\?;/);

  for (const file of [
    "index.html",
    "app.mjs",
    "playground-core.mjs",
    "ferro-language.mjs",
    "file-system.mjs",
    "desktop-download.mjs",
    "lessons.mjs",
  ]) {
    const content = readFileSync(new URL(`../../web-playground/${file}`, import.meta.url), "utf8");
    assert.ok(!/\.innerHTML\b/.test(content), `${file} não deve usar innerHTML`);
  }
});

test("web playground ships a searchable Ferro syntax reference panel", () => {
  const html = readFileSync(new URL("../../web-playground/index.html", import.meta.url), "utf8");
  assert.match(html, /id="pg-syntax-panel"/);
  assert.match(html, /id="pg-syntax-search"[^>]*type="search"/);
  assert.match(html, /id="pg-syntax-list"/);
  assert.match(html, /id="pg-syntax-empty"/);
});

test("web playground is organized as an editor shell with sidebar, tabs and bottom panels", () => {
  const html = readFileSync(new URL("../../web-playground/index.html", import.meta.url), "utf8");
  for (const id of ["pg-validate", "pg-format", "pg-run-ui", "pg-export-rust", "pg-output", "pg-example"]) {
    assert.doesNotMatch(html, new RegExp(`id="${id}"`), `${id} não deve existir`);
  }
  for (const id of [
    "pg-sidebar",
    "pg-file-list",
    "pg-example-list",
    "pg-lesson-list",
    "pg-tabs",
    "pg-active-file",
    "pg-panel-tabs",
    "pg-panel-terminal",
    "pg-reference-drawer",
    "pg-reference-toggle",
    "pg-reference-close",
    "pg-new-file",
    "pg-open-file",
    "pg-save-file",
    "pg-lesson-check",
    "pg-lesson-progress",
    "pg-lesson-title",
    "pg-lesson-prompt",
    "pg-lesson-hint",
    "pg-lesson-bar",
    "pg-run",
    "pg-terminal-history",
    "pg-stdin",
  ]) {
    assert.match(html, new RegExp(`id="${id}"`), `id ${id} ausente`);
  }
  for (const id of [
    "pg-menu-file",
    "pg-menu-edit",
    "pg-menu-run",
    "pg-menu-view",
    "pg-menu-help",
    "pg-menu-file-panel",
    "pg-menu-edit-panel",
    "pg-menu-run-panel",
    "pg-menu-view-panel",
    "pg-menu-help-panel",
  ]) {
    assert.match(html, new RegExp(`id="${id}"`), `id ${id} ausente`);
  }
  for (const menu of ["file", "edit", "run", "view", "help"]) {
    assert.match(html, new RegExp(`id="pg-menu-${menu}"[^>]*aria-haspopup="menu"`));
    assert.match(html, new RegExp(`id="pg-menu-${menu}-panel"[^>]*role="menu"[^>]*aria-labelledby="pg-menu-${menu}"`));
    assert.match(html, new RegExp(`id="pg-menu-${menu}-panel"[^>]*role="menu"[^>]*hidden`));
  }
  const app = readFileSync(new URL("../../web-playground/app.mjs", import.meta.url), "utf8");
  assert.match(app, /data-action/);
  assert.match(app, /action: "validate"/);
  assert.match(app, /action: "run"/);
  assert.doesNotMatch(html, /id="pg-action"/);
  assert.doesNotMatch(html, /data-panel="ui"/, "UI.* saiu do playground");
  assert.doesNotMatch(html, /data-panel="syntax"/, "Referência fica no painel lateral direito");
  assert.match(html, /data-panel="terminal"/);
  assert.doesNotMatch(html, /data-panel="tela"/, "A prévia da tela fica ao lado do código, não no painel inferior");
  assert.doesNotMatch(html, /pg-panel-rust|pg-rust-code|pg-copy-rust|Rust gerado|Copiar Rust/);
  assert.doesNotMatch(app, /runExportRust|copyRust|panel:rust/);
  for (const [, ref] of html.matchAll(/aria-labelledby="([^"]+)"/g)) {
    assert.match(html, new RegExp(`id="${ref}"`), `aria-labelledby ${ref} sem alvo`);
  }

  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");
  assert.match(css, /\.pg-workspace\s*\{[^}]*grid-template-columns:\s*240px minmax\(0, 1fr\)/);
  assert.match(css, /\[aria-selected="true"\]/);
  assert.doesNotMatch(css, /\[data-active=/);
  for (const width of [980, 720, 420]) {
    assert.match(css, new RegExp(`@media \\(max-width: ${width}px\\)`));
  }
});

test("web playground shell is a viewport-height workbench", () => {
  const html = readFileSync(new URL("../../web-playground/index.html", import.meta.url), "utf8");
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");

  for (const className of ["pg-titlebar", "pg-toolbar", "pg-workspace", "pg-statusbar"]) {
    assert.match(html, new RegExp(`class="${className}"`), `falta .${className}`);
  }
  assert.match(html, /<main class="pg-workspace">/);
  assert.match(html, /<footer class="pg-statusbar">/);
  assert.match(html, /class="pg-statusbar"[\s\S]*id="pg-status"/);
  assert.match(html, /<button id="pg-tab-terminal"[^>]*role="tab"[^>]*aria-controls="pg-panel-terminal"/);
  assert.match(
    html,
    /<aside id="pg-reference-drawer"[^>]*class="pg-reference-pane"[^>]*aria-label="Referência de sintaxe"/,
  );
  assert.match(
    html,
    /<button id="pg-reference-toggle"[^>]*aria-expanded="false"[^>]*aria-controls="pg-reference-drawer"/,
  );
  assert.match(html, /<section id="pg-panel-terminal"[^>]*role="tabpanel"[^>]*aria-labelledby="pg-tab-terminal"/);
  assert.match(css, /@media \(max-width: 1024px\)[\s\S]*\.pg-reference-pane/);

  assert.match(css, /\.pg-app\s*\{[^}]*grid-template-rows:/);
  assert.match(css, /100dvh/);
  assert.match(css, /\.pg-statusbar\s*\{[^}]*display:\s*flex/);
  assert.match(css, /\.pg-statusbar\s+\.pg-status\[data-tone="error"\]/);
});

test("web playground uses a flat professional visual system", () => {
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");
  assert.doesNotMatch(css, /radial-gradient/);
  assert.match(css, /--pg-accent:\s*#c2410c/);
  assert.match(css, /:root\[data-theme="dark"\][\s\S]*--pg-accent:\s*#fb923c/);
  assert.match(css, /\.pg-menu\[role="menu"\]/);
  assert.match(css, /\.pg-menu\[role="menu"\]\s*\{[^}]*border-radius:\s*[68]px/);
  assert.match(css, /\[hidden\][^{}]*\{[^}]*display:\s*none\s*!important\s*;/);
});

test("web playground keeps responsive and accessibility fallbacks", () => {
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");
  const readme = readFileSync(new URL("../../web-playground/README.md", import.meta.url), "utf8");

  assert.match(css, /@media \(max-width: 980px\)[\s\S]*\.pg-workspace/);
  assert.match(css, /@media \(max-width: 720px\)[\s\S]*\.pg-sidebar/);
  assert.match(css, /@media \(max-width: 420px\)[\s\S]*\.pg-toolbar/);
  assert.match(css, /@media \(forced-colors: active\)[\s\S]*\.pg-highlight\s*\{[^}]*display:\s*none/);
  assert.match(css, /@media \(prefers-reduced-motion: reduce\)/);
  assert.match(readme, /Arquivo.*Editar.*Executar.*Exibir.*Ajuda/s);
  assert.match(readme, /Ctrl\/Cmd\+Enter/);
});

test("web playground shrinks the sidebar before turning it into a strip", () => {
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");
  assert.match(css, /@media \(max-width: 980px\)\s*\{[^@]*?\.pg-workspace\s*\{[^}]*grid-template-columns:\s*200px/);
  assert.match(css, /@media \(max-width: 720px\)\s*\{[^@]*?\.pg-sidebar\s*\{[^}]*flex-direction:\s*row/);
  assert.match(css, /@media \(max-width: 720px\)\s*\{[^@]*?\.pg-sidebar\s*\{[^}]*overflow-x:\s*auto/);
});

test("web playground CSS keeps elements with hidden attribute out of layout", () => {
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");
  // Painéis como .pg-nested-section definem `display: flex`, que vence a regra da UA
  // para [hidden] sem uma declaração explícita com precedência.
  assert.match(css, /\[hidden\][^{}]*\{[^}]*display:\s*none\s*!important\s*;/);
});

test("web playground does not present generated Rust", () => {
  const app = readFileSync(new URL("../../web-playground/app.mjs", import.meta.url), "utf8");
  assert.doesNotMatch(app, /runExportRust|copyRust|pg-panel-rust/);
});

test("web playground exposes a persistent theme toggle and a safe syntax highlight layer", () => {
  const html = readFileSync(new URL("../../web-playground/index.html", import.meta.url), "utf8");
  assert.match(html, /id="pg-theme"/);
  assert.match(html, /id="pg-highlight"[^>]*aria-hidden="true"/);

  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");
  assert.match(css, /:root\[data-theme="dark"\]/);
  assert.match(css, /@media \(max-width: 720px\)/);

  const app = readFileSync(new URL("../../web-playground/app.mjs", import.meta.url), "utf8");
  assert.match(app, /localStorage\.setItem\(THEME_STORAGE_KEY/);
  assert.match(app, /document\.createTextNode\(/);
});

test("web playground theme control is a sliding sun and moon switch", () => {
  const html = readFileSync(new URL("../../web-playground/index.html", import.meta.url), "utf8");
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");
  const button = html.match(/<button id="pg-theme"[\s\S]*?<\/button>/)?.[0] ?? "";

  assert.match(button, /class="pg-theme-track"/);
  assert.match(button, /class="pg-theme-thumb"/);
  assert.match(button, /class="pg-theme-icon pg-theme-icon-sun"/);
  assert.match(button, /class="pg-theme-icon pg-theme-icon-moon"/);
  assert.doesNotMatch(button, /Tema: claro|Tema: escuro/);

  const rule = (selector) => {
    const start = css.indexOf(`${selector} {`);
    assert.notEqual(start, -1, `regra ${selector} deve existir`);
    return css.slice(start, css.indexOf("}", start));
  };

  assert.match(rule(".pg-theme-thumb"), /transition:[^}]*transform/);
  assert.match(rule(':root[data-theme="dark"] .pg-theme-thumb'), /transform:\s*translateX/);
  assert.match(rule(".pg-theme-icon-moon"), /display:\s*none/);
  assert.match(rule(':root[data-theme="dark"] .pg-theme-icon-sun'), /display:\s*none/);
  assert.match(rule(':root[data-theme="dark"] .pg-theme-icon-moon'), /display:\s*(block|grid|inline)/);

  const reducedMotion = css.slice(css.indexOf("@media (prefers-reduced-motion: reduce)"));
  assert.match(reducedMotion, /\.pg-theme-thumb/);
});

test("web playground paints the editor selection behind the highlighted text", () => {
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");
  const app = readFileSync(new URL("../../web-playground/app.mjs", import.meta.url), "utf8");

  const rule = (selector) => {
    const start = css.indexOf(`${selector} {`);
    assert.notEqual(start, -1, `regra ${selector} deve existir`);
    return css.slice(start, css.indexOf("}", start));
  };

  // A pintura nativa do textarea cobriria o texto colorido do <pre>.
  assert.match(
    rule(".pg-editor::selection"),
    /background:\s*transparent/,
    "a seleção nativa do textarea deve ser transparente",
  );
  // O destaque é desenhado atrás do texto do realce, preservando a sintaxe.
  assert.match(rule(".pg-highlight::highlight(pg-editor-selection)"), /background-color:\s*var\(--pg-selection\)/);

  // A seleção real do <textarea> não propaga para o <pre>; precisa ser
  // sincronizada para a Custom Highlight API.
  assert.match(app, /EDITOR_SELECTION_HIGHLIGHT\s*=\s*"pg-editor-selection"/);
  assert.match(app, /new Highlight\(range\)/);
  assert.match(app, /CSS\.highlights\.set\(EDITOR_SELECTION_HIGHLIGHT/);
  assert.match(app, /addEventListener\("select", syncEditorSelectionHighlight\)/);
});

test("web playground maps a partial selection to the matching highlighted text node", async () => {
  const h = createEditorHarness("partial-selection-highlight");
  try {
    await h.load();
    const editor = h.get("pg-editor");
    editor.selectionStart = 0;
    editor.selectionEnd = 1;
    editor.fire("select");

    const [range] = h.highlights.get("pg-editor-selection").ranges;
    assert.equal(range.startContainer.textContent, "funcao");
    assert.equal(range.startOffset, 0);
    assert.equal(range.endContainer.textContent, "funcao");
    assert.equal(range.endOffset, 1);
  } finally {
    h.restore();
  }
});

test("theme switch keeps its icons while flipping theme state", async () => {
  const h = createEditorHarness("theme-switch-icons");
  try {
    const button = h.get("pg-theme");
    const sun = h.get("theme-sun-icon");
    const moon = h.get("theme-moon-icon");
    sun.textContent = "☀";
    moon.textContent = "☾";
    button.append(sun, moon);

    await h.load();
    assert.equal(button.textContent, "☀☾");
    assert.equal(button.getAttribute("aria-label"), "Ativar tema escuro");
    assert.equal(button.getAttribute("aria-pressed"), "false");

    button.fire("click");
    assert.equal(button.textContent, "☀☾");
    assert.equal(button.getAttribute("aria-label"), "Ativar tema claro");
    assert.equal(button.getAttribute("aria-pressed"), "true");
    assert.equal(h.storage.get("pg-theme"), "dark");
  } finally {
    h.restore();
  }
});

test("web playground tabs show a close icon and an add button", () => {
  const html = readFileSync(new URL("../../web-playground/index.html", import.meta.url), "utf8");
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");

  assert.match(html, /<button id="pg-add-tab"[^>]*aria-label="Nova aba"[^>]*>\s*<svg[^>]*pg-toolbar-icon/);

  const rule = (selector) => {
    const start = css.indexOf(`${selector} {`);
    assert.notEqual(start, -1, `regra ${selector} deve existir`);
    return css.slice(start, css.indexOf("}", start));
  };

  assert.match(rule(".pg-tab-item"), /display:\s*inline-flex/);
  assert.match(rule(".pg-tab-item"), /align-items:\s*center/);
  assert.match(rule('.pg-tab-item[data-selected="true"]'), /background/);
  assert.match(rule(".pg-tab-close"), /color:\s*var\(--pg-muted\)/);
  assert.match(rule(".pg-add-tab"), /min-width:\s*28px/);
});

test("plus button creates and activates a new tab", async () => {
  const h = createEditorHarness("add-tab-button");
  try {
    await h.load();
    const tabs = h.get("pg-tabs");
    const before = h.findAll(tabs, (node) => node.dataset.tabId).length;

    h.get("pg-add-tab").fire("click");

    const after = h.findAll(tabs, (node) => node.dataset.tabId).length;
    assert.equal(after, before + 1);
    assert.match(h.get("pg-active-file").textContent, /sem-titulo-1\.fer/);
  } finally {
    h.restore();
  }
});

test("web playground panel header exposes height controls", () => {
  const html = readFileSync(new URL("../../web-playground/index.html", import.meta.url), "utf8");
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");

  assert.match(html, /<div id="pg-bottom" class="pg-bottom">/);
  assert.match(html, /<button id="pg-panel-smaller"[^>]*aria-label="Diminuir painel inferior"[^>]*>−<\/button>/);
  assert.match(html, /<button id="pg-panel-larger"[^>]*aria-label="Aumentar painel inferior"[^>]*>\+<\/button>/);

  const rule = (selector) => {
    const start = css.indexOf(`${selector} {`);
    assert.notEqual(start, -1, `regra ${selector} deve existir`);
    return css.slice(start, css.indexOf("}", start));
  };

  assert.match(rule(".pg-panel-bar"), /display:\s*flex/);
  assert.match(rule(".pg-panel-resize"), /gap:\s*2px/);
  assert.match(rule(".pg-panel-resize-button"), /min-width:\s*24px/);
});

test("panel height controls grow and shrink the terminal area", async () => {
  const h = createEditorHarness("panel-resize");
  try {
    await h.load();
    const bottom = h.get("pg-bottom");
    const smaller = h.get("pg-panel-smaller");
    const larger = h.get("pg-panel-larger");

    assert.equal(bottom.style.flexBasis, "252px");
    larger.fire("click");
    assert.equal(bottom.style.flexBasis, "276px");
    smaller.fire("click");
    assert.equal(bottom.style.flexBasis, "252px");
    smaller.fire("click");
    assert.equal(bottom.style.flexBasis, "228px");

    for (let i = 0; i < 20; i += 1) larger.fire("click");
    assert.equal(bottom.style.flexBasis, "480px");
    assert.equal(larger.disabled, true);
  } finally {
    h.restore();
  }
});

test("web playground sidebar sections expose collapse controls", () => {
  const html = readFileSync(new URL("../../web-playground/index.html", import.meta.url), "utf8");
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");

  for (const [key, listId] of [
    ["file", "pg-file-list"],
    ["example", "pg-example-list"],
    ["lesson", "pg-lesson-list"],
  ]) {
    assert.match(
      html,
      new RegExp(`id="pg-section-${key}-toggle"[^>]*aria-expanded="true"[^>]*aria-controls="${listId}"`),
    );
    assert.match(html, new RegExp(`id="pg-section-${key}"[^>]*data-collapsed="false"`));
  }

  const rule = (selector) => {
    const start = css.indexOf(`${selector} {`);
    assert.notEqual(start, -1, `regra ${selector} deve existir`);
    return css.slice(start, css.indexOf("}", start));
  };

  assert.match(rule(".pg-section-toggle"), /display:\s*flex/);
  assert.match(rule('.pg-sidebar-section[data-collapsed="true"] .pg-section-chevron'), /rotate\(-90deg\)/);
});

test("sidebar section toggle hides and restores its list", async () => {
  const h = createEditorHarness("sidebar-section-toggle");
  try {
    await h.load();
    const toggle = h.get("pg-section-example-toggle");
    const section = h.get("pg-section-example");
    const list = h.get("pg-example-list");

    toggle.fire("click");
    assert.equal(list.hidden, true);
    assert.equal(section.dataset.collapsed, "true");
    assert.equal(toggle.getAttribute("aria-expanded"), "false");

    toggle.fire("click");
    assert.equal(list.hidden, false);
    assert.equal(section.dataset.collapsed, "false");
    assert.equal(toggle.getAttribute("aria-expanded"), "true");
    assert.ok(h.findByDataset(list, "exampleId", "vetores"));
  } finally {
    h.restore();
  }
});

test("web playground keeps the editor and terminal inside the viewport", () => {
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");
  const rule = (selector) => {
    const start = css.indexOf(`${selector} {`);
    assert.notEqual(start, -1, `regra ${selector} deve existir`);
    return css.slice(start, css.indexOf("}", start));
  };

  assert.match(rule("body"), /height:\s*100dvh/);
  assert.match(rule("body"), /overflow:\s*hidden/);
  assert.match(rule(".pg-app"), /height:\s*100dvh/);
  assert.match(rule(".pg-app"), /overflow:\s*hidden/);
  assert.match(rule(".pg-workspace"), /min-height:\s*0/);
  assert.match(rule(".pg-sidebar"), /min-height:\s*0/);
  assert.match(rule(".pg-sidebar"), /overflow:\s*auto/);
  assert.match(rule(".pg-editor-area"), /min-height:\s*0/);

  const shortViewport = css.slice(css.indexOf("@media (max-height: 560px)"));
  assert.match(shortViewport, /\.pg-editor-wrap\s*\{[^}]*min-height:\s*88px/);
  assert.match(shortViewport, /\.pg-bottom\s*\{[^}]*flex:\s*0 0 128px/);
});

test("playground runtime encodes/decodes UTF-8 across linear memory for validate/run", () => {
  const memory = new WebAssembly.Memory({ initial: 1 });
  let nextPtr = 64;
  let lastResultPtr = 0;
  let lastResultLen = 0;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder("utf-8");

  const writeResponse = (payload) => {
    const bytes = encoder.encode(JSON.stringify(payload));
    lastResultPtr = 2048;
    lastResultLen = bytes.length;
    new Uint8Array(memory.buffer, lastResultPtr, bytes.length).set(bytes);
    return bytes.length;
  };

  const readUtf8 = (ptr, len) => decoder.decode(new Uint8Array(memory.buffer, ptr, len));

  const runtime = createPlaygroundRuntime({
    memory,
    ferro_alloc(len) {
      const ptr = nextPtr;
      nextPtr += len;
      return ptr;
    },
    ferro_dealloc() {},
    ferro_result_ptr: () => lastResultPtr,
    ferro_result_len: () => lastResultLen,
    ferro_validate(ptr, len) {
      const src = readUtf8(ptr, len);
      return writeResponse({ ok: src.includes("funcao"), diagnostics: [] });
    },
    ferro_format(ptr, len) {
      const src = readUtf8(ptr, len);
      return writeResponse({ ok: true, changed: false, formatted: src });
    },
    ferro_export_rust(ptr, len) {
      const src = readUtf8(ptr, len);
      return writeResponse({ ok: true, code: `fn main() { /* ${src.length} */ }`, diagnostics: [] });
    },
    ferro_run(srcPtr, srcLen, inPtr, inLen) {
      const src = readUtf8(srcPtr, srcLen);
      const input = readUtf8(inPtr, inLen);
      return writeResponse({ ok: true, stdout: `${src.length}:${input.trim()}`, diagnostics: [] });
    },
  });

  assert.equal(runtime.validate("funcao inicio() {}").ok, true);
  assert.equal(runtime.run("funcao inicio() {}", "Ada\n").stdout, "18:Ada");
  assert.equal(runtime.exportRust("funcao inicio() {}").code, "fn main() { /* 18 */ }");
});

class FakeElement {
  children = [];
  dataset = {};
  className = "";
  style = {};
  _text = null;
  value = "";
  hidden = false;
  disabled = false;
  scrollTop = 0;
  scrollLeft = 0;
  attributes = new Map();
  listeners = new Map();
  constructor(tag) {
    this.tag = tag;
  }
  append(...nodes) {
    this.children.push(...nodes);
  }
  replaceChildren(...nodes) {
    this.children = [];
    for (const node of nodes) {
      if (node?.isFragment) {
        this.children.push(...node.children);
      } else {
        this.children.push(node);
      }
    }
  }
  setAttribute(key, value) {
    this.attributes.set(key, String(value));
    if (key === "class") this.className = String(value);
  }
  addEventListener(type, fn) {
    this.listeners.set(type, fn);
  }
  get textContent() {
    if (this._text === null) {
      return this.children.map((child) => child.textContent).join("");
    }
    return this._text;
  }
  set textContent(text) {
    this._text = String(text);
  }
}

function collectTokenClasses(root) {
  const classes = [];
  const visit = (node) => {
    const className = typeof node.className === "string" ? node.className : (node.getAttribute?.("class") ?? "");
    if (className.startsWith("pg-tok-")) classes.push(className);
    for (const child of node.children ?? []) {
      if (child && typeof child === "object") visit(child);
    }
  };
  visit(root);
  return classes;
}

function collectTokenTexts(root, className) {
  const texts = [];
  const visit = (node) => {
    if (node.className === className || node.getAttribute?.("class") === className) texts.push(node.textContent);
    for (const child of node.children ?? []) {
      if (child && typeof child === "object") visit(child);
    }
  };
  visit(root);
  return texts;
}

test("web playground highlights interpolated strings and escreval builtins", async () => {
  const elementsById = new Map();
  const fakeDocument = {
    documentElement: new FakeElement("html"),
    createElement: (tag) => new FakeElement(tag),
    createDocumentFragment: () => {
      const fragment = new FakeElement("#document-fragment");
      fragment.isFragment = true;
      return fragment;
    },
    createTextNode: (text) => {
      const node = new FakeElement("#text");
      node.textContent = text;
      return node;
    },
    getElementById: (id) => {
      if (!elementsById.has(id)) elementsById.set(id, new FakeElement("div"));
      return elementsById.get(id);
    },
  };
  const previousDocument = globalThis.document;
  globalThis.document = fakeDocument;
  try {
    await import("../../web-playground/app.mjs?highlight-contract");

    const editorEl = fakeDocument.getElementById("pg-editor");
    const highlightEl = fakeDocument.getElementById("pg-highlight");

    const render = (source) => {
      editorEl.value = source;
      const listener = editorEl.listeners.get("input");
      if (typeof listener === "function") listener();
    };

    render('escreval("Olá, {nome}!");');
    const classes = collectTokenClasses(highlightEl);
    assert.ok(classes.includes("pg-tok-interpolation"), `esperava pg-tok-interpolation no realce: ${classes}`);
    assert.ok(classes.includes("pg-tok-builtin"), `esperava pg-tok-builtin no realce: ${classes}`);

    for (const doc of ['escreval("\\{nome}");', 'escreval("{}");', 'escreval("abri {");']) {
      render(doc);
      const docClasses = collectTokenClasses(highlightEl);
      assert.ok(!docClasses.includes("pg-tok-interpolation"), `${doc} não deve produzir pg-tok-interpolation`);
    }

    render('escreval("Olá, {nome}!");');
    assert.equal(highlightEl.textContent, editorEl.value);

    for (const [doc, expected] of [
      ['escreval("{a{b}");', "{a{b}"],
      ['escreval("{\n nome \n}");', "{\n nome \n}"],
    ]) {
      render(doc);
      assert.deepEqual(collectTokenTexts(highlightEl, "pg-tok-interpolation"), [expected], doc);
      assert.equal(highlightEl.textContent, editorEl.value);
    }

    const appSource = readFileSync(new URL("../../web-playground/app.mjs", import.meta.url), "utf8");
    assert.ok(!appSource.includes(".innerHTML"));
  } finally {
    globalThis.document = previousDocument;
  }
});

test("web playground autocomplete suggests Ferro words and supports keyboard selection", async () => {
  class CompletionFakeElement {
    children = [];
    dataset = {};
    attributes = new Map();
    listeners = new Map();
    _text = null;
    value = "";
    hidden = false;
    disabled = false;
    className = "";
    placeholder = "";
    scrollTop = 0;
    scrollLeft = 0;
    selectionStart = 0;
    selectionEnd = 0;
    isFragment = false;
    constructor(tag) {
      this.tag = tag;
    }
    append(...nodes) {
      this.children.push(...nodes);
    }
    replaceChildren(...nodes) {
      this.children = [];
      for (const node of nodes) {
        if (node?.isFragment) this.children.push(...node.children);
        else this.children.push(node);
      }
    }
    setAttribute(key, value) {
      this.attributes.set(key, String(value));
    }
    removeAttribute(key) {
      this.attributes.delete(key);
    }
    addEventListener(type, fn) {
      if (!this.listeners.has(type)) this.listeners.set(type, []);
      this.listeners.get(type).push(fn);
    }
    fire(type, event = {}) {
      for (const fn of this.listeners.get(type) ?? []) fn(event);
    }
    focus() {}
    get textContent() {
      if (this._text !== null) return this._text;
      return this.children.map((child) => child.textContent).join("");
    }
    set textContent(text) {
      this._text = String(text);
    }
  }

  const elements = new Map();
  const getElement = (id) => {
    if (!elements.has(id)) elements.set(id, new CompletionFakeElement("div"));
    return elements.get(id);
  };
  const previous = {
    document: Object.getOwnPropertyDescriptor(globalThis, "document"),
    CSS: Object.getOwnPropertyDescriptor(globalThis, "CSS"),
    localStorage: Object.getOwnPropertyDescriptor(globalThis, "localStorage"),
    fetch: Object.getOwnPropertyDescriptor(globalThis, "fetch"),
  };
  globalThis.document = {
    documentElement: new CompletionFakeElement("html"),
    activeElement: null,
    getElementById: getElement,
    createElement: (tag) => new CompletionFakeElement(tag),
    createTextNode: (text) => {
      const node = new CompletionFakeElement("#text");
      node.textContent = text;
      return node;
    },
    createDocumentFragment: () => {
      const fragment = new CompletionFakeElement("#fragment");
      fragment.isFragment = true;
      return fragment;
    },
  };
  globalThis.CSS = { escape: (value) => value };
  globalThis.localStorage = { getItem: () => null, setItem() {} };
  globalThis.fetch = async () => ({ ok: false, status: 404 });

  try {
    await import("../../web-playground/app.mjs?autocomplete");

    const editor = getElement("pg-editor");
    const list = getElement("pg-completions");

    editor.value = "escr";
    editor.selectionStart = editor.selectionEnd = 4;
    editor.fire("input");
    assert.equal(list.hidden, false);
    assert.ok(list.children.some((child) => child.textContent === "escreval"));
    assert.equal(editor.attributes.get("aria-expanded"), "true");
    assert.equal(editor.attributes.get("aria-activedescendant"), "pg-completion-0");
    assert.equal(list.children[0].id, "pg-completion-0");

    editor.fire("keydown", { key: "ArrowDown", ctrlKey: false, metaKey: false, preventDefault() {} });
    if (list.children.length > 1) {
      assert.equal(editor.attributes.get("aria-activedescendant"), "pg-completion-1");
    }
    editor.fire("keydown", { key: "Enter", ctrlKey: false, metaKey: false, preventDefault() {} });
    assert.equal(editor.value, "escreval");
    assert.equal(list.hidden, true);
    assert.equal(editor.attributes.get("aria-expanded"), "false");
    assert.equal(editor.attributes.has("aria-activedescendant"), false);

    editor.value = "escr";
    editor.selectionStart = editor.selectionEnd = 4;
    editor.fire("input");
    const item = list.children.find((child) => child.textContent === "escreval");
    assert.ok(item, "escreval deve estar na lista");
    let defaultPrevented = false;
    item.fire("mousedown", {
      preventDefault() {
        defaultPrevented = true;
      },
    });
    if (!defaultPrevented) editor.fire("blur");
    item.fire("click");
    assert.equal(editor.value, "escreval");

    editor.value = "// escr";
    editor.selectionStart = editor.selectionEnd = 7;
    editor.fire("input");
    assert.equal(list.hidden, true);
  } finally {
    for (const [key, descriptor] of Object.entries(previous)) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor);
      else delete globalThis[key];
    }
  }
});

test("web playground syntax panel filters entries and inserts the selected snippet", async () => {
  class SyntaxFakeElement {
    children = [];
    dataset = {};
    attributes = new Map();
    listeners = new Map();
    _text = null;
    value = "";
    hidden = false;
    disabled = false;
    className = "";
    placeholder = "";
    scrollTop = 0;
    scrollLeft = 0;
    selectionStart = 0;
    selectionEnd = 0;
    isFragment = false;
    constructor(tag) {
      this.tag = tag;
    }
    append(...nodes) {
      this.children.push(...nodes);
    }
    replaceChildren(...nodes) {
      this.children = [];
      for (const node of nodes) {
        if (node?.isFragment) this.children.push(...node.children);
        else this.children.push(node);
      }
    }
    setAttribute(key, value) {
      this.attributes.set(key, String(value));
    }
    removeAttribute(key) {
      this.attributes.delete(key);
    }
    addEventListener(type, fn) {
      if (!this.listeners.has(type)) this.listeners.set(type, []);
      this.listeners.get(type).push(fn);
    }
    fire(type, event = {}) {
      for (const fn of this.listeners.get(type) ?? []) fn(event);
    }
    focus() {}
    get textContent() {
      if (this._text !== null) return this._text;
      return this.children.map((child) => child.textContent).join("");
    }
    set textContent(text) {
      this._text = String(text);
    }
  }

  const elements = new Map();
  const getElement = (id) => {
    if (!elements.has(id)) elements.set(id, new SyntaxFakeElement("div"));
    return elements.get(id);
  };
  const findInsertButton = (node) => {
    if (node.className === "pg-syntax-card" && node.textContent.includes("escreval")) {
      return (
        (node.children ?? [])
          .flatMap((child) => [child, ...(child.children ?? [])])
          .find((child) => child.className === "pg-syntax-insert") ?? null
      );
    }
    for (const child of node.children ?? []) {
      const found = findInsertButton(child);
      if (found) return found;
    }
    return null;
  };
  const previous = {
    document: Object.getOwnPropertyDescriptor(globalThis, "document"),
    CSS: Object.getOwnPropertyDescriptor(globalThis, "CSS"),
    localStorage: Object.getOwnPropertyDescriptor(globalThis, "localStorage"),
    fetch: Object.getOwnPropertyDescriptor(globalThis, "fetch"),
  };
  globalThis.document = {
    documentElement: new SyntaxFakeElement("html"),
    activeElement: null,
    getElementById: getElement,
    createElement: (tag) => new SyntaxFakeElement(tag),
    createTextNode: (text) => {
      const node = new SyntaxFakeElement("#text");
      node.textContent = text;
      return node;
    },
    createDocumentFragment: () => {
      const fragment = new SyntaxFakeElement("#fragment");
      fragment.isFragment = true;
      return fragment;
    },
  };
  globalThis.CSS = { escape: (value) => value };
  globalThis.localStorage = { getItem: () => null, setItem() {} };
  globalThis.fetch = async () => ({ ok: false, status: 404 });

  try {
    await import("../../web-playground/app.mjs?syntax-panel");

    const list = getElement("pg-syntax-list");
    const empty = getElement("pg-syntax-empty");
    const search = getElement("pg-syntax-search");
    const editor = getElement("pg-editor");
    assert.ok(list.children.length > 0);
    assert.equal(list.children[0].tag, "details");
    assert.equal(list.children[0].className, "pg-syntax-group");
    assert.equal(list.children[0].open, false);
    assert.match(list.children[0].children[0].textContent, /\(\d+\)$/);

    search.value = "inexistente";
    search.fire("input");
    assert.equal(list.children.length, 0);
    assert.equal(empty.hidden, false);

    search.value = "escreval";
    search.fire("input");
    assert.equal(list.children[0].open, true);
    const card = list.children[0].children.find((child) => child.className === "pg-syntax-card");
    assert.equal(card.open, true);
    const insertBtn = findInsertButton(list);
    assert.ok(insertBtn, "botão Inserir para escreval deve estar na lista filtrada");
    insertBtn.fire("click");
    assert.ok(editor.value.includes("escreval"));

    search.value = "";
    search.fire("input");
    assert.equal(list.children[0].open, false);
  } finally {
    for (const [key, descriptor] of Object.entries(previous)) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor);
      else delete globalThis[key];
    }
  }
});

test("web playground terminal shows stdin history and literal stdout with the action combobox", async () => {
  class TerminalFakeElement {
    children = [];
    dataset = {};
    attributes = new Map();
    listeners = new Map();
    _text = null;
    value = "";
    hidden = false;
    disabled = false;
    className = "";
    placeholder = "";
    scrollTop = 0;
    scrollLeft = 0;
    selectionStart = 0;
    selectionEnd = 0;
    isFragment = false;
    constructor(tag) {
      this.tag = tag;
    }
    append(...nodes) {
      this.children.push(...nodes);
    }
    replaceChildren(...nodes) {
      this.children = [];
      for (const node of nodes) {
        if (node?.isFragment) this.children.push(...node.children);
        else this.children.push(node);
      }
    }
    setAttribute(key, value) {
      this.attributes.set(key, String(value));
    }
    removeAttribute(key) {
      this.attributes.delete(key);
    }
    addEventListener(type, fn) {
      if (!this.listeners.has(type)) this.listeners.set(type, []);
      this.listeners.get(type).push(fn);
    }
    fire(type, event = {}) {
      for (const fn of this.listeners.get(type) ?? []) fn(event);
    }
    focus() {}
    get textContent() {
      if (this._text !== null) return this._text;
      return this.children.map((child) => child.textContent).join("");
    }
    set textContent(text) {
      this._text = String(text);
    }
  }

  const elements = new Map();
  const getElement = (id) => {
    if (!elements.has(id)) elements.set(id, new TerminalFakeElement("div"));
    return elements.get(id);
  };
  const memory = new WebAssembly.Memory({ initial: 1 });
  const encoder = new TextEncoder();
  let nextPtr = 1024;
  let resultPtr = 2048;
  let resultLen = 0;
  const writeResult = (payload) => {
    const bytes = encoder.encode(JSON.stringify(payload));
    resultPtr = 2048;
    resultLen = bytes.length;
    new Uint8Array(memory.buffer, resultPtr, resultLen).set(bytes);
    return resultLen;
  };
  const exports = {
    memory,
    ferro_alloc(len) {
      const ptr = nextPtr;
      nextPtr += len;
      return ptr;
    },
    ferro_dealloc() {},
    ferro_result_ptr: () => resultPtr,
    ferro_result_len: () => resultLen,
    ferro_validate: () => writeResult({ ok: true, diagnostics: [] }),
    ferro_format: () => writeResult({ ok: true, changed: false, formatted: "" }),
    ferro_export_rust: () => writeResult({ ok: true, code: "", diagnostics: [] }),
    ferro_run: () =>
      writeResult({
        ok: true,
        stdout: "Olá\n<script>x</script>\n",
        diagnostics: [],
      }),
  };
  const previous = {
    document: Object.getOwnPropertyDescriptor(globalThis, "document"),
    CSS: Object.getOwnPropertyDescriptor(globalThis, "CSS"),
    localStorage: Object.getOwnPropertyDescriptor(globalThis, "localStorage"),
    navigator: Object.getOwnPropertyDescriptor(globalThis, "navigator"),
    fetch: Object.getOwnPropertyDescriptor(globalThis, "fetch"),
    instantiate: Object.getOwnPropertyDescriptor(WebAssembly, "instantiate"),
  };
  globalThis.document = {
    documentElement: new TerminalFakeElement("html"),
    activeElement: null,
    getElementById: getElement,
    createElement: (tag) => new TerminalFakeElement(tag),
    createTextNode: (text) => {
      const node = new TerminalFakeElement("#text");
      node.textContent = text;
      return node;
    },
    createDocumentFragment: () => {
      const fragment = new TerminalFakeElement("#fragment");
      fragment.isFragment = true;
      return fragment;
    },
  };
  globalThis.CSS = { escape: (value) => value };
  globalThis.localStorage = { getItem: () => null, setItem() {} };
  Object.defineProperty(globalThis, "navigator", {
    value: { clipboard: { writeText: async () => {} } },
    configurable: true,
  });
  globalThis.fetch = async () => ({
    ok: true,
    clone() {
      throw new Error("stream indisponível no teste");
    },
    async arrayBuffer() {
      return new ArrayBuffer(8);
    },
  });
  Object.defineProperty(WebAssembly, "instantiate", {
    value: async () => ({ instance: { exports } }),
    configurable: true,
    writable: true,
  });

  try {
    await import("../../web-playground/app.mjs?terminal-contract");
    await new Promise((resolve) => setTimeout(resolve, 0));

    const stdin = getElement("pg-stdin");
    const history = getElement("pg-terminal-history");
    stdin.value = "Ada\n\n";
    getElement("pg-run").fire("click");

    const lines = history.children.map((child) => ({
      kind: child.dataset.kind,
      text: child.textContent,
    }));
    assert.deepEqual(lines, [
      { kind: "input", text: "Ada" },
      { kind: "input", text: "" },
      { kind: "output", text: "Olá" },
      { kind: "output", text: "<script>x</script>" },
    ]);

    const validate = getElement("pg-menu-edit-panel").children.find((node) => node.dataset?.action === "validate");
    assert.ok(validate, "item Validar deve existir");
    validate.fire("click");
    assert.match(getElement("pg-status-text").textContent, /válido/);
  } finally {
    for (const [key, descriptor] of Object.entries(previous)) {
      const target = key === "instantiate" ? WebAssembly : globalThis;
      if (descriptor) Object.defineProperty(target, key, descriptor);
      else delete target[key];
    }
  }
});

class EditorFakeElement {
  children = [];
  dataset = {};
  attributes = new Map();
  listeners = new Map();
  _text = null;
  value = "";
  hidden = false;
  disabled = false;
  className = "";
  placeholder = "";
  style = {};
  scrollTop = 0;
  scrollLeft = 0;
  selectionStart = 0;
  selectionEnd = 0;
  isFragment = false;
  constructor(tag) {
    this.tag = tag;
  }
  append(...nodes) {
    this.children.push(...nodes);
  }
  replaceChildren(...nodes) {
    this.children = [];
    for (const node of nodes) {
      if (node?.isFragment) this.children.push(...node.children);
      else this.children.push(node);
    }
  }
  setAttribute(key, value) {
    this.attributes.set(key, String(value));
    if (key === "class") this.className = String(value);
  }
  getAttribute(key) {
    return this.attributes.get(key) ?? (this.className || null);
  }
  addEventListener(type, fn) {
    if (!this.listeners.has(type)) this.listeners.set(type, []);
    this.listeners.get(type).push(fn);
  }
  remove() {
    this.removed = true;
  }
  fire(type, event = {}) {
    for (const fn of this.listeners.get(type) ?? []) {
      fn({ preventDefault() {}, stopPropagation() {}, ...event });
    }
  }
  click() {
    this.fire("click");
  }
  focus() {}
  get textContent() {
    if (this._text !== null) return this._text;
    return this.children.map((child) => child.textContent).join("");
  }
  set textContent(text) {
    this._text = String(text);
  }
}

function createEditorHarness(query, { wasm = false, lessons = null } = {}) {
  const elements = new Map();
  const created = [];
  const storage = new Map();
  if (lessons !== null) storage.set("pg-lessons", JSON.stringify(lessons));

  const getElement = (id) => {
    if (!elements.has(id)) elements.set(id, new EditorFakeElement("div"));
    return elements.get(id);
  };
  const findAll = (root, predicate) => {
    const found = [];
    const visit = (node) => {
      if (!node || typeof node !== "object") return;
      if (
        predicate(node) ||
        (node.getAttribute?.("class") && predicate({ ...node, className: node.getAttribute("class") }))
      )
        found.push(node);
      for (const child of node.children ?? []) visit(child);
    };
    visit(root);
    return found;
  };
  const findByDataset = (root, key, value) => findAll(root, (node) => node.dataset?.[key] === value)[0] ?? null;

  const memory = new WebAssembly.Memory({ initial: 1 });
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  const runCalls = [];
  const control = { failRuns: false };
  let nextPtr = 1024;
  let resultPtr = 2048;
  let resultLen = 0;
  const writeResult = (payload) => {
    const bytes = encoder.encode(JSON.stringify(payload));
    resultPtr = 2048;
    resultLen = bytes.length;
    new Uint8Array(memory.buffer, resultPtr, resultLen).set(bytes);
    return resultLen;
  };
  const readUtf8 = (ptr, len) => decoder.decode(new Uint8Array(memory.buffer, ptr, len));
  const exports = {
    memory,
    ferro_alloc(len) {
      const ptr = nextPtr;
      nextPtr += len;
      return ptr;
    },
    ferro_dealloc() {},
    ferro_result_ptr: () => resultPtr,
    ferro_result_len: () => resultLen,
    ferro_validate: () => writeResult({ ok: true, diagnostics: [] }),
    ferro_format: () => writeResult({ ok: true, changed: false, formatted: "" }),
    ferro_export_rust: () => writeResult({ ok: true, code: "", diagnostics: [] }),
    ferro_run(srcPtr, srcLen, inPtr, inLen) {
      if (control.failRuns) throw new Error("WASM falhou");
      const source = readUtf8(srcPtr, srcLen);
      const stdin = readUtf8(inPtr, inLen);
      runCalls.push({ source, stdin });
      return writeResult({
        ok: true,
        stdout: source.includes("Ada") ? "Olá, Ada!\n" : "sem Ada\n",
        diagnostics: [],
      });
    },
  };

  const previous = {
    document: Object.getOwnPropertyDescriptor(globalThis, "document"),
    CSS: Object.getOwnPropertyDescriptor(globalThis, "CSS"),
    localStorage: Object.getOwnPropertyDescriptor(globalThis, "localStorage"),
    navigator: Object.getOwnPropertyDescriptor(globalThis, "navigator"),
    window: Object.getOwnPropertyDescriptor(globalThis, "window"),
    NodeFilter: Object.getOwnPropertyDescriptor(globalThis, "NodeFilter"),
    Highlight: Object.getOwnPropertyDescriptor(globalThis, "Highlight"),
    fetch: Object.getOwnPropertyDescriptor(globalThis, "fetch"),
    instantiate: Object.getOwnPropertyDescriptor(WebAssembly, "instantiate"),
    createObjectURL: Object.getOwnPropertyDescriptor(URL, "createObjectURL"),
    revokeObjectURL: Object.getOwnPropertyDescriptor(URL, "revokeObjectURL"),
  };

  const documentListeners = new Map();
  const documentFake = {
    documentElement: new EditorFakeElement("html"),
    body: new EditorFakeElement("body"),
    activeElement: null,
    getElementById: getElement,
    addEventListener(type, fn) {
      if (!documentListeners.has(type)) documentListeners.set(type, []);
      documentListeners.get(type).push(fn);
    },
    fire(type, event = {}) {
      for (const fn of documentListeners.get(type) ?? []) {
        fn({ preventDefault() {}, stopPropagation() {}, ...event });
      }
    },
    createElement: (tag) => {
      const node = new EditorFakeElement(tag);
      created.push(node);
      return node;
    },
    createTextNode: (text) => {
      const node = new EditorFakeElement("#text");
      node.textContent = text;
      return node;
    },
    createDocumentFragment: () => {
      const fragment = new EditorFakeElement("#fragment");
      fragment.isFragment = true;
      return fragment;
    },
    createTreeWalker(root) {
      const textNodes = [];
      const visit = (node) => {
        if (node.tag === "#text" || node._text !== null) {
          textNodes.push(node.tag === "#text" ? node : { tag: "#text", textContent: node._text });
        } else for (const child of node.children ?? []) if (typeof child === "object") visit(child);
      };
      visit(root);
      let index = 0;
      return { nextNode: () => textNodes[index++] ?? null };
    },
    createRange() {
      return {
        setStart(node, offset) {
          this.startContainer = node;
          this.startOffset = offset;
        },
        setEnd(node, offset) {
          if (offset < 0 || offset > node.textContent.length) throw new RangeError("Range offset outside text node");
          this.endContainer = node;
          this.endOffset = offset;
        },
      };
    },
  };
  globalThis.document = documentFake;
  const highlights = new Map();
  globalThis.CSS = { escape: (value) => value, highlights };
  globalThis.NodeFilter = { SHOW_TEXT: 4 };
  globalThis.Highlight = class Highlight {
    constructor(...ranges) {
      this.ranges = ranges;
    }
  };
  globalThis.localStorage = {
    getItem: (key) => storage.get(key) ?? null,
    setItem: (key, value) => storage.set(key, String(value)),
  };
  Object.defineProperty(globalThis, "navigator", {
    value: { clipboard: { writeText: async () => {} } },
    configurable: true,
  });
  globalThis.window = {};
  URL.createObjectURL = () => "blob:fer";
  URL.revokeObjectURL = () => {};
  globalThis.fetch = wasm
    ? async () => ({
        ok: true,
        clone() {
          throw new Error("stream indisponível no teste");
        },
        async arrayBuffer() {
          return new ArrayBuffer(8);
        },
      })
    : async () => ({ ok: false, status: 404 });
  Object.defineProperty(WebAssembly, "instantiate", {
    value: async () => ({ instance: { exports } }),
    configurable: true,
    writable: true,
  });

  return {
    get: getElement,
    fireDocument: (type, event) => documentFake.fire(type, event),
    created,
    storage,
    highlights,
    runCalls,
    control,
    findAll,
    findByDataset,
    async load() {
      await import(`../../web-playground/app.mjs?${query}`);
      await new Promise((resolve) => setTimeout(resolve, 0));
    },
    restore() {
      for (const [key, descriptor] of Object.entries(previous)) {
        const target =
          key === "instantiate" ? WebAssembly : ["createObjectURL", "revokeObjectURL"].includes(key) ? URL : globalThis;
        if (descriptor) Object.defineProperty(target, key, descriptor);
        else delete target[key];
      }
    },
  };
}

test("playground menus expose real menus and keep actions reachable", async () => {
  const h = createEditorHarness("menu-contract", { wasm: true });
  try {
    await h.load();
    const trigger = h.get("pg-menu-edit");
    const panel = h.get("pg-menu-edit-panel");

    trigger.fire("click");
    assert.equal(trigger.attributes.get("aria-expanded"), "true");
    assert.equal(panel.hidden, false);

    const validate = h.findByDataset(panel, "action", "validate");
    assert.ok(validate, "item Validar deve existir");
    validate.fire("click");
    assert.equal(panel.hidden, true);
    assert.equal(trigger.attributes.get("aria-expanded"), "false");
    assert.match(h.get("pg-status-text").textContent, /válido/);

    trigger.fire("click");
    trigger.fire("keydown", { key: "Escape", preventDefault() {} });
    assert.equal(panel.hidden, true);

    const app = readFileSync(new URL("../../web-playground/app.mjs", import.meta.url), "utf8");
    assert.doesNotMatch(app, /byId\("pg-action"\)/);
  } finally {
    h.restore();
  }
});

test("playground menus work with HTMLCollection-style children", async () => {
  const h = createEditorHarness("menu-htmlcollection", { wasm: true });
  try {
    await h.load();
    const trigger = h.get("pg-menu-edit");
    const panel = h.get("pg-menu-edit-panel");
    const items = [...panel.children];
    panel.children = Object.assign({ length: items.length, item: (index) => items[index] ?? null }, items);

    trigger.fire("click");
    assert.equal(panel.hidden, false);
    const validate = items.find((node) => node.dataset.action === "validate");
    validate.fire("keydown", { key: "ArrowDown", preventDefault() {} });
    validate.fire("click");
    assert.match(h.get("pg-status-text").textContent, /válido/);
  } finally {
    h.restore();
  }
});

test("playground menus answer ArrowDown, Tab and document Escape", async () => {
  const h = createEditorHarness("menu-keyboard", { wasm: true });
  try {
    await h.load();
    const trigger = h.get("pg-menu-edit");
    const panel = h.get("pg-menu-edit-panel");

    trigger.fire("keydown", { key: "ArrowDown", preventDefault() {} });
    assert.equal(panel.hidden, false);
    assert.equal(trigger.attributes.get("aria-expanded"), "true");

    h.fireDocument("keydown", { key: "Tab" });
    assert.equal(panel.hidden, true);
    assert.equal(trigger.attributes.get("aria-expanded"), "false");

    trigger.fire("click");
    h.fireDocument("keydown", { key: "Escape" });
    assert.equal(panel.hidden, true);
    assert.equal(trigger.attributes.get("aria-expanded"), "false");
  } finally {
    h.restore();
  }
});

test("playground keeps help reachable when WASM is unavailable", async () => {
  const h = createEditorHarness("menu-wasm-off");
  try {
    await h.load();
    assert.equal(h.get("pg-run").disabled, true);
    assert.equal(h.get("pg-menu-file").disabled, true);
    assert.equal(h.get("pg-menu-help").disabled, false);
  } finally {
    h.restore();
  }
});

function setEditorSource(editor, source) {
  editor.value = source;
  editor.selectionStart = editor.selectionEnd = source.length;
  editor.fire("input");
}

test("playground opens examples as tabs and preserves edited buffers", async () => {
  const h = createEditorHarness("tabs-contract", { wasm: true });
  try {
    await h.load();
    const editor = h.get("pg-editor");
    const tabs = h.get("pg-tabs");
    assert.equal(h.get("pg-active-file").textContent, "ola.fer");
    assert.equal(tabs.children.length, 1);

    h.findByDataset(h.get("pg-example-list"), "exampleId", "vetores").fire("click");
    assert.equal(h.get("pg-active-file").textContent, "vetores.fer");
    assert.equal(tabs.children.length, 2);

    setEditorSource(editor, "funcao inicio() { escreval(42); }");
    h.findByDataset(tabs, "tabId", "ola.fer").fire("click");
    assert.notEqual(editor.value, "funcao inicio() { escreval(42); }");
    assert.equal(h.get("pg-stdin").value, "");

    h.findByDataset(tabs, "tabId", "vetores.fer").fire("click");
    assert.equal(editor.value, "funcao inicio() { escreval(42); }");
  } finally {
    h.restore();
  }
});

test("playground activates an open file and closes tabs", async () => {
  const h = createEditorHarness("file-tabs-contract", { wasm: true });
  try {
    await h.load();
    h.findByDataset(h.get("pg-example-list"), "exampleId", "vetores").fire("click");
    h.findByDataset(h.get("pg-file-list"), "fileTabId", "ola.fer").fire("click");
    assert.equal(h.get("pg-active-file").textContent, "ola.fer");
    assert.equal(
      h.findByDataset(h.get("pg-file-list"), "fileTabId", "ola.fer").attributes.get("aria-selected"),
      "true",
    );

    h.findByDataset(h.get("pg-tabs"), "closeTabId", "vetores.fer").fire("click");
    const ids = h.findAll(h.get("pg-tabs"), (node) => node.dataset.tabId).map((node) => node.dataset.tabId);
    assert.deepEqual(ids, ["ola.fer"]);
  } finally {
    h.restore();
  }
});

test("playground lesson locks stdin and records progress after a check", async () => {
  const h = createEditorHarness("lesson-contract", { wasm: true });
  try {
    await h.load();
    h.findByDataset(h.get("pg-lesson-list"), "lessonId", "variaveis").fire("click");

    assert.equal(h.get("pg-stdin").disabled, true);
    assert.equal(h.get("pg-lesson-bar").hidden, false);
    assert.match(h.get("pg-lesson-title").textContent, /Variáveis/);

    setEditorSource(h.get("pg-editor"), LESSON_SOLUTIONS.variaveis);
    h.get("pg-lesson-check").fire("click");
    assert.deepEqual(JSON.parse(h.storage.get("pg-lessons")), ["variaveis"]);
    assert.equal(h.findAll(h.get("pg-lesson-list"), (node) => node.className === "pg-semantic-icon").length > 0, true);

    h.findByDataset(h.get("pg-tabs"), "tabId", "ola.fer").fire("click");
    assert.equal(h.get("pg-stdin").disabled, false);
    assert.equal(h.get("pg-lesson-bar").hidden, true);
  } finally {
    h.restore();
  }
});

test("playground terminal panel and reference drawer persist independently", async () => {
  const h = createEditorHarness("panels-contract", { wasm: true });
  try {
    await h.load();
    assert.equal(h.get("pg-panel-terminal").hidden, false);
    assert.equal(h.get("pg-reference-drawer").hidden, true);
    assert.equal(h.get("pg-reference-toggle").getAttribute("aria-expanded"), "false");

    h.get("pg-reference-toggle").fire("click");
    assert.equal(h.get("pg-reference-drawer").hidden, false);
    assert.equal(h.get("pg-reference-toggle").getAttribute("aria-expanded"), "true");
    assert.equal(h.storage.get("pg-reference-open"), "true");

    // Executar código ativa o terminal, mas não fecha o painel lateral de Referência.
    h.get("pg-run").fire("click");
    assert.equal(h.get("pg-panel-terminal").hidden, false);
    assert.equal(h.get("pg-reference-drawer").hidden, false);

    h.get("pg-reference-close").fire("click");
    assert.equal(h.get("pg-reference-drawer").hidden, true);
    assert.equal(h.get("pg-reference-toggle").getAttribute("aria-expanded"), "false");
    assert.equal(h.storage.get("pg-reference-open"), "false");
  } finally {
    h.restore();
  }
});

test("playground save button downloads the active buffer and clears the dirty mark", async () => {
  const h = createEditorHarness("save-contract");
  try {
    await h.load();
    setEditorSource(h.get("pg-editor"), "funcao inicio() { escreval(7); }");
    assert.equal(
      h.findByDataset(h.get("pg-tabs"), "tabId", "ola.fer").children.some((node) => node === "*"),
      true,
    );

    h.get("pg-save-file").fire("click");
    await new Promise((resolve) => setTimeout(resolve, 0));
    await new Promise((resolve) => setTimeout(resolve, 0));

    const anchors = h.created.filter((node) => node.tag === "a" && node.download);
    assert.equal(anchors.length, 1);
    assert.equal(anchors[0].download, "ola.fer");
    assert.match(h.get("pg-status-text").textContent, /baixado|salvo/i);
    assert.doesNotMatch(h.findByDataset(h.get("pg-tabs"), "tabId", "ola.fer").textContent, /\*/);
  } finally {
    h.restore();
  }
});

test("playground reports cursor line while editing", async () => {
  const h = createEditorHarness("cursor-contract");
  try {
    await h.load();
    const editor = h.get("pg-editor");
    setEditorSource(editor, "funcao inicio() {\n    escreval(1);\n}");
    editor.selectionStart = editor.selectionEnd = 25;
    editor.fire("keyup");
    assert.match(h.get("pg-cursor").textContent, /linha 2/);
  } finally {
    h.restore();
  }
});

test("playground passes the typed-input example as real stdin lines", async () => {
  const h = createEditorHarness("stdin-lines-contract", { wasm: true });
  try {
    await h.load();
    const example = PLAYGROUND_EXAMPLES.find((item) => item.id === "entrada");
    assert.deepEqual(example.input.split("\n"), ["Ada", "17", ""]);

    h.findByDataset(h.get("pg-example-list"), "exampleId", "entrada").fire("click");
    assert.equal(h.get("pg-stdin").value, "Ada\n17\n");
    assert.equal(h.runCalls.at(-1).stdin, "Ada\n17\n");
  } finally {
    h.restore();
  }
});

test("playground executes the accepted autocomplete suggestion and marks both lists dirty", async () => {
  const h = createEditorHarness("completion-commit-contract", { wasm: true });
  try {
    await h.load();
    const editor = h.get("pg-editor");
    setEditorSource(editor, "escr");
    editor.selectionStart = editor.selectionEnd = 4;
    editor.fire("input");
    assert.equal(h.get("pg-completions").hidden, false);

    editor.fire("keydown", { key: "ArrowDown", ctrlKey: false, metaKey: false });
    editor.fire("keydown", { key: "Enter", ctrlKey: false, metaKey: false });
    assert.equal(editor.value, "escreval");

    h.get("pg-run").fire("click");
    assert.equal(h.runCalls.at(-1).source, "escreval");
    assert.equal(
      h.findByDataset(h.get("pg-tabs"), "tabId", "ola.fer").children.some((node) => node === "*"),
      true,
    );
    assert.equal(
      h.findByDataset(h.get("pg-file-list"), "fileTabId", "ola.fer").children.some((node) => node === "*"),
      true,
    );
  } finally {
    h.restore();
  }
});

test("playground reports a failed lesson check instead of throwing", async () => {
  const h = createEditorHarness("lesson-error-contract", { wasm: true });
  try {
    await h.load();
    h.findByDataset(h.get("pg-lesson-list"), "lessonId", "variaveis").fire("click");
    h.control.failRuns = true;
    h.get("pg-lesson-check").fire("click");
    assert.match(h.get("pg-status-text").textContent, /verificar/i);
  } finally {
    h.restore();
  }
});

test("web playground ships screen examples as .design + .fer pairs and a side preview pane", async () => {
  const { PLAYGROUND_SCREEN_EXAMPLES } = await import("../../web-playground/playground-core.mjs");
  assert.deepEqual(
    PLAYGROUND_SCREEN_EXAMPLES.map((example) => example.id),
    ["tela-contador"],
  );
  for (const example of PLAYGROUND_SCREEN_EXAMPLES) {
    assert.equal(example.group, "Telas (prévia da IDE)");
    const names = example.files.map((file) => file.file);
    assert.ok(names.includes(`${example.start}.design`), `${example.id}: falta ${example.start}.design`);
    for (const name of names) assert.match(name, /\.(design|fer)$/);
  }
  const html = readFileSync(new URL("../../web-playground/index.html", import.meta.url), "utf8");
  // Design | Código | Prévia: a prévia é a última coluna, à direita do código.
  const panes = [...html.matchAll(/<section id="(pg-(?:design|code|preview)-pane)"/g)].map((match) => match[1]);
  assert.deepEqual(panes, ["pg-design-pane", "pg-code-pane", "pg-preview-pane"]);
  assert.match(html, /id="pg-preview-pane"[\s\S]*id="pg-screen-stage"/);
  assert.match(html, /id="pg-design-editor"/);
  assert.match(html, /id="pg-preview-restart"/);
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");
  assert.match(css, /\.pg-screen-stage\s*\{[^}]*min-height:\s*240px/);
  assert.match(
    css,
    /\.pg-editor-panes\[data-layout="tela"\]\s*\{[^}]*grid-template-columns:\s*minmax\(0, 1fr\) minmax\(0, 1fr\) minmax\(300px, 1fr\)/,
  );
  const build = readFileSync(new URL("../../../scripts/build-web-playground.sh", import.meta.url), "utf8");
  assert.match(build, /strip-designer-modules\.mjs/);
});

test("web playground app.mjs não usa tokens obsoletos na colorização Ferro", () => {
  const app = readFileSync(new URL("../../web-playground/app.mjs", import.meta.url), "utf8");
  assert.doesNotMatch(app, /senao_se|faca_enquanto|\bnulo\b/);
});

test("playground opens a screen example as one .tela tab with design, code and preview side by side", async () => {
  const h = createEditorHarness("tela-contract", { wasm: true });
  try {
    await h.load();
    const tabs = h.get("pg-tabs");
    assert.equal(h.get("pg-editor-panes").dataset.layout, "codigo");
    assert.equal(h.get("pg-design-pane").hidden, true);
    assert.equal(h.get("pg-preview-pane").hidden, true);

    h.findByDataset(h.get("pg-example-list"), "exampleId", "tela-contador").fire("click");
    assert.equal(h.get("pg-active-file").textContent, "JanelaPrincipal.tela");
    assert.equal(tabs.children.length, 2, "design e código numa aba só");
    assert.equal(h.get("pg-editor-panes").dataset.layout, "tela");
    assert.equal(h.get("pg-design-pane").hidden, false);
    assert.equal(h.get("pg-code-pane-header").hidden, false);
    assert.equal(h.get("pg-preview-pane").hidden, false);
    assert.match(h.get("pg-design-editor").value, /<Janela/);
    assert.match(h.get("pg-editor").value, /funcao btnInc_clicar/);

    // Voltar a um .fer comum esconde o design e a prévia, e o buffer da tela fica guardado.
    const design = h.get("pg-design-editor");
    design.value = design.value.replace('Titulo="Contador"', 'Titulo="Placar"');
    design.fire("input");
    h.findByDataset(tabs, "tabId", "ola.fer").fire("click");
    assert.equal(h.get("pg-editor-panes").dataset.layout, "codigo");
    assert.equal(h.get("pg-design-pane").hidden, true);
    h.findByDataset(tabs, "tabId", "JanelaPrincipal.tela").fire("click");
    assert.match(h.get("pg-design-editor").value, /Titulo="Placar"/);
  } finally {
    h.restore();
  }
});

test("a janela da prévia recebe as cores do desenho na coluna Prévia", () => {
  const html = readFileSync(new URL("../../web-playground/index.html", import.meta.url), "utf8");
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");
  // O palco da tela fica dentro da coluna Prévia: é dali que vêm as variáveis.
  assert.match(html, /<section id="pg-preview-pane"[\s\S]*id="pg-screen-stage"[\s\S]*<\/section>/);
  const block = /^\.pg-preview-pane\s*\{([^}]*)\}/m.exec(css)?.[1] ?? "";
  const used = new Set([...css.matchAll(/var\((--design-[\w-]+)/g)].map((match) => match[1]));
  assert.ok(used.size > 0);
  for (const name of used) {
    assert.match(block, new RegExp(`${name}:`), `${name} usada pela janela, mas não definida em .pg-preview-pane`);
  }
});
