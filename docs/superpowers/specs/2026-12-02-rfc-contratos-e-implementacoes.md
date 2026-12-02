# RFC: contratos e implementações no FERRO

- **Status:** Primeira fatia validada na VM, no depurador e na IDE desktop; escopo limitado a registros locais e despacho estático
- **Data:** 2026-12-02
- **Relacionados:** [ADR 0026 — Contratos e composição orientada a objetos](../../adr/0026-contratos-e-composicao-orientada-a-objetos-no-ferro.md), [ADR 0018 — Projetos desktop](../../adr/0018-projetos-desktop-ferro-com-designer-visual.md), [ADR 0019 — Contrato mínimo de tipos](../../adr/0019-contrato-minimo-de-tipos-ferro.md), [ADR 0025 — Programa multi-projeto](../../adr/0025-programa-multi-projeto.md)

> **Escopo da primeira fatia:** contratos, implementações e genéricos limitados
> executam na VM Ferro. Tipos de bibliotecas, enums, despacho dinâmico e
> geração equivalente em Rust permanecem fora desta entrega.

## Resumo

Adicionar ao Ferro um tipo chamado `contrato`, que declara assinaturas de
funções, e uma declaração `implemente` que associa operações a um tipo
concreto. Esta RFC não trata de DI. A trilha pedagógica começa com valores,
funções e resultados de `enum`; contratos entram quando houver um exemplo que
precise compartilhar comportamento entre tipos.

O modelo pedagógico começa antes dos contratos: dados em `registro`, valores
com `enum`, transformações em funções e resultados explícitos entre janelas.
Um valor de `registro` pode ser chamado de objeto no sentido amplo de valor
com estado; isso não significa que tenha identidade de classe nem métodos.

## Motivação

O aluno deve poder compreender ideias de POO e programação funcional usando
uma linguagem em português. `registro` responde “quais dados este valor
contém?”; funções mostram como transformar os dados; enums representam
resultados distintos; contratos respondem “quais operações tipos diferentes
prometem oferecer?”.

Classes de Java e C# e tipos com métodos de Go podem ser comparações
posteriores. A referência opcional a Rust pode informar que contratos se
aproximam de `trait`; `trait` não vira palavra-chave Ferro. DI e IoC não
motivam esta RFC e podem ser retomadas em um contexto próprio, como aplicações
web.

## Relação com programação funcional

Esta RFC não define funções como valores nem closures. A trilha de programação
funcional recomendada para o Ferro é incremental: primeiro funções nomeadas
que recebem e devolvem valores; depois passar funções como argumentos para
personalizar operações; mais tarde considerar closures e operações de
sequência, como transformar, filtrar e acumular. Captura de ambiente, regras
de empréstimo, tipos de closure e avaliação preguiçosa ficam fora desta RFC.
Essa sequência acompanha a apresentação do Rust Book sobre funções como
valores, closures e iteradores, adaptada para não importar suas regras de
ownership para a primeira etapa.

## Relação com programação orientada a objetos

O Rust Book observa que não há consenso sobre uma definição única de POO e
discute objetos como dados com operações, encapsulamento e herança como
características comuns, além de distinguir herança de polimorfismo. Para o
Ferro, a RFC adota esta ordem pedagógica:

1. Valores de `registro` como objetos no sentido amplo de dados com estado;
   funções nomeadas operam sobre esses valores.
2. Resultados e estados modelados por `enum` e transformados por funções.
   Esse é o primeiro modelo para fluxos como editar uma conta em outra janela.
3. Encapsulamento depois de existir uma regra explícita de visibilidade que
   permita proteger a representação interna sem dificultar o começo.
4. Funções associadas a tipos se exemplos concretos mostrarem que essa forma
   organiza melhor as operações.
5. Contratos quando tipos diferentes precisarem oferecer operações comuns.
6. Polimorfismo dinâmico e padrões de estado baseados em objetos apenas em
   etapa avançada, se houver um caso que justifique seu custo.

