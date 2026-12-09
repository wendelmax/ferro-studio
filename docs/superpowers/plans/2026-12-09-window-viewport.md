# Prévia de tamanhos de janela — Plano de Implementação

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Adicionar presets e dimensão customizada ao designer de janelas, com preview em Editar/Executar e navegação de overflow, sem editar o `.design`.

**Architecture:** Adicionar dimensão raiz opcional ao `buildCanvasModel`; criar um módulo focado para presets, validação e cálculo de overflow; manter tamanho por aba no `designer-shell`; encaminhar o mesmo estado ao canvas e à execução ao vivo. Detectar overflow no DOM renderizado e expor os itens como ações que selecionam o nó correspondente.

**Tech Stack:** TypeScript, DOM, Node test runner, modelo compartilhado `apps/shared/designer/canvas-model.ts`, renderer existente do designer.

**Spec:** `docs/superpowers/specs/2026-12-09-window-viewport-design.md`

## Global Constraints

- A escolha da prévia nunca altera o texto `.design`.
- Dimensão customizada aceita somente inteiros de 1 a 4096.
- Usar o mesmo tamanho lógico nos modos Editar e Executar.
- Não simular âncoras ou responsividade ausentes do gerador/runtime.
- Nenhuma dependência nova.

## Review Focus

- Valores vazios, decimais, negativos e acima de 4096 não substituem o preview válido; testar a validação.
- Uma janela/documento inválido ou sem nó visual não causa falha durante o cálculo de overflow; testar lista vazia.
- Um controle totalmente fora ou parcialmente recortado da janela é listado uma vez; testar limites geométricos.
- Trocar de aba não transfere tamanho customizado entre documentos; testar identidade por id.
- O modo Executar usa a mesma dimensão e continua acionando eventos; testar model size e callback live.

---

### Task 1: Presets, dimensões e overflow geométrico

**Files:**
- Create: `apps/desktop/src/designer/window-viewport.ts`
- Modify: `apps/shared/designer/canvas-model.ts`
- Test: `apps/desktop/tests/window-viewport.test.mjs`
- Test: `apps/desktop/tests/designer-canvas-model.test.mjs`

**Interfaces:** `window-viewport.ts` exporta `PREVIEW_PRESETS`, `parseCustomPreviewSize(width, height)`, `findOverflowingControls(windowBounds, controls)` e os tipos `PreviewSize`, `OverflowControl`. `buildCanvasModel` recebe um último argumento opcional `previewSize` e o aplica apenas ao estilo de `window`.

- [x] **Step 1: Escrever testes falhos** para presets, dimensões válidas/inválidas, overflow completo/parcial e tamanho raiz sobrescrito sem mutar `DesignNode`.
- [x] **Step 2: Rodar** `node --experimental-strip-types --test tests/window-viewport.test.mjs tests/designer-canvas-model.test.mjs`; confirmar falhas pela API ausente.
- [x] **Step 3: Implementar** modelo puro e sobrescrita não mutante de `CanvasModel.window.style.width/height`.
- [x] **Step 4: Rodar** os testes de novo; todos passam.

### Task 2: Estado da prévia na shell e modo ao vivo

**Files:**
- Modify: `apps/desktop/src/designer/designer-shell.ts`
- Modify: `apps/desktop/src/designer/live-run.ts`
- Modify: `apps/desktop/src/main.ts`
- Test: `apps/desktop/tests/designer-shell.test.mjs`
- Test: `apps/desktop/tests/designer-live.test.mjs`

**Interfaces:** `DesignerShellDependencies.preview` fornece select, campos customizados, rótulo de dimensões e contêiner de overflow. `canvasResources()` inclui `previewSize`. Tamanho fica em `Map<tabId, PreviewSelection>` e o render de edição/live recebe a dimensão resolvida da aba ativa.

- [x] **Step 1: Escrever teste falho** para selecionar preset, alterar tamanho mostrado sem chamar `replaceSource`, preservar dimensões independentes por aba e encaminhar tamanho ao preview ao vivo.
- [x] **Step 2: Rodar** `node --experimental-strip-types --test tests/designer-shell.test.mjs tests/designer-live-run.test.mjs`; confirmar falha esperada.
- [x] **Step 3: Implementar** estado por aba, validação e passagem da dimensão ao modelo usado pelos dois modos.
- [x] **Step 4: Rodar** os testes novamente; confirmar preview não persistido e sincronizado.

### Task 3: Controles acessíveis e navegação de overflow

**Files:**
- Modify: `apps/desktop/index.html`
- Modify: `apps/desktop/src/main.ts`
- Modify: `apps/desktop/src/designer/designer-shell.ts`
- Modify: `apps/desktop/src/styles/designer.css`
- Test: `apps/desktop/tests/designer-shell.test.mjs`
- Test: `apps/desktop/tests/designer-canvas-model.test.mjs`

**Interfaces:** a shell mede elementos `[data-path]` no `.design-window`, produz `OverflowControl[]` e desenha uma lista de botões; cada botão chama seleção de caminho no designer e revela o painel de propriedades. A lista é limpa em `Original` sem overflow e quando a aba muda.

- [x] **Step 1: Escrever teste falho** para lista de overflow incluindo um controle selecionável, mensagem de limites de layout e limpeza após voltar ao original.
- [x] **Step 2: Rodar** os testes de shell e overflow e confirmar a falha esperada.
- [x] **Step 3: Implementar** controles de viewport e lista de overflow com semântica teclado/leitor de tela.
- [x] **Step 4: Rodar** os testes e `npm run lint`; confirmar que os controles não marcam o documento como editado.

### Task 4: Verificação completa e PR

**Files:** apenas os arquivos listados nas tarefas acima e documentos de plano/spec.

- [x] **Step 1:** rodar `npm test`, `npm run build`, `npm run lint` em `apps/desktop`.
- [ ] **Step 2:** rodar `cargo fmt --all --check`, caso a checagem do workspace exija ferramentas Rust.
- [x] **Step 3:** conferir `git diff --check`, revisar escopo e solicitar revisão independente.
- [ ] **Step 4:** commitar, publicar `issue/595`, abrir PR com `Closes #595`; corrigir CI e fazer squash merge quando verde.
