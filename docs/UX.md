# Experiência de uso da IDE

Este documento define os princípios de interação, a organização atual da IDE e
os critérios para evoluir suas telas. É uma especificação do produto; planos de
implementação, auditorias e relatórios de agentes não são contratos de UX.

## Direção do produto

O Ferro Studio é uma aplicação desktop Rust + Tauri para aprender lógica,
Ferro e Rust real. Ferro (`.fer`) é a linguagem autoral e o caminho
principal de aprendizagem; arquivos Rust (`.rs`) permitem avançar para a
linguagem e a toolchain reais. A interface deve ser familiar para quem aprende
programação e evoluir em função desses fluxos.

O suporte a pseudocódigo clássico (`.por`/`.pex`) foi retirado na Fase 6 do
[ADR 0016](adr/0016-ferro-como-linguagem-autoral-e-retirada-do-por.md). Quando o
usuário tenta abrir um arquivo `.por` ou `.pex`, a interface e a CLI informam
que o formato não é suportado, sem converter nem modificar o arquivo.

## Princípios de experiência

1. **Execução verdadeira.** A IDE só apresenta como saída de execução o
   resultado devolvido pelo runtime para a revisão atual do arquivo. Exemplos,
   resultados ilustrativos e simulações são identificados como tais.
2. **Origem sempre visível.** O aluno consegue distinguir código escrito por
   ele, Rust gerado a partir da revisão atual, exemplos editoriais e estados
   simulados. Uma tradução pendente ou desatualizada não é apresentada como
   correspondência atual.
3. **Ver o Rust não muda o programa.** Não há modos de aprendizagem (ADR
   0024): o botão Rust abre a prévia do Rust gerado ao lado do pseudocódigo, e
   o painel Aprender segue o arquivo aberto (exemplos em Ferro num `.fer`, com
   "Ver em Rust" recolhido; em Rust num `.rs`). Nada disso troca o dialeto do
   arquivo, reescreve seu conteúdo ou converte `.fer` em `.rs`.
4. **Progresso exige evidência.** Abrir conteúdo, ler uma explicação ou iniciar
   um exercício não conclui uma etapa. O progresso só muda quando a solução
   revisada passa em todos os testes definidos para o exercício.
5. **Simulações são didáticas, não telemetria.** O laboratório de ownership
   explica cenários pré-definidos. Deve informar que não executa o código do
   aluno, não inspeciona memória real e não produz um trace Rust.
6. **A ação seguinte é clara e reversível.** Salvar, executar, depurar,
   interromper e exportar têm estados e resultados explícitos. Comparar ou
   visualizar código gerado não altera o fonte do aluno.
7. **A linguagem da interface é direta.** Diagnósticos em português informam o
   problema, sua localização e, quando disponível, uma ação para corrigi-lo.
   Recursos ainda não suportados são descritos sem sugerir compatibilidade que
   não existe.
8. **Acessibilidade faz parte do comportamento.** Funcionalidades essenciais
   são operáveis por teclado, têm foco visível, nomes acessíveis e estados
   anunciados; cor nunca é o único indicador de erro, sucesso ou seleção.

## Organização atual da IDE

### Início

Ao abrir a IDE, a página inicial ocupa a janela sozinha, como a janela de
início do Visual Studio: sem abas, painéis ou barra de atividades. Criar, abrir
ou retomar algo (ou *Continuar sem abrir nada*) revela a IDE completa; depois
disso, a página inicial segue como a guia Início. Ela tem duas vistas:

- **Começar:** à esquerda, *Abrir recente* (nome e pasta de cada arquivo); à
  direita, os cartões Novo Projeto, Novo Arquivo (Ferro `.fer`, ou Rust `.rs`
  pelo menu ▾), Abrir Projeto (escolhe um `.projeto` ou `.programa`, abre a
  raiz e a entrada inicial; `Ctrl+Shift+O`), Abrir Pasta, Abrir
  Arquivo e *Aprender a programar*, que vira
  *Continuar aprendendo* com a lição em que o aluno parou.