Herança de classes não é requisito para ensinar POO. Java e C# podem ser
usados como comparação de uma escolha de linguagem; Go e Rust mostram outras
formas de organizar dados e comportamentos. A comparação deve explicar que
polimorfismo é a capacidade mais geral de trabalhar com diferentes tipos que
oferecem uma operação comum, enquanto herança é apenas um mecanismo possível
em algumas linguagens.

## Forma implementada

### 1. Declarar um contrato

Um contrato tem nome e assinaturas de função. Cada assinatura declara
parâmetros e retorno, mas não corpo:

```ferro
contrato ArmazenamentoDeContas {
    funcao salvar(conta: Conta) -> vazio;
    funcao buscar(id: inteiro) -> Opcao<Conta>;
}
```

As operações são chamadas pelo valor que cumpre o contrato, com a notação de
ponto que o Ferro já usa para campos. Contratos não adicionam métodos livres
a registros: uma operação só pode ser declarada e implementada dentro do
contrato/implementação correspondente.

### 2. Implementar para um tipo

`implemente Contrato para Tipo` associa as operações do contrato ao tipo
concreto. `implemente` é o verbo em português que descreve a ação completa:

```ferro
implemente ArmazenamentoDeContas para ArmazenamentoEmMemoria {
    funcao salvar(este: ArmazenamentoEmMemoria, conta: Conta) -> vazio {
        // corpo da implementação
    }

    funcao buscar(este: ArmazenamentoEmMemoria, id: inteiro) -> Opcao<Conta> {
        // corpo da implementação
    }
}
```

O compilador verifica que cada assinatura exigida existe e que parâmetros e
retorno correspondem. O primeiro parâmetro `este` é o receptor reservado:
seu tipo é o registro implementador e ele só existe no corpo da operação.
Implementações não adicionam estado ao registro.

### 3. Usar um parâmetro de tipo limitado pelo contrato

Usamos generics com despacho estático. O nome do parâmetro de tipo é escolhido
pelo autor; `T` é apenas convenção e poderia ser qualquer identificador de
tipo válido. O limite afirma que esse tipo implementa o contrato:

```ferro
funcao atualizar<T que implementa ArmazenamentoDeContas>(
    armazenamento: T,
    conta: Conta
) {
    armazenamento.salvar(conta);
}
```

`T` pode ser `ArmazenamentoEmMemoria`, `ArmazenamentoEmArquivo` ou outro tipo
que cumpra o contrato. `T` é qualquer identificador de tipo válido escolhido
pelo autor, não uma palavra especial. O parâmetro é inferido pelo argumento
correspondente na chamada.

A chamada genérica infere o registro concreto no ponto de chamada e guarda no
quadro da VM uma tabela estática com as funções implementadoras. A operação do
contrato indexa essa tabela pela posição declarada no contrato. Não há valor
de contrato que possa ser armazenado ou passado separadamente (equivalente a
`dyn`/objeto de
interface); a chamada genérica é limitada estaticamente e a implementação é
determinada pelo tipo inferido na chamada. A estratégia deve permanecer
compatível com o depurador.

### 4. Ordem de despacho

O tipo concreto é resolvido estaticamente na chamada. O quadro da função
conserva o índice da tabela de despacho associada a esse ponto de chamada. O
programa não cria nem transporta objetos de contrato dinâmicos.

### 5. Restrições da primeira fatia

- `contrato` contém apenas assinaturas de função; sem campos, valores
  padrão, contratos associados ou herança entre contratos.
- Apenas registros declarados no programa principal implementam contratos
  nesta fatia; enums, tipos primitivos e contratos/genéricos exportados por
  bibliotecas ficam para depois.
- Toda implementação é completa e explícita; não há operação padrão ou
  implementação parcial.
- Não há objetos `dyn`/de contrato, referência a contrato,
  tipo associado ou conversão automática entre implementações.
- Não há herança de classes, construtor especial ou bloco geral de métodos
  `impl Tipo` sem contrato.
- Não há estado global de serviços, localizador de serviços, contêiner de DI,
  anotação ou configuração externa.
- Não há mudança no protocolo atual de eventos/telas. O envio de dados e o
  retorno da janela permanecem valores explícitos; contratos não substituem
  `Telas.abrir` nem o resultado de conclusão.

