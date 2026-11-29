# Playground Workbench Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Transformar o playground web num workbench de viewport inteiro, com menus reais, painéis encaixados e status bar, sem virar a IDE e sem dependências.

**Architecture:** A casca HTML passa a ser um grid de quatro faixas (título, toolbar, workspace, status) e o CSS troca a página centralizada por superfícies planas e densas. O `app.mjs` centraliza as ações num mapa `ACTIONS` compartilhado entre toolbar e menus; o runtime WASM, as lições e os módulos de arquivos não mudam.

**Tech Stack:** HTML estático, CSS moderno, ES modules sem dependências, `ferro-wasm` via `fetch`/`WebAssembly.instantiate`, testes Node com DOM falso.

**Spec:** `docs/superpowers/specs/2026-11-29-playground-workbench-design.md`

## Global Constraints

- `apps/web-playground` continua estático e sem dependências JavaScript externas.
- `scripts/build-web-playground.sh` continua copiando os mesmos arquivos; nenhum módulo novo entra no build.
- Nenhum `innerHTML` em `index.html`, `app.mjs`, `playground-core.mjs`, `ferro-language.mjs`, `file-system.mjs` ou `lessons.mjs`; SVGs inline estáticos no HTML são aceitos.
- A chave de tema continua `pg-theme`; `applyTheme` continua persistindo em `localStorage`.
- Os breakpoints `980px`, `720px` e `420px` permanecem no CSS.
- IDs preservados: `pg-sidebar`, `pg-file-list`, `pg-example-list`, `pg-lesson-list`, `pg-tabs`, `pg-active-file`, `pg-panel-tabs`, `pg-panel-terminal`, `pg-panel-rust`, `pg-panel-syntax`, `pg-new-file`, `pg-open-file`, `pg-save-file`, `pg-lesson-check`, `pg-lesson-progress`, `pg-lesson-title`, `pg-lesson-prompt`, `pg-lesson-hint`, `pg-lesson-bar`, `pg-run`, `pg-terminal-history`, `pg-stdin`, `pg-syntax-panel`, `pg-syntax-search`, `pg-syntax-list`, `pg-syntax-empty`, `pg-status`, `pg-status-text`, `pg-theme`, `pg-highlight`, `pg-editor`, `pg-completions`, `pg-cursor`, `pg-screen-stage`.
- `pg-action` é removido; nenhum `<select>` oculto por compatibilidade.
- O acento permanece `#c2410c` no claro e `#fb923c` no escuro; raios de `6px` a `8px`; sem `radial-gradient` no `body`.
- Verificação final termina com build WASM e servidor local em `http://localhost:8080`.

## Review Focus

- **Menu aberto com foco do teclado e leitor de tela:** `Escape` e setas não podem deixar `aria-expanded="true"` ou um painel visível. Pinado em Task 1, teste `playground menus expose real menus and keep actions reachable`.
- **Painéis com `display` próprio ignorando `hidden`:** os painéis de menu e os painéis inferiores precisam continuar fora do layout quando escondidos. Pinado em Task 1, asserção de `hidden` no teste de estrutura, e na regra `[hidden] { display: none !important; }` preservada em Task 3.
- **Comando órfão após sair do `<select>`:** `Validar`, `Formatar` e `Ver Rust` precisam continuar alcançáveis sem `pg-action`. Pinado em Task 1, asserção de que `app.mjs` não contém `byId("pg-action")` e teste do terminal reescrito para clicar no item do menu.
- **Tom de status após mudança de posição:** `data-tone` precisa continuar colorindo a mensagem dentro da status bar. Pinado em Task 2, asserção CSS para `.pg-statusbar .pg-status[data-tone="error"]`.
- **Bundle servido não corresponde ao fonte:** o servidor local precisa entregar `index.html`, `app.mjs` e `ferro_wasm.wasm` com HTTP 200 e WASM não vazio. Pinado em Task 4, etapa de `curl` após o build.

---

### Task 1: Menus reais e mapa de ações

**Files:**
- Modify: `apps/web-playground/index.html`
- Modify: `apps/web-playground/app.mjs`
- Test: `apps/desktop/tests/web-playground.test.mjs`

