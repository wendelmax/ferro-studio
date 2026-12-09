# Refatorações locais no editor Ferro

Use **Refatorar código** na seção Ações do editor, na paleta de comandos ou com **Ctrl+Alt+R**. O editor mostra os trechos antes e depois e só aplica a alteração quando você confirma. Cancelar fecha a prévia sem editar o documento.

## Formas disponíveis

- **Extrair para variável local:** deixe o cursor dentro da expressão que inicializa uma variável local em uma linha própria, ou selecione a expressão inteira. A nova variável recebe um tipo explícito e a expressão é avaliada uma vez. Seleções parciais de expressões aninhadas não são aceitas, pois poderiam mudar a ordem ou a avaliação condicional.
- **Extrair para função auxiliar:** selecione uma instrução simples `escreva(...)` cujos argumentos sejam variáveis locais. Os valores usados viram parâmetros explícitos. Escritas, captura implícita de estado, retornos e controles de fluxo não são movidos.

O serviço analisa a fonte antes e valida sintaxe e tipos depois de gerar a prévia. Se não consegue provar que a transformação é segura, não oferece uma edição. Se o documento ou a aba mudar enquanto a prévia está aberta, o resultado antigo é descartado.
