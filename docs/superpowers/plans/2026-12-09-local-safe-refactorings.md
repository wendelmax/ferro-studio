# Refatorações locais seguras — plano de implementação

> Execução autorizada pelo usuário para a issue #590.

**Objetivo:** oferecer extração segura de expressões para variáveis e de instruções simples para funções, com prévia e aplicação transacional.

**Arquitetura:** o `ferro-service` analisa HIR tipada, limita as ações a formas comprovadamente seguras e retorna edição UTF-16 mais prévia. O frontend solicita essa prévia, descarta resultados obsoletos e aplica a transação somente após confirmação.

**Tecnologias:** Rust, `ferro-hir`, frontend TypeScript, CodeMirror, Tauri.

**Restrições globais:** sem mudança de APIs públicas Ferro; nunca aplicar se fonte/aba mudou; validar o resultado novamente com o frontend tipado; manter rename e atalhos existentes.

## Etapas

1. Testar a seleção/cursor e a extração de uma expressão que seja a inicialização completa de uma variável local. Recusar expressões aninhadas ou tipos sem representação segura.
2. Testar e implementar extração de instruções selecionadas para função auxiliar apenas quando não houver escrita/captura, retorno ou fluxo de controle que mude de escopo; inferir parâmetros de bindings lidos.
3. Gerar a fonte resultante, validar sintaxe e tipos com `lower` e expor edições, resumo e trechos antes/depois.
4. Implementar prévia acessível, cancelamento, verificação da fonte/aba e despacho único de edições.
5. Integrar ação contextual e paleta/atalho sem conflitar com Ctrl+.; cobrir obsolescência e cancelamento.
6. Documentar as formas elegíveis e recusadas; rodar testes do serviço, frontend, lint e build.

## Foco de revisão

- Texto com emoji antes da expressão — offsets UTF-16 permanecem corretos.
- Expressão interna de operação com curto-circuito — não oferece extração que alteraria avaliação.
- Seleção atravessando blocos/funções — não extrai variáveis de escopos diferentes.
- Edição durante a prévia — não aplica offsets obsoletos.
- Capturas ou fluxo de controle — não move semântica para outro escopo.
