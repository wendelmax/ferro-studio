// Sistema proprietário de ícones vetoriais SVG (sem assets bitmap legados).

type SvgPrimitive =
  | { tag: "path"; attrs: Record<string, string> }
  | { tag: "circle"; attrs: Record<string, string> }
  | { tag: "rect"; attrs: Record<string, string> }
  | { tag: "line"; attrs: Record<string, string> }
  | { tag: "polyline"; attrs: Record<string, string> }
  | { tag: "polygon"; attrs: Record<string, string> };

const p = (d: string, extra: Record<string, string> = {}): SvgPrimitive => ({
  tag: "path",
  attrs: { d, ...extra },
});
const c = (
  cx: string,
  cy: string,
  r: string,
  extra: Record<string, string> = {},
): SvgPrimitive => ({
  tag: "circle",
  attrs: { cx, cy, r, ...extra },
});
const rect = (
  x: string,
  y: string,
  width: string,
  height: string,
  rx = "2",
  extra: Record<string, string> = {},
): SvgPrimitive => ({ tag: "rect", attrs: { x, y, width, height, rx, ...extra } });
const line = (x1: string, y1: string, x2: string, y2: string): SvgPrimitive => ({
  tag: "line",
  attrs: { x1, y1, x2, y2 },
});

const SVG_ICONS: Readonly<Record<string, readonly SvgPrimitive[]>> = {
  undo: [p("M3 7v6h6"), p("M3 13a9 9 0 1 0 2.64-6.36L3 10")],
  redo: [p("M21 7v6h-6"), p("M21 13a9 9 0 1 1-2.64-6.36L21 10")],
  // Explorador (visão de programa e de pastas), no estilo do Solution Explorer.
  "tree-programa": [
    rect("3", "3", "8", "8", "1.5"),
    rect("13", "3", "8", "8", "1.5"),
    rect("3", "13", "8", "8", "1.5"),
    rect("13", "13", "8", "8", "1.5"),
  ],
  "tree-app": [
    rect("3", "4", "18", "16", "2"),
    line("3", "8", "21", "8"),
    line("6", "6", "6.5", "6"),
    line("8.5", "6", "9", "6"),
  ],
  "tree-jogo": [
    p("M6 8h12a4 4 0 0 1 4 4v1a4 4 0 0 1-7 2.6L14 14h-4l-1 1.6A4 4 0 0 1 2 13v-1a4 4 0 0 1 4-4z"),
    line("7", "10.5", "7", "13.5"),
    line("5.5", "12", "8.5", "12"),
    c("16", "11", "0.8", { fill: "currentColor" }),
    c("18", "13", "0.8", { fill: "currentColor" }),
  ],
  "tree-console": [
    rect("3", "4", "18", "16", "2"),
    p("M7 9l3 3-3 3"),
    line("12", "15", "17", "15"),
  ],
  "tree-logica": [
    p("M8 4c-2 0-3 1-3 3v2c0 1.5-1 2.5-2 3 1 .5 2 1.5 2 3v2c0 2 1 3 3 3"),
    p("M16 4c2 0 3 1 3 3v2c0 1.5 1 2.5 2 3-1 .5-2 1.5-2 3v2c0 2-1 3-3 3"),
  ],
  "tree-recursos": [rect("3", "5", "18", "14", "2"), c("8.5", "10", "1.5"), p("M21 16l-5-5-8 8")],
  "tree-biblioteca-jogo": [
    p(
      "M10 3h4v3a2 2 0 1 0 4 0V5h3v6h-2a2 2 0 1 0 0 4h2v6h-6v-2a2 2 0 1 0-4 0v2H3v-6h2a2 2 0 1 0 0-4H3V5h7z",
    ),
  ],
  "tree-referencias": [
    p("M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"),
    p("M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"),
  ],
  "tree-referencia": [rect("4", "6", "12", "12", "2"), p("M12 3h9v9"), line("21", "3", "11", "13")],
  "tree-tela": [
    rect("3", "4", "18", "16", "2"),
    line("3", "8", "21", "8"),
    rect("6", "11", "5", "6", "1"),
    line("14", "12", "18", "12"),
    line("14", "15", "18", "15"),
  ],
  "tree-fer": [
    p("M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"),
    p("M14 2v6h6"),
    p("M10 18v-6h4"),
    line("10", "15", "13", "15"),
  ],
  "tree-rust": [
    p("M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"),
    p("M14 2v6h6"),
    p("M9 18v-6h3a1.5 1.5 0 0 1 0 3H9"),
    line("12", "15", "15", "18"),
  ],
  "tree-design": [
    p("M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"),
    p("M14 2v6h6"),
    rect("7.5", "12", "9", "6", "1"),
  ],
  "tree-manifesto": [
    p("M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"),
    p("M14 2v6h6"),
    c("12", "15", "2.2"),
    line("12", "11.5", "12", "12.3"),
    line("12", "17.7", "12", "18.5"),
    line("8.5", "15", "9.3", "15"),
    line("14.7", "15", "15.5", "15"),
  ],
  "tree-imagem": [rect("3", "4", "18", "16", "2"), c("8.5", "9.5", "1.5"), p("M21 16l-5-5-8 8")],
  "tree-som": [p("M9 18V6l10-2v12"), c("6.5", "18", "2.5"), c("16.5", "16", "2.5")],
  "tree-dados": [
    p("M8 4c-2 0-3 1-3 3v3l-2 2 2 2v3c0 2 1 3 3 3"),
    p("M16 4c2 0 3 1 3 3v3l2 2-2 2v3c0 2-1 3-3 3"),
    c("12", "12", "0.8", { fill: "currentColor" }),
  ],
  "tree-texto": [
    p("M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"),
    p("M14 2v6h6"),
    line("8", "13", "16", "13"),
    line("8", "17", "13", "17"),
  ],
  "tree-licao": [p("M2 7l10-4 10 4-10 4z"), p("M6 9v5c2 2 10 2 12 0V9")],
  "tree-arquivo": [p("M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"), p("M14 2v6h6")],
  "window-min": [line("5", "12", "19", "12")],
  "window-max": [rect("5", "5", "14", "14", "2")],
  "window-close": [line("6", "6", "18", "18"), line("18", "6", "6", "18")],
  refresh: [
    p("M20 7v5h-5"),
    p("M4 17v-5h5"),
    p("M5.6 9a7 7 0 0 1 12-2L20 12"),
    p("M4 12l2.4 5a7 7 0 0 0 12-2"),
  ],
  copy: [
    rect("8", "8", "12", "12", "2"),
    p("M16 8V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h3"),
  ],
  plus: [line("12", "5", "12", "19"), line("5", "12", "19", "12")],
  "chevron-down": [p("M6 9l6 6 6-6")],
  "chevron-left": [p("M15 18l-6-6 6-6")],
  "chevron-right": [p("M9 18l6-6-6-6")],
  check: [p("M5 12l4 4L19 6")],
  "folder-close": [
    p("M3 7a2 2 0 0 1 2-2h4.6a2 2 0 0 1 1.6.8L12.6 8H19a2 2 0 0 1 2 2v1"),
    p("M3 11h17.5a1.5 1.5 0 0 1 1.45 1.88l-1.5 5.62A2 2 0 0 1 18.52 20H5a2 2 0 0 1-2-2z"),
    p("M10 14l4 4m0-4-4 4"),
  ],
  "file-plus": [
    p("M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"),
    p("M14 2v6h6"),
    line("12", "12", "12", "18"),
    line("9", "15", "15", "15"),
  ],
  "file-code": [
    p("M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"),
    p("M14 2v6h6"),
    p("M10 13l-2 2 2 2"),
    p("M14 13l2 2-2 2"),
  ],
  "folder-open": [
    p("M3 7a2 2 0 0 1 2-2h4.6a2 2 0 0 1 1.6.8L12.6 8H19a2 2 0 0 1 2 2v1"),
    p("M3 11h17.5a1.5 1.5 0 0 1 1.45 1.88l-1.5 5.62A2 2 0 0 1 18.52 20H5a2 2 0 0 1-2-2z"),
  ],
  folder: [
    p(
      "M3 7a2 2 0 0 1 2-2h4.6a2 2 0 0 1 1.6.8L12.6 8H19a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
    ),
  ],
  layout: [rect("3", "4", "18", "16", "2"), line("3", "9", "21", "9"), line("9", "9", "9", "20")],
  "folder-plus": [
    p(
      "M3 7a2 2 0 0 1 2-2h4.6a2 2 0 0 1 1.6.8L12.6 8H19a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
    ),
    line("12", "11", "12", "17"),
    line("9", "14", "15", "14"),
  ],
  // Caixa de ferramentas do designer: um ícone por controle, no estilo do Windows Forms.
  "tool-rotulo": [p("M6 19l6-14 6 14"), line("8.5", "13.5", "15.5", "13.5")],
  "tool-botao": [rect("3", "7", "18", "10", "3"), line("8", "12", "16", "12")],
  "tool-caixa-texto": [rect("3", "7", "18", "10", "2"), line("7", "10", "7", "14")],
  "tool-caixa-selecao": [rect("4", "4", "16", "16", "3"), p("M8 12l3 3 5-6")],
  "tool-botao-opcao": [c("12", "12", "8"), c("12", "12", "3", { fill: "currentColor" })],
  "tool-combo": [
    rect("3", "7", "18", "10", "2"),
    line("15", "7", "15", "17"),
    p("M16.8 11.2l1.2 1.3 1.2-1.3"),
  ],
  "tool-lista": [
    rect("3", "4", "18", "16", "2"),
    line("7", "9", "17", "9"),
    line("7", "13", "17", "13"),
    line("7", "17", "13", "17"),
  ],
  "tool-imagem": [rect("3", "5", "18", "14", "2"), c("8.5", "10", "1.5"), p("M21 16l-5-5-8 8")],
  "tool-painel": [rect("3", "4", "18", "16", "2", { "stroke-dasharray": "3 2.5" })],
  "tool-pilha": [
    rect("5", "3", "14", "5", "1"),
    rect("5", "10", "14", "5", "1"),
    rect("5", "17", "14", "4", "1"),
  ],
  "tool-grade": [
    rect("3", "3", "18", "18", "2"),
    line("3", "9", "21", "9"),
    line("3", "15", "21", "15"),
    line("9", "3", "9", "21"),
    line("15", "3", "15", "21"),
  ],
  "tool-encaixe": [
    rect("3", "3", "18", "18", "2"),
    line("3", "8", "21", "8"),
    line("8", "8", "8", "21"),
  ],
  "tool-temporizador": [
    c("12", "13", "8"),
    line("12", "13", "12", "9"),
    line("10", "2", "14", "2"),
  ],
  "tool-dialogo-arquivo": [
    p("M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"),
    line("9", "14", "15", "14"),
  ],
  "tool-deslizante": [line("3", "12", "21", "12"), c("9", "12", "3")],
  "tool-caixa-numero": [
    rect("3", "7", "18", "10", "2"),
    line("7", "12", "11", "12"),
    p("M16 10.5l1.5-1.5 1.5 1.5"),
    p("M16 13.5l1.5 1.5 1.5-1.5"),
  ],
  "tool-interruptor": [
    rect("2", "7", "20", "10", "5"),
    c("16", "12", "3", { fill: "currentColor" }),
  ],
  "tool-barra-progresso": [
    rect("3", "9", "18", "6", "2"),
    rect("3", "9", "10", "6", "2", { fill: "currentColor" }),
  ],
  "tool-indicador-ocupado": [
    p("M12 3a9 9 0 1 0 9 9"),
    p("M12 3a9 9 0 0 1 9 9", { opacity: "0.35" }),
  ],
  "tool-grupo": [
    p("M8 5H5a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-3"),
    line("10", "5", "14", "5"),
  ],
  "tool-abas": [
    p("M3 9h18v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"),
    p("M3 9V5a2 2 0 0 1 2-2h4l2 3v3"),
    line("11", "6", "16", "6"),
  ],
  "tool-rolagem": [
    rect("3", "3", "15", "18", "2"),
    line("21", "5", "21", "19"),
    line("21", "8", "21", "12"),
  ],
  "tool-tabela": [
    rect("3", "4", "18", "16", "2"),
    line("3", "9", "21", "9"),
    line("3", "14", "21", "14"),
    line("10", "4", "10", "20"),
  ],
  "tool-seletor-data": [
    rect("3", "5", "18", "16", "2"),
    line("3", "10", "21", "10"),
    line("8", "3", "8", "7"),
    line("16", "3", "16", "7"),
  ],
  "tool-seletor-hora": [c("12", "12", "9"), p("M12 7v5l3 2")],
  "tool-menu": [
    rect("3", "4", "18", "16", "2"),
    line("3", "9", "21", "9"),
    line("6", "6.5", "9", "6.5"),
    line("11", "6.5", "14", "6.5"),
  ],
  "tool-menu-contexto": [
    rect("8", "8", "13", "13", "2"),
    line("11", "12", "18", "12"),
    line("11", "16", "18", "16"),
    p("M3 3l4 9 1.5-3.5L12 7z"),
  ],
  "tool-generico": [rect("4", "4", "16", "16", "2"), c("12", "12", "2")],
  "book-open": [
    p(
      "M2 5.5A2.5 2.5 0 0 1 4.5 3H10a3 3 0 0 1 2 1a3 3 0 0 1 2-1h5.5A2.5 2.5 0 0 1 22 5.5v13a1.5 1.5 0 0 1-1.5 1.5H14a2 2 0 0 0-2 1a2 2 0 0 0-2-1H3.5A1.5 1.5 0 0 1 2 18.5z",
    ),
    line("12", "4", "12", "20"),
  ],
  sparkles: [
    p("M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z"),
    p("M19 15l.9 2.1L22 18l-2.1.9L19 21l-.9-2.1L16 18l2.1-.9z"),
  ],
  "graduation-cap": [
    p("M22 10L12 5 2 10l10 5 10-5z"),
    p("M6 12v5c0 1.7 2.7 3 6 3s6-1.3 6-3v-5"),
    line("22", "10", "22", "15"),
  ],
  home: [p("M3 10.5L12 3l9 7.5"), p("M5 9.5V20a1 1 0 0 0 1 1h4.5v-6h3v6H18a1 1 0 0 0 1-1V9.5")],
  play: [p("M6 4.5L19 12 6 19.5z", { fill: "currentColor" })],
  "step-forward": [p("M5 6.5L13 12 5 17.5z"), line("17", "6", "17", "18")],
  pin: [
    line("12", "17", "12", "22"),
    p(
      "M5 17h14v-1.8a2 2 0 0 0-1.1-1.8l-1.8-.9A2 2 0 0 1 15 10.8V6h1a2 2 0 0 0 0-4H8a2 2 0 0 0 0 4h1v4.8a2 2 0 0 1-1.1 1.7l-1.8.9A2 2 0 0 0 5 15.2z",
    ),
  ],
  package: [p("M21 8l-9-5-9 5v8l9 5 9-5z"), p("M3 8l9 5 9-5"), line("12", "13", "12", "21")],
  square: [rect("6", "6", "12", "12", "2", { fill: "currentColor" })],
  save: [
    p("M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"),
    p("M17 21v-7H7v7"),
    p("M7 3v5h8"),
  ],
  "save-as": [
    p("M17 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h9l4 4v4"),
    p("M7 3v4h7"),
    p("M14.5 18.5l4.8-4.8a1.4 1.4 0 0 1 2 2l-4.8 4.8L13.5 21z"),
  ],
  bug: [
    p("M8 9a4 4 0 0 1 8 0v6a4 4 0 0 1-8 0z"),
    p("M9.5 5.5L8 4"),
    p("M14.5 5.5L16 4"),
    line("4", "11", "8", "11"),
    line("16", "11", "20", "11"),
    line("4", "15", "8", "15"),
    line("16", "15", "20", "15"),
    line("12", "9", "12", "19"),
  ],
  settings: [
    c("12", "12", "3"),
    p(
      "M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3h.1a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8v.1a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z",
    ),
  ],
  library: [
    line("5", "4", "5", "20"),
    line("9", "4", "9", "20"),
    line("13", "5", "13", "20"),
    p("M17 5l3 15"),
  ],
  "alert-circle": [
    c("12", "12", "9"),
    line("12", "8", "12", "12.5"),
    c("12", "16", "0.7", { fill: "currentColor" }),
  ],
  "alert-triangle": [
    p("M10.3 3.9L1.8 18.5A2 2 0 0 0 3.5 21.5h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"),
    line("12", "9.5", "12", "14"),
    c("12", "17.5", "0.7", { fill: "currentColor" }),
  ],
  "panel-right": [rect("3", "4", "18", "16", "2"), line("15", "4", "15", "20")],
  "panel-bottom": [rect("3", "4", "18", "16", "2"), line("3", "14", "21", "14")],
  "maximize-2": [
    p("M15 3h6v6"),
    p("M9 21H3v-6"),
    line("21", "3", "14", "10"),
    line("3", "21", "10", "14"),
  ],
  "minimize-2": [
    p("M4 14h6v6"),
    p("M20 10h-6V4"),
    line("14", "10", "21", "3"),
    line("3", "21", "10", "14"),
  ],
  "check-square": [rect("3", "3", "18", "18", "3"), p("M8.5 12.2l2.4 2.4 4.8-5.2")],
};

