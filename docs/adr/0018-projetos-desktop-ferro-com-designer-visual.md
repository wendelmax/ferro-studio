# ADR 0018: Projetos desktop FERRO com designer visual, code-behind puro e exportação Slint

- **Status:** Aceita
- **Data:** 2026-11-27
- **Responsável:** mantenedor do produto
- **Relacionados:** [ADR 0015](0015-evolucao-visual-orientada-a-aprendizagem.md), [ADR 0016](0016-ferro-como-linguagem-autoral-e-retirada-do-por.md), [ADR 0017](0017-modelo-execucao-e-estado-ui-visual-ferro.md), [ADR 0020](0020-ajustes-pedagogicos-da-sintaxe-ferro.md), [ADR 0021](0021-tela-como-forma-unica-de-interface-ferro.md)
- **Emendas:** Emendas 1 a 3 (2026-11-27); Emendas 4 a 6 (2026-11-28); Emenda 7 (2026-11-30)

> **Emenda 1 (2026-11-27).** O formato da tela passa a usar uma marcação de tags no
> estilo XAML (pseudo-XAML) em vez da sintaxe de chaves da versão inicial. O
> designer segue um caminho híbrido em três níveis: posição livre como no
> Windows Forms, layout com `Pilha` e `Grade` como no WPF, e vinculação de
> exibição com `{dados.campo}`. `Pilha` e `Grade` passam da última fase para
> a fase do designer. O `UI.*` deixa de ser um caminho paralelo e é aposentado
> pelo [ADR 0021](0021-tela-como-forma-unica-de-interface-ferro.md). As seções
> 2, 3, 4, 6 e 7, as alternativas e as consequências foram reescritas; as
> decisões de handler puro, execução em janela própria e exportação Slint não
> mudaram.

> **Emenda 2 (2026-11-27).** Uma tela é a junção de dois arquivos com o mesmo
> nome: `JanelaPrincipal.design` (o pseudo-XAML) e `JanelaPrincipal.fer` (o
> code-behind). Não existe arquivo `.tela` em disco: "tela" é o nome do
> conceito e do nó que agrupa os dois arquivos no Explorador. Abrir o nó abre o
> modo visual; abrir o `.design` mostra o pseudo-XAML; abrir o `.fer` mostra o
> código. O modo visual ganha as vistas *Design*, *Dividido* e *Código*.

> **Emenda 3 (2026-11-27).** Registra quais conceitos do WPF o formato
> aproveita, em versão simplificada, e quais ficam de fora. Entram já: o
> contêiner `Encaixe`, os atributos `Preenchimento` e `Alinhamento`, a ordem de
> tabulação, as teclas de acesso e a `Descricao` para leitores de tela (Fase 2);
> a vinculação de mão dupla em controles de entrada, `Habilitado` vinculado e
> dados de exemplo no designer (Fase 4). Modelos de itens, estilos, validação
> junto do campo e diálogos entre telas ficam para depois. Eventos roteados,
> *templates* de controle, *triggers*, animações, conversores e `ICommand` não
> serão adotados. Ver a seção 8.

> **Emenda 4 (2026-11-28).** Define o formato das permissões dos serviços do
> sistema: o atributo `Permissoes` do `<Projeto>` no `.ferproj`, com os
> serviços separados por vírgula (`Permissoes="Dialogo,AreaTransferencia"`),
> no mesmo estilo de `Ancora="Cima,Esquerda"`. Ver a seção 5.

> **Emenda 5 (2026-11-28).** Uma tela pode abrir outra tela do projeto por
> cima dela, com o módulo `Telas`: `Telas.abrir("Outra")`, ou
> `Telas.abrir("Outra", dados, "aoFechar")` para entregar dados e receber a
> resposta. A tela aberta termina com `Telas.concluir()` (devolve os dados) ou
> `Telas.fechar()` (sem resposta). O handler não fica parado esperando: a
> resposta chega numa função de retorno, o que mantém o handler puro e
> funciona igual na VM e no Slint exportado. Ver a seção 9.

> **Emenda 6 (2026-11-28).** Substitui a parte da Emenda 2 sobre os
> arquivos em disco. Uma tela passa a ser uma pasta `JanelaPrincipal.tela`
> com os dois arquivos dentro, `JanelaPrincipal.design` e
> `JanelaPrincipal.fer`. Para o sistema operacional é uma pasta comum; a IDE a
> mostra como um item só e a abre no designer, como um pacote `.app` do macOS.
> Mover, renomear ou apagar a tela leva os dois arquivos juntos. A tela já
> nasce com o `.fer`, e o duplo clique num controle continua criando a função
> do evento nele. Telas soltas (`.design` e `.fer` lado a lado) continuam
> funcionando, e a IDE oferece converter. Ver a seção 1.

> **Nota (2026-11-27, [ADR 0023](0023-identidade-e-marca-ferro-studio.md)
> Emenda 1).** O manifesto passa a usar a extensão `.ferproj`. Como o
> `.ferproj` nunca saiu numa versão lançada, a troca foi feita direto, sem
> leitura de transição. O code-behind continua `.fer` até a migração para
> `.fer`.

> **Emenda 7 (2026-11-30).** O manifesto passa a usar `.projeto` em vez de
> `.ferproj`. A raiz `<Projeto>` continua a mesma e admite filhos
> `<Referencia>` para dependências dentro de um `.programa`. O formato
> compartilhado também aceita `<Janela>` em jogos e `<Recurso>` em
> bibliotecas de recursos; esses filhos não pertencem ao projeto Desktop.
> As telas, o code-behind e a exportação Slint permanecem como definidos.
> Ver [ADR 0025](0025-programa-multi-projeto.md).

## Contexto

