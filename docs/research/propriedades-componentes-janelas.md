# Propriedades dos componentes de janela

Inventário da issue [#487](https://github.com/wendelmax/ferro-studio/issues/487), parte do plano da [#474](https://github.com/wendelmax/ferro-studio/issues/474). Conferido em `crates/ferro-tela/src/schema.rs`, `crates/ferro-service/src/designer.rs` e `apps/desktop/src/designer/`.

## Contrato atual

- `schema.rs` é a fonte de atributos aceitos, valores, limites, vínculos, eventos e posição permitida.
- O backend expõe esse esquema à IDE; `properties-model.ts` seleciona as propriedades compatíveis com o componente e seu contêiner.
- `side-panel.ts` grava alterações como edições no `.design`. Booleanos, escolhas, números e âncoras têm editores próprios. Tipos restantes caem em campo de texto.
- `canvas-model.ts` transforma os atributos em prévia; a implementação tem cobertura por tipo visual, que deve ser ampliada junto com cada propriedade nova.
- O `.design` permanece a fonte dos valores visuais. O code-behind `.fer` declara os controles pelo atributo `Nome` e recebe os nomes dos handlers dos atributos de evento; propriedades não devem ser duplicadas no `.fer`.

## Matriz dos elementos

Todos os controles e contêineres visuais herdam `Nome`, tamanho, posição ou encaixe, âncoras, margem, alinhamentos, visibilidade, habilitação, dica e descrição, sujeitos ao contêiner. A janela tem seus próprios atributos. A tabela abaixo lista os atributos específicos.

| Elemento | Categoria/layout | Atributos específicos | Evento no esquema |
| --- | --- | --- | --- |
| Janela | contêiner livre | Titulo, Largura, Altura, Redimensionavel, Preenchimento, Dados | AoAbrir, AoFechar |
| Rotulo | controle | Texto | — |
| Botao | controle | Texto, Preenchimento | AoClicar |
| CaixaTexto | controle | Texto, TextoVazio, SomenteLeitura, Senha, Multilinha | AoAlterar |
| CaixaSelecao | controle | Texto, Marcado | AoAlterar |
| BotaoOpcao | controle | Texto, Marcado, Grupo | AoAlterar |
| Lista | controle de itens | Selecionado; filhos Item | AoSelecionar |
| Combo | controle de itens | Selecionado; filhos Item | AoSelecionar |
| Deslizante | controle | Valor, Minimo, Maximo | AoAlterar |
| CaixaNumero | controle | Valor, Minimo, Maximo | AoAlterar |
| Interruptor | controle | Texto, Marcado | AoAlterar |
| BarraProgresso | controle | Valor, Indeterminado | — |
| IndicadorOcupado | controle | Ativo | — |
| Tabela | controle de itens | Colunas; filhos Item; Selecionado | AoSelecionar |
| SeletorData | controle | Dia, Mes, Ano | AoAlterar |
| SeletorHora | controle | Hora, Minuto | AoAlterar |
| Imagem | controle | Arquivo | — |
| Painel | contêiner livre | Titulo, Borda, Preenchimento | — |
| Grupo | contêiner livre | Titulo | — |
| Abas | contêiner de abas | AbaAtual; filhos Aba | AoSelecionar |
| Aba | contêiner livre | Titulo | — |
| Rolagem | contêiner livre | LarguraConteudo, AlturaConteudo | — |
| Pilha | contêiner empilhado | Orientacao, Espaco, Preenchimento | — |
| Grade | contêiner em grade | Linhas, Colunas, Espaco, Preenchimento | — |
| Encaixe | contêiner por borda | Preenchimento | — |
| Temporizador | componente | Intervalo, Ativo | AoDisparar |
| Menu | componente de menu | filhos ItemMenu e Separador | — |
| MenuContexto | componente de menu | Alvo; filhos ItemMenu e Separador | — |
| ItemMenu | item de menu | Texto, Habilitado; filhos ItemMenu para submenu | AoClicar |
| Separador | item de menu | — | — |
| DialogoArquivo | componente | Titulo, Modo, Filtro | — |

## Lacunas observadas e ordem sugerida

O painel já cobre edição genérica de quase todos os atributos e separa eventos numa aba própria. O principal problema de uso é que valores estruturados parecem texto livre: `Espessura` (Margem/Preenchimento), `Trilhas` (Linhas/Colunas), `ResourcePath` (Imagem.Arquivo) e `Names` (Tabela.Colunas). A prévia da Imagem mostra o caminho como texto, em vez do arquivo visual.

Ordem de implementação em fatias:

1. Editor de `Espessura` por lado: issue #491.
2. Editor de colunas de `Tabela` como lista: issue #488.
3. Editor de trilhas de `Grade`: issue #490.
4. Escolha e prévia de arquivos no componente `Imagem`: issue #489.

Cada fatia deve preservar a serialização existente, manter `.design` como fonte visual e atualizar a prévia a partir do mesmo esquema. A auditoria não encontrou necessidade de duplicar propriedades no code-behind `.fer`.
