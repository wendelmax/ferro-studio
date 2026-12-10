# Histórico de versões

## 0.11.0 (2026-12-10)

### Novidades

- **ide:** improve screen and markup IntelliSense (#617)
- **games:** prototype frame animation preview (#616)
- **designer:** preview window sizes (#614)
- unificar execução de testes no Test Explorer (#613)
- **designer:** audit screen accessibility (#598)
- executar jogo com cena não salva (#611)
- **ide:** add safe local refactorings (#610)
- grade e alinhamento magnético no editor de cenas (#609)
- add safe quick fixes for screen diagnostics (#587)
- **ide:** contextual signature help (closes #591)
- **debugger:** conditional breakpoints (closes #603)

### Correções

- **release:** alinhar formatos de projeto suportados
- **ide:** show component attributes after tag name (#618)
- **ide:** prioritize screen component completions (#586)

### Documentação

- **debugger:** investigar correlação visual em jogos (#615)

### Manutenção

- [Alta] Navegar entre eventos do designer e code-behind da tela (#605)
- [Média] Enriquecer o depurador com breakpoints temporários/condicionais e valores inline (#602)
- **interpolation:** verificar paridade entre destinos (#604)
- [Média] Tornar seleção de texto mais clara no editor desktop (#601)

Comparação completa: https://github.com/wendelmax/ferro-studio/compare/v0.10.3...v0.11.0

## 0.11.0 (2026-12-09)

### Novidades

- **ide:** improve screen and markup IntelliSense (#617)
- **games:** prototype frame animation preview (#616)
- **designer:** preview window sizes (#614)
- unificar execução de testes no Test Explorer (#613)
- **designer:** audit screen accessibility (#598)
- executar jogo com cena não salva (#611)
- **ide:** add safe local refactorings (#610)
- grade e alinhamento magnético no editor de cenas (#609)
- add safe quick fixes for screen diagnostics (#587)
- **ide:** contextual signature help (closes #591)
- **debugger:** conditional breakpoints (closes #603)

### Correções

- **ide:** show component attributes after tag name (#618)
- **ide:** prioritize screen component completions (#586)

### Documentação

- **debugger:** investigar correlação visual em jogos (#615)

### Manutenção

- [Alta] Navegar entre eventos do designer e code-behind da tela (#605)
- [Média] Enriquecer o depurador com breakpoints temporários/condicionais e valores inline (#602)
- **interpolation:** verificar paridade entre destinos (#604)
- [Média] Tornar seleção de texto mais clara no editor desktop (#601)

Comparação completa: https://github.com/wendelmax/ferro-studio/compare/v0.10.3...v0.11.0

## 0.11.0 (2026-12-09)

### Novidades

- **games:** prototype frame animation preview (#616)
- **designer:** preview window sizes (#614)
- unificar execução de testes no Test Explorer (#613)
- **designer:** audit screen accessibility (#598)
- executar jogo com cena não salva (#611)
- **ide:** add safe local refactorings (#610)
- grade e alinhamento magnético no editor de cenas (#609)
- add safe quick fixes for screen diagnostics (#587)
- **ide:** contextual signature help (closes #591)
- **debugger:** conditional breakpoints (closes #603)

### Correções

- **ide:** prioritize screen component completions (#586)

### Documentação

- **debugger:** investigar correlação visual em jogos (#615)

### Manutenção

- [Alta] Navegar entre eventos do designer e code-behind da tela (#605)
- [Média] Enriquecer o depurador com breakpoints temporários/condicionais e valores inline (#602)
- **interpolation:** verificar paridade entre destinos (#604)
- [Média] Tornar seleção de texto mais clara no editor desktop (#601)

Comparação completa: https://github.com/wendelmax/ferro-studio/compare/v0.10.3...v0.11.0

## 0.10.3 (2026-12-06)

### Correções

- **release:** AppImage sem o libxkbcommon embutido (#585)

Comparação completa: https://github.com/wendelmax/ferro-studio/compare/v0.10.2...v0.10.3

## 0.10.2 (2026-12-06)

### Novidades

- **ferro:** aceitar tipos escalares na interpolação de cadeias (#583)

### Correções

- **desktop:** telas voltam a abrir no Linux e macOS instalados (#582)

### Manutenção

- remove labels status:* ao fechar issues automaticamente (#581)

Comparação completa: https://github.com/wendelmax/ferro-studio/compare/v0.10.0...v0.10.2

## 0.10.0 (2026-12-06)

### Novidades

- **desktop:** automatizar quick-fix add-reference no editor (#573)
- **designer:** Editar | Executar no canvas, com a tela ao vivo (#558) (#574)
- **web:** Baixar IDE Desktop leva direto ao instalador do sistema (#563)
- **designer:** vista Tela com marcação, código e desenho lado a lado (#558) (#561)
- **web:** tela como aba .tela com design, código e prévia ao vivo lado a lado (#556)
- **web:** exporta jogos para WebAssembly em 1 clique sem exigir Rust/Cargo (#550)
- **cli:** add ferro testar command, extract workspace tests and expand core unit tests (#548)
- **ide:** add syntax parity tests and complete top-level hover docs (#543)
- **web:** move reference to collapsible side panel, fold cards and curate examples (#542)
- **web:** add URL code sharing, desktop CTA and unit tests (#538)

### Correções

- **web:** a janela da prévia volta a ter cara de janela (#562)
- **a11y:** fix focus management and ARIA semantics in designer, shell and playground (#536)
- **ide:** remove stale rustc warning and residual Rust/Cargo UI (#533)
- **learning:** fix web loop lesson and trail exercise ordering (#532)

### Desempenho

- **desktop:** otimizar code-splitting do Vite e corrigir import dinâmico em project-dialogs (#572)

### Documentação

- alinha documentação ao codebase atual e adiciona seção Sobre com autoria (#555)
- fill Ferro syntax, resource types, tips, playground and CLI gaps (#539)
- **help:** document full .design and .cena reference (#535)
- align README and technical docs with Ferro-first positioning (#534)

### Manutenção

- **desktop:** extract remaining inline dialogs into factories (#570) (#579)
- **ferro-service:** limite de saída não depende da velocidade do runner (#580)
- **ferro-service:** concluir migração para erros tipados com thiserror (#578)
- **desktop:** remove dead rustfmtAvailable and residual Cargo commands (#567) (#577)
- **desktop:** modularize lib.rs and workspace/programa.rs (#576)
- **ferro-service:** modularize programa.rs into cohesive submodules (#575)
- **release:** revisão da assinatura dos instaladores e actionlint no CI (#512) (#571)
- Biome no HTML da IDE e do playground, no JS dos jogos e nos scripts, e imports organizados (#560)
- **release:** assinatura opcional dos instaladores Windows e macOS (#554)
- Adota Biome no frontend e padroniza a extensão .ts nos imports (#553)
- adotar thiserror, contratos TS-Rust e factories de diálogos (#525) (#551)
- **ide:** consolidate root source files into domain modules (#549)
- share designer runtime modules via apps/shared (#547)
- Criar assistente visual de exercícios .licao e expandir trilha com Telas e Jogos (#546)
- **ide:** split api by domain, extract preferences store and modularize explorer (#545)
- extract ferro-projeto crate and gate os-runner in ferro-service (#544)
- **ide:** remove zombie Rust preview and .rs/Cargo execution code (#540)
- extract ferro-empacotador crate from ferro-executor (#537)
- Corrigir divergências de sintaxe Ferro, destaque no Playground/IDE e validação de .cena (#531)

Comparação completa: https://github.com/wendelmax/ferro-studio/compare/v0.9.5...v0.10.0

## 0.9.5 (2026-12-04)

### Novidades

- **designer:** choose image from project resources (#496)
- **explorer:** add item-specific context menus
- **editor:** edit secondary split pane
- **editor:** toggle split editor orientation
- **designer:** create component events from structure menu
- **designer:** create default events from structure menu
- **ide:** allow closing home tab (#444)

### Correções

- **explorer:** filter file types by project kind (#485)
- **projects:** offer resources for window apps (#482)
- **explorer:** hide game startup badge on window projects (#481)
- **explorer:** move startup selection to project menu (#473)
- **ide:** use save dialog for new projects (#472)
- **designer:** align structure accessibility semantics (#445)

### Documentação

- **ide:** remove stale Rust bridge references from help and tips (#507)
- audit labs for Ferro migration (#498)

### Manutenção

- centralize workspace dependencies, lints, CI and fail-fast DOM lookup (#526)
- Harden create dialog cancellation (#506)
- Preserve errors after workspace creation (#505)
- Improve create dialog error guidance (#504)
- Document game asset library boundaries (#500)
- Move ownership learning practice to Ferro (#499)
- Editar trilhas da Grade no inspetor (#495)
- Editar colunas da Tabela no inspetor (#494)
- Editar espessuras por lado no designer (#493)
- Mapear propriedades do designer de janelas
- Importar recursos locais para projetos
- Remover comparação Rust do painel Aprender (#471)
- Remover ações de exportação Rust da IDE (#470)
- Descontinuar abertura e execução de arquivos rs (#469)
- Remove Rust file creation from IDE (#462)
- Remove IDE Rust comparison preview (#460)
- Remove generated Rust panel from web playground (#466)
- Show generated screen members in code-behind editor
- Suggest screen component properties in code-behind
- Suggest screen component names in code-behind
- Add component actions to designer structure menu
- Refine screen designer view selector
- Make undo and redo global workbench actions
- Make split view the screen designer default
- Remove redundant Code button from screen designer
- Remove redundant screen toolbar button

Comparação completa: https://github.com/wendelmax/ferro-studio/compare/v0.9.1...v0.9.5

## 0.9.1 (2026-12-03)

### Documentação

- completa a ajuda oficial da linguagem Ferro (#439)
- **readme:** alinhar identidade e catálogo (#438)
- **readme:** adiciona badges do projeto (#436)

Comparação completa: https://github.com/wendelmax/ferro-studio/compare/v0.9.0...v0.9.1

## 0.9.0 (2026-12-02)

### Novidades

- add 2D scene editor (#431)
- add desktop learning trail for contracts (#429)
- complete contract generics acceptance (#428)
- adiciona contratos com despacho estático na VM (#427)
- **ui:** ícones semânticos e paleta da marca (#419)
- organize examples by difficulty (#415)
- improve learning tab navigation (#414)
- melhorar a aba Começar (#413)
- aplicativo de console (CLI elaborada) no .programa (#412)
- **ferro-rust:** Graficos e Sons que faltavam na exportação Rust de jogos (#411)
- **desktop:** expand learning and examples layouts (#410)

### Correções

- limit strict clippy fixes to scene changes (#433) (#433)
- run web export checks in CI (#401) (#435)
- build generated parity project without lockfile (#434)
- **desktop:** compact titlebar and clarify controls (#426)
- **playground:** exibir seleções parciais do editor
- **playground:** render editor selection behind syntax (#417)
- validate workspace creation flows (#416)

### Documentação

- clarify record behavior methods (#430)
- define pedagogia de objetos e contratos (#424)

### Manutenção

- compare game rendering between VM and Rust (#432)

Comparação completa: https://github.com/wendelmax/ferro-studio/compare/v0.8.5...v0.9.0

## 0.8.5 (2026-12-01)

### Novidades

- **desktop:** Biblioteca cadastra sprites e sons na biblioteca de recursos do .programa (#409)

Comparação completa: https://github.com/wendelmax/ferro-studio/compare/v0.8.1...v0.8.5

## 0.8.1 (2026-12-01)

### Novidades

- **desktop:** Explorador com visão de programa ou de pastas e ícones (#408)

### Manutenção

- Novo projeto com nome do programa e do projeto (estilo Visual Studio) (#407)
- Corrige os instaladores Linux e Windows do CLI ferro (#406)
- Aba e vista de exemplos na tela inicial e na IDE (#405)

Comparação completa: https://github.com/wendelmax/ferro-studio/compare/v0.8.0...v0.8.1

## 0.8.0 (2026-12-01)

### Novidades

- **programa:** registros e enums de biblioteca visíveis a quem a referencia (#404)
- **cli:** ferro executar para .programa, com a janela de jogo (#403)
- **desktop:** autosave and close work commands (#391)
- **ajuda:** ajuda da linguagem escrita para o Ferro (#376)
- **desktop:** dicas sorteadas cobrem toda a sintaxe Ferro (#371)
- **desktop:** Executar e Depurar mostram os jogos na janela Slint do executor (#369)
- jogos viram executável — Graficos, Teclado, Mouse e Sons no executor (#368)
- Criar instalador — .msi (Windows), .deb e .tar.gz (Linux), .app (macOS) (#367)
- **desktop:** Executar uma tela usa o executor Slint, como o app gerado (#366)
- **desktop:** guide the debugger empty state (#359)
- **desktop:** remember used contextual actions (#355)
- **desktop:** explain common Ferro diagnostics (#352)
- **desktop:** explain empty tests panel by help level (#350)
- **desktop:** Abrir Projeto pelo .ferproj na página inicial (#348)
- **desktop:** janela de início antes da IDE, como no Visual Studio (#345)
- **desktop:** página inicial com Começar e Aprender, trilha de lições e progresso salvo (#342)
- **desktop:** editor dividido (Ctrl+\) (#341)
- **desktop:** painel de saída que se move, maximiza e oculta (#340)
- **desktop:** abas como no VS Code (#339)
- **desktop:** Executar e Exportar num lugar só, seguindo o arquivo aberto (#338)
- **desktop:** refine CodeMirror completion UX (#337)
- **ide:** sem modos de aprendizagem; a prévia Rust é o botão Rust (ADR 0024) (#336)
- **exemplos:** projeto Diário de Estudos com três telas e quase todos os controles (#334)
- **telas:** controles da Fase 3 (menu, menu de contexto, seletores de data e hora) (#332)
- **telas:** controles da Fase 2 — Abas, Rolagem e Tabela (#331)
- **telas:** controles da Fase 1 — Deslizante, CaixaNumero, Interruptor, BarraProgresso, IndicadorOcupado, Grupo e CaixaTexto multilinha (#330)
- **designer:** caixa de ferramentas com ícones, grupos e busca, como no Windows Forms (#329)
- **ide:** pasta com .ferproj aparece como nó de projeto no Explorador (#328)
- **ide:** correção rápida com Ctrl+. e a permissão que falta no .ferproj (#327)
- **ide:** renomear tela troca a pasta, os arquivos e o nome em todo o projeto (ADR 0018, Emenda 6) (#325)
- **ide:** Nova tela e conversão de telas soltas para Nome.tela (ADR 0018, Emenda 6) (#324)
- **tela:** tela em pasta Nome.tela com o .design e o .fer (ADR 0018, Emenda 6) (#323)
- **ide:** novo projeto de programa ou com janelas, em qualquer lugar da IDE (#321)
- **playground:** telas no playground web com a execução da IDE no WASM (#317)
- **rust:** exportação Slint de todas as telas do projeto com Telas.abrir (#315)
- **desktop:** Telas.abrir abre a outra tela numa janela filha na execução (#314)
- **tela:** Telas.abrir, concluir e fechar entre telas do projeto (ADR 0018, Emenda 5) (#313)
- remove UI.* da linguagem (ADR 0021, Etapa C) (#311)
- **cli:** instala o CLI Ferro como binário (#302)
- **tela:** botões de opção agrupados na exportação Slint (#310)
- **rust:** serviços do sistema nas telas exportadas (#309)
- **ide:** botão Exportar Rust no designer de telas (#308)
- **rust:** exportação de tela desktop para projeto Cargo com Slint (#307)
- **tela:** aviso de permissão na análise do code-behind (#306)
- **tela:** tradutor do .design para Slint (Fase 6, primeiro passo) (#305)
- **tela:** permissões dos serviços no manifesto (Permissoes) (#304)
- **tela:** AreaTransferencia e Notificacao para as telas desktop (#303)
- **ide:** prévia visual abre as telas no designer (ADR 0021, Etapa B) (#301)
- contador vira projeto desktop de exemplo (ADR 0021, Etapa B) (#299)
- UI.* marcado como obsoleto, com aviso ferro.ui-obsoleto (#298)

### Correções

- **executor:** bordas suaves na janela de jogo (MSAA 4x) (#393)
- **test:** mede cancelamento a partir do sinal no runner (#378)
- **executor:** janela gráfica nítida em telas com escala (HiDPI) (#374)
- **desktop:** clear stale debugger guidance state (#362)
- **desktop:** improve adaptive help accessibility (#357)
- **desktop:** a cópia de arquivos do Explorador deixa de se chamar Exportar (#349)
- **ponte:** prévia Rust do código de uma tela no modo Ponte (#335)
- **ide:** abrir projeto de exemplo dava erro null (#333)
- **marca:** monograma Fe com as cores do ícone na IDE e favicon no playground (#320)
- formatar o código de uma tela com os tipos do .design (#300)

### Documentação

- remove o inventário de paridade com o produto original (#379)
- tira as menções diretas à instituição de origem (#377)
- **adr:** tela como pasta X.tela com o .design e o .fer (ADR 0018, Emenda 6) (#322)
- **adr:** emenda 5 do ADR 0018, várias janelas com Telas.abrir (#312)

### Manutenção

- Integra exportação e execução de programas multi-projeto (#390)
- Exportar jogos para Rust com Macroquad (#396)
- Jogos em .programa: lógica separada do visual (#395)
- Janela dos jogos pelo Macroquad, sem o Slint (#392)
- Programa multi-projeto: .programa, .projeto, referências e bibliotecas (#389)
- Quebra-tijolos com a biblioteca de recursos e ajuda de jogos 2D (#388)
- Add 2D Game project model and window configuration (#386)
- Projeto de jogo: Tipo="Jogo" no .ferproj e ferro novo --jogo (#384)
- **git:** ignora artefatos de build e arquivos de editor (#383)
- Coletor de estrelas: asteroides, estrelas famosas, efeitos e chiado (#382)
- Sons.tocar_tom: tons sintetizados, e sons no Coletor de estrelas (#381)
- Coletor de estrelas: nave que gira e acelera para a frente (#380)
- Exemplos próprios do Ferro no lugar dos exemplos importados (#375)
- Remove as janelas WebView de telas e de jogos (#370)
- Remove recentes que não estão mais disponíveis (#373)
- Ajusta ações e recentes da tela inicial (#365)
- App único: projetos com telas viram executável (Slint + VM) (#363)
- UX: transforma o playground web em workbench app-like (#360)
- Gerar executável e lançar release de programas .fer (#353)
- IDE: ajuda contextual configurável e dicas dispensáveis (#344)
- **paridade:** cenários com telas em pasta Nome.tela, e a documentação (#326)
- tira os restos de UI.* da IDE, da ajuda, do playground e dos documentos (#319)
- IDE: exibe Início como uma guia do workbench (#318)
- paridade das telas entre a VM e o programa exportado para Slint (#316)
- Playground web como editor: arquivos .fer, abas e trilha (#297)

Comparação completa: https://github.com/wendelmax/ferro-studio/compare/v0.7.0...v0.8.0

## 0.7.0 (2026-11-28)

### Novidades

- Primeira versão pública do Ferro Studio: uma IDE educacional para aprender programação com pseudocódigo em português e avançar para Rust.
- Editor Ferro com realce, ajuda contextual, validação, formatação, execução, depuração e exemplos.
- Painel Aprender com exercícios `.licao`, progresso e explicações que conectam conceitos Ferro a Rust.
- Designer visual para criar e executar telas e projetos interativos.
- Web Playground com autocomplete da linguagem, referência de sintaxe, terminal de entrada/saída e visualização do Rust equivalente.
- Integração com projetos Cargo e edição de código Rust.
- Instaladores para Windows, Linux e macOS, incluindo pacotes Arch Linux para x86_64 e ARM64.

### Correções

- Simplifica o Rust gerado pelo Playground.
- Corrige a execução e o histórico de entrada e saída do terminal no Playground.
- Corrige os testes do runtime WebAssembly para acompanhar a interface Ferro.

### Documentação

- Atualiza a Ajuda, os exemplos, o README e as instruções de distribuição para Ferro Studio.
