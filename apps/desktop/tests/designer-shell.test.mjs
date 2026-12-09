import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  codeBehindCandidates,
  codeBehindPath,
  designPathForCode,
  isDesignTab,
  mountDesignerShell,
  textChange,
} from "../src/designer/designer-shell.ts";

function fakeElement() {
  const listeners = {};
  const attributes = {};
  return {
    hidden: false,
    disabled: false,
    value: "",
    title: "",
    textContent: "",
    dataset: {},
    firstElementChild: null,
    children: [],
    classList: { add() {}, remove() {} },
    setAttribute(name, value) {
      attributes[name] = value;
    },
    getAttribute(name) {
      return attributes[name];
    },
    addEventListener(type, listener) {
      listeners[type] = listener;
    },
    replaceChildren(...children) {
      this.children = children;
      this.firstElementChild = children[0] ?? null;
    },
    append(...children) {
      this.children.push(...children);
    },
    querySelector() {
      return null;
    },
    click() {
      listeners.click?.({ target: null });
    },
    dispatch(type, event) {
      return listeners[type]?.(event);
    },
  };
}

function setup({
  files = [],
  tab,
  tree = null,
  editDesign = async (source) => source,
  history = [],
  schema = { window: {}, elements: [] },
  codeTexts = {},
  codeBeside,
  live,
  sceneGame,
  accessibilityAudit,
  preview,
  canvas,
}) {
  const opened = [];
  const statuses = [];
  const edits = [];
  let source = "<Janela />";
  let cursorAt = -1;
  let selectedRange = null;
  let interactionHost;
  let active = tab;
  const buttons = { design: fakeElement(), split: fakeElement(), text: fakeElement() };
  if (codeBeside) buttons.tela = fakeElement();
  const viewport = fakeElement();
  const area = fakeElement();
  const toolbar = fakeElement();
  const surface = fakeElement();
  const mode = live
    ? { bar: fakeElement(), edit: fakeElement(), run: fakeElement(), restart: fakeElement(), live }
    : undefined;
  const shell = mountDesignerShell({
    area,
    toolbar,
    surface,
    viewport,
    status: fakeElement(),
    buttons,
    activeTab: () => active,
    source: () => source,
    cursorOffset: () => 0,
    selectInEditor: () => {},
    selectRangeInEditor: (from, to) => {
      selectedRange = { from, to };
    },
    designTree: async () => tree,
    accessibilityAudit,
    designSchema: async () => schema,
    hasFile: (_workspace, path) => files.includes(path),
    openFile: async (_workspace, path) => {
      opened.push(path);
      if (path.endsWith(".design")) active = { id: 9, workspaceId: "w", workspacePath: path, path: `/p/${path}` };
      else {
        active = { id: 10, workspaceId: "w", workspacePath: path, path: `/p/${path}` };
        source = codeTexts[path] ?? "";
      }
      return true;
    },
    createFile: async (_workspace, path) => {
      opened.push(`criado:${path}`);
      files.push(path);
      active = { id: 11, workspaceId: "w", workspacePath: path, path: `/p/${path}` };
      source = "";
      return true;
    },
    editActive: (insert, cursor) => {
      if (insert) source = source.slice(0, insert.from) + insert.insert + source.slice(insert.from);
      cursorAt = cursor;
    },
    editDesign: async (current, requested) => {
      edits.push(requested);
      return editDesign(current, requested);
    },
    replaceSource: (next) => {
      source = next;
    },
    canvas: canvas ?? { paint() {}, highlight() {} },
    mountInteractions: (host) => {
      interactionHost = host;
      return { refresh() {} };
    },
    undo: () => {
      history.push("undo");
      return true;
    },
    redo: () => {
      history.push("redo");
      return true;
    },
    codeBeside,
    mode,
    sceneGame,
    preview,
    setStatus: (message) => statuses.push(message),
    setTimeout: () => 1,
    clearTimeout: () => {},
  });
  return {
    shell,
    viewport,
    buttons,
    area,
    toolbar,
    surface,
    mode,
    sceneGame,
    opened,
    statuses,
    edits,
    source: () => source,
    cursor: () => cursorAt,
    selectedRange: () => selectedRange,
    interactionHost: () => interactionHost,
    setSource: (next) => {
      source = next;
    },
    setActive: (next) => {
      active = next;
    },
  };
}