O ADR 0017 introduziu programas visuais em FERRO no modelo MVU
(`iniciar`/`atualizar`/`visualizar`) com uma árvore declarativa pequena
(`UI.coluna`, `UI.linha`, `UI.texto`, `UI.botao`, `UI.entrada`, `UI.lista`),
renderizada no WebView Tauri e no DOM Web. Esse modelo atende bem à prévia e a
exercícios, mas não atende a aplicativos desktop:

1. a tela é escrita só em código, sem um editor visual;
2. não existe o conceito de **projeto** de aplicativo (janela inicial, ícone,
   recursos, manifesto);
3. o programa não abre uma janela própria do sistema operacional nem usa
   serviços do SO (diálogos de arquivo, caixas de mensagem, área de
   transferência);
4. eventos são identificados por cadeias (`alvo == "inc"`), sem ligação
   verificável entre o controle e o código que reage a ele;
5. a exportação Rust gera um runtime próprio que serializa a árvore em JSON,
   sem interface nativa no binário resultante.

O objetivo é uma experiência parecida com o Visual Studio + Windows Forms/WPF:
criar um projeto a partir de um modelo, montar a janela arrastando componentes
de uma caixa de ferramentas, editar propriedades, ligar eventos aos componentes
e escrever em FERRO a lógica ligada ao visual, sem perder a depuração passo a
passo e a ponte para Rust real que o produto já oferece.

Foram avaliados frameworks de UI em Rust para servir de base. O FerroUI
(port de Avalonia/WinUI) foi descartado por ora: o projeto tem menos de dois
meses, API ainda instável, um único mantenedor, executáveis de 51–71 MB para um
"olá mundo" e uma pilha WASM (`wasm32-unknown-emscripten`) diferente da adotada
no ADR 0017. Iced foi considerado pelo modelo Elm/MVU, mas não oferece
posicionamento absoluto nem uma descrição de tela em marcação, que um designer
no estilo Windows Forms exige. Leptos, Yew, Sycamore e Dioxus resolvem a Web ou
reaproveitam WebView, não um binário desktop nativo.

## Decisão

### 1. Projeto desktop FERRO

Um novo modelo **Aplicativo Desktop FERRO** em *Novo projeto* (ou
`ferro novo --desktop <pasta>` no CLI) cria:

```
MeuApp/
  meu-app.ferproj        # manifesto: nome, versão, janela inicial, ícone
  JanelaPrincipal.tela/  # a tela (Emenda 6)
    JanelaPrincipal.design # desenho da janela em pseudo-XAML, mantido pelo designer
    JanelaPrincipal.fer    # code-behind: as funções dos eventos
  recursos/              # imagens e ícones referenciados pelas telas
```

O manifesto `.ferproj` é a raiz do projeto: a IDE o reconhece ao abrir a
pasta, como já faz com `Cargo.toml`. Ele usa a mesma marcação do `.design`,
como o `.csproj` do Visual Studio, para que o aluno veja uma única linguagem
de marcação:

```xml
<Projeto Nome="Meu App" Versao="0.1.0" JanelaInicial="JanelaPrincipal" Formato="1" />
```

- `Tipo` diz que tipo de projeto é: `Desktop` (o padrão, quando o atributo é
  omitido) ou `Jogo`, do [ADR 0022](0022-projetos-de-jogos-2d-ferro-e-exportacao-macroquad.md).
  Os dois tipos compartilham o formato, o parser e a validação.
- `JanelaInicial` indica a tela aberta ao executar, como o formulário de
  inicialização do Visual Studio. Por isso não há um `principal.fer` de
  ponto de entrada.
- O nome do arquivo do manifesto vem do nome do projeto, em minúsculas e sem
  acento (`"Meu App"` → `meu-app.ferproj`).
- O code-behind `JanelaPrincipal.fer` já vem no modelo, com o registro da
  janela pronto para receber as funções dos eventos (Emenda 6).
- Um projeto pode ter várias janelas.

**Uma tela é a junção de dois arquivos**, ligados pelo mesmo nome: o
`.design`, que descreve como a janela é, e o `.fer`, que diz o que ela faz.
Os dois ficam numa pasta com o nome da tela e a extensão `.tela` (Emenda 6).
O compilador junta os dois pelo nome na análise e na execução, e o Explorador
da IDE mostra a pasta como um nó de tela:

```
MeuApp/
├─ meu-app.ferproj
├─ JanelaPrincipal.tela      ← nó "JanelaPrincipal · tela": abre o modo visual
│   ├─ JanelaPrincipal.design  ← abre o pseudo-XAML
│   └─ JanelaPrincipal.fer    ← abre o code-behind
└─ recursos/
```

- O nome aparece em quatro lugares: a pasta `X.tela`, os arquivos `X.design`
  e `X.fer` e o `Nome="X"` da `<Janela>`. A IDE renomeia os quatro juntos. Se
  ficarem diferentes, por exemplo depois de renomear a pasta fora da IDE, a
  análise explica qual nome falta trocar e a IDE oferece corrigir.
- A pasta `.tela` guarda só esses dois arquivos. Imagens e ícones ficam em
  `recursos/`, na pasta do projeto, e os caminhos do `.design`
  (`Arquivo="recursos/logo.png"`) são relativos à pasta do projeto, não à
  pasta da tela.
- Um `.design` sem `.fer` é uma tela sem comportamento: abre e executa, e o
  primeiro duplo clique num controle cria o `.fer`.
- Fora da IDE, como no CLI, no Git ou num gerenciador de arquivos, aparece
  uma pasta com os dois arquivos, o que deixa a separação explícita também
  ali.
