# Fechar trabalho e salvamento automático

## Intenção

Disponibilizar ações explícitas para fechar a pasta, o programa ou um projeto e evitar perda de alterações com salvamento automático ativado por padrão.

## Estado atual e restrições

- A IDE mantém uma única raiz de trabalho aberta: uma pasta comum, um projeto avulso (`.projeto`) ou um programa (`.programa`) que reúne projetos.
- A raiz aberta é restaurada na próxima inicialização.
- Arquivos com caminho conhecido podem ser gravados sem diálogo. Arquivos novos sem destino precisam de “Salvar como”.

## Abordagens

1. **Salvamento apenas no fechamento:** simples, mas não protege contra encerramento inesperado e mantém a confirmação como parte central do fechamento.
2. **Autosave após pausa curta na edição:** grava arquivos com destino conhecido após um debounce; é a opção escolhida pelo usuário por oferecer proteção contínua sem gravar a cada tecla.
3. **Autosave ao perder o foco:** evita gravações frequentes, mas deixa alterações em risco enquanto o usuário continua no arquivo.

## Desenho escolhido

- Ativar por padrão o autosave após uma pausa curta (1 segundo) para arquivos com destino conhecido, inclusive arquivos dentro do trabalho aberto.
- Arquivos sem caminho não podem ser gravados automaticamente; ao fechar o trabalho, pedir “Salvar como”. Se salvar ou gravar falhar, manter o trabalho aberto.
- Disponibilizar “Fechar pasta” e “Fechar programa” para fechar a raiz aberta. “Fechar workspace” é o nome genérico para fechar a raiz. “Fechar projeto” fecha a raiz quando ela é um projeto avulso; dentro de um `.programa`, fecha somente o projeto escolhido e esconde sua árvore na sessão. Fechar não apaga arquivos nem remove o projeto do manifesto.
- Fechar somente as abas vinculadas à raiz ou ao projeto escolhido, após garantir que as alterações foram gravadas.
- Limpar a preferência de restauração automática ao fechar a raiz. Fechar um projeto aninhado não afeta a restauração do programa.

## Fora de escopo

Workspaces multi-raiz e um formato próprio para portfólios.

## Decisões para implementação

Debounce de 1 segundo e comandos de fechamento da raiz são escolhas de implementação baseadas no comportamento solicitado. O autosave vale para arquivos com caminho; documentos sem destino exigem escolha de local.
