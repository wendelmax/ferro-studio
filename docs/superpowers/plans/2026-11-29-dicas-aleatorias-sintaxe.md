# Dicas aleatórias de sintaxe Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fazer o diálogo de Dicas (F3) abrir dicas sorteadas, com uma categoria Sintaxe que cobre toda a sintaxe Ferro implementada, mantendo as 8 dicas de IDE existentes.

**Architecture:** Um catálogo estático de metadados mais snippets `.fer` válidos alimenta o diálogo existente; um módulo puro escolhe dicas sem repetir recentes e persiste o progresso em `localStorage`. O diálogo passa a ter abas `Sintaxe | IDE`, mostra código destacado nas dicas de sintaxe e abre o tópico correspondente na Ajuda.

**Tech Stack:** Tauri 2, TypeScript 7, Vite 8, DOM nativo, `import.meta.glob`, `node --test`, `ferro_frontend::lower` em Rust.

**Spec:** `docs/superpowers/specs/2026-11-29-dicas-aleatorias-sintaxe-design.md`

## Global Constraints

- Cobrir somente a sintaxe **Ferro (`.fer`)** implementada pelo compilador; nunca reviver `.por`, `UI.*`, `inclua biblioteca`, `const` ou `caso contrario`.
- Não alterar lexer, parser, HIR, VM, Rust gerado nem `apps/desktop/package-lock.json` (já modificado no checkout).
- Nenhum dado de uso sai do app; estado apenas em `localStorage`.
- Manter a chave existente `ferro.tips.showOnStartup` e a preferência “Mostrar dicas ao iniciar”.
- A categoria inicial é `syntax`; a última categoria usada é lembrada; não haverá categoria “Todas”.
- Todo snippet de sintaxe é um programa Ferro completo, com `funcao inicio()`, e deve passar em `ferro_frontend::lower`.
- A cobertura canônica é a lista de 91 ids da seção “Cobertura de sintaxe” do spec; nenhum construto pode ficar fora dela.
- Nenhuma mensagem de commit, PR, issue, README ou documentação deve mencionar IA, Claude, Anthropic, “Generated with” ou emoji de robô; nunca usar `Co-Authored-By`.

## Review Focus

- **Snippet inválido:** uma dica não pode ensinar código que o compilador rejeita — Task 2, teste Rust `tips_snippets.rs` sobre todo arquivo em `snippets/`.
- **Construto sem dica:** o catálogo parece completo mas omite um recurso do parser — Task 3, teste `tips-catalog.test.mjs` comparando a união de `covers` com `SYNTAX_CONSTRUCT_IDS`.
- **Estado persistido corrompido ou de versão antiga:** `localStorage` com JSON inválido ou ids removidos não pode quebrar o F3 — Task 5, testes de `loadTipsState` com JSON inválido e ids inexistentes.
- **Repetição imediata ou recente demais:** o sorteio não pode devolver `lastId` ou um dos 5 últimos itens — Task 5, testes de `pickRandomTip` com `rng` fixo.
- **`helpTopic` inexistente ou de API removida:** o botão “Abrir ajuda” não pode navegar para tópico que não existe — Task 3, teste de catálogo validando HTMLs, ids `ferro:*` e ids `ferro-lib:<Modulo>`.

## File Structure

| Arquivo | Responsabilidade |
| --- | --- |
| `apps/desktop/src/tips-catalog.ts` | Tipos de dica e lista canônica `SYNTAX_CONSTRUCT_IDS`; puro, sem DOM. |
| `apps/desktop/src/assets/tips/index.json` | Mantém as 8 dicas de IDE, sem alteração de formato. |
| `apps/desktop/src/assets/tips/syntax.json` | Metadados das 91 dicas de sintaxe. |
| `apps/desktop/src/assets/tips/snippets/*.fer` | Um programa Ferro válido por dica de sintaxe. |
| `apps/desktop/src/syntax-tips.ts` | Adaptador Vite que junta JSONs e snippets em `TipItem[]`. |
| `apps/desktop/src/tips-selection.ts` | Seleção aleatória, estado e persistência; puro, com `rng` injetável. |
| `apps/desktop/src/tips.ts` | Montagem do diálogo: abas, navegação, sorteio, renderização e botão de ajuda. |
| `apps/desktop/src/main.ts` | Passa `openHelp` para `mountTips`. |
| `apps/desktop/index.html` | Abas, botão “Sortear outra” e botão “Abrir ajuda”. |
| `apps/desktop/src/styles/dialogs.css` | Estilos das abas e do `<pre>` de código. |
| `apps/desktop/tests/*.test.mjs` | Testes de catálogo, cobertura, seleção e markup. |
| `crates/ferro-frontend/tests/tips_snippets.rs` | Compila todos os snippets com `lower`. |
| `docs/UX.md` | Registro do novo comportamento do F3. |