- **Telas soltas.** Um `X.design` com o `X.fer` ao lado, sem a pasta, continua
  sendo uma tela, como antes da Emenda 6. A IDE mostra o mesmo nó e oferece
  converter para `X.tela`. Quando existem as duas formas com o mesmo nome, a
  pasta `.tela` vale e a análise avisa da duplicada.

Separar os arquivos deixa visível para o aluno que a tela é desenho mais
lógica, como no Visual Studio, em que o formulário do Windows Forms aparece
como um nó com o código e o arquivo do designer dentro.

### 2. Formato `.design`: pseudo-XAML, fonte de verdade do layout

O layout é descrito numa marcação de tags **própria do Ferro Studio RS**,
inspirada no XAML do WPF: o aluno reconhece a estrutura de HTML e XAML, e o que
aprende aqui vale depois em WPF, MAUI ou Avalonia. A tela fica na marcação e a
lógica fica no `.fer`, a mesma separação do XAML com C#.

```xml
<Janela Nome="JanelaPrincipal" Titulo="Olá" Largura="300" Altura="160">
    <Rotulo Nome="lblMensagem" X="16" Y="16" Texto="Clique no botão" />
    <Botao Nome="btnOla" X="16" Y="56" Texto="Dizer olá" AoClicar="btnOla_clicar" />
</Janela>
```

Regras da marcação:

- Elementos e atributos em PascalCase, só com letras sem acento, para facilitar
  a digitação: `<CaixaTexto>`, `TextoVazio`, `AoClicar`.
- Todo valor fica entre aspas; o esquema do controle define se o valor é
  número, lógico (`verdadeiro`/`falso`), texto, nome de handler, lista de
  bordas ou caminho de recurso, e a validação aponta o atributo errado.
- `Nome` identifica o controle e vira o nome do campo no code-behind. É o
  equivalente ao `x:Name` do XAML, sem prefixo.
- Comentários usam `<!-- ... -->` e são preservados pelo formatador.
- Só existem as entidades `&lt;`, `&gt;`, `&amp;`, `&quot;` e `&apos;`. Não há
  namespaces, `xmlns`, DTD, instruções de processamento nem extensões de
  marcação (`{Binding ...}`): é XML simples, com mensagens de erro em português
  ("Falta fechar `<Pilha>` aberta na linha 3").
- Itens de `Lista` e `Combo` são elementos filhos: `<Item>Somar</Item>`. Nenhum
  outro elemento aceita texto solto.
- A raiz é sempre `<Janela>`. O atributo `Formato="1"` indica a versão do
  esquema; sem ele, vale a versão atual, e o formatador canônico o escreve.

O designer e o editor de texto editam o mesmo arquivo, nos dois sentidos, e o
designer reescreve o arquivo com um formatador canônico que preserva
comentários e a ordem dos elementos. O formato é validado por um crate sem
dependências de UI, compilável para `wasm32-unknown-unknown`, e **não** é o de
nenhum framework, o que mantém o alvo de exportação trocável.

#### Controles

Controles: `Rotulo`, `Botao`, `CaixaTexto` (com `Multilinha`),
`CaixaSelecao`, `BotaoOpcao`, `Lista`, `Combo`, `Imagem`, `Deslizante`,
`CaixaNumero`, `Interruptor`, `BarraProgresso`, `IndicadorOcupado` e
`Tabela` (cada `<Item>` é uma linha, com as células separadas por `;`, e as
colunas vêm de `Colunas="Nome,Nota"`), `SeletorData` (`Dia`, `Mes`, `Ano`) e
`SeletorHora` (`Hora`, `Minuto`). Componentes não visuais: `Temporizador`,
`DialogoArquivo`, `Menu` (a barra de menus) e `MenuContexto` (abre com o
botão direito sobre o controle do `Alvo`), que ficam direto na `<Janela>`. Os
menus têm `<ItemMenu Nome Texto AoClicar>`, que vira submenu quando tem itens
dentro, e `<Separador />`; um item com `AoClicar` precisa de `Nome`.
Contêineres: `Painel`, `Grupo` (moldura com título), `Abas` (com uma `<Aba>`
por página, cada uma de posição livre), `Rolagem` (conteúdo maior que a área,
com `LarguraConteudo` e `AlturaConteudo`), `Pilha`, `Grade` e `Encaixe`,
descritos abaixo.

Cada controle corresponde a um widget padrão do Slint na exportação:
`CaixaTexto` vira `LineEdit` ou, com `Multilinha`, `TextEdit`; `Deslizante`
vira `Slider`; `CaixaNumero`, `SpinBox`; `Interruptor`, `Switch`;
`BarraProgresso` (`Valor` de 0 a 100), `ProgressIndicator`;
`IndicadorOcupado`, `Spinner`; `Grupo`, `GroupBox`; `Abas` e `Aba`,
`TabWidget` e `Tab` (o `AoSelecionar` vira `changed current-index`);
`Rolagem`, `ScrollView`; `Tabela`, `StandardTableView`; `Menu`,
`MenuBar` com `Menu`, `MenuItem` e `MenuSeparator`; `MenuContexto`,
`ContextMenuArea` dentro do controle do `Alvo`; e `SeletorData` e
`SeletorHora`, um campo com um botão que abre o `DatePickerPopup` ou o
`TimePickerPopup`. Os seletores guardam números (`dia`, `mes`, `ano`; `hora`,
`minuto`), como o `DateTimePicker` do Windows Forms, para o código não
precisar ler datas em texto. O `Valor` do
`Deslizante` é `inteiro` no código, embora o `Slider` guarde `float`: o
programa exportado arredonda.

Atributos comuns a todos os controles visuais, além de posição e tamanho:

- `Margem` (espaço por fora) e, nos contêineres e em `Botao`, `Preenchimento`
  (espaço por dentro), com um, dois ou quatro números (`"8"`, `"8,4"`,
  `"8,4,8,4"`);