- **Aprender:** o cartão *Continue de onde parou* com a próxima lição e a
  barra de progresso; a trilha de lições por etapa (✓ concluída, destaque na
  atual), com os exemplos de cada etapa e o Laboratório de Ownership; o
  catálogo de exemplos; todas as lições (e importar `.licao`); e os conceitos
  ao lado do código (painel Aprender nos Utilitários).

Ao abrir uma lição da trilha, a **barra de lição** aparece acima do editor,
como nas trilhas do IntelliJ: posição na trilha, *Verificar* (roda os casos de
teste), *Dica* (uma de cada vez) e *Próxima lição*, que vira o botão principal
quando todos os casos passam.

O progresso (lições concluídas e a lição atual) fica em `aprendizado.json`, na
pasta de configuração da IDE, e é lido ao iniciar para sempre continuar de onde
parou. O progresso antigo, guardado no navegador, é migrado para o arquivo na
primeira vez.

Ajuda FERRO, Dicas de interface, Atalhos, Alertas e Sobre ficam no rodapé da
página inicial.

`F3` abre uma dica aleatória, com abas `Sintaxe | IDE`, botão “Sortear outra” e botão “Abrir ajuda” nas dicas de sintaxe.

### Espaço de trabalho

- **Programa multi-projeto:** o `.programa` ocupa a única raiz do Explorador
  e lista projetos `.projeto` e suas referências. Por exemplo, no
  [Arcade](adr/0025-programa-multi-projeto.md), Jogo pode ser a partida e
  Regras sua biblioteca. Escolher a partida ou fechar um projeto não fecha
  a raiz nem reescreve o manifesto. O salvamento automático das abas continua
  funcionando. `F1` sobre `Programa`, `Projeto`, `Referencia` ou `Biblioteca`
  abre **Projetos e programas** na Ajuda.
- **Executar e exportar um `.programa`:** Executar usa a VM por padrão.
  Com partida Jogo, **Executar como Rust** pelo workspace Cargo fica
  indisponível. A ação **Exportar jogo para Rust (Macroquad)** exporta um
  projeto nativo separado; a exportação pelo Explorador gera o workspace
  Cargo completo.
