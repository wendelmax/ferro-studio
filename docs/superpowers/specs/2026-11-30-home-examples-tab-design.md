# Aba e vista de exemplos

## Intenção

Deixar exemplos fáceis de encontrar sem transformar o aprendizado em uma etapa obrigatória antes de programar. A pessoa deve poder começar direto no código e abrir conteúdo de aprendizagem apenas quando quiser.

## Estado atual e restrições

- A tela inicial tem as abas **Começar** e **Aprender**; o catálogo de exemplos fica dentro de **Aprender**, junto da trilha de lições.
- A barra de atividades tem um segundo acesso a **Aprender**, que abre a aba de trilha da tela inicial. A paleta também abre o painel contextual de conceitos.
- O catálogo tem busca, seleção, prévia e ações para abrir exemplos Ferro, jogos e projetos de desktop.
- A aba inicial padrão é sempre **Começar**. A seleção da aba não é restaurada entre sessões, então nenhuma vista de aprendizado abre sozinha.

## Abordagens

1. **Somente uma terceira aba na tela inicial:** torna os exemplos visíveis ao visitar o início, mas não os oferece enquanto a pessoa edita código.
2. **Aba inicial mais vista própria na IDE:** a terceira aba organiza o início e um comando opcional abre os mesmos exemplos na área central durante a edição. É a opção escolhida pelo usuário.

## Desenho escolhido

- Adicionar a aba **Exemplos** na tela inicial, com o catálogo, busca, estado vazio e prévia. Manter **Aprender** focada na trilha de lições e seus recursos.
- Adicionar à IDE a ação **Abrir exemplos**, disponível na paleta e pelo atalho `Ctrl+Alt+E`, que não conflita com os atalhos existentes.
- A ação mostra uma vista própria na área central da IDE, sem substituir nem fechar a aba de código ativa; incluir ação para voltar ao código.
- A lista e a prévia de ambas as vistas usam o mesmo catálogo e os mesmos fluxos de abrir exemplos.
- Remover a atividade **Aprender** da barra lateral, que duplicava a navegação da tela inicial. Manter o painel contextual de conceitos acessível pela paleta.
- A vista inicial continua sendo **Começar** em cada sessão; a seleção de exemplos ou lições não é persistida. Exemplos, lições e conceitos nunca se abrem sem ação da pessoa.
- Preservar navegação acessível por teclado e anúncio de estado para busca e catálogo vazio.

## Fora de escopo

- Alterar conteúdo, progressão, catálogo ou semântica de abertura dos exemplos.
- Tornar o aprendizado obrigatório, mudar a aba inicial padrão ou remover o painel de conceitos da paleta.