- `Alinhamento` e `AlinhamentoVertical` (`Inicio`, `Centro`, `Fim`,
  `Esticar`), usados dentro de `Pilha`, `Grade` e `Encaixe`;
- `Descricao`, o texto lido por leitores de tela quando o controle não tem
  texto visível próprio (uma `Imagem`, por exemplo).

Acessibilidade de teclado sem atributos extras: a **ordem de tabulação** é a
ordem dos elementos no `.design`, e um `_` no texto define a **tecla de
acesso** (`Texto="_Salvar"` mostra "Salvar" com o S sublinhado e responde a
Alt+S; `__` escreve um `_` literal).

#### Três níveis: do Windows Forms ao WPF

O aluno sobe de nível sem trocar de ferramenta nem de formato:

1. **Posição livre (Windows Forms).** `Janela` e `Painel` posicionam os filhos
   por `X` e `Y`, com `Largura`, `Altura` e `Ancora="Cima,Esquerda"`
   opcionais. É o comportamento padrão de arrastar e soltar no designer e não
   exige entender layout.
2. **Layout que se adapta (WPF).** `Pilha` empilha os filhos
   (`Orientacao="Vertical"` ou `"Horizontal"`, `Espaco`) e `Grade` os distribui
   em linhas e colunas (`Linhas="Auto,*"`, `Colunas="120,*"`, com `Linha` e
   `Coluna` em cada filho). Dentro deles não há `X`/`Y`: a posição é automática,
   e o diagnóstico explica isso. Todo controle aceita `Margem`. Uma `Pilha` ou
   `Grade` que é o único filho de `Janela` ou `Painel` ocupa todo o espaço; caso
   contrário, é posicionada por `X`/`Y` como qualquer controle. O designer
   continua arrastando controles para dentro deles.

   `Encaixe` monta o layout clássico de aplicativo: cada filho declara
   `Encaixar="Cima"`, `"Baixo"`, `"Esquerda"` ou `"Direita"` e ocupa aquela
   borda, na ordem do arquivo; o último filho sem `Encaixar` preenche o espaço
   que sobra.

   ```xml
   <Encaixe>
       <Rotulo Encaixar="Cima" Texto="Cadastro de alunos" />
       <Pilha Encaixar="Esquerda" Largura="160"> ... </Pilha>
       <Grade> ... </Grade>
   </Encaixe>
   ```

   Os atributos que o filho declara para o contêiner ler (`Linha`, `Coluna`,
   `Encaixar`) são o equivalente às propriedades anexadas do WPF; a ajuda os
   apresenta como "propriedades que o pai usa para posicionar o filho".
3. **Vinculação de exibição (WPF simplificado).** Um atributo pode mostrar o
   estado do programa com `{dados.campo}`, a mesma sintaxe da interpolação de
   cadeias (ADR 0020):

   ```xml
   <Rotulo Nome="lblResultado" Texto="Resultado: {dados.resultado}" />
   <Botao Nome="btnSalvar" Texto="Salvar" Habilitado="{dados.pode_salvar}" />
   ```

   - Só são aceitos caminhos de campos de `dados` (`{dados.pessoa.nome}`), sem
     chamadas nem operações: a marcação mostra o estado, não calcula.
   - Em atributos de texto, o valor pode misturar texto e vínculos, com os tipos
     escalares do ADR 0020. Em atributos de outro tipo, o valor deve ser
     exatamente um vínculo `{...}` do tipo do atributo.
   - `\{` e `\}` escrevem chaves literais, como nas cadeias FERRO.
   - Nos atributos de exibição, a vinculação é de mão única (estado → tela).
     Depois de cada handler, os vínculos são reavaliados.
   - Nos controles de entrada, a vinculação é de **mão dupla**: em
     `<CaixaTexto Texto="{dados.nome}" />`, digitar atualiza `dados.nome`, e
     uma mudança em `dados.nome` atualiza o campo. Vale para `Texto` de
     `CaixaTexto`, `Marcado` de `CaixaSelecao` e `BotaoOpcao` e `Selecionado`
     de `Lista` e `Combo`. O valor vinculado deve ser exatamente um caminho
     `{dados.campo}` do tipo do atributo. Com isso, um formulário funciona sem
     um handler por campo; o handler `AoAlterar` continua disponível para
     reagir à mudança.
   - Uma regra de negócio decide se uma ação está disponível com
     `Habilitado="{dados.pode_salvar}"`, no lugar dos comandos com
     `CanExecute` do WPF.
   - O designer mostra os vínculos com **dados de exemplo**: o aluno define
     valores de exemplo para os campos de `Dados` no painel de propriedades, e
     o modo visual exibe "Resultado: 42" em vez de `{dados.resultado}`. Os
     exemplos ficam no `.design` (`<DadosExemplo resultado="42" />`, filho da
     `<Janela>`), são ignorados na execução e na exportação, e só aceitam
     campos e tipos que existem no registro. É o único elemento cujos
     atributos não seguem o PascalCase: eles são os nomes dos campos do
     registro, como escritos no `.fer`.

### 3. Designer visual na IDE

Abrir um nó de tela no Explorador abre o **modo visual**, com três vistas:

| Vista | O que mostra |
|---|---|
| *Design* | Só a janela, com arrastar e soltar |
| *Dividido* | A janela em cima e o `.design` embaixo. Arrastar um controle muda o pseudo-XAML na hora, e editar o texto move o controle |
| *Código* (F7, como no Visual Studio) | O `.fer` da tela |

A vista *Dividido* é a que mais ensina: o aluno vê que o designer apenas
escreve o `.design` por ele. Abrir o arquivo `.design` diretamente mostra o
pseudo-XAML no editor de texto, com validação e autocompletar, e um botão para
ir ao modo visual.