**Interfaces:**
- Consumes: funções existentes em `app.mjs`: `newFile`, `openFile`, `saveFile`, `runValidate`, `runFormat`, `runExportRust`, `runActive`, `checkCurrentLesson`, `activatePanel`, `applyTheme`, `setStatus`.
- Produces: `ACTIONS` (mapa de `string` para `() => void`) com chaves `new`, `open`, `save`, `download-ide`, `validate`, `format`, `copy-rust`, `run`, `lesson-check`, `panel:terminal`, `panel:tela`, `panel:rust`, `panel:syntax`, `theme`, `focus-syntax`, `help-github`; `setupMenus(): void`; gatilhos `pg-menu-file`, `pg-menu-edit`, `pg-menu-run`, `pg-menu-view`, `pg-menu-help`; painéis `pg-menu-{mesmo}-panel`; itens com `data-action`.

- [ ] **Step 1: Write the failing tests**

Em `apps/desktop/tests/web-playground.test.mjs`:

1. No teste `web playground is organized as an editor shell with sidebar, tabs and bottom panels`, remover `pg-action` da lista de IDs obrigatórios e acrescentar asserções:

```js
for (const id of [
  "pg-menu-file", "pg-menu-edit", "pg-menu-run", "pg-menu-view", "pg-menu-help",
  "pg-menu-file-panel", "pg-menu-edit-panel", "pg-menu-run-panel",
  "pg-menu-view-panel", "pg-menu-help-panel",
]) {
  assert.match(html, new RegExp(`id="${id}"`), `id ${id} ausente`);
}
for (const menu of ["file", "edit", "run", "view", "help"]) {
  assert.match(html, new RegExp(`id="pg-menu-${menu}"[^>]*aria-haspopup="menu"`));
  assert.match(html, new RegExp(`id="pg-menu-${menu}-panel"[^>]*role="menu"[^>]*hidden`));
}
assert.match(html, /data-action="validate"/);
assert.match(html, /data-action="run"/);
assert.doesNotMatch(html, /id="pg-action"/);
```

2. Acrescentar teste logo após `createEditorHarness`:

```js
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
```

3. Em `web playground terminal shows stdin history and literal stdout with the action combobox`, trocar o bloco do `<select>` por:

```js
const validate = getElement("pg-menu-edit-panel").children.find(
  (node) => node.dataset?.action === "validate",
);
assert.ok(validate, "item Validar deve existir");
validate.fire("click");
assert.match(getElement("pg-status-text").textContent, /válido/);
```

- [ ] **Step 2: Run test to verify it fails**

Run: `node --test apps/desktop/tests/web-playground.test.mjs`

Expected: falhas em `menu-contract` e na asserção de `pg-menu-edit-panel` (IDs ausentes).

- [ ] **Step 3: Implement menus and ACTIONS**

Em `index.html`, dentro da futura `.pg-titlebar`, criar os cinco pares gatilho/painel com os IDs exatos acima. Cada painel começa com `class="pg-menu"`, `hidden`, `role="menu"` e itens `<button type="button" role="menuitem" data-action="...">`; links externos usam `<a role="menuitem" href="...">`. Distribuir as ações:

- `Arquivo`: `new`, `open`, `save`, link `download-ide`.
- `Editar`: `validate`, `format`, `copy-rust`.
- `Executar`: `run`, `lesson-check`.
- `Exibir`: `panel:terminal`, `panel:tela`, `panel:rust`, `panel:syntax`, `theme`.
- `Ajuda`: `focus-syntax`, link `help-github`.

Remover o `<select id="pg-action">`. Manter `pg-new-file`, `pg-open-file`, `pg-save-file`, `pg-run` e `pg-theme` na toolbar.

Em `app.mjs`, substituir `actionSelect`/`ACTION_HANDLERS` pelo mapa `ACTIONS` com as chaves da seção Interfaces. `ACTIONS.run` chama `runActive`; `ACTIONS.theme` chama a mesma troca de tema do botão; `ACTIONS["panel:*"]` chama `activatePanel(name)`. Implementar `setupMenus()` usando apenas `byId`, `children`, `dataset` e `setAttribute` — os harnesses de teste não oferecem `document.querySelectorAll` nem `document.addEventListener`; qualquer listener em `document` deve ser protegido por `typeof document.addEventListener === "function"`. Abrir com clique, fechar com `Escape`, clique no item ou clique no gatilho aberto; setas esquerda/direita mudam de menu e seta baixo foca o primeiro item quando `focus()` existir. Chamar `setupMenus()` uma vez na inicialização.

- [ ] **Step 4: Run tests to verify they pass**

Run: `node --test apps/desktop/tests/web-playground*.test.mjs`

Expected: 34 testes passando, 0 falhas.

- [ ] **Step 5: Commit**

