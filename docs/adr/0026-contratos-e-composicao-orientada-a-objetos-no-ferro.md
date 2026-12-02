# ADR 0026: Objetos, funções e contratos de comportamento no Ferro

- **Status:** Aceita
- **Data:** 2026-12-02
- **Responsável:** mantenedor do produto
- **Relacionados:** [ADR 0018 — Projetos desktop](0018-projetos-desktop-ferro-com-designer-visual.md), [ADR 0019 — Contrato mínimo de tipos](0019-contrato-minimo-de-tipos-ferro.md), [ADR 0020 — Ajustes pedagógicos da sintaxe](0020-ajustes-pedagogicos-da-sintaxe-ferro.md), [ADR 0025 — Programa multi-projeto](0025-programa-multi-projeto.md)

## Contexto

O Ferro precisa ajudar o aluno a compreender ideias de programação orientada
a objetos (POO) e programação funcional sem importar de uma só vez classes,
herança, ciclo de vida de frameworks e contêineres de injeção. O modelo do
Ferro pode tratar objetos como valores concretos que reúnem estado e podem
participar de operações, sem exigir que toda linguagem organize esses valores
por classes.

A linguagem já tem `registro`, `enum` com dados, `escolha` exaustivo,
funções e telas cujos eventos recebem e devolvem o estado da tela. O exemplo
de várias janelas do playground demonstra a passagem de dados e o retorno
`Opcao<Conta>`. Um `registro` pode ser explicado como um tipo de objeto e
também cumprir o papel de objeto de transferência de dados; isso não implica
identidade, métodos, igualdade especial ou mutabilidade automática. Funções
livres continuam sendo a primeira forma de ensinar operações sobre valores.

## Decisão proposta

1. Ensinar primeiro `registro` como tipo nomeado de dados e seus valores como
   objetos no sentido amplo: valores com campos que podem ser passados entre
   funções e telas. Não afirmar que `registro` equivale em todos os detalhes
   ao `record` de C# ou a uma classe de Java.
2. Ensinar operações inicialmente como funções que recebem valores e devolvem
   novos valores ou resultados. Funções de evento podem transformar o estado
   da tela e devolver a tela atualizada, mantendo o fluxo explícito.
3. Como ponte para programação funcional, depois que funções nomeadas e
   transformações de dados forem familiares, introduzir funções como valores:
   passar uma função para outra função para personalizar uma operação. Uma
   forma curta sem nome pode vir depois, se a sintaxe de closures for adotada.
   Sequências podem então ser processadas com operações como transformar,
   filtrar e acumular, mantendo laços explícitos disponíveis para iniciantes.
   Captura de ambiente, inferência complexa e avaliação preguiçosa não são
   requisitos da primeira apresentação.
4. Usar o fluxo entre janelas para ensinar composição de dados: a janela de
   origem passa um `registro` à janela de edição; a edição conclui com um
   `enum` tipado, como `Salvo(Conta)` ou `Cancelado`; a origem trata o resultado
   e decide como atualizar seu estado. Isso não requer estado global, classes,
   DI ou IoC.
5. Apresentar classes de Java e C# como uma forma comum de agrupar dados e
   operações, e Go como exemplo de linguagem que organiza valores por tipos e
   associa métodos sem classes. Essas comparações ajudam a transferir o
   conceito; não determinam a sintaxe Ferro.
6. Se exemplos concretos mostrarem que operações associadas a um tipo
   organizam melhor o código, considerar funções associadas como etapa
   posterior. Elas não são necessárias para a primeira lição de objetos.
7. Ensinar encapsulamento como controle de acesso aos dados e às operações
   quando o Ferro tiver uma regra de visibilidade clara. A ideia central é
   poder mudar a representação interna mantendo estável a forma de uso; não
   esconder campos por padrão sem uma proposta de módulos e visibilidade.
8. Ensinar estados e transições inicialmente com `enum` e funções que recebem
   um estado e devolvem outro. Isso permite modelar fluxos inválidos e
   resultados explícitos sem exigir objetos alocados por estado ou despacho
   dinâmico.
9. Quando um exemplo exigir o mesmo comportamento em tipos diferentes,
   introduzir **contratos de comportamento**. `contrato` é o termo e a
   palavra-chave proposta do Ferro; `trait` aparece somente como equivalência
   opcional na ponte para Rust. Um tipo concreto fornece a implementação dos
   comportamentos declarados pelo contrato. A RFC de sintaxe permanece uma
   proposta separada; esta aceitação não autoriza sua implementação.