O modo visual oferece:

- **Caixa de ferramentas** com os controles e contêineres da seção 2,
  arrastáveis para a janela, para um `Painel` ou para dentro de uma `Pilha` ou
  `Grade`;
- seleção, movimentação e redimensionamento com alças, grade com *snap*, guias
  de alinhamento, desfazer/refazer; em `Pilha` e `Grade`, arrastar reordena ou
  muda a célula em vez de mover por `X`/`Y`;
- **árvore de elementos**, que mostra o aninhamento da marcação e permite
  envolver uma seleção num `Painel`, `Pilha` ou `Grade`;
- **painel de propriedades** com as abas *Propriedades* e *Eventos*;
- **duplo clique** num controle cria o handler do evento padrão no code-behind
  (por exemplo `btnSomar_clicar`) e leva o cursor até ele;
- componentes não visuais aparecem numa faixa abaixo da janela.

O designer é implementado na própria IDE (Tauri + DOM), evoluindo o
renderizador da prévia visual atual. Nenhum framework de UI Rust é embutido na
IDE.

### 4. Code-behind com handlers puros

A partir de cada `.design`, o frontend FERRO gera um `registro` com o nome da
janela, que tem um campo por controle nomeado e as propriedades editáveis de
cada um, além do campo `dados`. Os atributos em PascalCase viram campos em
minúsculas com `_` (`Texto` → `texto`, `TextoVazio` → `texto_vazio`). Um
handler recebe a janela e **devolve a janela atualizada**.

```xml
<Janela Nome="JanelaPrincipal" Titulo="Calculadora" Largura="360" Altura="240"
        Dados="Conta">
    <Pilha Margem="16" Espaco="8">
        <CaixaTexto Nome="txtA" TextoVazio="Primeiro número" />
        <CaixaTexto Nome="txtB" TextoVazio="Segundo número" />
        <Botao Nome="btnSomar" Texto="Somar" AoClicar="btnSomar_clicar" />
        <Rotulo Nome="lblResultado" Texto="{dados.mensagem}" />
    </Pilha>
</Janela>
```

O texto dos campos é lido como `cadeia` bruta; a conversão para `inteiro`
continua explícita com `Tipos.para_*` e `Resultado`, conforme a exceção
`UI.entrada` registrada na matriz de migração:

```ferro
registro Conta {
    mensagem: cadeia
}

funcao btnSomar_clicar(tela: JanelaPrincipal) -> JanelaPrincipal {
    seja mutavel t: JanelaPrincipal = tela;
    escolha Tipos.para_inteiro(t.txtA.texto) {
        caso Resultado::Ok(a) => {
            escolha Tipos.para_inteiro(t.txtB.texto) {
                caso Resultado::Ok(b) => {
                    t.dados.mensagem = "Resultado: {a + b}";
                }
                caso Resultado::Erro(_) => {
                    t.dados.mensagem = "O segundo valor não é um número";
                }
            }
        }
        caso Resultado::Erro(_) => {
            t.dados.mensagem = "O primeiro valor não é um número";
        }
    }
    retorne t;
}
```

