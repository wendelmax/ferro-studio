# Trilha didática: dados, funções, estados e contratos

## Objetivo

Organizar a ajuda desktop e os exemplos do Ferro numa progressão executável: registros como dados, funções nomeadas que recebem e devolvem valores, enums para estados e respostas entre telas, estilo funcional com transformações explícitas, e contratos com polimorfismo estático.

## Direção

- Manter `registro`, `enum`, `funcao`, `contrato` e `implemente` como a sintaxe Ferro ensinada.
- Usar o projeto desktop existente Diário de Estudos para mostrar o fluxo entre telas (`Telas.abrir`, `Telas.concluir`/`Telas.fechar` e `Opcao<T>`), sem alterar o runtime.
- Disponibilizar um exemplo pequeno de contrato executável com dois registros e a mesma função genérica.
- Explicar funções como transformações de valores e laços explícitos sobre vetores. Não sugerir `map`/`filter`, closures ou funções passadas como valores, que ainda não fazem parte da linguagem.
- Comparar classes/herança e traits/interfaces somente como vocabulário de ponte, sem apresentá-los como construções do Ferro.
- Deixar claro que funções transformadoras podem seguir um estilo funcional, mas o Ferro não impõe pureza.

## Integração

- Acrescentar um tópico didático pesquisável à ajuda contextual do desktop, com os exemplos e limites acima.
- Inserir ligação ao tópico na página inicial da ajuda e mapear as palavras-chave relevantes para ele.
- Acrescentar um projeto desktop introdutório de duas telas, distinto do Diário de Estudos avançado, para editar e devolver um registro ou cancelar.
- Acrescentar uma etapa de contratos à trilha de aprendizagem com exemplo e exercício executáveis.

## Fora de escopo

Aplicações web, DI/IoC, camadas globais de memória, funções de primeira classe, closures, geração Rust e mudança de semântica das telas.