10. Para usar um contrato com implementações diferentes, a direção recomendada
    é polimorfismo estático com um parâmetro de tipo genérico limitado pelo
    contrato. O nome do parâmetro é escolhido pelo autor; `T` é convenção, não
    palavra reservada. Objetos de contrato e despacho dinâmico ficam adiados.
11. Manter DI e IoC fora da introdução desktop desta decisão. Podem ser
   retomados quando existir um contexto pedagógico apropriado, como aplicações
   web, sem serem requisito para explicar objetos ou contratos.
12. Adiar objetos de contrato dinâmicos, herança de classes e despacho dinâmico
   até existir uma necessidade didática e implementação viável.
13. Distinguir o estado local de uma janela, o estado compartilhado pelo
   aplicativo e os dados persistidos pelo tempo de vida e pelo responsável
   pelos dados. Não criar camadas de memória ou um modelo geral de heap para
   ensinar passagem de dados entre telas.
14. Manter o escopo pedagógico inicial em aplicativos desktop. Aplicações web
   ficam fora desta decisão.

## Exemplo pedagógico

O exemplo abaixo ilustra o fluxo desejado, não uma nova sintaxe aprovada:

```ferro
enum ResultadoEdicao {
    Salvo(Conta),
    Cancelado
}

funcao editar_conta(conta: Conta) -> ResultadoEdicao {
    // A tela de edição devolve um resultado; não altera a janela de origem.
}

funcao aplicar_resultado(conta: Conta, resultado: ResultadoEdicao) -> Conta {
    escolha resultado {
        caso ResultadoEdicao::Salvo(atualizada) => retorne atualizada;
        caso ResultadoEdicao::Cancelado => retorne conta;
    }
}
```

Uma etapa posterior pode introduzir `contrato` quando um problema mostrar por
que tipos distintos precisam oferecer o mesmo comportamento. DI e IoC não
fazem parte do exemplo desktop que apresenta passagem de dados entre janelas.

## Alternativas consideradas

### Fazer herança de classes um requisito para POO

Rejeitada como fundação do Ferro. Há diferentes definições de POO; objetos,
encapsulamento e herança são características comuns, mas herança não é a única
forma de modelar comportamento compartilhado ou polimorfismo. O Ferro pode
ensinar objetos como valores com dados e operações, e apresentar herança como
uma escolha de Java/C# com seus custos e benefícios.

### Começar por classes e herança

Rejeitada para a introdução. Exige explicar identidade, mutabilidade,
subtipagem e ciclo de vida antes de resolver o problema observável de passar
dados à janela e receber uma resposta.

### Ensinar operações primeiro com funções livres

Aceita como primeira etapa, mas insuficiente como direção completa. Funções e
enums ensinam transformação e resultados explicitamente; contratos podem ser
introduzidos depois para comportamentos compartilhados, quando houver um caso
motivador.

### Usar `interface` ou `trait` como palavra-chave

Rejeitada nesta proposta por consistência com o português do Ferro. `contrato`
é compreensível como promessa de comportamento; a relação com `trait` de Rust
fica na documentação de ponte.

### Começar por DI ou contêiner automático

Fora do escopo desktop desta decisão. DI pode ser estudada em outro contexto
quando ajudar a responder um problema concreto; contêineres automáticos
esconderiam a composição e não são requisito para esta progressão.

### Camadas de memória para janelas

Rejeitada como modelo inicial. O fluxo deve ser explicado pela posse
conceitual e pelo tempo de vida do estado (janela, aplicativo, persistência),
sem apresentar detalhes de alocação ou criar uma abstração geral de memória.

## Consequências

- O material desktop progride de valores de `registro`, funções e resultados
  de `enum` para contratos de comportamento quando houver um caso motivador.
  O aluno aprende “objeto” como valor com estado sem depender de classes.
- Classes de Java/C# e tipos com métodos de Go podem aparecer em comparações;
  nenhuma dessas sintaxes determina o desenho do Ferro.
- `Telas.abrir`, a função de conclusão e o tipo de resultado precisam ser
  avaliados como uma superfície pedagógica coerente; o mecanismo atual não
  implica que toda tela deva compartilhar estado mutável.
- A aceitação fixa a direção pedagógica, não a sintaxe nem a implementação de
  contratos. A RFC separada ainda precisa decidir como o consumidor expressa
  dependência de comportamento, como se declara o receptor e como VM/Rust
  gerado resolvem as chamadas. Não alterar parser, HIR, VM, bytecode, Rust
  gerado ou API das telas com base apenas nesta ADR.
- A decisão não define modelo geral de memória, propriedade, empréstimos,
  coletor de lixo ou compartilhamento concorrente.