- **Barra superior (`TitleBar`):** monograma `Fe` da marca (ADR 0023), seletor do projeto aberto, ações primárias (`Executar`, `Depurar`, `Parar`, `Compilar ▾`, `Rust`, `Tela`) e controles da janela. Cada ação existe num lugar só e segue o arquivo aberto: num programa, Executar roda na VM e Compilar (`Ctrl+Shift+B`) gera o executável em `dist/`; o menu ▾ tem ainda *Lançar release…* (um executável e um `.zip` por sistema: Windows, Linux e macOS, em x64 e ARM64) e *Exportar para Rust (Cargo)*. Numa tela (o `.design` ou o código dela), Executar abre a janela da tela e Compilar abre o menu, em que vale a exportação para Rust com a interface em Slint (telas ainda não viram executável). Depurar vale só para programas.
- **Criar instalador** (Compilar ▾): um instalador por sistema, montado pela própria IDE, de qualquer sistema para qualquer sistema, e todos conferem os requisitos antes de instalar. **Windows:** `.msi` do Windows Installer, por usuário e sem administrador (`%LOCALAPPDATA%\Programs`), que confere a versão do Windows (`LaunchCondition`), a arquitetura e o espaço em disco, cria os atalhos, aparece em "Adicionar ou remover programas" (desinstalar e reparar), substitui a versão anterior e aceita instalação silenciosa (`msiexec /i app.msi /qn`); não há dependências extras, porque o runtime do C vai dentro do app. **Linux:** `.deb` (Ubuntu, Debian, Mint) com as dependências declaradas, que o apt instala sozinho, e `.tar.gz` com `instalar.sh`, que confere arquitetura, glibc 2.35 e as bibliotecas de janela e oferece instalar o que falta pelo apt/dnf/pacman/zypper, pondo o app no menu do usuário. **macOS:** o `.app` num `.zip`, com a versão mínima (11) no `Info.plist`. Nome, versão e ícone vêm do `.projeto`.
- **Executar uma tela:** roda pelo mesmo executor do app gerado (`ferro-executor --projeto … --tela …`, Slint + VM), num processo à parte, com o que está no editor (mesmo sem salvar); a saída de `escreva` e os erros vão para o Console. Assim o que se vê na IDE é o que vai no app. Sem o executor na instalação, a IDE usa a janela antiga.
- **Executáveis (app único):** o executável é o executor (`ferro-executor`: a VM Ferro e o Slint) com o app gravado dentro, comprimido, num arquivo só; roda em qualquer computador do sistema escolhido, sem a IDE e sem Rust. Fora de um projeto, vira app o programa de console da aba; num projeto Desktop com `.projeto`, vira app o projeto inteiro (telas, código e recursos), que abre a `JanelaInicial` com o mesmo `.slint` do Exportar para Rust e o código rodando na VM, como na IDE. Antes de gerar, a IDE pede para salvar os arquivos do projeto. Jogos também viram app: um programa que usa `Graficos`, `Teclado`, `Mouse` ou `Sons` abre a janela gráfica do executor, com a VM executando o código Ferro. Na IDE, o Executar e o Depurar usam essa mesma janela: a VM (com o depurador) continua na IDE e manda os quadros para `ferro-executor --janela-grafica`, que devolve o teclado e o mouse. As telas e os jogos sempre usam o executor (os instaladores o trazem; em desenvolvimento, `cargo build -p ferro-executor`); `Dialogo`, `Telas`, `AreaTransferencia` e `Notificacao` continuam exigindo um projeto com telas. Os caminhos relativos de `Arquivos` partem da pasta do executável, e os parâmetros da linha de comando chegam a `funcao inicio(cadeia params[])`. No Windows, um programa de console aberto com dois cliques espera um Enter antes de fechar, e um app com janelas não mostra o console. O LEIA-ME de cada app traz o crédito ao Slint.
- **Barra de atividades (`ActivityRail`):** Início (vista Começar), Aprender (vista Aprender da página inicial; clicar de novo volta ao editor), Depurar e Ajustes (abre o diálogo dedicado de `Configurações`, `Ctrl+,`, com Tema, Fonte, a situação da toolchain Rust, Parâmetros e `Restaurar layout padrão`), além de atalhos rápidos de Explorador, Salvar, Abrir e Ajuda.
- **Explorador e abas:** navegação pela pasta aberta e pelos documentos em
  edição. O conteúdo e a extensão da aba ativa determinam a linguagem do
  documento. As abas funcionam como no VS Code: arrastar reordena, o botão do
  meio fecha, o botão direito (ou Shift+F10) abre Fechar, Fechar outras,
  Fechar à direita, Fechar salvas, Fechar todas, Fixar, Copiar caminho e
  Revelar no Explorador. Abas fixadas ficam à esquerda e não fecham com
  "outras/todas". Um clique no Explorador abre o arquivo numa aba de
  visualização (em itálico), que o próximo clique substitui; dois cliques ou
  uma edição a mantêm aberta.
- **Editor dividido:** Ctrl+\ (ou *Abrir ao lado* no menu da aba) mostra
  outra aba ao lado da ativa. O editor ativo é o que salva, executa e mostra
  diagnósticos; o do lado só exibe. Clicar no lado troca as abas de editor
  sem mudar as posições, e a aba que está ao lado fica sublinhada na faixa.
  Ctrl+\ de novo, ou o × do painel, fecha a divisão.
- **Painel de saída (Console, Testes, Mensagens, Depuração):** Ctrl+J mostra
  ou oculta; os botões no canto do painel o movem para baixo ou para a direita
  do editor, maximizam (o painel ocupa o lugar do editor) e ocultam. Clicar de
  novo no ícone Depurar ativo da barra lateral recolhe o painel. Abrir o
  Console ou as Mensagens (ao executar, por exemplo) traz o painel de volta.
  Posição e visibilidade ficam salvas; *Restaurar layout padrão* volta tudo ao
  início.