---

### Task 1: Tipos e lista canônica de construtos

**Files:**
- Create: `apps/desktop/src/tips-catalog.ts`
- Test: `apps/desktop/tests/tips-catalog.test.mjs`

**Interfaces:**
- Consumes: lista de 91 ids da seção “Cobertura de sintaxe” do spec.
- Produces:
  - `export type TipCategory = "ide" | "syntax"`
  - `export interface IdeTip { id: string; badge: string; title: string; shortcut: string; visual: string; description: string; category: "ide" }`
  - `export interface SyntaxTip { id: string; badge: string; title: string; visual: string; description: string; snippet: string; helpTopic?: string; covers: readonly string[]; category: "syntax" }`
  - `export type TipItem = IdeTip | SyntaxTip`
  - `export const SYNTAX_CONSTRUCT_IDS: readonly string[]`
  - `export type SyntaxConstructId = (typeof SYNTAX_CONSTRUCT_IDS)[number]`

- [ ] **Step 1: Escrever teste que falha para a lista canônica**

Em `apps/desktop/tests/tips-catalog.test.mjs`, importe `SYNTAX_CONSTRUCT_IDS` de `../src/tips-catalog.ts`. Copie os 91 ids exatos da seção “Cobertura de sintaxe” do spec para um array `EXPECTED`. Afirme:
- `SYNTAX_CONSTRUCT_IDS.length === 91`
- `new Set(SYNTAX_CONSTRUCT_IDS).size === SYNTAX_CONSTRUCT_IDS.length`
- para cada id em `EXPECTED`, `SYNTAX_CONSTRUCT_IDS.includes(id)`
- `SYNTAX_CONSTRUCT_IDS.every((id) => EXPECTED.includes(id))`

- [ ] **Step 2: Rodar o teste e confirmar a falha**

Run (em `apps/desktop`): `node --experimental-strip-types --test tests/tips-catalog.test.mjs`
Expected: FAIL com módulo/export não encontrado.

- [ ] **Step 3: Criar `tips-catalog.ts` com os tipos e a lista**

Declarar os tipos exatamente como na seção Interfaces. Colar os 91 ids do spec em `SYNTAX_CONSTRUCT_IDS`, na ordem em que aparecem, terminando com os 16 ids `stdlib.*`. Não adicionar lógica nem funções além das declaradas.

- [ ] **Step 4: Rodar o teste e confirmar a passagem**

