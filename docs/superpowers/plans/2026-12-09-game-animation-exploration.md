# Animações por quadros em jogos — Plano de implementação

> Execução em tarefas pequenas, com testes primeiro. A prévia é transitória e não altera o formato de cena.

**Objetivo:** prototipar sequência de imagens, duração por quadro, loop e reprodução no editor; documentar a arquitetura atual e recomendação para implementação futura.

**Arquitetura:** modelo puro de timeline e limites em módulo TypeScript; diálogo acessível no editor de cenas com arquivos `File`/URLs temporárias e Canvas; exemplo Ferro separado para playback no ciclo do jogo; documento comparativo sem persistência.

**Restrições:** sem dependências novas, sem mudanças em `.cena`/`.projeto`, orçamento máximo do protótipo de 120 quadros/16 Mpx RGBA, preservar projeto e arquivos originais.

## Tarefa 1 — Modelo de tempo e limites

Arquivos: criar `apps/desktop/src/designer/animation-sequence.ts`; criar `apps/desktop/tests/animation-sequence.test.mjs`.

- [x] Escrever testes para avanço com duração variável, parada no fim quando loop falso, retorno circular quando loop verdadeiro e orçamento de sequência.
- [x] Rodar os testes e confirmar falhas esperadas.
- [x] Implementar modelo sem dependências.
- [x] Rodar testes e confirmar passagem.

## Tarefa 2 — Protótipo no editor de cenas

Arquivos: criar `apps/desktop/src/designer/animation-preview.ts`; modificar `apps/desktop/index.html`, `apps/desktop/src/main.ts`, `apps/desktop/src/designer/designer-shell.ts`, `apps/desktop/src/styles/designer.css`.

- [x] Escrever testes de integração para importar sequência e limpar URL ao fechar/trocar sequência.
- [x] Confirmar falha esperada.
- [x] Implementar diálogo com seleção múltipla, duração individual, loop, play/pause, quadro anterior/próximo e reiniciar; rejeitar limites excedidos com mensagem acessível.
- [x] Rodar testes direcionados e lint.

## Tarefa 3 — Demonstração de jogo e relatório técnico

Arquivos: adicionar exemplo Ferro de animação controlada pelo ciclo de jogo; criar teste demonstrando quadros distintos; completar documento de pesquisa com APIs e lacuna Web.

- [x] Criar exemplo com frameIndex/tempo no estado; pausa conserva estado, reinício zera quadro/tempo.
- [x] Testar compilação do exemplo no runtime VM e verificar assets do projeto.
- [x] Concluir comparação GIF/spritesheet/recurso `.anim`, exportação VM/Rust/WASM e orçamento explícito.

## Tarefa 4 — Verificação e PR

- [ ] Rodar testes da IDE e crates alterados, `npm run lint`, `npm run build`, `cargo fmt --all --check`, `git diff --check` (5 testes focados, lint, build, fmt passaram; suíte desktop ampla tem 2 falhas preexistentes a investigar).
- [ ] Revisar escopo, pedir revisão independente e corrigir findings.
- [ ] Commitar, abrir PR com `Closes #594`, corrigir CI e mesclar por squash quando verde.
