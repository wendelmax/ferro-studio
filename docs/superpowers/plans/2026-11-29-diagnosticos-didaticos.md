# Plano: diagnósticos didáticos

## Issue #351

1. Criar um catálogo de explicações por código estável de diagnóstico Ferro.
2. Adaptar o painel Mensagens nos níveis Complete, Reduced e Off.
3. Preservar a mensagem técnica, ajuda existente, severidade e navegação à origem.
4. Não adaptar `rustc` nem inventar orientação para códigos sem catálogo.
5. Atualizar esta etapa do plano de UX adaptativa.
6. Validar build do frontend e `git diff --check`; o CI do PR executa os testes.

## Revisão

- Conferir especificamente que nível Off e diagnósticos desconhecidos não
  acrescentam texto, e que alternar o nível redesenha o painel aberto.