Run (em `apps/desktop`): `node --experimental-strip-types --test tests/tips-catalog.test.mjs`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/tips-catalog.ts apps/desktop/tests/tips-catalog.test.mjs
git commit -m "feat(desktop): define catálogo canônico de sintaxe para dicas"
```

---

### Task 2: Dicas fundamentais e validação dos snippets

**Files:**
- Modify: `apps/desktop/tests/tips-catalog.test.mjs`
- Create: `apps/desktop/src/assets/tips/syntax.json`
- Create: `apps/desktop/src/assets/tips/snippets/*.fer` (60 arquivos desta task)
- Test: `crates/ferro-frontend/tests/tips_snippets.rs`

**Interfaces:**
- Consumes: `SyntaxTip`, `SYNTAX_CONSTRUCT_IDS` da Task 1.
- Produces: `syntax.json` com 60 itens válidos cobrindo fundamentos, tipos, E/S, expressões e controle; diretório `snippets/` com um `.fer` por item; teste Rust que compila qualquer arquivo adicionado ao diretório.

- [ ] **Step 1: Escrever o teste Rust que falha**

Criar `crates/ferro-frontend/tests/tips_snippets.rs`:
- usar `std::fs::read_dir` em `Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src/assets/tips/snippets")`;
- falhar se o diretório não existir;
- para cada arquivo `.fer`, ler o conteúdo e chamar `ferro_frontend::lower(&source)`;
- usar `expect` com o nome do arquivo no caso de erro;
- incluir um teste separado que afirme `count >= 60`.

- [ ] **Step 2: Rodar o teste e confirmar a falha**

Run: `cargo test -p ferro-frontend --test tips_snippets`
Expected: FAIL porque `snippets/` ainda não existe.

- [ ] **Step 3: Escrever os testes de catálogo para o primeiro bloco**

Acrescentar a `apps/desktop/tests/tips-catalog.test.mjs`:
- ler `src/assets/tips/syntax.json` com `JSON.parse(readFileSync(...))`;
- para cada item, afirmar `id`, `badge`, `title`, `description`, `snippet`, `covers` e `category === "syntax"`;
- afirmar que `snippet` termina em `.fer` e que `src/assets/tips/snippets/<snippet>` existe;
- afirmar que a união de `covers` contém os 60 ids dos grupos “Fundamentos e tipos”, “Entrada e saída”, “Expressões e operadores” e “Controle de fluxo” do spec;
- afirmar ids de dica únicos.

- [ ] **Step 4: Rodar o teste e confirmar a falha**

Run (em `apps/desktop`): `node --experimental-strip-types --test tests/tips-catalog.test.mjs`
Expected: FAIL porque `syntax.json` ainda não existe.

- [ ] **Step 5: Criar `syntax.json` e os 60 snippets**

Criar um item por construto dos quatro grupos, com pelo menos:
`id` (slug estável em português, por exemplo `literal-inteiro`), `badge` curto, `title`, `description` de 1–3 frases, `snippet` (nome do arquivo), `covers: [<id canônico>]`, `category: "syntax"` e `helpTopic` quando houver tópico correspondente. Use os HTMLs existentes em `help-assets/topicos/linguagem_ferro/` ou os ids `ferro:*` de `FERRO_HELP_TOPICS` como ajuda; ignore as entradas removidas de `UI.*` em `help-navigation.ts`. Cada `.fer` deve ser um programa completo com `funcao inicio()` e demonstrar apenas a construção da dica.

- [ ] **Step 6: Rodar os dois testes e confirmar a passagem**

Run (em `apps/desktop`): `node --experimental-strip-types --test tests/tips-catalog.test.mjs`
Run: `cargo test -p ferro-frontend --test tips_snippets`
Expected: PASS nos dois.

- [ ] **Step 7: Commit**

```bash
git add apps/desktop/src/assets/tips/syntax.json apps/desktop/src/assets/tips/snippets crates/ferro-frontend/tests/tips_snippets.rs apps/desktop/tests/tips-catalog.test.mjs
git commit -m "feat(desktop): adiciona dicas de fundamentos e valida snippets Ferro"
```

---

### Task 3: Completar cobertura e validar tópicos de ajuda

**Files:**
- Modify: `apps/desktop/src/assets/tips/syntax.json`
- Modify: `apps/desktop/src/assets/tips/snippets/*.fer`
- Modify: `apps/desktop/tests/tips-catalog.test.mjs`
- Modify: `apps/desktop/tests/proprietary-ui.test.mjs`

**Interfaces:**
- Consumes: catálogo e snippets da Task 2; `SYNTAX_CONSTRUCT_IDS` da Task 1.
- Produces: 91 dicas de sintaxe com cobertura exata; validação de `helpTopic`; teste de diretório de assets atualizado.

- [ ] **Step 1: Escrever testes que falham para cobertura completa**

Em `tips-catalog.test.mjs`, acrescentar:
- `syntax.length >= 91`;
- ids de dica únicos;
- `assert.deepEqual([...new Set(syntax.flatMap((t) => t.covers))].sort(), [...SYNTAX_CONSTRUCT_IDS].sort())`;
- nenhum `covers` com id fora de `SYNTAX_CONSTRUCT_IDS`;
- todo `helpTopic` pertence a um destes conjuntos: caminhos relativos existentes em `src/help-assets/topicos/**`, ids `ferro:*` de `FERRO_HELP_TOPICS`, ids `ferro-lib:<Modulo>` de `FERRO_STDLIB_MODULES`;
- as 16 dicas `stdlib.*` usam exatamente `ferro-lib:<Modulo>`.

Em `proprietary-ui.test.mjs`, trocar `assert.deepEqual(tipFiles, ["index.json"])` por uma asserção de que o diretório contém `index.json`, `syntax.json` e `snippets`, sem arquivos de imagem.

- [ ] **Step 2: Rodar os testes e confirmar a falha**

Run (em `apps/desktop`): `node --experimental-strip-types --test tests/tips-catalog.test.mjs tests/proprietary-ui.test.mjs`
Expected: FAIL por cobertura incompleta e pelo assertion antigo de diretório.

- [ ] **Step 3: Adicionar as 31 dicas restantes**

Completar `syntax.json` com os grupos “Itens, funções e tipos nomeados” (8), “Vetores” (7) e “Biblioteca padrão” (16), sempre com `covers` apontando para um id canônico ainda não usado. Para cada módulo de `FERRO_STDLIB_MODULES`, criar uma dica `stdlib.<Modulo>` com `helpTopic: "ferro-lib:<Modulo>"`. Criar o snippet `.fer` correspondente.

- [ ] **Step 4: Rodar os testes e confirmar a passagem**

Run (em `apps/desktop`): `node --experimental-strip-types --test tests/tips-catalog.test.mjs tests/proprietary-ui.test.mjs`
Run: `cargo test -p ferro-frontend --test tips_snippets`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/assets/tips apps/desktop/tests/tips-catalog.test.mjs apps/desktop/tests/proprietary-ui.test.mjs
git commit -m "feat(desktop): cobre toda a sintaxe Ferro nas dicas"
```

---

### Task 4: Seleção aleatória e estado persistido

**Files:**
- Create: `apps/desktop/src/tips-selection.ts`
- Test: `apps/desktop/tests/tips-selection.test.mjs`

**Interfaces:**
- Consumes: `TipCategory`, `TipItem` da Task 1.
- Produces:
  - `export interface TipState { seen: string[]; recent: string[]; lastId: string | null }`
  - `export interface TipsStateV1 { category: TipCategory; syntax: TipState; ide: TipState }`
  - `export function emptyTipsState(): TipsStateV1`
  - `export function loadTipsState(raw: string | null, idsByCategory: Record<TipCategory, readonly string[]>): TipsStateV1`
  - `export function saveTipsState(state: TipsStateV1): string`
  - `export function setTipsCategory(state: TipsStateV1, category: TipCategory): TipsStateV1`
  - `export function pickRandomTip(items: readonly TipItem[], state: TipsStateV1, rng?: () => number): { tip: TipItem; state: TipsStateV1 }`

- [ ] **Step 1: Escrever testes que falham para o estado**

Em `apps/desktop/tests/tips-selection.test.mjs`:
- `loadTipsState(null, ids)` e `loadTipsState("{", ids)` devolvem `emptyTipsState()`;
- com estado válido, mas `category: "bogus"`, a categoria vira `syntax`;
- ids em `seen`/`recent`/`lastId` que não estão em `idsByCategory` são removidos;
- `saveTipsState(emptyTipsState())` produz JSON que `loadTipsState` reconstrói;
- `setTipsCategory(state, "ide")` troca apenas `category`.

- [ ] **Step 2: Rodar o teste e confirmar a falha**

Run (em `apps/desktop`): `node --experimental-strip-types --test tests/tips-selection.test.mjs`
Expected: FAIL com módulo não encontrado.

- [ ] **Step 3: Escrever testes que falham para o sorteio**

No mesmo arquivo, com `rng: () => 0` e três itens `a`, `b`, `c`:
- estado inicial escolhe `a`;
- com `lastId: "a"`, não escolhe `a`;
- com `recent: ["a", "b"]` e `lastId: "c"`, escolhe `a` (relaxa `recent` quando não há elegíveis);
- com `seen: ["a","b","c"]`, `recent: []`, escolhe `a` e o novo `seen` é `["a"]`;
- com `seen: ["a"]`, escolhe `b` (prefere não vistos);
- o estado devolvido contém o escolhido em `seen`, `recent` e `lastId`.

- [ ] **Step 4: Rodar o teste e confirmar a falha**

Run (em `apps/desktop`): `node --experimental-strip-types --test tests/tips-selection.test.mjs`
Expected: FAIL.

- [ ] **Step 5: Implementar `tips-selection.ts`**

Seguir as regras do spec:
- `emptyTipsState()` usa `category: "syntax"`;
- `loadTipsState` usa `JSON.parse` em `try/catch`, normaliza arrays e filtra ids desconhecidos;
- `pickRandomTip` filtra `items` por `state.category`, exclui `recent` e `lastId`, prefere itens fora de `seen`; se não houver preferidos, escolhe entre os elegíveis e reinicia `seen` para `[tip.id]`; se não houver elegíveis, relaxa `recent` e depois `lastId`;
- o índice escolhido é `Math.floor(rng() * candidates.length)`, com `rng` padrão `Math.random`;
- nunca mutar o estado recebido.

- [ ] **Step 6: Rodar os testes e confirmar a passagem**

Run (em `apps/desktop`): `node --experimental-strip-types --test tests/tips-selection.test.mjs`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add apps/desktop/src/tips-selection.ts apps/desktop/tests/tips-selection.test.mjs
git commit -m "feat(desktop): sortea dicas sem repetir recentes"
```

---

### Task 5: Adaptador Vite e integração no diálogo

**Files:**
- Create: `apps/desktop/src/syntax-tips.ts`
- Create: `apps/desktop/tests/tips-dialog.test.mjs`
- Modify: `apps/desktop/index.html`
- Modify: `apps/desktop/src/styles/dialogs.css`
- Modify: `apps/desktop/src/tips.ts`
- Modify: `apps/desktop/src/main.ts`

**Interfaces:**
- Consumes: `TipItem`, `TipCategory` da Task 1; `TIP_ITEMS` e `TIP_IDS_BY_CATEGORY` deste adaptador; funções da Task 4; `tokenizeFerroCode` de `help-navigation.ts`; `openHelp` já disponível em `main.ts`.
- Produces:
  - `export const TIP_ITEMS: readonly TipItem[]`
  - `export const TIP_IDS_BY_CATEGORY: Record<TipCategory, readonly string[]>`
  - `export function mountTips(toggleTheme: () => void, openHelp?: (topicId?: string) => void): { open: () => void }`
  - estado em `localStorage` sob `ferro.tips.state.v1`. O adaptador não é importado por testes Node porque usa `import.meta.glob`.

- [ ] **Step 1: Escrever teste de markup e ligações que falha**

Em `apps/desktop/tests/tips-dialog.test.mjs`, ler `index.html`, `src/tips.ts`, `src/main.ts` e `src/styles/dialogs.css` como texto. Afirmar:
- `index.html` contém `class="tips-tabs"`, `data-tips-category="syntax"`, `data-tips-category="ide"`, `id="tips-random"` e `id="tips-help"`;
- `tips.ts` contém `pickRandomTip`, `TIP_ITEMS`, `loadTipsState`, `saveTipsState` e `ferro.tips.state.v1`;
- `tips.ts` chama `pickRandomTip` dentro de `open()`;
- `main.ts` chama `mountTips(` com dois argumentos e passa `openHelp`;
- `dialogs.css` contém `.tips-tabs` e `.tip-code-preview`.

- [ ] **Step 2: Rodar o teste e confirmar a falha**

Run (em `apps/desktop`): `node --experimental-strip-types --test tests/tips-dialog.test.mjs`
Expected: FAIL.

- [ ] **Step 3: Criar o adaptador `syntax-tips.ts`**

Importar `index.json` e `syntax.json` e carregar snippets com:
`import.meta.glob<string>("./assets/tips/snippets/*.fer", { eager: true, query: "?raw", import: "default" })`.
Mapear a chave para o nome do arquivo (`snippet`), converter itens para `TipItem[]` com `category` explícita e exportar `TIP_ITEMS` e `TIP_IDS_BY_CATEGORY`. Em desenvolvimento, lançar erro se um `snippet` não existir no glob.

- [ ] **Step 4: Atualizar markup e estilos**

Em `index.html`, inserir antes de `.tips-meta` o `div.tips-tabs` com `role="tablist"` e os dois botões `role="tab"` (`aria-selected` inicial `true` em Sintaxe). Em `.tips-actions`, adicionar `#tips-random` e `#tips-help` (`hidden` inicialmente). Em `dialogs.css`, aumentar `#tips` para `min(720px, calc(100% - 24px))`, estilizar `.tips-tabs`, `.tip-code-preview` com `overflow-x: auto`, e replicar as cores `.hl-*` de `panels.css` sob `.tip-code-preview`.

- [ ] **Step 5: Integrar `tips.ts`**

Mudar a assinatura para `mountTips(toggleTheme: () => void, openHelp?: (topicId?: string) => void)`. Usar `TIP_ITEMS`, `TIP_IDS_BY_CATEGORY`, `loadTipsState`, `saveTipsState`, `setTipsCategory` e `pickRandomTip`. `open()` deve sortear na categoria atual antes de `dialog.showModal()`. Botões de aba trocam categoria e sorteiam; `#tips-random` sortea; `←`/`→` mantêm a navegação sequencial na categoria. Para dicas `ide`, manter `renderTipVisual(tip.visual)`; para `syntax`, renderizar `<pre class="tip-code-preview"><code>` com `tokenizeFerroCode(snippet.trimEnd())`, sem `innerHTML`. `#tips-help` aparece só com `helpTopic`; ao clicar, fechar o diálogo e chamar `openHelp(topicId)`. Gravar estado com `try/catch`, preservando o padrão da chave de startup.

- [ ] **Step 6: Passar `openHelp` em `main.ts`**

Trocar a chamada `mountTips(() => { ... })` por `mountTips(() => { ... }, (topicId) => { void openHelp(topicId); })`, mantendo o fechamento do diálogo ao trocar tema.

- [ ] **Step 7: Rodar testes e build**

Run (em `apps/desktop`): `node --experimental-strip-types --test tests/tips-dialog.test.mjs`
Run (em `apps/desktop`): `npm test && npm run build`
Expected: PASS.

- [ ] **Step 8: Commit**

```bash
git add apps/desktop/index.html apps/desktop/src/styles/dialogs.css apps/desktop/src/tips.ts apps/desktop/src/main.ts apps/desktop/src/syntax-tips.ts apps/desktop/tests/tips-dialog.test.mjs
git commit -m "feat(desktop): mostra dicas sorteadas com categoria de sintaxe"
```

---

### Task 6: Documentação e verificação final

**Files:**
- Modify: `docs/UX.md`

**Interfaces:**
- Consumes: comportamento entregue pelas Tasks 1–5.
- Produces: documentação atualizada e verificação completa.

- [ ] **Step 1: Atualizar `docs/UX.md`**

Acrescentar uma linha descrevendo que F3 abre uma dica aleatória, com abas `Sintaxe | IDE`, botão “Sortear outra” e botão “Abrir ajuda” nas dicas de sintaxe.

- [ ] **Step 2: Rodar a verificação completa**

Run (em `apps/desktop`): `npm test && npm run build`
Run: `cargo test -p ferro-frontend`
Run: `git status --short`
Expected: testes e build PASS; `apps/desktop/package-lock.json` permanece como estava no início; nenhum artefativo inesperado.

- [ ] **Step 3: Commit**

```bash
git add docs/UX.md
git commit -m "docs: documenta dicas sorteadas de sintaxe no desktop"
```
