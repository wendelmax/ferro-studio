# Design: estado vazio do painel Testes

## Problema

Quando não há exercício aberto, o painel Testes informa apenas que não há
testes configurados. Quem está aprendendo não descobre que os casos vêm das
lições `.licao` nem como encontrá-las.

## Decisão

- Complete: explicar que exercícios `.licao` incluem casos e oferecer “Ver
  exercícios”.
- Reduced: mostrar uma frase curta, sem ação adicional.
- Off: manter apenas o status essencial do painel.
- Exibir a explicação somente no estado `empty` de exercícios. Esconder para
  projetos Cargo e em estados de execução, resultado, erro ou sem casos.
- Reutilizar o seletor de nível já disponível em Configurações.

## Fora de escopo

Não criar walkthrough, modal ou dicas para o editor. A aba Começar já apresenta
os caminhos iniciais da IDE.
