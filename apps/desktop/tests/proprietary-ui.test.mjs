import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { ICON_NAMES, resolveIconName } from "../src/icons.ts";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const homeCss = readFileSync(new URL("../src/styles/home.css", import.meta.url), "utf8");
const tipsJson = JSON.parse(readFileSync(new URL("../src/assets/tips/index.json", import.meta.url), "utf8"));

test("interface proprietária não mantém ícones PNG nem capturas da IDE Java antiga", () => {
  assert.equal(existsSync(new URL("../src/ui-assets", import.meta.url)), false);

  const tipsUrl = new URL("../src/assets/tips", import.meta.url);
  const tipFiles = readdirSync(tipsUrl).sort();
  assert.deepEqual(tipFiles, ["index.json", "snippets", "syntax.json"]);
  assert.ok(
    tipFiles.every((name) => !/\.(png|jpe?g|gif|bmp|webp)$/i.test(name)),
    "dicas não podem conter imagens",
  );

  const snippetFiles = readdirSync(new URL("snippets/", `${tipsUrl.href}/`), { recursive: true });
  assert.ok(snippetFiles.length >= 91, `esperava ao menos 91 snippets, encontrado ${snippetFiles.length}`);
  assert.ok(
    snippetFiles.every((name) => name.endsWith(".fer")),
    "snippets devem conter apenas arquivos .fer",
  );
});

test("todos os data-icon do HTML resolvem para ícones vetoriais SVG próprios", () => {
  const icons = [...html.matchAll(/data-icon="([^"]+)"/g)].map((match) => match[1]);
  assert.ok(icons.length >= 20, "esperava ícones declarados no shell");
  assert.ok(ICON_NAMES.length >= 20);
  for (const name of icons) {
    assert.ok(!name.includes("/"), `ícone no HTML deve usar nome semântico proprietário: ${name}`);
    assert.ok(resolveIconName(name), `ícone não registrado em icons.ts: ${name}`);
  }
});

test("dicas da IDE são proprietárias de Ferro sem imagens legadas nem fluxos Rust removidos", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createTipsDialog } = await import("../src/help/tips-dialog.ts");
  createTipsDialog(body);
  assert.ok(Array.isArray(tipsJson) && tipsJson.length >= 6);
  for (const tip of tipsJson) {
    assert.ok(tip.id && tip.badge && tip.title && tip.shortcut && tip.visual && tip.description);
    assert.equal("image" in tip, false);
    assert.notEqual(tip.id, "ponte-rust");
    assert.notEqual(tip.visual, "rust-bridge");
    const text = `${tip.title} ${tip.shortcut} ${tip.description}`;
    assert.doesNotMatch(text, /Botão Rust|\.rs\b|projetos Cargo|rode Cargo/i, `${tip.id}: referência obsoleta`);
  }
  const tipsSource = readFileSync(new URL("../src/help/tips.ts", import.meta.url), "utf8");
  assert.doesNotMatch(tipsSource, /rust-bridge|Rust gerado|Cargo\.toml|src\/main\.rs|Cargo & Rust nativo/);
  assert.ok(byId.get("tips-visual"));
  assert.equal(byId.get("tips-image") ?? null, null);
});

test("tela inicial e prévia de temas usam identidade própria de Ferro", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createThemeEditorDialog } = await import("../src/themes/theme-editor-dialog.ts");
  createThemeEditorDialog(body);
  assert.doesNotMatch(homeCss, /border:\s*9px\s+solid\s+var\(--home-border\)/);
  assert.match(html, /class="home-tagline"/);
  assert.match(html, /class="titlebar-actions"[\s\S]*?id="btn-run"/);
  const preview = byId.get("theme-preview")?.querySelector("pre")?.textContent ?? "";
  assert.match(preview, /\bseja\b/);
  assert.doesNotMatch(preview, /\bprograma\b/);
});
