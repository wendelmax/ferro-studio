import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const ROOT = new URL("../", import.meta.url);

function read(relative) {
  return readFileSync(new URL(relative, ROOT), "utf8");
}

// Percorre uma região delimitada por parênteses, chaves ou colchetes,
// ignorando o conteúdo de literais de texto. Devolve o miolo ou null.
function balanced(source, openIndex, openChar, closeChar) {
  let depth = 0;
  let quote = null;
  for (let i = openIndex; i < source.length; i += 1) {
    const ch = source[i];
    if (quote) {
      if (ch === "\\") {
        i += 1;
      } else if (ch === quote) {
        quote = null;
      }
      continue;
    }
    if (ch === '"' || ch === "'" || ch === "`") {
      quote = ch;
      continue;
    }
    if (ch === openChar) {
      depth += 1;
    } else if (ch === closeChar) {
      depth -= 1;
      if (depth === 0) {
        return source.slice(openIndex + 1, i);
      }
    }
  }
  return null;
}

function functionBody(source, signature) {
  const start = source.indexOf(signature);
  assert.notStrictEqual(start, -1, `não encontrou ${signature}`);
  const brace = source.indexOf("{", start + signature.length);
  assert.notStrictEqual(brace, -1, `não encontrou o corpo de ${signature}`);
  const body = balanced(source, brace, "{", "}");
  assert.notStrictEqual(body, null, `corpo de ${signature} desbalanceado`);
  return body;
}

function callArguments(source, name) {
  const marker = `${name}(`;
  const start = source.indexOf(marker);
  assert.notStrictEqual(start, -1, `não encontrou a chamada ${name}(`);
  const args = balanced(source, start + name.length, "(", ")");
  assert.notStrictEqual(args, null, `argumentos de ${name}( desbalanceados`);
  return args;
}

function splitTopLevel(args) {
  const parts = [];
  let depth = 0;
  let quote = null;
  let start = 0;
  for (let i = 0; i < args.length; i += 1) {
    const ch = args[i];
    if (quote) {
      if (ch === "\\") {
        i += 1;
      } else if (ch === quote) {
        quote = null;
      }
      continue;
    }
    if (ch === '"' || ch === "'" || ch === "`") {
      quote = ch;
    } else if (ch === "(" || ch === "{" || ch === "[") {
      depth += 1;
    } else if (ch === ")" || ch === "}" || ch === "]") {
      depth -= 1;
    } else if (ch === "," && depth === 0) {
      parts.push(args.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(args.slice(start));
  return parts.map((part) => part.trim()).filter((part) => part.length > 0);
}

test("diálogo de dicas tem abas de categoria, sorteio e ajuda", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createTipsDialog } = await import("../src/help/tips-dialog.ts");
  const dialog = createTipsDialog(body);
  assert.ok(dialog.querySelector(".tips-tabs"));
  assert.equal(byId.get("tips-tab-syntax").getAttribute("data-tips-category"), "syntax");
  assert.equal(byId.get("tips-tab-ide").getAttribute("data-tips-category"), "ide");
  assert.ok(byId.get("tips-random"));
  assert.ok(byId.get("tips-help"));
});

test("tips.ts usa o catálogo, o estado persistido e o sorteio", () => {
  const tips = read("src/help/tips.ts");
  for (const token of ["pickRandomTip", "TIP_ITEMS", "loadTipsState", "saveTipsState", "ferro.tips.state.v1"]) {
    assert.ok(tips.includes(token), `tips.ts não menciona ${token}`);
  }
});

test("tips.ts sorteia dentro de open() antes de mostrar o diálogo", () => {
  const tips = read("src/help/tips.ts");
  const body = functionBody(tips, "function open()");
  const draw = body.indexOf("pickRandomTip");
  const show = body.indexOf("showModal");
  assert.notStrictEqual(draw, -1, "open() não chama pickRandomTip");
  assert.notStrictEqual(show, -1, "open() não chama showModal");
  assert.ok(draw < show, "open() deve sortear antes de abrir o diálogo");
});

test("tips.ts renderiza o código com tokenizeFerroCode, sem innerHTML", () => {
  const tips = read("src/help/tips.ts");
  assert.ok(tips.includes("tokenizeFerroCode"), "tips.ts não usa tokenizeFerroCode");
  assert.doesNotMatch(tips, /innerHTML/, "tips.ts não pode usar innerHTML");
});

test("main.ts passa openHelp como segundo argumento de mountTips", () => {
  const main = read("src/main.ts");
  const args = splitTopLevel(callArguments(main, "mountTips"));
  assert.ok(args.length >= 2, `mountTips recebeu ${args.length} argumento(s)`);
  assert.match(args[1], /openHelp/, "o segundo argumento de mountTips deve passar openHelp");
});

test("dialogs.css estiliza as abas e o bloco de código da dica", () => {
  const css = read("src/styles/dialogs.css");
  assert.match(css, /\.tips-tabs\s*\{/);
  assert.match(css, /\.tip-code-preview\s*\{/);
});

test("syntax-tips.ts monta TIP_ITEMS e TIP_IDS_BY_CATEGORY com import.meta.glob", () => {
  const adapter = read("src/help/syntax-tips.ts");
  assert.match(adapter, /export const TIP_ITEMS/);
  assert.match(adapter, /export const TIP_IDS_BY_CATEGORY/);
  assert.match(adapter, /import\.meta\.glob/);
  assert.match(adapter, /\?raw/);
});

test("tips.ts restaura o foco ao fechar e não intercepta setas nas abas de categoria", () => {
  const tips = read("src/help/tips.ts");
  assert.match(
    tips,
    /previousFocus\s*=\s*document\.activeElement instanceof HTMLElement \? document\.activeElement : null/,
  );
  assert.match(tips, /dialog\.addEventListener\("close",\s*\(\)\s*=>\s*\{[\s\S]*previousFocus\?\.focus\(\)/);
  assert.match(tips, /closest\?\.\("\[data-tips-category\]"\)/);
});