const designTab = {
  id: 1,
  workspaceId: "w",
  workspacePath: "App/JanelaPrincipal.design",
  path: "/p/App/JanelaPrincipal.design",
};

test("designer refreshes accessibility findings and ignores an older source response", async () => {
  let resolveOldAudit;
  const oldFinding = {
    severity: "warning",
    rule: "accessibility.missing-name",
    message: "Entrada antiga sem nome",
    path: [0],
    property: "Descricao",
  };
  const currentFinding = { ...oldFinding, message: "Entrada atual sem nome" };
  const { shell, interactionHost, setSource } = setup({
    tab: designTab,
    tree: treeNode("Janela", [], {}, [treeNode("CaixaTexto", [0])]),
    accessibilityAudit: (source) =>
      source === "<Janela />"
        ? new Promise((resolve) => (resolveOldAudit = resolve))
        : Promise.resolve([currentFinding]),
  });

  await shell.selectElement([0], "<Janela />");
  setSource('<Janela Formato="1" />');
  await shell.selectElement([0], '<Janela Formato="1" />');
  await Promise.resolve();
  assert.deepEqual(interactionHost().accessibilityFindings(), [currentFinding]);

  resolveOldAudit([oldFinding]);
  await Promise.resolve();
  assert.deepEqual(interactionHost().accessibilityFindings(), [currentFinding]);
});

test("window preview changes canvas size without editing the document and stays with its tab", async () => {
  const painted = [];
  const preview = {
    select: fakeElement(),
    width: fakeElement(),
    height: fakeElement(),
    custom: fakeElement(),
    dimensions: fakeElement(),
    overflow: fakeElement(),
  };
  const root = treeNode("Janela", [], { Largura: "500", Altura: "400" }, [treeNode("Pilha", [0])]);
  const { shell, setActive, source } = setup({
    tab: designTab,
    tree: root,
    preview,
    canvas: {
      paint: (...args) => painted.push(args),
      highlight() {},
    },
  });

  assert.equal(await shell.selectElement([], source()), true);
  preview.select.value = "small";
  await preview.select.dispatch("change", {});
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(painted.at(-1)?.[4], { width: 320, height: 240 });
  assert.deepEqual(shell.canvasResources().previewSize, { width: 320, height: 240 });
  assert.equal(source(), "<Janela />");

  preview.select.value = "custom";
  await preview.select.dispatch("change", {});
  preview.width.value = "360";
  preview.height.value = "180";
  await preview.width.dispatch("change", {});
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(shell.canvasResources().previewSize, { width: 360, height: 180 });
  preview.width.value = "4097";
  await preview.width.dispatch("change", {});
  assert.deepEqual(shell.canvasResources().previewSize, { width: 360, height: 180 });
  assert.match(preview.dimensions.textContent, /inteiros de 1 a 4096/);

  setActive({ ...designTab, id: 2, workspacePath: "App/Outra.design" });
  shell.sync();
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(preview.select.value, "original");
  assert.equal(shell.canvasResources().previewSize, undefined);

  setActive(designTab);
  shell.sync();
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(preview.select.value, "custom");
  assert.deepEqual(shell.canvasResources().previewSize, { width: 360, height: 180 });
});

