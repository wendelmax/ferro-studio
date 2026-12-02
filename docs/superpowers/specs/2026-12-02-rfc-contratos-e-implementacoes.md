# RFC: contratos e implementações no FERRO

- **Status:** Proposta (polimorfismo estático com parâmetro de tipo limitado; aguarda sintaxe do receptor e validação técnica)
- **Data:** 2026-12-02
- **Relacionados:** [ADR 0026 — Contratos e composição orientada a objetos](../../adr/0026-contratos-e-composicao-orientada-a-objetos-no-ferro.md), [ADR 0018 — Projetos desktop](../../adr/0018-projetos-desktop-ferro-com-designer-visual.md), [ADR 0019 — Contrato mínimo de tipos](../../adr/0019-contrato-minimo-de-tipos-ferro.md), [ADR 0025 — Programa multi-projeto](../../adr/0025-programa-multi-projeto.md)

> **Aviso:** Esta RFC propõe uma direção e sintaxe candidata. Os exemplos não
> executam no `main`. A proposta não autoriza mudanças no parser, na HIR, na
> VM, no bytecode ou na API das telas.

## Resumo

Adicionar futuramente ao Ferro um tipo chamado `contrato`, que declara
assinaturas de funções, e uma declaração `implemente` que associa operações a
um tipo concreto. Esta RFC trata apenas dessa direção futura e não de DI. A
primeira fatia pedagógica permanece em valores, funções e resultados de
`enum`; contratos entram quando houver um exemplo que precise compartilhar
comportamento entre tipos.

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

## Proposta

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
ponto que o Ferro já usa para campos. Esta RFC propõe chamada de operação,
mas não introduz métodos em `registro` nem blocos `impl` gerais.

### 2. Implementar para um tipo

`implemente Contrato para Tipo` associa as operações do contrato ao tipo
concreto. `implemente` é a forma candidata por ser verbo em português e
descrever uma ação completa:

```ferro
implemente ArmazenamentoDeContas para ArmazenamentoEmMemoria {
    funcao salvar(conta: Conta) -> vazio {
        // corpo da implementação
    }

    funcao buscar(id: inteiro) -> Opcao<Conta> {
        // corpo da implementação
    }
}
```

O compilador verifica que cada assinatura exigida existe e que parâmetros e
retorno correspondem. A implementação não pode adicionar estado ao tipo; os
dados permanecem declarados no `registro` ou `enum`.

### 3. Usar um parâmetro de tipo limitado pelo contrato

A proposta é usar generics com despacho estático. O nome do parâmetro de tipo
é escolhido pelo autor; `T` é apenas convenção e poderia ser qualquer
identificador de tipo válido. O limite afirma que esse tipo implementa o
contrato:

```ferro
funcao atualizar<T que implementa ArmazenamentoDeContas>(
    armazenamento: T,
    conta: Conta
) {
    armazenamento.salvar(conta);
}
```

`T` pode ser `ArmazenamentoEmMemoria`, `ArmazenamentoEmArquivo` ou outro tipo
que cumpra o contrato. A chamada é resolvida estaticamente para o tipo
concreto escolhido na chamada da função; não há objeto dinâmico nem despacho
em tempo de execução nesta proposta. A grafia `<T que implementa Contrato>` é
candidata e ainda precisa ser validada contra a gramática do Ferro. DI e IoC
não são conceitos necessários para ensinar objetos, fluxo de dados entre
janelas ou o papel de um contrato.

### 4. Ordem de despacho

As chamadas são resolvidas estaticamente por monomorfização ou estratégia
equivalente a ser decidida tecnicamente. Não há tabela de despacho dinâmica
nem objeto de contrato nesta proposta. Uma chamada
`armazenamento.salvar(conta)` seleciona a implementação associada ao tipo
concreto usado para o parâmetro de tipo.

### 5. Restrições da primeira fatia

- `contrato` contém apenas assinaturas de função; sem campos, valores
  padrão, contratos associados ou herança entre contratos.
- Uma implementação é explícita e pertence a um tipo local ao programa ou
  biblioteca que a declara; não se implementa contrato para tipo primitivo ou
  tipo pertencente a outra biblioteca nesta fatia.
- Não há despacho dinâmico, `dyn`, objeto de contrato, referência a contrato,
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

## Impacto previsto

Uma implementação futura afetaria o lexer/parser, a HIR e a análise
semântica, os diagnósticos, a resolução de chamadas e o bytecode/VM. Ajuda,
autocomplete, realce e exemplos desktop também precisariam reconhecer
`contrato`, `implemente` e parâmetros de tipo. A estratégia de instanciação
dos parâmetros genéricos precisa ser decidida para o runtime Ferro; a prévia
de código Rust não é requisito desta proposta.

O exemplo atual é ilustrativo e não executa no `main`: omite a declaração e a
construção de `ArmazenamentoEmMemoria` e ainda não mostra como o corpo da
operação acessa o valor concreto. Além disso, a chamada por ponto sugere
métodos, embora métodos gerais estejam fora do escopo. Esses pontos precisam
ser resolvidos antes de apresentar o exemplo como código Ferro válido.

## Questões para decisão antes de implementação

1. **Como declarar o receptor da operação?** A chamada
   `armazenamento.salvar(conta)` parece método, mas o corpo de `salvar` precisa
   acessar o valor concreto. Definir receptor explícito em português, como
   parâmetro reservado, ou adotar outra forma clara. Evitar criar um `impl`
   geral por acidente.
2. **A forma do limite genérico é legível e consistente?** A candidata é
   `<T que implementa Contrato>`, com qualquer identificador válido no lugar
   de `T`. Validar parsing, escopo e diagnósticos sem tomar a convenção `T`
   como requisito.
3. **Como expressar ausência de implementação?** Recomendação: cada
   implementação fornece todas as operações exigidas; não há implementação
   parcial nem corpo padrão na primeira fatia.
4. **Qual retorno representa “sem valor”?** O exemplo usa `vazio`, o tipo de
   retorno já existente no Ferro (ADR 0019). A compatibilidade exata com
   chamadas de operação ainda precisa ser especificada.
5. **Quais tipos podem implementar contratos?** O resumo menciona `registro`
   e `enum`, mas não há exemplo de contrato implementado por enum. Para a
   primeira entrega, escolher explicitamente um escopo (recomendação: começar
   por registros) e ampliar depois com um caso motivador.
6. **Como os limites e chamadas serão representados na VM?** Validar uma
   estratégia de despacho estático compatível com a arquitetura atual e com o
   depurador. Não exigir paridade com Rust gerado.

## Fora de escopo

- Suporte web ou uma API web para compartilhar dados entre telas.
- Redesenho de camadas de estado ou de memória.
- Alteração do formato de projetos desktop ou do grafo `<Referencia>` do ADR
  0025.
- Adoção de herança, classes, reflexão, coleta de lixo ou modelo de
  propriedade de Rust.
- Implementação no compilador nesta etapa.

## Próximos passos

1. Revalidar a proposta contra a gramática, HIR, VM, depurador e arquitetura
   atuais do repositório.
2. Definir receptor e forma de chamada sem introduzir métodos gerais por
   acidente; validar também parsing e diagnósticos de `<T que implementa C>`.
3. Fechar escopo dos tipos implementadores, retorno `vazio` e estratégia VM;
   então revisar esta RFC como contrato implementável.
4. Só depois escrever plano de implementação para frontend, HIR, VM,
   depurador, IDE, ajuda e exemplo desktop. A prévia de Rust não é requisito.
