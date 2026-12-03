# Orientação do editor dividido

## Intento

Permitir escolher se duas abas abertas ao lado ficam lado a lado ou empilhadas, como em uma IDE com grupos de editores.

## Objetivos e limites

- Mostrar o controle de orientação no cabeçalho do editor secundário.
- Alternar entre disposição horizontal (painéis lado a lado) e vertical (painéis empilhados), mantendo as abas e seus conteúdos.
- Não mudar o mecanismo existente de troca de abas nem de fechamento da divisão.
- Não implementar múltiplos grupos independentes nem janelas destacadas nesta etapa.

## Abordagens

- Botão visível no cabeçalho do painel: fácil de descobrir e próximo da divisão. **Escolhida**.
- Ação somente na paleta: reutiliza comandos existentes, mas fica escondida durante a edição.
- Redimensionador que também troca a direção: mistura duas ações e não explica como restaurar a orientação.

## Restrições e decisão

O editor usa Flexbox; a disposição padrão já é lado a lado. A nova orientação será uma classe no contêiner `.editor-area`, com botão acessível que informa e alterna a disposição. A orientação volta ao padrão horizontal quando a divisão fecha.
