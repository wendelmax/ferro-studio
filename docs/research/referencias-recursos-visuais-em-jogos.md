# Referências a recursos visuais nas bibliotecas de jogo

Issue de origem: [#477](https://github.com/wendelmax/ferro-studio/issues/477),
parte da auditoria do Explorador em [#440](https://github.com/wendelmax/ferro-studio/issues/440).

## Modelo atual

Um `.programa` declara projetos por uma chave e cada `.projeto` declara as
dependências com `<Referencia Projeto="..." />`. O grafo é validado antes da
análise do código, não pode ter ciclos e determina quais nomes de biblioteca
ficam disponíveis em cada fonte.

Os projetos de jogo usam três finalidades de biblioteca:

- `Logica` agrupa regras e funções sem acesso a gráficos, teclado, mouse ou
  som. A validação rejeita esses módulos nessa biblioteca.
- `Jogo` reúne código Ferro ligado à apresentação e à entrada. Pode referenciar
  outras bibliotecas, incluindo `Logica` e `Recursos`.
- `Recursos` declara arquivos de imagem e som com `<Recurso Nome="..."
  Arquivo="..." Tipo="Imagem|Som" />`. A referência gera constantes tipadas
  no namespace da chave do projeto.

O modelo atual deixa a direção explícita:

```text
Jogo ──────► Regras (Logica)
  └────────► Sprites (Recursos)

Visual (Jogo) ─► Regras (Logica)
       └───────► Sprites (Recursos)
```

O próprio modelo inicial usa `Jogo` com referências a `Regras` e `Sprites`.
Quando a apresentação precisa ser reutilizada, a biblioteca `Visual` pode
referenciar a lógica e os recursos; o projeto de jogo continua sendo o ponto de
composição. A biblioteca `Logica` não pode depender de uma biblioteca `Jogo`,
e o analisador também proíbe o uso dos módulos multimídia dentro dela. Isso
evita ciclos e permite testar movimento, pontuação e colisão sem carregar
arquivos gráficos ou iniciar uma janela.

## Resolução e empacotamento dos recursos

Uma biblioteca de recursos publica nomes como `Sprites.nave` e
`Sprites.som_moeda`. O tipo da constante é conferido ao chamar, por exemplo,
`Graficos.carregar_imagem` ou `Sons.carregar_som`. O caminho declarado no
manifesto é relativo à pasta do projeto da biblioteca e precisa permanecer
dentro da raiz do programa.

Na execução do `.programa`, a raiz do programa é a base dos caminhos. A
referência direta permite ao jogo resolver as constantes da biblioteca; a
exportação Cargo incorpora os arquivos com caminhos relativos e a exportação
Web os incorpora ao artefato WebAssembly. A pasta `recursos/` local também é
validada pelo Explorador e usada pela biblioteca de recursos.

Arquivos `.cena` podem nomear imagens locais do projeto e de suas dependências
diretas. A análise confere esses nomes no manifesto, e a cena mantém os dados
de posição, tamanho e nome da imagem. Essa referência de autoria não altera a
direção de dependências entre bibliotecas.

## Decisão recomendada

**A biblioteca `Regras` não deve referenciar imagens, sons nem uma biblioteca
visual.** Regras descrevem comportamento do jogo; os recursos pertencem à
apresentação. O jogo injeta os valores necessários nas funções de regra, como
dimensões de colisão, pontuação ou estados. Se uma operação visual precisar ser
reutilizada, colocá-la numa biblioteca de finalidade `Jogo` (como `Visual`),
que pode depender de `Regras` e de `Recursos`.

Isso mantém os limites já ensinados pelos modelos e implementados pelo
validador. Tornar `Logica` dependente de recursos permitiria que funções de
regra carregassem imagens ou sons, misturando apresentação com comportamento,
além de ampliar o conjunto de projetos dos quais as regras dependem. Não há
necessidade funcional desse acoplamento: o projeto de partida já pode referir
ambas as bibliotecas e chama as regras com parâmetros Ferro comuns.

## Nomenclatura recomendada

`Sprite` é um termo técnico inglês que não ajuda o aluno a identificar o que
está escolhendo. Na interface, usar **Imagem** para cada arte estática e
**Biblioteca de recursos** para o conjunto que pode conter imagens e sons. Em
modelos novos, preferir a chave de projeto **`Recursos`** ao nome `Sprites` e
organizar os novos arquivos em `recursos/imagens/` e `recursos/sons/`.

O nome da operação deve permanecer específico ao uso: `Graficos.carregar_imagem`
recebe um recurso tipado como imagem; `Sons.carregar_som` recebe um som. Não é
necessário criar uma abstração visual genérica no código Ferro para ocultar
esses tipos.

## Compatibilidade e migração

- Não alterar o formato do manifesto: `Finalidade="Recursos"`, os elementos
  `Recurso`, os tipos `Imagem` e `Som` e as referências existentes continuam
  válidos.
- Não renomear automaticamente a chave `Sprites`, pastas, caminhos ou código
  de programas existentes. As chaves fazem parte do namespace usado pelo
  código; uma migração automática poderia quebrar chamadas como
  `Graficos.carregar_imagem(Sprites.nave)`.
- Ao implementar a nomenclatura, atualizar somente os modelos e exemplos novos
  para `Recursos`, adotar `imagens/` para imagens desses modelos e manter os
  caminhos antigos aceitos. Para projetos existentes, qualquer migração deve
  ser explícita e atualizar manifesto, pasta e referências Ferro em conjunto.
- Remover “sprite(s)” de textos apresentados ao usuário, inclusive biblioteca
  de recursos, tooltip, títulos e descrições. Nomes internos de fixtures,
  arquivos da biblioteca embutida e formatos de compatibilidade podem ser
  migrados separadamente.

## Referências no código

- `crates/ferro-service/src/programa.rs`: valida o grafo, as finalidades das
  bibliotecas, o uso de multimídia e a resolução das constantes de recursos.
- `crates/ferro-tela/src/project.rs`: enumera `Finalidade`, tipos de recurso,
  caminhos de recursos e os modelos de jogo.
- `crates/ferro-rust/src/programa.rs`: liga as referências como dependências e
  incorpora arquivos de recursos na exportação Cargo.
- `crates/ferro-tela/src/biblioteca.rs`: catálogo embutido de imagens e sons.
- `crates/ferro-tela/assets/modelos/jogo/Jogo/principal.fer`: exemplo de
  composição chamando `Regras` e carregando constantes de `Sprites` no jogo.
- `crates/ferro-tela/assets/modelos/jogo/Regras/regras.fer`: funções de
  comportamento sem uso de multimídia.
- `docs/adr/0022-projetos-de-jogos-2d-ferro-e-exportacao-macroquad.md`:
  decisão de separar `Logica`, `Jogo` e `Recursos`.
