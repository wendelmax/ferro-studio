# Ações rápidas

O editor mostra ações rápidas com `Ctrl+.` e no aviso do diagnóstico quando há uma correção determinística disponível. Hoje, o catálogo contém:

- **Adicionar permissão ao projeto** quando um serviço usado não está declarado.
- **Adicionar referência ao projeto** quando uma biblioteca usada não está referenciada.
- **Criar handler de evento** quando um evento do `.design` aponta para uma função ausente no code-behind.

O handler usa o nome e o evento já declarados na tela. A ação abre o code-behind existente ou cria o arquivo pareado, preserva o texto ainda não salvo e posiciona o cursor no corpo do novo stub. Se a aba, o caminho ou o conteúdo mudarem desde a análise, a ação é recusada e a análise deve ser refeita.

Diagnósticos sem correção comprovadamente segura não exibem ação. Não há correção automática em massa nem substituição especulativa de nomes ou sintaxe.
