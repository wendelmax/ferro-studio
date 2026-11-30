# Fechar trabalho e salvamento automático — Plano de implementação

> **Para agentes executores:** usar a subskill `superpowers:executing-plans` para executar este plano tarefa por tarefa.

**Objetivo:** adicionar autosave padrão e comandos para fechar o trabalho aberto sem perder alterações.

**Arquitetura:** O editor agenda um salvamento após 1 segundo sem alterações para abas com caminho conhecido. A shell do Explorador coordenará o fechamento da raiz, a gravação de abas vinculadas, a remoção dessas abas e a limpeza da restauração automática. Os comandos serão acessíveis pela paleta de comandos, conforme o tipo de trabalho aberto.

**Stack:** TypeScript, CodeMirror, Tauri e Rust.

**Especificação:** `docs/superpowers/specs/2026-11-30-close-work-autosave-design.md`.

## Restrições globais

- A IDE mantém uma única raiz de trabalho aberta.
- Autosave padrão após 1 segundo de pausa, somente para arquivos com destino conhecido.
- Arquivos sem destino exigem “Salvar como” antes de fechar; falha de gravação mantém o trabalho aberto.
- Fechar o trabalho remove abas ligadas à raiz, preserva abas externas e limpa a preferência de restauração.
- Não adicionar dependências.
- Não adicionar nem executar testes sem solicitação do usuário.

## Foco de revisão

- Edição muda de aba durante o debounce: salvar o documento editado, sem gravar o conteúdo da aba atualmente ativa no arquivo errado.
- Falha no autosave ou no salvamento de fechamento: manter a aba e o trabalho abertos e informar erro.
- Documento novo sem caminho: pedir um destino antes de fechar; cancelar mantém tudo aberto.
- Aba de arquivo externo aberta junto ao trabalho: preservá-la ao fechar o trabalho.
- Inicialização depois de fechar: não restaurar a última raiz fechada.

---

### Task 1: Autosave por aba

**Arquivos:**
- Criar `apps/desktop/src/editor/auto-save.ts` para agendar, cancelar e descarregar salvamentos por id de aba.
- Modificar `apps/desktop/src/editor/update-controller.ts` para notificar autosave apenas em alterações de documento.
- Modificar `apps/desktop/src/files/io.ts` para gravar uma aba específica usando seu estado salvo, sem abrir diálogo quando já há destino.
- Modificar `apps/desktop/src/main.ts` para conectar o autosave à persistência existente.

**Interface:** `createAutoSave({ saveTab, delayMs })` agenda `saveTab(tabId)` por 1000 ms, substitui o timer anterior da mesma aba, permite `flush(tabId)` antes do fechamento e cancela timers de abas removidas.

- [ ] Implementar o controlador com timer por id, debounce de 1000 ms e `flush` aguardável.
- [ ] Estender o caminho de gravação de `io.ts` para aceitar aba e conteúdo daquela aba; documentos sem caminho não são autosalvos.
- [ ] Conectar o aviso de mudança de documento e configurar o autosave na montagem do editor.
- [ ] Confirmar por inspeção que troca de aba não troca o destino nem o conteúdo do salvamento agendado.

### Task 2: Encerramento do trabalho na sessão Tauri

**Arquivos:**
- Modificar `apps/desktop/src-tauri/src/workspace.rs` para encerrar o id de workspace ativo e limpar `last-workspace.json`.
- Modificar `apps/desktop/src-tauri/src/lib.rs` para registrar o comando Tauri.
- Modificar `apps/desktop/src/api.ts` para expor a chamada tipada.

**Interface:** comando `workspace_close(workspace_id: String) -> Result<(), String>` remove a raiz daquela sessão e limpa a preferência de restauração somente se ela apontar para essa raiz.

- [ ] Implementar remoção dos mapas de id/raiz/diretório sob o lock da sessão.
- [ ] Implementar limpeza segura da preferência da raiz fechada e registrar a invocação.
- [ ] Expor `closeWorkspace(workspaceId)` na API TypeScript.
- [ ] Confirmar por inspeção o retorno sem erro quando não há preferência salva e o erro visível quando a limpeza falha.

### Task 3: Comandos para fechar pasta, projeto, workspace e solução

**Arquivos:**
- Modificar `apps/desktop/src/workspace/explorer.ts` para identificar a raiz atual, salvar/fechar suas abas e limpar o estado visual.
- Modificar `apps/desktop/src/files/workspace-files-shell.ts` para fornecer a dependência de fechamento.
- Modificar `apps/desktop/src/command-palette.ts` e `apps/desktop/src/commands/ide-shortcuts.ts` para publicar ações contextuais na paleta.
- Modificar `apps/desktop/src/main.ts` para ligar os comandos à shell de arquivos e à coleção de abas.

**Interface:** `workspaceExplorer.close()` descarrega autosave e grava as abas do workspace aberto; se alguma aba não tiver caminho, pede “Salvar como”; ao sucesso fecha apenas abas com o id daquele workspace, chama `closeWorkspace`, limpa a raiz e mantém abas externas. A paleta expõe “Fechar pasta” ou “Fechar projeto” conforme o trabalho, além de “Fechar workspace” e “Fechar solução”; todos atuam sobre a raiz única suportada hoje.

- [ ] Implementar fechamento sequencial com parada no primeiro cancelamento ou erro, sem remover abas antes de todos os salvamentos concluírem.
- [ ] Preservar abas fora do workspace e cancelar timers das abas removidas.
- [ ] Adicionar comandos contextuais e desabilitá-los quando não houver trabalho aberto ou enquanto ele estiver carregando.
- [ ] Confirmar por inspeção que a raiz fechada não é restaurada no próximo início e que as ações não apagam arquivos em disco.
