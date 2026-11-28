# Home como guia do workbench — plano de implementação

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Exibir a Home dentro do workbench da IDE como conteúdo da guia Início, preservando a moldura e as áreas persistentes da IDE.

**Architecture:** Manter `homeId` como identidade virtual fora da coleção de documentos. Colocar o conteúdo Home dentro de `.workspace`, ao lado da superfície dos documentos, e coordenar visibilidade a partir do ativador de abas. A superfície de documentos será agrupada para alternar entre editor e Home sem afetar a faixa de abas nem a barra lateral da IDE.

**Tech Stack:** HTML, CSS, TypeScript, Tauri webview.

**Spec:** `docs/superpowers/specs/2026-11-28-home-as-workbench-tab-design.md`

## Global Constraints

- Home não é um documento editável e não participa da coleção `Tab`.
- O clique em Início e o atalho existente continuam selecionando Home.
- Ajuda permanece no fluxo atual, fora desta mudança.
- A troca para Home preserva os estados dos documentos abertos.
- Não alterar conteúdo nem comportamento das ações existentes na Home.

## Review Focus

- Inicialização sem documentos: Home aparece dentro do workbench com a moldura completa da IDE.
- Alternância Home/arquivo: documentos mantêm conteúdo e seleção, e cada superfície tem somente seu conteúdo visível.
- Fechamento do último documento: ativa Home sem esconder a barra de abas ou a IDE.
- Ajuda selecionada a partir de Home: continua abrindo e retornando conforme o fluxo atual.
- Reflow da Home com explorador aberto e em janela estreita: conteúdo não deve escapar nem ocultar ações essenciais.

---

### Task 1: Mover Home para a área central do workbench

**Files:**
- Modify: `apps/desktop/index.html`
- Modify: `apps/desktop/src/state/tab-activation-shell.ts`
- Modify: `apps/desktop/src/styles/home.css`
- Modify: `apps/desktop/src/styles/shell.css`
- Modify: `apps/desktop/src/styles/editor.css`
- Modify: `apps/desktop/src/main.ts`

**Interfaces:**
- Consumes: `homeId`, `helpId`, `Tab | undefined` e o `setPageVisibility(id, tab)` chamado pelo ativador.
- Produces: `#home` dentro de `.workspace`, e um contêiner `#document-workbench` envolvendo as superfícies específicas de documento.

- [x] **Step 1: Reorganizar o HTML sem alterar os IDs das ações da Home**

Mover o conteúdo de `#home` de seu `<main>` independente para `.workspace`, imediatamente após `#tabs`. Torná-lo uma seção com `tabindex="-1"`. Agrupar a navegação de comparação, a barra do designer e `.editor-area` dentro de `#document-workbench`. Remover o botão Home “Voltar ao Editor”; manter o botão equivalente da Ajuda.

- [x] **Step 2: Atualizar as referências ao botão Home removido**

Em `main.ts`, deixar o botão `help-back-editor` ligado a `returnToEditor` sem depender de `home-return-editor`.

- [x] **Step 3: Alternar as superfícies sem esconder o shell da IDE**

Em `tab-activation-shell.ts`, mostrar `#code` quando a identidade ativa for Home ou um documento; esconder `#home` e mostrar `#document-workbench` para documentos; mostrar `#home` e esconder `#document-workbench` para Home. Preservar a regra de que Ajuda esconde `#code`. Manter intactas as atualizações de estado e o cancelamento de prévia no ativador.

- [x] **Step 4: Ajustar o layout da Home no workbench**

Em `home.css`, preservar o grid e os limites de rolagem, permitindo que a Home ocupe o espaço restante abaixo da faixa de abas; usar uma consulta de contêiner para empilhar o conteúdo quando a largura real do workbench for estreita. Em `editor.css`, fazer `#document-workbench` ocupar o espaço restante. Em `shell.css`, preservar o seletor que oculta o contexto da barra de título somente quando `#code` está oculto para Ajuda.

- [ ] **Step 5: Conferir manualmente a navegação principal**

Iniciar a IDE, alternar entre Início e um arquivo, fechar o último documento, abrir Ajuda e retornar ao documento. Confirmar que barra de título, barra de atividades, explorador e faixa de abas continuam montados e que o conteúdo Home não aparece junto do editor.

### Task 2: Completar semântica de título e foco da guia Início

**Files:**
- Modify: `apps/desktop/src/state/tabs-view.ts`

**Interfaces:**
- Consumes: `activeId`, `homeId`, `helpId` e a superfície `#home` focável montada pela Task 1.
- Produces: título de janela `Início — Ferro Studio` quando Home está ativa, mantendo o foco acessível no conteúdo Home.

- [x] **Step 1: Definir o título da janela para Home**

Atualizar `createTabsView.render()` para usar `Início` quando `activeId === homeId`, e continuar usando os títulos atuais de arquivo e Ajuda.

- [ ] **Step 2: Conferir foco e visibilidade acessível**

O foco programático existente em `#home` deve continuar funcionando após a mudança de estrutura. Com Home ativa, confirmar que o foco vai para `#home`; com documento ativo, a Home fica oculta e não recebe foco; com Ajuda ativa, o fluxo atual permanece.

## Verificação

- `git diff --check`
- Verificação manual dos cinco cenários listados em Review Focus.
- Nenhum teste automatizado será adicionado ou executado nesta mudança.