test("overflow warning selects the control in the designer tree", async () => {
  globalThis.document = {
    createElement: () => fakeElement(),
  };
  const preview = {
    select: fakeElement(),
    width: fakeElement(),
    height: fakeElement(),
    custom: fakeElement(),
    dimensions: fakeElement(),
    overflow: fakeElement(),
  };
  const root = treeNode("Janela", [], { Largura: "320", Altura: "240" }, [
    treeNode("Botao", [0], { Nome: "btnFora", X: "300", Y: "8", Largura: "80", Altura: "32" }),
  ]);
  const { shell, viewport, interactionHost, source } = setup({
    tab: designTab,
    tree: root,
    live: fakeLive(),
    preview,
    canvas: { paint() {}, highlight() {} },
  });
  const overflowElement = {
    dataset: { path: "0", name: "btnFora", tag: "Botao" },
    getBoundingClientRect: () => ({ left: 300, top: 8, right: 380, bottom: 40 }),
  };
  viewport.querySelector = (selector) =>
    selector === ".design-window"
      ? {
          getBoundingClientRect: () => ({ left: 0, top: 0, right: 320, bottom: 240 }),
          querySelectorAll: () => [overflowElement],
        }
      : null;

  assert.equal(await shell.selectElement([], source()), true);
  const selectButton = preview.overflow.children[2].children[0].children[0];
  assert.match(selectButton.textContent, /btnFora/);
  selectButton.click();
  assert.equal(interactionHost().selected(), "0");
  shell.setMode("run");
  assert.equal(preview.overflow.hidden, true);
  delete globalThis.document;
});

test("selectElement abre a vista Design e preserva o span exato do evento", async () => {
  const child = treeNode("Botao", [0]);
  const { shell, selectedRange } = setup({ tab: designTab, tree: treeNode("Janela", [], {}, [child]) });
  assert.equal(await shell.selectElement([0], "<Janela />", { from: 18, to: 29 }), true);
  assert.deepEqual(selectedRange(), { from: 18, to: 29 });
});

test("cena de jogo mostra ações de execução e encaminha o buffer atual", () => {
  const sceneTab = { id: 20, workspaceId: "w", workspacePath: "Jogo/Fase1.cena", path: "/p/Jogo/Fase1.cena" };
  const calls = [];
  const sceneGame = {
    bar: fakeElement(),
    runButton: fakeElement(),
    restartButton: fakeElement(),
    eligible: () => true,
    run: (...args) => calls.push(args),
  };
  const { shell } = setup({ tab: sceneTab, sceneGame });
  shell.sync();

  assert.equal(sceneGame.bar.hidden, false);
  sceneGame.runButton.click();
  sceneGame.restartButton.click();
  assert.deepEqual(calls, [
    [sceneTab, false],
    [sceneTab, true],
  ]);
});

test("cena fora de jogo não oferece ação de execução", () => {
  const sceneTab = { id: 21, workspaceId: "w", workspacePath: "Jogo/Fase1.cena", path: "/p/Jogo/Fase1.cena" };
  const sceneGame = {
    bar: fakeElement(),
    runButton: fakeElement(),
    restartButton: fakeElement(),
    eligible: () => false,
    run() {
      assert.fail("ação indisponível não deve executar");
    },
  };
  const { shell } = setup({ tab: sceneTab, sceneGame });
  shell.sync();

  assert.equal(sceneGame.bar.hidden, true);
  assert.equal(sceneGame.runButton.disabled, true);
  assert.equal(sceneGame.restartButton.disabled, true);
});

test("caminhos do code-behind e do desenho de uma tela", () => {
  assert.equal(codeBehindPath("App/JanelaPrincipal.design"), "App/JanelaPrincipal.fer");
  assert.equal(codeBehindPath("Inicio.DESIGN"), "Inicio.fer");
  assert.deepEqual(codeBehindCandidates("App/JanelaPrincipal.design"), ["App/JanelaPrincipal.fer"]);
  assert.equal(designPathForCode("App/JanelaPrincipal.fer"), "App/JanelaPrincipal.design");
  assert.equal(designPathForCode("main.rs"), null);
  assert.equal(isDesignTab(designTab), true);
  assert.equal(isDesignTab({ id: 2, path: "/p/meu-app.projeto" }), false);
  assert.equal(isDesignTab(undefined), false);
});

