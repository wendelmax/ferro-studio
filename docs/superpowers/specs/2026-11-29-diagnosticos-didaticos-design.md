# Design: explicações didáticas de diagnósticos Ferro

## Objetivo

Dar a quem está aprendendo uma explicação curta e uma próxima ação sem trocar,
ocultar ou reinterpretar o diagnóstico original.

## Comportamento

- Aplicar somente a códigos conhecidos do compilador e analisador Ferro.
- Complete: explicação e ação sugerida junto da mensagem técnica.
- Reduced: explicação curta sem ação adicional.
- Off: apresentação técnica atual.
- Código sem entrada no catálogo mantém a apresentação atual, sem texto inferido.
- Preservar severidade, linha, mensagem original, ajuda do compilador e navegação
  para o trecho de origem.
- Diagnósticos vindos de `rustc` permanecem sem adaptação nesta etapa.

## Catálogo inicial

Cobrir erros recorrentes de nome desconhecido, função desconhecida, expressão ou
instrução esperada, token inesperado, tipo incompatível, aridade de chamada,
função de entrada e literais numéricos ou de texto inválidos. O catálogo cresce
por código estável, não por correspondência textual da mensagem.

## Acessibilidade

A explicação aparece como texto associado visualmente ao diagnóstico. A mensagem
técnica continua sendo o controle que leva ao trecho de origem; a explicação não
intercepta a navegação nem substitui os rótulos de severidade/localização.