const ICON_ALIASES: Readonly<Record<string, string>> = {
  "pequeno/window_min": "window-min",
  "pequeno/window_max": "window-max",
  "pequeno/window_close": "window-close",
  "grande/newfile64": "file-plus",
  "grande/newfile": "file-plus",
  "grande/file": "file-code",
  "grande/openfile64": "folder-open",
  "grande/openfile": "folder-open",
  "grande/open": "folder-open",
  "pequeno/folder_closed": "folder",
  "grande/helplow": "book-open",
  "pequeno/light_pix": "sparkles",
  "grande/resultset_next": "play",
  "grande/step": "step-forward",
  "grande/stop": "square",
  "grande/save": "save",
  "grande/save_as": "save-as",
  "pequeno/bug": "bug",
  "pequeno/gear_in": "settings",
  "pequeno/biblioteca": "library",
  "pequeno/exclamation": "alert-circle",
  "pequeno/warning": "alert-triangle",
  "pequeno/expandir_componente": "minimize-2",
};

export const ICON_NAMES = Object.keys(SVG_ICONS);

export function resolveIconName(name: string): string | null {
  const canonical = ICON_ALIASES[name] ?? name;
  return canonical in SVG_ICONS ? canonical : null;
}

const SVG_NS = "http://www.w3.org/2000/svg";

function buildSvg(canonical: string): SVGSVGElement {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "1.8");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("focusable", "false");
  for (const primitive of SVG_ICONS[canonical] ?? []) {
    const node = document.createElementNS(SVG_NS, primitive.tag);
    for (const [key, value] of Object.entries(primitive.attrs)) {
      node.setAttribute(key, value);
    }
    svg.append(node);
  }
  return svg;
}

export function setIcon(element: HTMLElement, file: string) {
  const canonical = resolveIconName(file) ?? "file-code";
  element.classList.add("ui-icon");
  element.dataset.iconName = canonical;
  element.setAttribute("aria-hidden", "true");
  element.replaceChildren(buildSvg(canonical));
}

export function icon(file: string) {
  const element = document.createElement("span");
  setIcon(element, file);
  return element;
}

export function mountIcons() {
  for (const element of document.querySelectorAll<HTMLElement>("[data-icon]")) {
    const file = element.dataset.icon;
    if (file) setIcon(element, file);
  }
}