test(".design aberto direto começa na vista dividida", () => {
  const { shell, toolbar, surface, area, buttons } = setup({ tab: designTab });
  shell.sync();
  assert.equal(toolbar.hidden, false);
  assert.equal(surface.hidden, false);
  assert.equal(area.dataset.designView, "split");
  assert.equal(buttons.split.getAttribute("aria-pressed"), "true");
});

test("o nó de tela abre na vista dividida padrão e permite escolher Design ou Marcação", () => {
  const { shell, surface, area, buttons } = setup({ tab: designTab });
  shell.screenOpened();
  assert.equal(surface.hidden, false);
  assert.equal(area.dataset.designView, "split");
  assert.equal(buttons.split.getAttribute("aria-pressed"), "true");
  buttons.design.click();
  assert.equal(area.dataset.designView, "design");
  buttons.text.click();
  assert.equal(area.dataset.designView, undefined);
  assert.equal(surface.hidden, true);
});

test("abas que não são telas escondem a barra", () => {
  const { shell, toolbar, setActive } = setup({ tab: designTab });
  setActive({ id: 3, path: "/p/programa.fer" });
  shell.sync();
  assert.equal(toolbar.hidden, true);
});

test("F7 vai da vista dividida ao código e volta à vista anterior", async () => {
  const files = ["App/JanelaPrincipal.design", "App/JanelaPrincipal.fer"];
  const { shell, opened, setActive, area } = setup({ files, tab: designTab });
  shell.sync();
  assert.equal(await shell.toggleCode(), true);
  assert.deepEqual(opened, ["App/JanelaPrincipal.fer"]);

  setActive({ id: 4, workspaceId: "w", workspacePath: "App/JanelaPrincipal.fer", path: "/p/App/JanelaPrincipal.fer" });
  assert.equal(await shell.toggleCode(), true);
  assert.deepEqual(opened, ["App/JanelaPrincipal.fer", "App/JanelaPrincipal.design"]);
  assert.equal(area.dataset.designView, "split");
});

test("F7 numa tela sem código avisa e não abre nada; fora de telas não faz nada", async () => {
  const { shell, opened, statuses, setActive } = setup({ tab: designTab });
  assert.equal(await shell.toggleCode(), true);
  assert.deepEqual(opened, []);
  assert.match(statuses.at(-1), /primeiro evento/);
  setActive({ id: 5, workspaceId: "w", workspacePath: "solto.fer", path: "/p/solto.fer" });
  assert.equal(await shell.toggleCode(), false);
});

test("textChange troca só o trecho alterado", () => {
  assert.equal(textChange("abc", "abc"), null);
  assert.deepEqual(textChange('<A X="1" />', '<A X="16" />'), { from: 7, to: 7, insert: "6" });
  assert.deepEqual(textChange("abcdef", "abXYef"), { from: 2, to: 4, insert: "XY" });
  assert.deepEqual(textChange("aaa", "aaaa"), { from: 3, to: 3, insert: "a" });
});

function treeNode(tag, path, attributes = {}, children = []) {
  return {
    tag,
    path,
    attributes: Object.entries(attributes).map(([name, value]) => ({ name, value })),
    text: null,
    from: 0,
    to: 0,
    children,
  };
}

test("item da caixa de ferramentas insere em cascata na janela e troca o texto do editor", async () => {
  const tree = treeNode("Janela", [], { Largura: "300", Altura: "200" }, [
    treeNode("Botao", [0], { X: "16", Y: "16" }),
  ]);
  const { shell, edits, source } = setup({ tab: designTab, tree, editDesign: async () => "<Janela>novo</Janela>" });
  shell.screenOpened();
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.equal(await shell.insertTool("Rotulo"), true);
  assert.deepEqual(edits.at(-1), [
    {
      kind: "insert",
      parent: [],
      index: 1,
      tag: "Rotulo",
      attributes: [
        ["X", "32"],
        ["Y", "32"],
      ],
    },
  ]);
  assert.equal(source(), "<Janela>novo</Janela>");
});