- **Editor e comandos:** edição central, salvar, executar, depurar, interromper,
  abrir ajuda, inspecionar a tradução Rust e abrir a tela no designer quando
  o arquivo é de uma tela.
- **Painel inferior:** Console, Testes, Mensagens e Depuração. Diagnósticos
  apontam para o código; o depurador apresenta estado real da VM para
  linguagens suportadas.
- **Inspector (`Aprender` e utilitários FERRO):** explicações contextuais mapeadas por source map (mutabilidade, decisões, laços, funções, `Opcao`/`Resultado`, vetores, registros/enums), prática vinculada diretamente a lições `.licao`, 16 módulos FERRO e 11 modelos `.fer`, estrutura do programa e inspetor de variáveis.
- **Prévia Rust:** mostra Rust gerado, estado da tradução, mapeamentos de
  origem e diferenças. O usuário pode copiar, salvar ou desvincular para editar
  um arquivo `.rs` independente.
- **Telas:** num projeto desktop, cada tela é uma pasta `Nome.tela` com o
  `.design` e o código, mostrada no Explorador como um item só; *Nova tela*
  cria outra, e o item tem ações para renomear e, nas telas antigas com os
  arquivos soltos, para pôr os dois na pasta. A tela abre no designer, com as
  vistas Design, Dividido e Código; o Executar e o Compilar da barra superior
  valem para a tela (ADR 0018). O botão `Tela` da barra superior leva ao designer
  da tela aberta.
- **Paletas de cores padronizadas:** `Sistema` como padrão (alternando entre VS Code Light Modern e VS Code Dark Modern em `tokens.css`), `IntelliJ Rust Dark/Light`, temas populares do VS Code e `Alto contraste`, todos verificados em WCAG AA (`>= 4,5:1`) — ver [`docs/next-ui/design/COLOR_THEMES.md`](next-ui/design/COLOR_THEMES.md).

### Arquivos e execução

| Documento | Comportamento apresentado ao usuário |
| --- | --- |
| `.fer` | Linguagem principal; análise, execução e depuração na VM FERRO, além de prévia/exportação Rust. Executar o fonte não exige `rustc`. |
| `.rs` | Código Rust real. Análise, formatação, compilação e execução dependem das ferramentas Rust correspondentes instaladas; a IDE informa quando uma capacidade não está disponível. |
| `.licao` | Exercício estruturado Ferro avaliado no serviço local com casos de teste reais. |
| `.fer` / `.fer` | Extensões retiradas. Não são abertas como código ou lições; renomear para `.fer` ou `.licao` mantém o conteúdo. |
| `.por` / `.pex` | Não suportados (Fase 6 / ADR 0016). A IDE e a CLI rejeitam a abertura com aviso claro, sem alterar nem converter o arquivo. |

O Rust gerado é um artefato de tradução do Ferro, não uma promessa de
compatibilidade com toda a linguagem Rust. A prévia deve corresponder à revisão
atual e indicar quando está sendo recalculada ou ficou desatualizada. Uma
execução real e a simulação didática de ownership nunca compartilham o mesmo
rótulo de proveniência.

## Critérios de aceite para telas e fluxos

Uma tela ou mudança de interação está pronta para uso quando:

- explica o que o usuário está vendo e qual ação pode tomar, incluindo estados
  vazio, carregando, sucesso, erro, indisponível e desatualizado quando se
  aplicarem;
- não inventa saída, execução, análise, progresso ou correspondência entre
  códigos;
- distingue fonte do usuário, conteúdo editorial, Rust gerado e simulação;
- preserva o arquivo e a revisão do usuário ao abrir e fechar a prévia Rust, comparação,
  prévia, exemplos e painéis;
