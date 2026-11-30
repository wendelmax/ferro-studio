# Fechar trabalho e salvamento automático

## Intenção

Disponibilizar ações explícitas para fechar a pasta, o projeto ou a solução (o trabalho aberto) e evitar perda de alterações com salvamento automático ativado por padrão.

## Estado atual e restrições

- A IDE mantém uma única raiz de trabalho aberta; ela pode ser uma pasta comum ou a pasta de um projeto `.ferproj`.
- Um trabalho pode representar um programa ou uma pasta que reúne arquivos de portfólio. O app não mantém hoje uma solução multi-raiz nem uma operação de fechar somente um projeto aninhado.
- A raiz aberta é restaurada na próxima inicialização.
- Arquivos com caminho conhecido podem ser gravados sem diálogo. Arquivos novos sem destino precisam de “Salvar como”.

## Abordagens

1. **Salvamento apenas no fechamento:** simples, mas não protege contra encerramento inesperado e mantém a confirmação como parte central do fechamento.
2. **Autosave após pausa curta na edição:** grava arquivos com destino conhecido após um debounce; é a opção escolhida pelo usuário por oferecer proteção contínua sem gravar a cada tecla.
3. **Autosave ao perder o foco:** evita gravações frequentes, mas deixa alterações em risco enquanto o usuário continua no arquivo.

## Desenho escolhido

- Ativar por padrão o autosave após uma pausa curta (1 segundo) para arquivos com destino conhecido, inclusive arquivos dentro do trabalho aberto.
- Arquivos sem caminho não podem ser gravados automaticamente; ao fechar o trabalho, pedir “Salvar como”. Se salvar ou gravar falhar, manter o trabalho aberto.
- Disponibilizar “Fechar pasta”, “Fechar projeto”, “Fechar workspace” e “Fechar solução” na paleta de comandos, com rótulo apropriado ao trabalho atual. Com o modelo atual, os comandos fecham a raiz aberta; não fecham projetos aninhados individualmente.
- Fechar as abas vinculadas à raiz após garantir que as alterações foram gravadas. Manter abertas as abas que não pertencem ao trabalho.
- Limpar a preferência de restauração automática ao fechar o trabalho, para a IDE iniciar sem reabri-lo.

## Fora de escopo

Adicionar workspaces multi-raiz, gerenciar projetos aninhados como entidades independentes ou criar um formato próprio para portfólios.

## Decisões para implementação

Debounce de 1 segundo e comandos de fechamento da raiz são escolhas de implementação baseadas no comportamento solicitado. O autosave vale para arquivos com caminho; documentos sem destino exigem escolha de local.