test("componente da caixa vai para o fim da janela, mesmo com uma pilha selecionada", async () => {
  const tree = treeNode("Janela", [], {}, [treeNode("Pilha", [0])]);
  const { shell, edits } = setup({ tab: designTab, tree });
  shell.screenOpened();
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.equal(await shell.insertTool("Temporizador"), true);
  assert.deepEqual(edits.at(-1), [{ kind: "insert", parent: [], index: 1, tag: "Temporizador" }]);
});

test("edição recusada pelo núcleo vira mensagem e não troca o texto", async () => {
  const tree = treeNode("Janela", [], {}, []);
  const { shell, statuses, source } = setup({
    tab: designTab,
    tree,
    editDesign: async () => {
      throw "Posição fora da janela";
    },
  });
  shell.screenOpened();
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.equal(await shell.insertTool("Botao"), false);
  assert.equal(statuses.at(-1), "Posição fora da janela");
  assert.equal(source(), "<Janela />");
});

test("desfazer e refazer no canvas usam o histórico do editor pelo teclado", () => {
  const history = [];
  const { viewport } = setup({ tab: designTab, history });
  const key = (key, extra = {}) => ({
    key,
    ctrlKey: true,
    metaKey: false,
    altKey: false,
    shiftKey: false,
    preventDefault() {},
    ...extra,
  });
  viewport.dispatch("keydown", key("z"));
  viewport.dispatch("keydown", key("y"));
  viewport.dispatch("keydown", key("Z", { shiftKey: true }));
  viewport.dispatch("keydown", key("z", { ctrlKey: false }));
  assert.deepEqual(history, ["undo", "redo", "redo"]);
});

const HANDLER_SCHEMA = {
  window: { name: "Janela", label: "Janela", defaultEvent: "AoAbrir", attributes: [] },
  elements: [
    {
      name: "Botao",
      label: "Botão",
      defaultEvent: "AoClicar",
      defaultWidth: 100,
      defaultHeight: 32,
      attributes: [{ name: "AoAlterar", type: "event" }],
    },
    { name: "Rotulo", label: "Rótulo", defaultEvent: null, defaultWidth: 100, defaultHeight: 24, attributes: [] },
  ],
};

async function handlerSetup(options) {
  const tree = treeNode("Janela", [], { Nome: "J", Dados: "Conta" }, [
    treeNode("Botao", [0], { Nome: "btnOk" }),
    treeNode("Rotulo", [1], { Nome: "lbl" }),
  ]);
  const env = setup({ tab: designTab, tree, schema: HANDLER_SCHEMA, ...options });
  env.shell.screenOpened();
  await new Promise((resolve) => setTimeout(resolve, 0));
  return env;
}

