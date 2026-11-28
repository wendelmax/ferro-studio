# Home como guia do workbench — design

## Intenção

Fazer a Home se comportar como uma guia de conteúdo da IDE. A barra de título,
a barra de atividades, o Explorador e a faixa de abas devem permanecer visíveis
quando a guia Início estiver selecionada.

## Estado atual

`#home` é um `<main>` irmão de `#code`. O item Início já aparece na faixa de
abas, mas selecionar sua identidade virtual oculta `#code` e mostra uma tela
separada. `#editor`, `#rust-preview` e as demais superfícies do editor vivem em
`.editor-area` dentro de `#code`.

## Abordagens consideradas

1. Mover o conteúdo Home para `.workspace`, como irmã da superfície de
   documentos, e manter a identidade virtual `homeId` atual. Isso conserva o
   ciclo do editor de código, permite alternar a superfície central completa e
   não força a Home a ser um documento editável. **Escolhida:** menor mudança
   compatível com o layout atual.
2. Transformar Home em um `Tab` comum. Isso unificaria o estado das guias, mas
   exigiria tratar conteúdo não editável na fábrica, persistência e ativação de
   documentos.

## Comportamento desejado

- A IDE inicia com a guia Início selecionada dentro do workbench.
- Início continua disponível na faixa de abas e no comando/atalho existente.
- Selecionar Início troca somente a superfície central; as demais áreas da IDE
  permanecem montadas e visíveis.
- Abrir um arquivo cria/seleciona sua própria guia; voltar a Início preserva o
  estado das guias de código.
- Fechar a última guia de código retorna à Home selecionada.
- A Home não ganha comportamento de edição ou salvamento de arquivo.
- A Ajuda continua com seu fluxo atual, fora do escopo desta mudança.

## Escopo e limites

O trabalho altera a estrutura do shell, a visibilidade durante ativação, o foco
e o título da janela para Home, além do ajuste de layout da Home dentro da área
central. Ações de Home (criar/abrir projeto, recentes, exemplos, exercícios e
ajuda) mantêm seu comportamento. Não muda o modelo comum de `Tab`, a Ajuda, os
painéis da IDE nem a persistência de documentos.

## Critério visual

Com Início selecionado, a moldura completa da IDE permanece visível e a Home
ocupa somente a área central onde aparece o editor de arquivos. Alternar entre
Início e um arquivo não substitui o workbench por uma tela independente.
