import assert from "node:assert/strict";
import test from "node:test";
import {
  anchorsValue,
  elementTreeRows,
  eventRows,
  gridTracks,
  gridTracksValue,
  handlerSuggestion,
  moveGridTrack,
  moveTableColumn,
  parentLayout,
  planWrap,
  propertyEdit,
  propertyRows,
  tableColumnNames,
  tableColumnNamesValue,
  thicknessInputValue,
  thicknessSides,
  thicknessValue,
} from "../src/designer/properties-model.ts";
import { SCENE_DESIGN_SCHEMA } from "../src/designer/scene-schema.ts";

function node(tag, path, attributes = {}, children = []) {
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

const attr = (name, type, extra = {}) => ({
  name,
  description: `Descrição de ${name}`,
  type,
  min: null,
  max: null,
  choices: [],
  required: false,
  binding: "none",
  placement: "any",
  ...extra,
});

const VISUAL = [
  attr("Nome", "name"),
  attr("X", "integer", { placement: "free", min: -10000, max: 10000 }),
  attr("Y", "integer", { placement: "free" }),
  attr("Ancora", "anchors", {
    placement: "free",
    choices: ["Cima", "Baixo", "Esquerda", "Direita"],
  }),
  attr("Largura", "integer"),
  attr("Alinhamento", "choice", {
    placement: "layout",
    choices: ["Inicio", "Centro", "Fim", "Esticar"],
  }),
  attr("Linha", "integer", { placement: "grid" }),
  attr("Encaixar", "choice", { placement: "dock", choices: ["Cima", "Baixo"] }),
  attr("Habilitado", "bool", { binding: "oneWay" }),
];

const SCHEMA = {
  window: {
    name: "Janela",
    attributes: [
      attr("Nome", "name", { required: true }),
      attr("Formato", "integer"),
      attr("Titulo", "text", { required: true, binding: "oneWay" }),
      attr("AoAbrir", "event"),
    ],
  },
  elements: [
    {
      name: "Botao",
      category: "control",
      attributes: [
        ...VISUAL,
        attr("Texto", "text", { binding: "oneWay" }),
        attr("AoClicar", "event"),
      ],
    },
    { name: "Pilha", category: "container", attributes: [...VISUAL] },
    { name: "Grade", category: "container", attributes: [...VISUAL] },
    {
      name: "Temporizador",
      category: "component",
      attributes: [attr("Nome", "name"), attr("Intervalo", "integer"), attr("AoDisparar", "event")],
    },
  ],
};

const TREE = node("Janela", [], { Nome: "J", Titulo: "T" }, [
  node("Botao", [0], {
    Nome: "btnSomar",
    X: "16",
    Y: "8",
    Habilitado: "{dados.pode}",
    AoClicar: "btnSomar_clicar",
  }),
  node("Pilha", [1], { X: "16", Y: "48", Margem: "4" }, [
    node("Botao", [1, 0], { Nome: "btnB", Alinhamento: "Centro" }),
  ]),
  node("Combo", [2], { Nome: "cmb" }, [node("Item", [2, 0])]),
  node("Temporizador", [3], { Nome: "relogio" }),
]);

test("árvore de elementos com profundidade e sem Item", () => {
  assert.deepEqual(elementTreeRows(TREE), [
    { path: "", depth: 0, tag: "Janela", label: "J (Janela)" },
    { path: "0", depth: 1, tag: "Botao", label: "btnSomar (Botao)" },
    { path: "1", depth: 1, tag: "Pilha", label: "Pilha" },
    { path: "1.0", depth: 2, tag: "Botao", label: "btnB (Botao)" },
    { path: "2", depth: 1, tag: "Combo", label: "cmb (Combo)" },
    { path: "3", depth: 1, tag: "Temporizador", label: "relogio (Temporizador)" },
  ]);
});

test("propriedades mostram só o que vale no contêiner do controle", () => {
  assert.equal(parentLayout(TREE, [0]), "free");
  assert.equal(parentLayout(TREE, [1, 0]), "stack");
  const free = propertyRows(SCHEMA, TREE, [0]).map((row) => row.name);
  assert.deepEqual(free, ["Nome", "X", "Y", "Ancora", "Largura", "Habilitado", "Texto"]);
  const stacked = propertyRows(SCHEMA, TREE, [1, 0]).map((row) => row.name);
  assert.deepEqual(stacked, ["Nome", "Largura", "Alinhamento", "Habilitado", "Texto"]);
});

test("cada tipo ganha o editor certo; valor vinculado é editado como texto", () => {
  const rows = Object.fromEntries(propertyRows(SCHEMA, TREE, [0]).map((row) => [row.name, row]));
  assert.equal(rows.X.editor, "number");
  assert.equal(rows.X.value, "16");
  assert.equal(rows.X.min, -10000);
  assert.equal(rows.Ancora.editor, "anchors");
  assert.equal(rows.Habilitado.editor, "text", "{dados.pode} é vínculo");
  assert.equal(rows.Habilitado.bindable, true);
  const stacked = Object.fromEntries(
    propertyRows(SCHEMA, TREE, [1, 0]).map((row) => [row.name, row]),
  );
  assert.equal(stacked.Alinhamento.editor, "choice");
  assert.equal(stacked.Alinhamento.value, "Centro");
  assert.equal(stacked.Habilitado.editor, "bool");
});

test("espessuras convertem os formatos compactos em quatro lados e de volta", () => {
  assert.deepEqual(thicknessSides("8"), { left: 8, top: 8, right: 8, bottom: 8 });
  assert.deepEqual(thicknessSides("8,4"), { left: 8, top: 4, right: 8, bottom: 4 });
  assert.deepEqual(thicknessSides("1,2,3,4"), { left: 1, top: 2, right: 3, bottom: 4 });
  assert.equal(thicknessSides("-1"), null);
  assert.equal(thicknessSides("1,2,3"), null);
  assert.equal(thicknessValue({ left: 5, top: 5, right: 5, bottom: 5 }), "5");
  assert.equal(thicknessValue({ left: 5, top: 2, right: 5, bottom: 2 }), "5,2");
  assert.equal(thicknessValue({ left: 1, top: 2, right: 3, bottom: 4 }), "1,2,3,4");
  assert.equal(thicknessInputValue({ left: "", top: "", right: "", bottom: "" }), "");
  assert.equal(thicknessInputValue({ left: "8", top: "", right: "8", bottom: "4" }), null);
  assert.equal(thicknessInputValue({ left: "-1", top: "2", right: "3", bottom: "4" }), null);
  assert.equal(thicknessInputValue({ left: "1.5", top: "2", right: "3", bottom: "4" }), null);
  assert.equal(thicknessInputValue({ left: "8", top: "4", right: "8", bottom: "4" }), "8,4");
});

test("atributos Espessura usam editor por lado", () => {
  const schema = {
    window: { name: "Janela", attributes: [] },
    elements: [{ name: "Botao", attributes: [attr("Margem", "thickness")] }],
  };
  const tree = node("Janela", [], {}, [node("Botao", [0], { Margem: "8,4" })]);
  assert.equal(propertyRows(schema, tree, [0])[0].editor, "thickness");
});

test("colunas da Tabela são editadas como títulos distintos e ordenados", () => {
  assert.deepEqual(tableColumnNames(" Nome, Nota Final "), ["Nome", "Nota Final"]);
  assert.equal(tableColumnNamesValue([" Nome ", "Nota Final"]), "Nome,Nota Final");
  assert.equal(
    tableColumnNamesValue(["Nome", " nome "]),
    null,
    "duplicidade sem diferença de caixa é bloqueada",
  );
  assert.equal(tableColumnNamesValue(["Nome", "   "]), null, "título vazio é bloqueado");
  assert.equal(
    tableColumnNamesValue(["Nome, sobrenome"]),
    null,
    "vírgula não pode fazer parte do título serializado",
  );
  assert.equal(tableColumnNamesValue([]), null);
  assert.deepEqual(moveTableColumn(["Nome", "Nota", "Presença"], 2, 0), [
    "Presença",
    "Nome",
    "Nota",
  ]);
  assert.equal(moveTableColumn(["Nome"], 0, 1), null);
});

test("apenas Colunas da Tabela ganha o editor de lista", () => {
  const schema = {
    window: { name: "Janela", attributes: [] },
    elements: [
      { name: "Tabela", attributes: [attr("Colunas", "names")] },
      { name: "Grade", attributes: [attr("Colunas", "names")] },
    ],
  };
  const tree = node("Janela", [], {}, [
    node("Tabela", [0], { Colunas: "Nome,Nota" }),
    node("Grade", [1], { Colunas: "Auto,*" }),
  ]);
  assert.equal(propertyRows(schema, tree, [0])[0].editor, "names");
  assert.equal(propertyRows(schema, tree, [1])[0].editor, "text");
});

test("trilhas da Grade preservam formatos Auto, proporcional e pixels", () => {
  const tracks = gridTracks("Auto,*,2*,120");
  assert.deepEqual(tracks, [
    { kind: "auto", value: "" },
    { kind: "star", value: "1" },
    { kind: "star", value: "2" },
    { kind: "pixels", value: "120" },
  ]);
  assert.equal(gridTracksValue(tracks), "Auto,*,2*,120");
  assert.deepEqual(
    gridTracks(""),
    [{ kind: "star", value: "1" }],
    "atributo ausente usa o padrão proporcional da prévia",
  );
  assert.equal(gridTracksValue([{ kind: "pixels", value: "" }]), null);
  assert.equal(gridTracksValue([{ kind: "star", value: "101" }]), null);
  assert.equal(gridTracksValue([{ kind: "pixels", value: "10001" }]), null);
  assert.deepEqual(moveGridTrack(tracks, 3, 0), [tracks[3], ...tracks.slice(0, 3)]);
  assert.equal(moveGridTrack(tracks, 0, 4), null);
  assert.deepEqual(
    gridTracks("bad,,"),
    [
      { kind: "pixels", value: "bad" },
      { kind: "pixels", value: "" },
      { kind: "pixels", value: "" },
    ],
    "valores inválidos continuam recuperáveis no editor",
  );
});

test("Linhas e Colunas de Grade usam o editor de trilhas", () => {
  const schema = {
    window: { name: "Janela", attributes: [] },
    elements: [
      { name: "Grade", attributes: [attr("Linhas", "tracks"), attr("Colunas", "tracks")] },
    ],
  };
  const tree = node("Janela", [], {}, [
    node("Grade", [0], { Linhas: "Auto,*", Colunas: "120,2*" }),
  ]);
  assert.deepEqual(
    propertyRows(schema, tree, [0]).map((row) => row.editor),
    ["tracks", "tracks"],
  );
});

test("janela e componentes não filtram por contêiner; Formato fica de fora", () => {
  const window = propertyRows(SCHEMA, TREE, []);
  assert.deepEqual(
    window.map((row) => row.name),
    ["Nome", "Titulo"],
  );
  assert.equal(window[0].required, true);
  assert.deepEqual(
    propertyRows(SCHEMA, TREE, [3]).map((row) => row.name),
    ["Nome", "Intervalo"],
  );
  assert.deepEqual(propertyRows(SCHEMA, TREE, [9]), []);
});

test("objetos e propriedades de cena mostram campos editáveis no inspetor", () => {
  const scene = node("Cena", [], { Nome: "Fase1", Largura: "640", Altura: "480" }, [
    node(
      "Objeto",
      [0],
      {
        Nome: "jogador",
        Tipo: "Imagem",
        Recurso: "nave",
        X: "16",
        Y: "24",
        Largura: "32",
        Altura: "32",
      },
      [node("Propriedade", [0, 0], { Nome: "vida", Tipo: "inteiro", Valor: "3" })],
    ),
  ]);
  assert.deepEqual(
    propertyRows(SCENE_DESIGN_SCHEMA, scene, [0]).map(({ name }) => name),
    [
      "Nome",
      "Tipo",
      "Recurso",
      "Texto",
      "X",
      "Y",
      "Largura",
      "Altura",
      "Rotacao",
      "Opacidade",
      "Camada",
      "Visivel",
    ],
  );
  assert.deepEqual(
    propertyRows(SCENE_DESIGN_SCHEMA, scene, [0, 0]).map(({ name }) => name),
    ["Nome", "Tipo", "Valor"],
  );
});

test("eventos com nome sugerido no padrão do ADR 0018", () => {
  assert.equal(handlerSuggestion("btnSomar", "AoClicar"), "btnSomar_clicar");
  assert.equal(handlerSuggestion("relogio", "AoDisparar"), "relogio_disparar");
  assert.deepEqual(eventRows(SCHEMA, TREE, [0]), [
    {
      name: "AoClicar",
      description: "Descrição de AoClicar",
      value: "btnSomar_clicar",
      suggestion: "btnSomar_clicar",
    },
  ]);
  assert.equal(eventRows(SCHEMA, TREE, [1])[0], undefined);
  assert.equal(eventRows(SCHEMA, TREE, [])[0].suggestion, "J_abrir");
});

test("valor vazio tira o atributo; bordas na ordem do esquema", () => {
  assert.deepEqual(propertyEdit([0], "Texto", "  Somar "), {
    kind: "setAttribute",
    path: [0],
    name: "Texto",
    value: "Somar",
  });
  assert.deepEqual(propertyEdit([0], "Texto", "  "), {
    kind: "removeAttribute",
    path: [0],
    name: "Texto",
  });
  assert.equal(
    anchorsValue(["Cima", "Baixo", "Esquerda", "Direita"], new Set(["Esquerda", "Cima"])),
    "Cima,Esquerda",
  );
});

test("envolver em Pilha herda a posição e o tamanho; o controle vai para dentro", () => {
  const plan = planWrap(TREE, [0], "Pilha", { Botao: [100, 32] });
  assert.deepEqual(plan, {
    edits: [
      {
        kind: "insert",
        parent: [],
        index: 0,
        tag: "Pilha",
        attributes: [
          ["X", "16"],
          ["Y", "8"],
          ["Largura", "100"],
          ["Altura", "32"],
        ],
      },
      { kind: "move", path: [1], parent: [0], index: 0 },
    ],
    select: [0],
  });
});

test("envolver em Painel deixa o controle no canto; atributos de posição passam ao contêiner", () => {
  const plan = planWrap(TREE, [1, 0], "Painel", {});
  assert.deepEqual(plan.edits[0], {
    kind: "insert",
    parent: [1],
    index: 0,
    tag: "Painel",
    attributes: [["Alinhamento", "Centro"]],
  });
  assert.deepEqual(plan.edits.slice(1), [
    { kind: "move", path: [1, 1], parent: [1, 0], index: 0 },
    { kind: "removeAttribute", path: [1, 0, 0], name: "Alinhamento" },
    { kind: "setAttribute", path: [1, 0, 0], name: "X", value: "0" },
    { kind: "setAttribute", path: [1, 0, 0], name: "Y", value: "0" },
  ]);
  assert.equal(planWrap(TREE, [], "Pilha", {}), null, "a janela não é envolvida");
  assert.equal(planWrap(TREE, [3], "Pilha", {}), null, "componentes não aparecem na tela");
});

test("designer structure exposes selectable controls without claiming an unsupported tree pattern", async () => {
  const { readFile } = await import("node:fs/promises");
  const source = await readFile(new URL("../src/designer/side-panel.ts", import.meta.url), "utf8");
  assert.match(source, /list\.setAttribute\("aria-label", "Elementos da tela"\)/);
  assert.match(source, /item\.setAttribute\("aria-pressed", String\(row\.path === selected\)\)/);
  assert.doesNotMatch(source, /setAttribute\("role", "treeitem"\)/);
});

test("painel oferece quatro campos acessíveis e restaura o padrão de espessura", async () => {
  const { readFile } = await import("node:fs/promises");
  const source = await readFile(new URL("../src/designer/side-panel.ts", import.meta.url), "utf8");
  assert.match(source, /case "thickness"/);
  for (const side of ["Esquerda", "Cima", "Direita", "Baixo"]) {
    assert.ok(source.includes(`"${side}"`));
  }
  assert.match(source, /input\.setAttribute\("aria-label", labelText\)/);
  assert.match(source, /input\.min = "0"/);
  assert.match(source, /value === null/);
  assert.match(source, /commit\(path, row\.name, value\)/);
  assert.match(source, /thicknessInputValue\(/);
});

test("painel oferece editor acessível para trilhas da Grade e não salva entrada inválida", async () => {
  const { readFile } = await import("node:fs/promises");
  const source = await readFile(new URL("../src/designer/side-panel.ts", import.meta.url), "utf8");
  assert.match(source, /case "tracks"/);
  assert.match(source, /Adicionar trilha/);
  assert.match(source, /Automática/);
  assert.match(source, /Proporcional/);
  assert.match(source, /Pixels/);
  assert.match(source, /gridTracksValue\(next\)/);
  assert.match(source, /value === null/);
  assert.match(source, /Corrija os valores; eles não serão alterados até ficarem válidos/);
});

test("propriedade Arquivo do componente Imagem usa seletor de recursos", () => {
  const schema = {
    window: { name: "Janela", attributes: [] },
    elements: [{ name: "Imagem", attributes: [attr("Arquivo", "path")] }],
  };
  const tree = node("Janela", [], {}, [node("Imagem", [0], { Arquivo: "recursos/logo.png" })]);
  assert.equal(propertyRows(schema, tree, [0])[0].editor, "image");
});

test("painel de Imagem preserva valores ausentes e só grava escolha não cancelada", async () => {
  const { readFile } = await import("node:fs/promises");
  const source = await readFile(new URL("../src/designer/side-panel.ts", import.meta.url), "utf8");
  assert.match(source, /case "image"/);
  assert.match(source, /Ausente: \$\{pathValue\}/);
  assert.match(source, /chooseImageResource\(/);
  assert.match(source, /commit\(path, row\.name, selectedPath\)/);
});

test("painel lateral corrige labels de grupos, remove crases literais, suporta Shift+F10/ContextMenu e preserva foco", async () => {
  const { readFile } = await import("node:fs/promises");
  const source = await readFile(new URL("../src/designer/side-panel.ts", import.meta.url), "utf8");
  assert.match(source, /editor\.setAttribute\("aria-labelledby", labelId\)/);
  assert.doesNotMatch(source, /Declare `Dados`/);
  assert.doesNotMatch(source, /declara \\`registro/);
  assert.match(
    source,
    /event\.key === "ContextMenu" \|\| \(event\.shiftKey && event\.key === "F10"\)/,
  );
  assert.match(source, /\.design-tree-item\[data-path="/);
  assert.match(source, /\.design-side-tabs \[data-tab="/);
  assert.match(source, /\[data-focus-key="/);
});