test("duplo clique numa tela sem código liga o evento, cria o .fer com o modelo e a função", async () => {
  const { shell, edits, opened, source, cursor } = await handlerSetup({ files: ["App/JanelaPrincipal.design"] });
  assert.equal(await shell.createHandler("0"), true);
  assert.deepEqual(edits[0], [{ kind: "setAttribute", path: [0], name: "AoClicar", value: "btnOk_clicar" }]);
  assert.deepEqual(opened, ["criado:App/JanelaPrincipal.fer"]);
  const code = source();
  assert.match(code, /^\/\/ Código da tela J\./);
  assert.match(code, /registro Conta \{/);
  assert.match(code, /funcao btnOk_clicar\(tela: J\) -> J \{/);
  assert.equal(code.slice(0, cursor()).endsWith("seja mutavel t: J = tela;\n    "), true);
});

test("handler explícito usa o evento solicitado em vez do padrão", async () => {
  const { shell, edits, source } = await handlerSetup({ files: ["App/JanelaPrincipal.design"] });
  assert.equal(await shell.createHandler("0", "AoAlterar"), true);
  assert.deepEqual(edits[0], [{ kind: "setAttribute", path: [0], name: "AoAlterar", value: "btnOk_alterar" }]);
  assert.match(source(), /funcao btnOk_alterar\(tela: J\) -> J \{/);
});

test("duplo clique com a função já escrita só leva o cursor até ela", async () => {
  const existing = "funcao btnOk_clicar(tela: J) -> J {\n    retorne tela;\n}\n";
  const files = ["App/JanelaPrincipal.design", "App/JanelaPrincipal.fer"];
  const { shell, edits, opened, source, cursor } = await handlerSetup({
    files,
    codeTexts: { "App/JanelaPrincipal.fer": existing },
  });
  assert.equal(await shell.createHandler("0"), true);
  assert.equal(edits.length, 1, "liga o evento que ainda não estava na marcação");
  assert.deepEqual(opened, ["App/JanelaPrincipal.fer"]);
  assert.equal(source(), existing);
  assert.equal(existing.slice(cursor()).startsWith("    retorne"), true);
});

test("controle sem evento padrão avisa e não muda nada", async () => {
  const { shell, edits, statuses } = await handlerSetup({ files: ["App/JanelaPrincipal.design"] });
  assert.equal(await shell.createHandler("1"), false);
  assert.equal(edits.length, 0);
  assert.match(statuses.at(-1), /Rótulo não tem evento padrão/);
});

test("a IDE monta as vistas da tela sem botão Código e mantém o atalho F7", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  assert.match(html, /class="design-view-selector" role="group" aria-label="Modo de exibição"/);
  for (const id of [
    "design-toolbar",
    "design-view-design",
    "design-view-split",
    "design-view-text",
    "design-surface",
    "design-toolbox",
    "design-viewport",
    "design-side",
  ]) {
    assert.match(html, new RegExp(`id="${id}"`));
  }
  assert.doesNotMatch(html, /id="design-view-code"/);
  const shortcuts = readFileSync(new URL("../src/commands/ide-shortcuts.ts", import.meta.url), "utf8");
  assert.match(shortcuts, /label: "F7",\s+command: "Alternar desenho e código da tela"/);
});

test("a prévia visual numa tela abre o designer: Design no .design, e o .design a partir do código", async () => {
  const files = ["App/JanelaPrincipal.design", "App/JanelaPrincipal.fer"];
  const { shell, area, opened, setActive } = setup({ files, tab: designTab });
  shell.sync();
  assert.equal(await shell.showScreen(), true);
  assert.equal(area.dataset.designView, "design");
  setActive({ id: 4, workspaceId: "w", workspacePath: "App/JanelaPrincipal.fer", path: "/p/App/JanelaPrincipal.fer" });
  assert.equal(await shell.showScreen(), true);
  assert.deepEqual(opened, ["App/JanelaPrincipal.design"]);
  setActive({ id: 5, workspaceId: "w", workspacePath: "solto.fer", path: "/p/solto.fer" });
  assert.equal(await shell.showScreen(), false);
});

/** Editor ao lado de mentira: guarda o arquivo que está à vista. */
function fakeBeside() {
  const calls = [];
  let showing = null;
  return {
    calls,
    showing: () => showing,
    isShowing: (_workspace, path) => showing === path,
    show: async (_workspace, path) => {
      calls.push(`mostrar:${path}`);
      showing = path;
      return true;
    },
    close: () => {
      calls.push("fechar");
      showing = null;
    },
  };
}

test("tela com código abre na vista Tela, com o code-behind no editor ao lado", async () => {
  const files = ["App/JanelaPrincipal.design", "App/JanelaPrincipal.fer"];
  const beside = fakeBeside();
  const { shell, area, buttons, surface } = setup({ files, tab: designTab, codeBeside: beside });
  shell.screenOpened();
  await Promise.resolve();
  assert.equal(area.dataset.designView, "tela");
  assert.equal(surface.hidden, false);
  assert.equal(buttons.tela.getAttribute("aria-pressed"), "true");
  assert.deepEqual(beside.calls, ["mostrar:App/JanelaPrincipal.fer"]);

  // Sincronizar de novo não reabre o que já está ao lado.
  shell.sync();
  await Promise.resolve();
  assert.deepEqual(beside.calls, ["mostrar:App/JanelaPrincipal.fer"]);

  // Sair da vista Tela tira o código do lado; voltar o põe de novo.
  buttons.split.click();
  assert.equal(area.dataset.designView, "split");
  assert.equal(beside.showing(), null);
  buttons.tela.click();
  await Promise.resolve();
  assert.equal(area.dataset.designView, "tela");
  assert.equal(beside.showing(), "App/JanelaPrincipal.fer");
});

test("tela sem código continua na vista dividida; na vista Tela, avisa e não abre nada", () => {
  const beside = fakeBeside();
  const { shell, area, buttons, statuses } = setup({ tab: designTab, codeBeside: beside });
  shell.screenOpened();
  assert.equal(area.dataset.designView, "split");
  buttons.tela.click();
  assert.equal(area.dataset.designView, "tela");
  assert.deepEqual(beside.calls, []);
  assert.ok(statuses.some((message) => /primeiro evento/.test(message)));
});

test("a vista Tela põe o desenho à direita da marcação e do código", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  assert.match(
    html,
    /id="design-view-text"[^>]*>Marcação<\/button>\s*<button id="design-view-tela"[^>]*>Tela<\/button>/,
  );
  const css = readFileSync(new URL("../src/styles/designer.css", import.meta.url), "utf8");
  assert.match(css, /\.design-mode\s*\{[^}]*flex-wrap:\s*wrap/);
  assert.match(css, /\.editor-area\[data-design-view="tela"\] > #editor\s*\{[^}]*grid-column:\s*1;/);
  assert.match(css, /\.editor-area\[data-design-view="tela"\] > #editor-secondary\s*\{[^}]*grid-column:\s*3;/);
  assert.match(css, /\.editor-area\[data-design-view="tela"\] > #design-surface\s*\{[^}]*grid-column:\s*4;/);
  assert.match(css, /@media \(max-width: 1280px\)\s*\{\s*\.editor-area\[data-design-view="tela"\]\.split/);
  const main = readFileSync(new URL("../src/main.ts", import.meta.url), "utf8");
  assert.match(main, /codeBeside:\s*\{[\s\S]*splitEditor\?\.openToSide\(code\.id\)/);
});

function fakeLive() {
  const calls = [];
  return {
    calls,
    start: () => calls.push("start"),
    schedule: () => calls.push("schedule"),
    stop: () => calls.push("stop"),
  };
}

test("o canvas da tela tem Editar | Executar; Executar roda a tela e Reiniciar volta ao início", () => {
  const live = fakeLive();
  const { shell, mode, surface } = setup({ tab: designTab, live });
  shell.sync();
  assert.equal(mode.bar.hidden, false);
  assert.equal(surface.dataset.mode, "edit");
  assert.equal(mode.edit.getAttribute("aria-pressed"), "true");
  assert.equal(mode.run.getAttribute("aria-pressed"), "false");
  assert.equal(mode.restart.hidden, true);
  assert.deepEqual(live.calls, []);

  mode.run.click();
  assert.equal(surface.dataset.mode, "run");
  assert.equal(mode.run.getAttribute("aria-pressed"), "true");
  assert.equal(mode.restart.hidden, false);
  assert.equal(shell.mode(), "run");
  assert.deepEqual(live.calls, ["start"]);

  // Sincronizar de novo não reinicia a execução.
  shell.sync();
  assert.deepEqual(live.calls, ["start"]);

  mode.restart.click();
  assert.deepEqual(live.calls, ["start", "start"]);
});

test("no Executar, editar a marcação ou o código-behind refaz a tela (com atraso)", () => {
  const live = fakeLive();
  const files = ["App/JanelaPrincipal.design", "App/JanelaPrincipal.fer"];
  const { shell, mode } = setup({ files, tab: designTab, live });
  shell.sync();
  // No Editar, nada roda.
  shell.editorChanged(true, false);
  shell.codeChanged({ id: 2, workspaceId: "w", workspacePath: "App/JanelaPrincipal.fer" });
  assert.deepEqual(live.calls, []);

  mode.run.click();
  shell.editorChanged(true, false);
  shell.editorChanged(false, true);
  shell.codeChanged({ id: 2, workspaceId: "w", workspacePath: "App/JanelaPrincipal.fer" });
  // Código de outra tela ou de outro workspace não refaz esta.
  shell.codeChanged({ id: 3, workspaceId: "w", workspacePath: "App/Outra.fer" });
  shell.codeChanged({ id: 4, workspaceId: "x", workspacePath: "App/JanelaPrincipal.fer" });
  assert.deepEqual(live.calls, ["start", "schedule", "schedule"]);
});

test("voltar para Editar, ir para Marcação ou trocar de aba para a tela em execução", () => {
  const live = fakeLive();
  const { shell, mode, buttons, surface, setActive } = setup({ tab: designTab, live });
  shell.sync();
  mode.run.click();
  mode.edit.click();
  assert.equal(surface.dataset.mode, "edit");
  assert.deepEqual(live.calls, ["start", "stop"]);

  mode.run.click();
  buttons.text.click();
  assert.deepEqual(live.calls, ["start", "stop", "start", "stop"]);
  // O modo fica guardado: de volta ao desenho, a tela roda de novo.
  buttons.design.click();
  assert.deepEqual(live.calls, ["start", "stop", "start", "stop", "start"]);

  setActive({ id: 2, path: "/p/main.fer" });
  shell.sync();
  assert.equal(live.calls.at(-1), "stop");
  setActive(designTab);
  shell.sync();
  assert.equal(live.calls.at(-1), "start");
  shell.forget(designTab.id);
  setActive({ ...designTab, id: 7 });
  shell.sync();
  assert.equal(live.calls.at(-1), "stop");
  assert.equal(surface.dataset.mode, "edit");
});

test("cenas não têm o seletor Editar | Executar", () => {
  const live = fakeLive();
  const sceneTab = { id: 5, workspaceId: "w", workspacePath: "Jogo/Fase.cena", path: "/p/Jogo/Fase.cena" };
  const { shell, mode, surface } = setup({ tab: sceneTab, live });
  shell.sync();
  assert.equal(mode.bar.hidden, true);
  assert.equal(surface.dataset.mode, "edit");
  mode.run.click();
  shell.setMode("run");
  shell.editorChanged(true, false);
  assert.equal(surface.dataset.mode, "edit");
  assert.equal(shell.mode(), "edit");
  assert.deepEqual(live.calls, []);
});

test("a IDE liga Editar | Executar no canvas com a tela ao vivo", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const surface = html.match(/<section id="design-surface"[\s\S]*?<\/section>\s*<section id="editor"/)?.[0] ?? "";
  assert.match(
    surface,
    /id="design-mode-edit"[^>]*>Editar<\/button>\s*<button id="design-mode-run"[^>]*>Executar<\/button>/,
  );
  assert.match(surface, /id="design-live-restart"[^>]*hidden>Reiniciar<\/button>/);
  assert.match(surface, /id="design-live-error"[^>]*role="alert"/);
  assert.match(surface, /id="design-live-stage"/);
  const css = readFileSync(new URL("../src/styles/designer.css", import.meta.url), "utf8");
  assert.match(css, /\.design-surface\[data-mode="run"\] > \.design-viewport/);
  assert.match(css, /\.design-live-stage\[data-stale="true"\]\s*\{[^}]*opacity/);
  const main = readFileSync(new URL("../src/main.ts", import.meta.url), "utf8");
  assert.match(main, /createLiveRun\(\{[\s\S]*start: api\.startLiveScreen/);
  assert.match(main, /mode:\s*\{[\s\S]*live: liveRun/);
  assert.match(main, /documentChanged: \(tab\) => \{[\s\S]*designer\?\.codeChanged\(tab\)/);
});
