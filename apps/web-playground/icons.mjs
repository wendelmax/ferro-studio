const ICONS = {
  "file-code": [
    ["path", { d: "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" }],
    ["path", { d: "M14 2v6h6M10 13l-2 2 2 2m4-4 2 2-2 2" }],
  ],
  "file-plus": [
    ["path", { d: "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" }],
    ["path", { d: "M14 2v6h6M12 12v6m-3-3h6" }],
  ],
  "tree-fer": [
    ["path", { d: "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" }],
    ["path", { d: "M14 2v6h6M10 18v-6h4m-4 3h3" }],
  ],
  check: [["path", { d: "m5 12 4 4L19 6" }]],
  close: [["path", { d: "m6 6 12 12M18 6 6 18" }]],
  plus: [["path", { d: "M12 5v14M5 12h14" }]],
  chevron: [["path", { d: "m6 9 6 6 6-6" }]],
  terminal: [
    ["rect", { x: "3", y: "4", width: "18", height: "16", rx: "2" }],
    ["path", { d: "m7 9 3 3-3 3m6 0h4" }],
  ],
  screen: [
    ["rect", { x: "3", y: "4", width: "18", height: "16", rx: "2" }],
    ["path", { d: "M3 8h18M9 8v12" }],
  ],
  rust: [
    ["path", { d: "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" }],
    ["path", { d: "M14 2v6h6M9 18v-6h3a1.5 1.5 0 0 1 0 3H9m3 0 3 3" }],
  ],
  reference: [
    ["path", { d: "M6 3h12a2 2 0 0 1 2 2v15H8a3 3 0 0 1-3-3V5a2 2 0 0 1 2-2z" }],
    ["path", { d: "M8 20V6m4 1h5m-5 4h5" }],
  ],
};

/** Cria SVGs decorativos, seguindo o traço usado pelos ícones da IDE. */
export function icon(name, tone = "") {
  const createSvgNode = (tag) =>
    document.createElementNS
      ? document.createElementNS("http://www.w3.org/2000/svg", tag)
      : document.createElement(tag);
  const svg = createSvgNode("svg");
  svg.setAttribute("class", "pg-semantic-icon");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "1.8");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("focusable", "false");
  if (tone) svg.classList.add(tone);
  for (const [tag, attributes] of ICONS[name] ?? ICONS["file-code"]) {
    const node = createSvgNode(tag);
    for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
    svg.append(node);
  }
  return svg;
}
