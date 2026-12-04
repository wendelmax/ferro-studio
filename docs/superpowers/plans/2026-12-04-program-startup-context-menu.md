# Configurar projeto de partida pelo projeto: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Tirar os controles duplicados de execução e o seletor global do Explorador, mantendo a configuração do projeto de partida no menu do próprio projeto.

**Architecture:** `workspaceContextMenuEntries` oferece “Definir como projeto de partida” somente a projetos executáveis não iniciais quando há callback. `workspace/explorer.ts` conecta a ação a `api.setProgramaInitial`, remove o seletor e os botões de execução, e mantém a lista de projetos fechados. O comando global “Executar” segue usando o manifesto.

**Tech Stack:** TypeScript, HTML, Node.js test runner, Tauri API existente.

**Spec:** `docs/superpowers/specs/2026-12-04-program-startup-context-menu-design.md`

## Global Constraints

- Não alterar o formato do manifesto `.programa`.
- Bibliotecas não podem ser o projeto de partida.
- Manter “Executar” no topo e “Mostrar projeto fechado” funcional.
- Interceptar botão direito apenas quando existir ação contextual útil.

## Review Focus

- Bibliotecas não recebem a ação de projeto de partida — teste de menu de contexto.
- Projeto já inicial não recebe ação redundante — teste de menu de contexto.
- Projeto executável elegível recebe a ação quando callback disponível — teste de menu de contexto.
- Callback ausente não produz menu vazio — teste de menu de contexto.
- A lista de projetos fechados continua no Explorador — teste de estrutura do diálogo e revisão do renderizador.

---

### Task 1: Mover a configuração de partida para o menu do projeto

**Files:**
- Modify: `apps/desktop/src/workspace/context-menu.ts`
- Modify: `apps/desktop/src/workspace/explorer.ts`
- Modify: `apps/desktop/index.html`
- Modify: `apps/desktop/src/main.ts`
- Modify: `apps/desktop/src/files/workspace-files-shell.ts`
- Test: `apps/desktop/tests/workspace-context-menu.test.mjs`
- Test: `apps/desktop/tests/workspace-explorer.test.mjs`

**Interfaces:**
- Produces optional `WorkspaceContextActions.setInitial: () => unknown`.
- Consumes existing `api.setProgramaInitial(workspaceId, projectKey)`.

- [ ] **Step 1: Add failing menu tests** for an eligible non-initial executable project, a library, an already initial project, and missing callback.
- [ ] **Step 2: Run the focused test file** with `node --experimental-strip-types --test apps/desktop/tests/workspace-context-menu.test.mjs`; expect the new eligibility assertions to fail.
- [ ] **Step 3: Implement the conditional context action** in `workspace/context-menu.ts` and connect it in `workspace/explorer.ts` to `api.setProgramaInitial` through `updatePrograma`.
- [ ] **Step 4: Remove the start selector and duplicate execution controls** from `index.html`, their handlers and availability plumbing from Explorer/main/files shell, and leave the closed-project selector rendered when needed.
- [ ] **Step 5: Add Explorer regression assertions** for the removed controls, retained closed-project selector, and the global run command.
- [ ] **Step 6: Run focused tests, the full desktop test suite, and `npm run build`** from `apps/desktop`; expect all to pass.
- [ ] **Step 7: Review `git diff --check` and commit** as `fix(explorer): move startup selection to project menu`.