## Alternativas consideradas

### Palavra-chave `interface`

Familiar para quem conhece Java e C#, mas mantém um termo inglês como
construto central e pode sugerir identidade com as regras dessas linguagens.
Não recomendada para uma pseudolinguagem em português.

### Palavra-chave `trait`

Tem correspondência direta com a ponte para Rust, mas contraria a decisão de
manter a linguagem em português. Deve aparecer apenas como comparação em
material de ponte.

### Palavra-chave `contrato` com bloco `implemente`

Recomendada. Nomeia o papel pedagógico e a ação em português. O custo é que a
semântica exata do nome “contrato” precisa permanecer clara na ajuda como
contrato de comportamento, não contrato de dados ou interface visual.

### Somente funções livres

Mais simples e suficiente para a etapa inicial de passagem de dados entre
telas, mas não oferece uma abstração explícita para verificar implementações
intercambiáveis. Funções livres continuam sendo a primeira etapa; contratos
entram apenas quando o exemplo precisar deles.

### Despacho dinâmico desde a primeira versão

Permite guardar tipos distintos sob um contrato comum, mas acrescenta
representação em tempo de execução, regras de propriedade e restrições de
backend antes de o aluno precisar desse recurso. Adiado.

## Implementação, validação e limites conhecidos

A primeira fatia está implementada no lexer/parser, HIR, bytecode e VM. A
regressão em `crates/ferro-vm/tests/ferro_core.rs` cobre dois registros que
implementam o mesmo contrato e são chamados pela mesma função genérica; as
saídas verificam que cada chamada seleciona a operação do registro recebido.
Também cobre inferência de um nome genérico diferente de `T`, operações com e
sem retorno e despacho correto quando a ordem das implementações difere da
ordem do contrato.

O teste `ferro_debugger_inspects_each_concrete_contract_implementation`, em
`crates/ferro-service/tests/ferro_debugger.rs`, pausa nas duas implementações e
confere o nome concreto da operação, o receptor `este` e seu campo. Os testes
de semântica em `crates/ferro-frontend/tests/semantics.rs` fixam diagnósticos
em português para implementação incompleta, receptor inválido, operação
desconhecida e argumento genérico sem implementação do contrato.

Na IDE desktop, `apps/desktop/src/ferro-language.ts` reconhece e destaca as
palavras `contrato` e `implemente`, oferece snippets e hover com suas
assinaturas e explicações. A dica de sintaxe inclui um exemplo com dois
registros chamados pela mesma função genérica. Não há conclusão contextual de
operações baseada no tipo do receptor.

O quadro guarda o índice de uma tabela estática criada no ponto de chamada.
Encaminhar um parâmetro genérico para outra função genérica ainda não é
suportado. A interface para bibliotecas e enums implementadores fica para
fatias futuras. A prévia de código Rust não é requisito.

## Questões técnicas durante a implementação

1. **Como o quadro guarda o despacho?** Cada chamada concreta cria uma tabela
   estática, e o quadro genérico guarda seu índice. Frames diferentes mantêm
   índices independentes; recursão com encaminhamento de `T` ainda não é
   suportada.
2. **O receptor `este` deve ser reservado?** Sim. É o primeiro parâmetro
   tipado pelo registro implementador em cada função de `implemente`.
3. **Como expressar ausência de implementação?** A análise exige todas as
   operações do contrato e não define corpo padrão.
4. **Qual retorno representa “sem valor”?** `vazio`, inclusive em chamadas de
   operação usadas como instrução.

## Fora de escopo

- Suporte web ou uma API web para compartilhar dados entre telas.
- Redesenho de camadas de estado ou de memória.
- Alteração do formato de projetos desktop ou do grafo `<Referencia>` do ADR
  0025.
- Adoção de herança, classes, reflexão, coleta de lixo ou modelo de
  propriedade de Rust.

## Próximos passos

1. Avaliar encaminhamento e recursão de parâmetros genéricos limitados.
2. Estender depois para enums e tipos de bibliotecas somente com motivação
   didática concreta.