```bash
git add apps/web-playground/index.html apps/web-playground/app.mjs apps/desktop/tests/web-playground.test.mjs
git commit -m "feat: troca o combobox de ações por menus no playground"
```

### Task 2: Casca de workbench em viewport inteiro

**Files:**
- Modify: `apps/web-playground/index.html`
- Modify: `apps/web-playground/style.css`
- Test: `apps/desktop/tests/web-playground.test.mjs`

**Interfaces:**
- Consumes: `.pg-titlebar` e menus da Task 1; IDs `pg-status`, `pg-status-text`, `pg-cursor`, `pg-lesson-progress`.
- Produces: `.pg-app` com `grid-template-rows`; faixas `.pg-titlebar`, `.pg-toolbar`, `.pg-workspace`, `.pg-statusbar`.

- [ ] **Step 1: Write the failing test**

Acrescentar em `apps/desktop/tests/web-playground.test.mjs`:

```js
test("web playground shell is a viewport-height workbench", () => {
  const html = readFileSync(new URL("../../web-playground/index.html", import.meta.url), "utf8");
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");

  for (const className of ["pg-titlebar", "pg-toolbar", "pg-workspace", "pg-statusbar"]) {
    assert.match(html, new RegExp(`class="${className}"`), `falta .${className}`);
  }
  assert.doesNotMatch(html, /<footer\b/);
  assert.match(html, /class="pg-statusbar"[\s\S]*id="pg-status"/);

  assert.match(css, /\.pg-app\s*\{[^}]*grid-template-rows:/);
  assert.match(css, /100dvh/);
  assert.match(css, /\.pg-statusbar\s*\{[^}]*display:\s*flex/);
  assert.match(css, /\.pg-statusbar\s+\.pg-status\[data-tone="error"\]/);
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `node --test apps/desktop/tests/web-playground.test.mjs`

Expected: falha em `viewport-height workbench` (classes e grid ainda ausentes).

- [ ] **Step 3: Restructure the shell**

Em `index.html`: eliminar o `<footer>` e o wrapper `.pg-main` com largura máxima. `.pg-app` vira o grid com as quatro faixas, nesta ordem: `.pg-titlebar` (menus da Task 1), `.pg-toolbar` (botões existentes), `.pg-workspace` (lateral + editor), `.pg-statusbar`. Mover o bloco `id="pg-status"` para dentro de `.pg-statusbar`, mantendo `pg-status-text` e `data-tone`. Mover `pg-cursor` e `pg-lesson-progress` para a status bar, mantendo os IDs e o texto atualizado pelo `app.mjs`.

Em `style.css`: `.pg-app` usa `min-height: 100dvh` e `grid-template-rows: auto auto minmax(0, 1fr) auto`; `.pg-workspace` mantém `grid-template-columns: 240px minmax(0, 1fr)`; `.pg-editor-area` e `.pg-bottom` usam `min-height: 0` para não empurrar o rodapé; `.pg-statusbar` é um flex de uma linha com borda superior. Os seletores de tom do status passam a ser `.pg-statusbar .pg-status[data-tone="ok"]` e `...="error"]`, preservando as cores atuais.

- [ ] **Step 4: Run tests to verify they pass**

Run: `node --test apps/desktop/tests/web-playground*.test.mjs`

Expected: 35 testes passando, 0 falhas.

- [ ] **Step 5: Commit**

```bash
git add apps/web-playground/index.html apps/web-playground/style.css apps/desktop/tests/web-playground.test.mjs
git commit -m "feat: remonta o playground como workbench de viewport inteiro"
```

### Task 3: Sistema visual plano e denso

**Files:**
- Modify: `apps/web-playground/style.css`
- Test: `apps/desktop/tests/web-playground.test.mjs`

**Interfaces:**
- Consumes: faixas da Task 2 e painéis de menu da Task 1.
- Produces: tokens `--pg-*`, estilos de menu, abas encaixadas, lateral e painel inferior com o novo visual.

- [ ] **Step 1: Write the failing test**

Acrescentar em `apps/desktop/tests/web-playground.test.mjs`:

```js
test("web playground uses a flat professional visual system", () => {
  const css = readFileSync(new URL("../../web-playground/style.css", import.meta.url), "utf8");
  assert.doesNotMatch(css, /radial-gradient/);
  assert.match(css, /--pg-accent:\s*#c2410c/);
  assert.match(css, /:root\[data-theme="dark"\][\s\S]*--pg-accent:\s*#fb923c/);
  assert.match(css, /\.pg-menu\[role="menu"\]/);
  assert.match(css, /\.pg-menu\[role="menu"\][^{}]*border-radius:\s*[68]px/);
  assert.match(css, /\[hidden\][^{}]*\{[^}]*display:\s*none\s*!important\s*;/);
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `node --test apps/desktop/tests/web-playground.test.mjs`

Expected: falha em `flat professional visual system` por `radial-gradient` e seletor de menu ausentes.

- [ ] **Step 3: Rewrite the visual layer**

Em `style.css`: remover o gradiente do `body` e as sombras de card; manter os tokens de cor atuais, com acento restrito a foco, item ativo e botão primário. Padronizar raios em `6px`/`8px`, fonte de UI `13px`, controles de `32px`, `line-height: 1.4`; código permanece em `var(--pg-code-font)` com `14px`/`1.55`. Estilizar `.pg-menu[role="menu"]` com `border-radius: 8px`, superfície plana, borda e sombra única discreta; item ativo com fundo suave e barra lateral de `2px`. Transformar abas do editor e do painel inferior em abas encaixadas (indicador na borda superior, sem cantos arredondados na base). Compactar a lateral e o painel inferior. Preservar `[hidden] !important`, `aria-selected`, `forced-colors`, `prefers-reduced-motion` e a regra de realce escondido em `forced-colors`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `node --test apps/desktop/tests/web-playground*.test.mjs`

Expected: 36 testes passando, 0 falhas.

- [ ] **Step 5: Commit**

```bash
git add apps/web-playground/style.css apps/desktop/tests/web-playground.test.mjs
git commit -m "feat: aplica sistema visual plano e denso no playground"
```

### Task 4: Responsivo, documentação e inspeção local

**Files:**
- Modify: `apps/web-playground/style.css`
- Modify: `apps/web-playground/README.md`
- Test: `apps/desktop/tests/web-playground.test.mjs`

**Interfaces:**
- Consumes: layout e sistema visual das Tasks 2–3.
- Produces: breakpoints finais, README atualizado e bundle local verificável.

- [ ] **Step 1: Write the failing test**

Acrescentar em `apps/desktop/tests/web-playground.test.mjs`:

```js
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
```

- [ ] **Step 2: Run test to verify it fails**

Run: `node --test apps/desktop/tests/web-playground.test.mjs`

Expected: falha em `responsive and accessibility fallbacks` (README ainda não descreve os menus).

- [ ] **Step 3: Finish responsive rules and docs**

Em `style.css`: em `≤980px` reduzir a lateral e manter o workspace em uma coluna; em `≤720px` transformar a lateral em faixa horizontal com rolagem e manter a toolbar quebrável; em `≤420px` incluir uma regra `.pg-toolbar` que esconde os rótulos por `font-size: 0` ou `clip`, preservando `aria-label` e ícones SVG. Confirmar que `forced-colors` esconde `.pg-highlight`, mostra texto no editor e mantém borda visível nos menus; confirmar que `prefers-reduced-motion` desativa transições.

Em `apps/web-playground/README.md`, substituir a descrição do seletor de ações pela lista de menus `Arquivo · Editar · Executar · Exibir · Ajuda`, mantendo as seções de Abrir/Salvar, abas, exemplos, trilha, telas, painéis e `Ctrl/Cmd+Enter`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `node --test apps/desktop/tests/web-playground*.test.mjs`

Expected: 37 testes passando, 0 falhas.

- [ ] **Step 5: Build and serve locally**

Run: `./scripts/build-web-playground.sh`

Expected: termina com `Web Playground pronto em apps/web-playground/dist` e `ferro_wasm.wasm` com tamanho maior que zero.

Run em background: `python3 -m http.server 8080 --directory apps/web-playground/dist`

Run:

```bash
for path in / /app.mjs /style.css /ferro_wasm.wasm; do
  curl -fsS -o /dev/null -w "$path %{http_code} %{size_download}\n" "http://localhost:8080$path"
done
```

Expected: quatro linhas com `200`; a de `/ferro_wasm.wasm` com `size_download > 0`. Informar `http://localhost:8080` ao usuário para inspeção visual; não encerrar o servidor até ele confirmar que olhou.

- [ ] **Step 6: Commit**

```bash
git add apps/web-playground/style.css apps/web-playground/README.md apps/desktop/tests/web-playground.test.mjs
git commit -m "feat: finaliza responsividade e documentação do workbench"
```
