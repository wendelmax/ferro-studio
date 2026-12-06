import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { ideSource } from "./support/ide-source.mjs";
import { ideStyles } from "./support/ide-styles.mjs";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const css = ideStyles();
const main = ideSource();
const activityBar = readFileSync(new URL("../src/shell/activity-bar.ts", import.meta.url), "utf8");

test("shell tem marca, contexto de projeto, configurações dedicadas e tabs dentro do workspace", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createSettingsDialog } = await import("../src/shell/settings-dialog.ts");
  const settingsDialog = createSettingsDialog(body);
  assert.match(html, /class="app-brand"/);
  assert.match(html, /<title>Ferro Studio<\/title>/);
  assert.match(html, /class="app-brand-mark"[^>]*>Fe<\/span>Ferro Studio/);
  assert.match(html, /id="titlebar-workspace"[^>]*data-testid="workspace-selector"/);
  assert.doesNotMatch(html, /learning-mode-switcher/, "sem seletor de modos: o botão Rust abre a prévia");
  assert.equal(settingsDialog.id, "settings-dialog");
  assert.equal(settingsDialog.getAttribute("data-testid"), "settings-view");
  assert.equal(byId.get("settings-reset-layout").getAttribute("data-testid"), "reset-layout");
  assert.match(html, /<aside[^>]*class="activity-rail"[^>]*aria-label="Atividades"/);
  for (const activity of ["home", "debug", "settings"]) {
    assert.match(html, new RegExp(`data-activity="${activity}"`));
  }
  assert.doesNotMatch(html, /data-activity="learn"/);
  assert.doesNotMatch(html, /data-activity="project"/);
  assert.match(html, /data-activity="debug"[^>]*aria-label="Painel de depuração"/);
  assert.match(html, /<nav class="code-toolbar" aria-label="Comandos do editor">/);
  assert.match(html, /<nav id="tabs" data-testid="editor-tabs" class="tabs" aria-label="Abas"><\/nav>/);
  assert.match(html, /<div class="workspace">\s*<nav id="tabs"/);
});

test("ações atuais e layout responsivo do shell continuam disponíveis", () => {
  for (const id of ["btn-run", "btn-debug", "btn-stop", "btn-save", "btn-open", "btn-help", "btn-explorer"]) {
    assert.ok(html.includes(`id="${id}"`), `a ação ${id} deve permanecer no DOM`);
  }
  assert.match(css, /\.activity-rail\s*\{[^}]*flex:\s*0 0 56px/s);
  assert.match(css, /\.utilities\s*\{[^}]*width:\s*clamp\(300px,\s*22vw,\s*380px\)/s);
  assert.match(css, /@media\s*\(max-width:\s*1280px\)/);
  assert.match(css, /@media\s*\(max-width:\s*960px\)/);
  assert.doesNotMatch(css, /\.code\.expanded\s+\.code-toolbar\s*\{[^}]*flex-direction:\s*row/s);
  assert.match(main, /setWorkspaceExplorerVisible\(window\.innerWidth\s*>=\s*1440\)/);
  assert.match(main, /showUtilities\(window\.innerWidth\s*>=\s*1440\)/);
});

test("aprender é servido pelo inspector; variáveis e ferramentas existentes continuam acessíveis", () => {
  assert.match(html, /id="learning-inspector-slot"/);
  assert.match(html, /id="variable-inspector"/);
  assert.match(html, /id="utilities-insert"/);
  assert.match(html, /id="outline"/);
  assert.match(
    readFileSync(new URL("../src/help/ferro-help.ts", import.meta.url), "utf8"),
    /atribuir uma cadeia cria uma cópia de valor/,
  );
  assert.doesNotMatch(activityBar, /activateHome\("learn"\)/, "a trilha é acessada pela página inicial");
  assert.match(
    readFileSync(new URL("../src/commands/ide-shortcuts.ts", import.meta.url), "utf8"),
    /command: "Abrir painel Aprender"/,
  );
});

test("vista de exemplos ocupa a área central e mantém o editor como conteúdo de retorno", () => {
  assert.match(html, /id="ide-examples-view"[^>]*aria-labelledby="ide-examples-title"/);
  assert.match(html, /id="ide-examples-back"[^>]*>Voltar ao código<\/button>/);
  assert.match(main, /function openExamplesView\(\)/);
  assert.match(main, /ideExamplesView\.hidden = false/);
  assert.match(main, /ideExamplesView\.hidden = true/);
  assert.match(main, /ideExamplesView\.hidden = true;[\s\S]*?view\.focus\(\)/);
  const openView = main.match(/function openExamplesView\(\) \{[\s\S]*?\n\}/)?.[0] ?? "";
  assert.doesNotMatch(openView, /activate\(/, "abrir exemplos não troca a aba de código ativa");
});

test("posicionamento Ferro-first na Home, Sobre e atalho de tema nas Dicas", () => {
  assert.doesNotMatch(html, /Evolua para Rust|evoluir para Rust real \(\.rs\)/);
  assert.match(main, /mountTips\([\s\S]*?openSettings\("theme"\)/);
});