- Para o aluno, o código se lê como Windows Forms ("altero o texto do
  rótulo") nos níveis 1 e 2, e como WPF ("altero os dados e a tela acompanha")
  no nível 3. Por baixo, continua sendo a transição pura do ADR 0017:
  `atualizar(estado, evento) -> estado`, sem `&mut` nem regras de empréstimo
  no caminho crítico.
- Uma propriedade vinculada na marcação é somente leitura no code-behind:
  atribuir `t.lblResultado.texto` quando `Texto` usa `{dados...}` é
  diagnóstico, para que a tela tenha uma única fonte de verdade. Na
  vinculação de mão dupla, o valor digitado é lido e alterado em `t.dados`, e
  não no campo do controle.
- `dados` e os handlers puros fazem o papel do *view model* do MVVM, sem a
  cerimônia: como o estado é recalculado a cada evento, não há notificação de
  mudança (`INotifyPropertyChanged`) para o aluno implementar.
- O registro de `Dados` começa com os valores padrão de cada campo (`0`, `""`,
  `falso`, vetor vazio). O handler opcional `AoAbrir` da janela ajusta o
  estado inicial.
- A VM registra a janela antes e depois de cada evento. Isso habilita a
  inspeção de estado e o histórico (*time-travel*) no depurador.
- A ligação entre `AoClicar="btnSomar_clicar"` e a função é verificada em
  tempo de análise: um handler ausente, com assinatura errada ou de outra
  janela gera diagnóstico em português com posição no `.design` e no `.fer`.
  O mesmo vale para vínculos com campo inexistente ou de tipo errado.
- O registro gerado não é escrito em disco. Ele é sintetizado na HIR a partir
  do `.design`, aparece no autocompletar e nas dicas, e é regenerado a cada
  mudança do layout.
- O ciclo de vida segue o ADR 0017, com orçamento por evento (tempo ativo do
  handler, memória de cadeias, número de controles) e cancelamento pelo host.

### 5. Execução em janela própria e serviços do SO

- **Prévia** no designer: renderizador DOM, sem executar handlers, ou com
  execução opcional na própria aba.
- **Executar**: abre uma **janela Tauri separada**, com título, tamanho e
  ícone do `.ferproj`/`.design`, e a VM FERRO conduzindo os eventos. Fechar a
  janela encerra a execução.
- Serviços do SO entram como módulos nativos da VM (`Op::CallNative`), com
  permissões explícitas no manifesto: `Dialogo` (abrir, salvar, mensagem,
  confirmação), `Arquivos` (restrito à pasta do projeto, como hoje),
  `AreaTransferencia` e `Notificacao`. O comportamento observável de cada
  serviço é especificado para que a VM e o Rust exportado se comportem igual.
- **Permissões** *(Emenda 4)*: o `<Projeto>` declara os serviços que as telas
  usam no atributo `Permissoes`, separados por vírgula:

  ```xml
  <Projeto Nome="Notas" JanelaInicial="JanelaPrincipal" Permissoes="Dialogo,Arquivos" />
  ```

  - Serviços aceitos: `Arquivos`, `Dialogo`, `AreaTransferencia` e
    `Notificacao`. Nome desconhecido é erro, com sugestão quando parece um
    serviço (`dialogo` → `Dialogo`); repetição é aviso.
  - Na execução, um serviço não declarado não roda: o erro diz o que
    acrescentar ("acrescente `Dialogo` em `Permissoes` no .ferproj"). O
    `Arquivos` só recebe a pasta do projeto quando está entre as permissões.
  - Uma tela fora de um projeto (sem `.ferproj` na pasta) não tem restrição.
  - Foi preferido a um elemento filho por serviço (`<Permissao Nome="..." />`)
    por ser uma linha só e seguir o estilo das listas da marcação.

### 6. Exportação para Rust com Slint

A exportação Cargo de um projeto desktop usa o **[Slint](https://slint.dev)**
como framework de UI do binário gerado:

- cada `.design` é traduzido para um componente `.slint`. Posição livre vira
  `x`/`y`, `Pilha` vira `VerticalLayout`/`HorizontalLayout`, `Grade` vira
  `GridLayout`, `Encaixe` vira uma combinação desses layouts (o Slint não tem
  um equivalente direto), e vínculos `{dados.campo}` viram *bindings* de propriedade do
  Slint; propriedades e *callbacks* mapeiam quase um para um;
- o code-behind é traduzido pelo `ferro-rust`: o registro da janela vira uma
  `struct` Rust; cada handler vira uma função `fn(JanelaPrincipal) ->
  JanelaPrincipal`, ligada ao *callback* do Slint por um adaptador gerado que
  lê as propriedades dos controles, chama o handler e escreve o resultado de
  volta;
- o projeto exportado usa o estilo nativo do Slint para a plataforma (Fluent no
  Windows, Cupertino no macOS, Fluent ou Qt no Linux);
- a exportação continua opcional: executar e depurar dentro da IDE não exige
  `rustc`.

Slint foi escolhido porque: (a) a descrição de tela em marcação, com posição
absoluta, layouts e *bindings*, corresponde diretamente aos três níveis do
`.design`; (b) é estável e
mantido há anos; (c) gera executáveis de poucos megabytes; (d) roda em
Windows, macOS, Linux e na Web; (e) possui um interpretador
(`slint-interpreter`) que pode, no futuro, servir de prévia nativa sem
compilação.

**Licença.** O Slint é distribuído sob GPLv3, sob a *Royalty-free License* ou
sob licença comercial. O Ferro Studio RS **não** incorpora o Slint na IDE.
Ele é apenas uma dependência dos projetos que o aluno exporta. O modelo gerado
declara a dependência e inclui a atribuição exigida pela *Royalty-free
License*, e o README do projeto exportado explica as opções de licença. O texto
vigente da licença deve ser conferido antes da primeira versão publicada da
exportação.

### 7. Relação com `UI.*`

A tela (`.design` com code-behind `.fer`) é a **única** forma de criar
interfaces em FERRO. O
`UI.*` do ADR 0017 foi aposentado em etapas, conforme o
[ADR 0021](0021-tela-como-forma-unica-de-interface-ferro.md), e saiu da
linguagem em 2026-11-28. Do ADR 0017
permanecem o modelo de estado puro, o orçamento por evento, o histórico e a VM
em WASM para a prévia. Nada aqui antecipa os gates de retirada de `.por`/`.pex`
do ADR 0016.

### 8. Conceitos do WPF: o que entra e o que fica de fora

O critério é o que ajuda a pensar em estrutura de interface; o que existe para
construir frameworks ou interfaces muito elaboradas fica de fora.

| Conceito do WPF | No FERRO | Quando |
|---|---|---|
| Separação XAML + code-behind | `.design` + `.fer` | Fase 1 |
| Árvore lógica | Aninhamento das tags e árvore de elementos do designer | Fase 2 |
| `StackPanel`, `Grid`, `DockPanel`, `Canvas` | `Pilha`, `Grade`, `Encaixe`, posição livre em `Janela`/`Painel` | Fase 2 |
| `Margin`, `Padding`, alinhamentos | `Margem`, `Preenchimento`, `Alinhamento`, `AlinhamentoVertical` | Fase 2 |
| Propriedades anexadas | `Linha`, `Coluna`, `Encaixar` | Fase 2 |
| `TabIndex`, teclas de acesso, `AutomationProperties.Name` | Ordem das tags, `_` no texto, `Descricao` | Fase 2 |
| Unidades independentes de resolução | Pixels lógicos | Fase 2 |
| Data binding de mão única e dupla | `{dados.campo}` | Fase 4 |
| `CanExecute` de comandos | `Habilitado="{dados...}"` | Fase 4 |
| Dados de tempo de design (`d:DataContext`) | `<DadosExemplo>` | Fase 4 |
| MVVM | `dados` + handlers puros, sem notificação de mudança | Fase 4 |
| `DataTemplate` | `<Lista Itens="{dados.alunos}">` com `<ModeloItem>` para cada `registro` | Depois |
| `Style`, `ResourceDictionary`, temas | `<Estilo Para="Botao" ... />` na janela ou no projeto, temas claro e escuro | Depois |
| Validação (`IDataErrorInfo`) | `Erro="{dados.erro_idade}"` junto do campo, ligado a `Resultado` e `Tipos.para_*` | Depois |
| Várias janelas e diálogos (`ShowDialog`) | `Telas.abrir` com função de retorno que recebe um `Opcao` (seção 9) | Emenda 5 |

Não serão adotados: eventos roteados (*bubbling*/*tunneling*), dependency
properties declaradas pelo aluno, `ControlTemplate`, *triggers* e
`VisualStateManager`, *storyboards* e animações, conversores
(`IValueConverter`, substituídos pela interpolação e pela formatação do
`escreva`), `ICommand` (substituído por handler + `Habilitado`) e o modelo de
conteúdo arbitrário (o máximo previsto é um `Botao` com `Icone`). Cada um é um
conceito a mais antes de o primeiro programa funcionar, sem ganho
proporcional no aprendizado.

### 9. Várias janelas *(Emenda 5)*

Um projeto tem várias telas, e uma tela abre outra pelo nome. A tela aberta
fica por cima da que a abriu e bloqueia essa tela até ser fechada, como o
`ShowDialog` do Windows Forms.

```ferro
// JanelaPrincipal.fer: abre a edição da conta e recebe a conta editada
funcao btnEditar_clicar(tela: JanelaPrincipal) -> JanelaPrincipal {
    Telas.abrir("EditarConta", tela.dados, "edicao_terminou");
    retorne tela;
}

funcao edicao_terminou(tela: JanelaPrincipal, resposta: Opcao<Conta>) -> JanelaPrincipal {
    seja mutavel t: JanelaPrincipal = tela;
    escolha resposta {
        caso Opcao::Algum(conta) => { t.dados = conta; }
        caso Opcao::Nenhum => { }
    }
    retorne t;
}

// EditarConta.fer: a tela aberta termina com concluir ou fechar
funcao btnSalvar_clicar(tela: EditarConta) -> EditarConta {
    Telas.concluir();
    retorne tela;
}
```

- `Telas.abrir("Nome")` abre a tela `Nome` do projeto, sem dados e sem
  resposta. `Telas.abrir("Nome", dados, "funcao")` entrega `dados` como o
  `dados` inicial da tela aberta, antes do `AoAbrir` dela, e chama `funcao`
  quando ela fechar. O nome da tela e o da função são textos literais, para
  que a análise confira os dois.
- A função de retorno recebe a janela e um `Opcao` com o tipo de `dados`, e
  devolve a janela: `funcao f(tela: J, resposta: Opcao<Conta>) -> J`. A
  análise confere a assinatura, como faz com os eventos do `.design`.
- `Telas.concluir()` fecha a tela atual e a função de retorno recebe
  `Opcao::Algum` com os `dados` dela. `Telas.fechar()` e o botão de fechar da
  janela entregam `Opcao::Nenhum`. Na janela inicial, os dois encerram o
  programa.
- As chamadas de `Telas` só registram o pedido. A tela abre, ou fecha, quando
  o handler termina, com a janela que ele devolveu. O handler continua puro e
  não fica parado à espera de outra janela. É assim que a VM, a janela Tauri
  e o Slint exportado podem se comportar igual: o Slint não tem um laço de
  eventos aninhado para um diálogo que bloqueia o handler.
- Cada tela declara o próprio registro de `Dados`. Para entregar dados, o
  registro das duas telas precisa ter o mesmo nome e os mesmos campos, com os
  mesmos tipos; a execução confere e explica a diferença. Um módulo com
  tipos compartilhados entre as telas fica para depois.
- `Telas` não precisa de permissão no `.ferproj`: abre só telas do próprio
  projeto.
- Na exportação, todas as telas da pasta entram no mesmo projeto Cargo: cada
  tela vira um módulo Rust e um componente Slint, os registros de dados ficam
  em `ui/dados.slint`, compartilhados, e os dados viajam entre as telas como a
  `struct` Slint deles. Um registro com o mesmo nome precisa ter os mesmos
  campos em todas as telas. O Slint não tem janela modal: no programa
  exportado, a janela de baixo continua recebendo cliques, e abrir uma tela
  que já está aberta não faz nada.
- Fica para depois: telas que não bloqueiam a que as abriu (janelas
  independentes, como o `Show` do Windows Forms), abrir a mesma tela mais de
  uma vez ao mesmo tempo e trocar mensagens entre telas abertas.

Alternativas consideradas:

- **Chamada que espera a resposta** (`seja r = Telas.mostrar(...)`, como o
  `ShowDialog`). Rejeitada: no Slint exportado o handler roda dentro do laço
  de eventos, que não aninha, e na VM o handler pararia no meio da execução
  com a janela antiga.
- **Abrir a tela pelo `.design`** (`AoClicar="abrir:EditarConta"`). Rejeitada:
  não entrega dados nem recebe resposta, e esconde do código o que acontece.

## Alternativas consideradas

### Dois arquivos soltos, agrupados só no Explorador (Emenda 2)
Substituída pela Emenda 6. Funcionava na IDE, mas fora dela renomear ou mover
um arquivo e esquecer o outro quebrava a tela sem aviso, e a pasta do projeto
ficava com dois arquivos por janela.

### Um arquivo `.tela` com o desenho e o código juntos
Rejeitada. Exigiria um formato novo, que mistura marcação e código, e o
editor, a exportação e os testes de paridade passariam a separar as duas
partes. A pasta mantém os dois formatos como são.

### Um arquivo `.tela` que aponta para o `.design` e o `.fer`
Rejeitada. Seria um terceiro arquivo para manter em sincronia com os outros
dois; a pasta já faz esse papel.

### Sintaxe de chaves (versão inicial deste ADR)
Substituída pela Emenda 1. Era mais curta, mas não lembrava nenhuma
tecnologia que o aluno encontrará depois. A marcação de tags é reconhecível de
HTML e transfere diretamente para XAML.

### XAML completo, com namespaces e extensões de marcação
Rejeitada. `xmlns`, `x:Name`, `{Binding Path=..., Mode=...}` e conversores são
cerimônia que não ensina programação. O pseudo-XAML mantém a estrutura e
troca as extensões pela interpolação que o aluno já conhece.

### Um elemento `<Tela>` separado para posição livre
Rejeitada. `Janela` e `Painel` já posicionam livremente; um elemento a mais
seria um conceito a mais no nível 1.

### Handlers com `&mut JanelaPrincipal` ou objetos mutáveis compartilhados
Rejeitada. É mais fiel ao Windows Forms, mas exigiria referências mutáveis e
checagem de empréstimos no frontend FERRO antes da Fase 2 do ADR 0016, além de
impedir os snapshots imutáveis que o depurador usa.

### Iced como alvo de exportação
Rejeitada para projetos desktop. O modelo Elm/MVU casa com o ADR 0017, mas o
layout é só em código, sem posicionamento absoluto nem marcação, o que
afastaria o binário exportado do que o designer mostra.

### FerroUI (XAML compilado, estilo WPF/Avalonia)
Adiada. É o mais parecido com WPF, mas está em 0.x com API instável, tem um
único mantenedor, gera binários grandes e usa outra pilha WASM. Pode virar um
segundo alvo de exportação, porque o `.design` não depende de framework.

### Usar o `.slint` diretamente como formato do designer
Rejeitada. Prenderia o formato do projeto, os diagnósticos e a prévia Web à
gramática e às versões do Slint, e exigiria o parser do Slint no núcleo WASM
da IDE.

### Embutir um framework de UI nativo na IDE para a prévia
Rejeitada. A IDE é Tauri + DOM. Um segundo renderizador dentro dela
duplicaria entrada, foco e acessibilidade sem ganho para o aluno.

### Exportar como aplicativo Tauri com a VM embutida
Rejeitada como caminho principal. Garantiria paridade total, mas não seria
"Rust real", carregaria WebView como dependência e contrariaria a ponte para
Rust do produto. Pode ser oferecida depois como "empacotar sem compilar".

## Consequências

- **Fase 1 (formato e projeto):** crate de parser, validação e formatação do
  `.design` em pseudo-XAML; manifesto `.ferproj`; modelo *Aplicativo Desktop
  FERRO*; reconhecimento do projeto e dos nós de tela no Explorador.
- **Fase 2 (designer, níveis 1 e 2):** modo visual com as vistas *Design*,
  *Dividido* e *Código*, canvas, caixa de ferramentas, árvore de
  elementos, seleção, movimentação, redimensionamento, painel de propriedades,
  desfazer/refazer e sincronização com o texto; `Janela`/`Painel` livres,
  `Pilha`, `Grade` e `Encaixe`; `Margem`, `Preenchimento`, alinhamentos,
  ordem de tabulação, teclas de acesso e `Descricao`.
- **Fase 3 (code-behind e execução):** síntese do registro da janela na HIR,
  verificação das ligações de eventos, criação do handler por duplo clique,
  execução em janela Tauri separada e snapshots no depurador; prévia visual da
  IDE e playground passam a usar telas (ADR 0021).
- **Fase 4 (vinculação, nível 3):** `{dados.campo}` em atributos, de mão única
  na exibição e de mão dupla nos controles de entrada; `Habilitado`
  vinculado; `<DadosExemplo>` no designer; verificação de tipos e
  propriedades vinculadas somente leitura.
- **Fase 5 (serviços do SO):** `Dialogo`, `Arquivos`, `AreaTransferencia`,
  `Notificacao` e `Temporizador`, com permissões no manifesto.
- **Fase 6 (exportação Slint):** `.design` → `.slint`, adaptadores de
  *callbacks* e testes de paridade entre a VM e o binário exportado. Os
  cenários de paridade (`crates/ferro-service/tests/paridade`) rodam na VM em
  todo CI; o workflow `paridade-slint.yml` compila os projetos exportados e
  roda os mesmos cenários com o backend de testes do Slint quando muda o
  tradutor, o gerador Rust ou os cenários.
- **Depois:** modelos de itens (`<ModeloItem>`), estilos e temas, validação
  junto do campo e células que ocupam várias linhas ou colunas.
- **Telas em pasta (Emenda 6):** a pasta `X.tela` no modelo, no Explorador,
  em `Telas.abrir`, na exportação e nos testes de paridade; o comando
  *Nova tela*; a conversão das telas soltas.
- **Várias janelas (Emenda 5):** `Telas.abrir`, `Telas.concluir` e
  `Telas.fechar` na linguagem e na VM; telas empilhadas na execução Tauri;
  exportação Slint de todas as telas do projeto.
- A HIR passa a aceitar tipos sintetizados de fora do código-fonte `.fer`,
  com *source maps* que apontam para o `.design`.
- Testes de paridade passam a cobrir a sequência de eventos → estado da janela
  na VM e no binário Slint, documentando diferenças inevitáveis de host
  (fontes, métricas de texto, aparência nativa).
- A exportação passa a depender de uma biblioteca externa (Slint). Atualizações
  de versão do Slint precisam de testes de regressão do gerador.
- O crate `ferro-tela` do PR #256, escrito com a sintaxe de chaves, é
  convertido para a marcação de tags e para a extensão `.design` antes da
  mesclagem. Esquema, validação e diagnósticos são mantidos; o nome do crate
  continua, porque ele trata do conceito de tela.