- erros e avisos apontam para uma posição navegável no documento sempre que
  houver localização disponível, e são explicados em texto;
- em larguras compactas, painéis podem ser recolhidos ou alternados sem perder
  acesso ao fluxo principal; comparações lado a lado permanecem legíveis ou
  oferecem uma alternativa por abas;
- estados de carregamento e operações longas permitem entender o andamento e,
  quando canceláveis, interromper a operação.

## Critérios de acessibilidade

- Todo fluxo principal funciona por teclado, com ordem de foco previsível,
  foco visível, atalhos descobríveis e nenhuma armadilha de foco.
- Controles têm nome, papel e estado acessíveis; diálogos têm título e o foco
  retorna ao controle de origem ao fechar.
- Diagnósticos, resultados de testes, execução e mudanças de estado são
  anunciados sem exigir que o usuário perceba apenas uma mudança visual.
- Contraste atende WCAG AA: pelo menos 4,5:1 para texto comum e 3:1 para texto
  grande e elementos visuais necessários para identificar controles e estados.
- Erro, sucesso, estado ativo e seleção não dependem apenas de cor; há rótulo,
  ícone, texto ou forma complementar.
- A interface respeita `prefers-reduced-motion` e continua utilizável em
  `forced-colors`/alto contraste.
- Temas claros, escuros e de alto contraste preservam a legibilidade de código,
  diagnósticos, foco e seleções.

Esses são critérios de projeto, não uma declaração de conformidade já medida.
Testes automatizados de contraste e uma verificação manual por teclado devem
acompanhar a implementação dos tokens e temas.

## Evolução rastreável

As issues abaixo registram entregas e próximas mudanças alinhadas a esta
experiência:

| Issue | Escopo | Estado |
| --- | --- | --- |
| [#132](https://github.com/wendelmax/ferro-studio/issues/132) | Executar `.fer` na VM sem exigir Rust instalado | Entregue |
| [#133](https://github.com/wendelmax/ferro-studio/issues/133) | Barra de status com linguagem, modo e diagnósticos | Aberta |
| [#134](https://github.com/wendelmax/ferro-studio/issues/134) | Condicionais encadeadas `senao se` | Entregue |
| [#135](https://github.com/wendelmax/ferro-studio/issues/135) | Recuperação de erros no parser | Aberta |
| [#136](https://github.com/wendelmax/ferro-studio/issues/136) | Tokens, contraste, movimento reduzido e alto contraste | Aberta; depende de #140 |
| [#137](https://github.com/wendelmax/ferro-studio/issues/137) | Trilha visível de aprendizagem | Aberta |
| [#138](https://github.com/wendelmax/ferro-studio/issues/138) | Comparação lado a lado com Rust gerado | Aberta; depende de #139 |
| [#139](https://github.com/wendelmax/ferro-studio/issues/139) | Modularização do shell da IDE | Aberta/em andamento |
| [#140](https://github.com/wendelmax/ferro-studio/issues/140) | Separação de estilos e tokens | Aberta/em andamento |

As decisões de produto relacionadas são os ADRs
[0015](adr/0015-evolucao-visual-orientada-a-aprendizagem.md),
[0016](adr/0016-ferro-como-linguagem-autoral-e-retirada-do-por.md),
[0017](adr/0017-modelo-execucao-e-estado-ui-visual-ferro.md),
[0018](adr/0018-projetos-desktop-ferro-com-designer-visual.md),
[0019](adr/0019-contrato-minimo-de-tipos-ferro.md),
[0020](adr/0020-ajustes-pedagogicos-da-sintaxe-ferro.md) e
[0021](adr/0021-tela-como-forma-unica-de-interface-ferro.md). Eles definem,
respectivamente, a direção visual, a evolução de `.por` para FERRO, o modelo
para programas visuais FERRO, os projetos desktop com designer visual, o
contrato mínimo de tipos, os ajustes pedagógicos da sintaxe e as telas
(`.design` + `.fer`) como forma única de interface.
