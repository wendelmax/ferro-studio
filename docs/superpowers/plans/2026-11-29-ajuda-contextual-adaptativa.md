# Plano: ajuda contextual adaptativa

## Mapa dos arquivos da primeira entrega

- `apps/desktop/src/contextual-guidance.ts`: níveis, persistência e ações para
  dispensar/restaurar dicas.
- `apps/desktop/index.html`: seletor em Configurações e blocos do empty state.
- `apps/desktop/src/main.ts`: conecta preferências, Configurações e Explorador.
- `apps/desktop/src/files/workspace-files-shell.ts` e
  `apps/desktop/src/workspace/explorer.ts`: injeta o estado e aplica nível,
  visibilidade e dispensa ao renderizar a árvore.
- `apps/desktop/src/styles/shell.css`: apresentação compacta e alinhada aos
  tokens existentes.

## Fase 1 — preferência e dica do Explorador (issue #343)

1. Criar a persistência tipada dos níveis `complete`, `reduced` e `off`, com
   fallback para Complete quando o armazenamento está indisponível ou inválido.
2. Criar Configurações para escolher o nível e restaurar as dicas dispensadas.
3. Separar o estado essencial “Nenhum projeto aberto” da explicação contextual
   e do atalho opcional do Explorador.
4. Manter os botões Abrir pasta/Novo projeto sempre operacionais e acessíveis.
5. Persistir dispensa da dica do Explorador e permitir restaurá-la.
6. Rodar `npm run build` e `git diff --check` no frontend. Não mexer nos testes
   nesta sessão por instrução do ambiente; registrar isso na descrição do PR.

## Fases seguintes

- **Fase 2:** issue #346 explica o estado vazio de Testes por nível de ajuda.
  A `main` atual já oferece Começar e Aprender na aba inicial; não duplicar esse
  onboarding com outro walkthrough. Revisar lacunas específicas remanescentes
  nos estados vazios de Depuração.
- **Fase 3:** issue #351 cobre apresentações didáticas por código de diagnóstico
  Ferro, mantendo mensagem original e localização no editor. Diagnósticos de
  `rustc` ficam técnicos até uma etapa específica.
- **Fase 4:** issue #354 suprime o CTA “Ver exercícios” após seu uso, mantendo
  a explicação e oferecendo restauração em Configurações. Não usar sucessos de
  execução para suprimir erros ou explicações de diagnóstico.
- **Fase 5:** issue #356 revisa acessibilidade e larguras estreitas dos estados
  adaptativos; corrigir as lacunas encontradas antes de encerrar o plano.

## Entrega

Manter a branch associada à issue #343, enviar commits convencionais, atualizar
o PR em rascunho, validar build/diff e marcar pronto quando a primeira fase
estiver revisável.
