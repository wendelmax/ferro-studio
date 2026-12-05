# Ferro Studio

<p align="center">
  <img src="https://raw.githubusercontent.com/wendelmax/ferro-studio/main/apps/desktop/src-tauri/icons/icon.png" alt="Monograma Fe 26 do Ferro Studio" width="144" />
</p>

<p align="center"><strong>Programe em português. Crie apps e jogos. Evolua para Rust.</strong></p>

<p align="center">
  <a href="https://github.com/wendelmax/ferro-studio/actions/workflows/ci.yml"><img src="https://github.com/wendelmax/ferro-studio/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI" /></a>
  <a href="https://github.com/wendelmax/ferro-studio/releases"><img src="https://img.shields.io/github/v/release/wendelmax/ferro-studio?label=vers%C3%A3o%20publicada" alt="Versão publicada" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licen%C3%A7a-LGPL--3.0--only-blue" alt="Licença LGPL-3.0-only" /></a>
</p>

Ambiente de programação em português para aprender lógica, criar aplicativos desktop com **Designer Visual**, desenvolver jogos 2D com **Editor de Cenas (`.cena`)** e biblioteca embutida de sprites e sons, e gerar executáveis e instaladores nativos sem exigir Rust instalado.

O Ferro Studio reúne editor, console, depurador, designer visual, editor de cenas, ajuda integrada, exemplos, exercícios corrigidos automaticamente (com assistente visual para autoria de `.licao`) e um **Web Playground** no navegador. **Ferro (`.fer`)** é uma linguagem em português com tipos explícitos, imutabilidade por padrão, registros, enumerações e tratamento de erros. Como capacidade avançada opcional, a IDE e a CLI também oferecem exportação para **Rust (`.rs`)** e projetos Cargo (incluindo Slint e Macroquad), além de suporte direto a workspaces Cargo.

## Para quem é

- **Estudantes** que estão começando em lógica de programação e querem escrever
  código em português, ver erros enquanto digitam e acompanhar a execução passo
  a passo.
- **Professores** que buscam uma trilha progressiva de programação em português, com
  ajuda integrada, catálogo de 42 exemplos `.fer` e 7 projetos de exemplo de desktop e jogos, janela gráfica/áudio,
  telas desktop com designer visual, cenas 2D e exercícios `.licao` com correção
  automática.
- **Quem quer ir além com Rust (opcional)**: o Ferro ensina conceitos inspirados no
  Rust (variáveis imutáveis por padrão, `Opcao`, `Resultado`, `escolha`
  exaustivo, operador `?`) e permite visualizar ou exportar o código equivalente
  para projetos Cargo quando desejar.
- **Desenvolvedores** interessados em compiladores, máquinas virtuais, WASM ou
  IDEs educacionais: o núcleo da linguagem está em crates Rust independentes da
  interface.

## Instalação

> **Experimente no navegador sem instalar:** acesse o
> [**Ferro Studio Web Playground (WASM)**](https://wendelmax.github.io/ferro-studio/)
> para validar, formatar e executar programas `.fer` diretamente no navegador.

Baixe o instalador da sua plataforma na página de
[Releases](https://github.com/wendelmax/ferro-studio/releases):

| Sistema | Arquivo |
|---|---|
| Windows (x86_64 e ARM64) | `.exe` (instala sem pedir administrador; x64 e ARM64) ou `.msi` (x64) |
| Linux (x86_64 e ARM64) | `.deb`, `.rpm`, `.AppImage` ou `.pkg.tar.zst` (Arch Linux) |
| macOS (Apple Silicon ARM64 e Intel x86_64) | `.dmg` |

No **Arch Linux**, você pode instalar o pacote `.pkg.tar.zst` da página de Releases com `sudo pacman -U ferro-studio-*.pkg.tar.zst` ou compilar localmente a partir do repositório com `bash packaging/arch/build-package.sh`.

Os instaladores ainda não são assinados. No Windows, o SmartScreen pode exibir
"O Windows protegeu o seu computador": clique em **Mais informações** e depois
em **Executar assim mesmo**. No macOS, abra o aplicativo pela primeira vez com
o botão direito e escolha **Abrir**.

Programas `.fer`, aplicativos desktop, jogos 2D (inclusive exportados em 1 clique para WebAssembly no navegador), executáveis nativos e instaladores gerados pela IDE funcionam diretamente com a máquina virtual e o executor embutidos, sem precisar instalar nada além do instalador (sem exigir Rust instalado). O Rust ([rustup.rs](https://rustup.rs)) só é necessário para os recursos avançados opcionais: compilar projetos Cargo exportados ou abrir e executar workspaces Cargo diretamente na IDE.

## O que a IDE oferece

- Interface desktop proprietária (Tauri v2 + CodeMirror 6) com barra superior de projeto/modo/execução, `ActivityRail`, `Explorer`, `Inspector` (`Aprender`, `Bibliotecas`/`Modelos` Ferro, árvore estrutural e variáveis) e diálogo dedicado de `Configurações` (`Ctrl+,`) com restauração de layout.
- Editor com realce de sintaxe para Ferro (`.fer`) e Rust (`.rs`), autocompletar de palavras, funções e módulos Ferro, dicas ao passar o mouse, dobramento de código, busca, renomeação de símbolos e formatação automática.
- Erros e avisos em português enquanto você digita, com indicação da linha.
- Console com entrada de dados (`leia`) e parâmetros de execução.
- Depurador com pontos de parada, execução passo a passo, pilha de chamadas e inspeção de variáveis, vetores, registros e enums.
- Janela gráfica para programas que usam `Graficos`, `Teclado` e `Mouse`, reprodução de áudio com `Sons`, jogos 2D com **Editor de Cenas (`.cena`)** e **biblioteca embutida de sprites e sons**, e telas desktop (`.design` + código) com **Designer Visual**.
- Geração de **executáveis únicos e instaladores nativos** (Windows `.msi`/`.exe`, Linux `.deb`/`.tar.gz`, macOS `.app`) diretamente pela IDE (`Compilar ▾`), sem exigir Rust instalado.
- **Web Playground (WASM)** para experimentar, validar, formatar e executar código `.fer` no navegador, com painel lateral recolhível de Referência, compartilhamento de código por URL (`#code=...`) e prévia da tela `Contador`, sem instalação.
- Ajuda integrada em português, catálogo de 42 exemplos `.fer` e 7 projetos de exemplo de desktop e jogos, 7 dicas ilustradas da IDE e 21 exercícios `.licao` com correção automática e assistente visual de autoria.
- Capacidade avançada opcional de exportação para projetos Cargo/Macroquad/Slint e execução de workspaces Cargo (`cargo check` / `cargo test` / `cargo run`), além de exportação estática de jogos 2D em WebAssembly (`ferro exportar-web`) sem exigir Rust/Cargo.
- Temas padronizados com contraste WCAG AA (`>= 4,5:1`): `Sistema` automático (VS Code Light/Dark Modern), `IntelliJ Rust Dark/Light`, `GitHub`, `One Dark Pro`, `Dracula`, `Catppuccin Mocha`, `Night Owl`, `Alto contraste` e editor de temas personalizados.

### Atalhos do depurador

Clique na margem esquerda do editor para criar ou remover um ponto de parada.

| Ação | Atalho |
|---|---|
| Depurar começando pausado | `Shift+F5` |
| Executar (para nos pontos de parada) | `Shift+F6` ou `Ctrl+Enter` |
| Pausar | `F9` |
| Continuar até o próximo ponto de parada | `F5` |
| Passo por cima (não entra em funções) | `Shift+F9` ou `F10` |
| Entrar na função chamada | `Alt+F11` |
| Voltar para quem chamou | `Shift+F11` |
| Parar | `Shift+F7` |
| Ir à declaração (no editor) | `F12` |
| Ajuda | `F1` |
| Lista de atalhos | `F11` |

## Ferro (`.fer`) e Rust (`.rs`)

O **Ferro** é o dialeto autoral deste projeto para ensinar lógica de
programação com palavras-chave em português e transição natural para Rust:

- variáveis com `seja`, imutáveis por padrão (`seja mutavel` para alterar);
- tipos explícitos: `inteiro`, `real`, `logico`, `cadeia`, `caracter`,
  `vetor<T>`;
- funções com parâmetros e retorno tipados, incluindo recursão;
- `registro` e `enum` com `escolha` exaustivo;
- `Opcao<T>` e `Resultado<T, E>` com o operador `?`;
- vetores dinâmicos (`adicionar`, `remover`, `obter`, `tamanho`);
- bibliotecas padrão e multimídia do Ferro: `Matematica`, `Texto`, `Tipos`, `Util`,
  `Calendario`, `Arquivos`, `Json`, `Internet`, `Graficos`, `Teclado`,
  `Mouse` e `Sons`;
- interfaces como telas: um `.design` desenhado no designer visual e o código
  dele (`.fer`), num projeto desktop (ADR 0018).

```
funcao dividir(a: inteiro, b: inteiro) -> Resultado<inteiro, cadeia> {
    se (b == 0) {
        retorne Resultado::Erro("divisão por zero");
    }
    retorne Resultado::Ok(a / b);
}

funcao inicio() {
    seja nome = leia();
    seja a: inteiro = leia();
    seja b: inteiro = leia();
    escolha dividir(a, b) {
        caso Resultado::Ok(v) => {
            escreval("{nome}: resultado = ", v);
        }
        caso Resultado::Erro(e) => {
            escreval("{nome}: erro: {e}");
        }
    }
}
```

Programas `.fer` podem ser exportados opcionalmente como um arquivo Rust ou como um projeto
Cargo completo. Os exemplos comentados aparecem no menu de exemplos da IDE. Detalhes sobre a
exportação avançada e a execução de Rust estão em [`docs/FERRO-RUST.md`](docs/FERRO-RUST.md).

## Linha de comando

O instalador do Ferro Studio também instala o executável `ferro` no `PATH`.
Assim, o CLI pode ser usado sem abrir a IDE e sem precisar de Cargo:

```bash
ferro programa.fer                             # executa na máquina virtual
ferro valida programa.fer                      # valida um arquivo
ferro valida                                   # valida a pasta atual
ferro valida src/                              # também aceita diretórios
ferro depurar programa.fer                     # depurador interativo no terminal
ferro testar exercicio.licao                   # executa casos de teste de uma lição
ferro novo exercicio.fer                       # cria um arquivo inicial
ferro novo --desktop "Meu App" --exemplo contador # cria projeto desktop de exemplo
ferro novo --programa Arcade --jogo             # cria um .programa com jogo e bibliotecas
ferro validar Arcade                            # valida o programa e suas referências
ferro executar Arcade/arcade.programa            # executa o projeto de partida na VM
ferro exportar-cargo Arcade arcade-nativo       # exporta o jogo nativo Macroquad
ferro exportar-cargo Arcade/arcade.programa arcade-cargo # exporta o workspace Cargo
ferro exportar-web Arcade arcade-web             # exporta o jogo em WebAssembly estático para a Web
ferro formatar programa.fer                    # formata (--check só confere)
ferro exportar-rust programa.fer               # imprime o Rust gerado
ferro exportar-cargo programa.fer projeto      # gera um projeto Cargo
ferro exportar-cargo App/JanelaPrincipal.tela/JanelaPrincipal.design projeto # exporta tela em Slint
ferro ajuda executar                           # ajuda de um comando
ferro ajuda programa                           # ajuda sobre o modelo multi-projeto
ferro sintaxe                                  # resumo da sintaxe Ferro
ferro --version
```

No repositório clonado, `cargo run -p ferro-cli -- ...` continua disponível
para desenvolvimento; ele não é necessário para quem instalou o produto.

Cada projeto desktop Ferro tem um manifesto `.projeto` e telas em pastas
`Nome.tela`, cada uma com `Nome.design` (o desenho em pseudo-XAML) e
`Nome.fer` (o code-behind). Um `.programa` reúne projetos Desktop, Jogo e
Biblioteca na mesma raiz e declara o projeto de partida:

```xml
<Programa Nome="Arcade" Formato="1" ProjetoInicial="Jogo">
  <Projeto Nome="Jogo" Caminho="Jogo/jogo.projeto" />
  <Projeto Nome="Regras" Caminho="Regras/regras.projeto" />
</Programa>
```

O jogo declara `<Referencia Projeto="Regras" />` no próprio `.projeto` para
usar funções como `Regras.calcular()`. Arquivos `.fer` avulsos continuam sem
manifesto. Na IDE, a ajuda **Projetos e programas** explica esses formatos.
Exportar o jogo nativo é uma ação separada do workspace Cargo: com partida
Jogo, a execução pelo workspace Cargo da IDE permanece indisponível; a VM é
o padrão. Veja o [ADR 0025](docs/adr/0025-programa-multi-projeto.md).

`executar --bytecode` mostra as instruções geradas para a máquina virtual,
útil para quem estuda compiladores. `validar --quiet` lista apenas os arquivos
com erro. `formatar` também aceita `.design`, `.projeto` e `.programa`.

## Para desenvolvedores

### Organização

| Caminho | Conteúdo |
|---|---|
| `crates/ferro-formatos` | tabela única dos formatos de arquivo do Ferro Studio |
| `crates/ferro-hir` | representação intermediária tipada, spans e diagnósticos compartilhados |
| `crates/ferro-frontend` | lexer, parser, formatador e verificação de tipos do Ferro (`.fer`) |
| `crates/ferro-bytecode` | conjunto de instruções e compilador HIR → bytecode |
| `crates/ferro-vm` | máquina virtual, bibliotecas padrão/multimídia, protocolo gráfico e depurador |
| `crates/ferro-executor` | executor autônomo de apps empacotados (VM + Slint + janela gráfica) |
| `crates/ferro-rust` | geração de código Rust, projetos Cargo e source maps |
| `crates/ferro-wasm` | núcleo do Ferro compilado para WebAssembly (`wasm32-unknown-unknown`) |
| `crates/ferro-service` | camada usada pela IDE: verificar, executar, depurar, exemplos e exercícios `.licao` |
| `crates/ferro-projeto` | manifestos `.projeto` e `.programa`: parser, validação, grafo e formatação |
| `crates/ferro-tela` | formato `.design` das telas desktop e `.cena` das cenas 2D: parser, esquema, validação, formatação e modelos |
| `crates/ferro-empacotador` | geração de executáveis autônomos e instaladores nativos (`.msi`, `.deb`, `.tar.gz`, `.app`) |
| `crates/ferro-cli` | ferramentas de linha de comando do Ferro |
| `apps/desktop` | IDE em Tauri v2 com frontend TypeScript modularizado, Biome e CodeMirror 6 |
| `apps/shared` | módulos compartilhados entre o Designer Visual da IDE e o Web Playground |
| `apps/web-playground` | playground web estático sem dependências usando `ferro-wasm` (`scripts/build-web-playground.sh`) |
| `docs` | arquitetura, design e distribuição |

A IDE usa Tauri porque o produto depende de um editor de código completo
(seleção, desfazer, busca, autocompletar, entrada de acentos). Com a webview, o
CodeMirror resolve essa parte, e toda a lógica da linguagem fica em Rust.

### Ambiente

As versões de Rust e Node estão fixadas em [`mise.toml`](mise.toml):

```bash
mise install
mise exec -- cargo test
```

Para compilar a IDE no Linux, instale também o WebKitGTK 4.1 e o ALSA. No
Ubuntu:

```bash
sudo apt install libwebkit2gtk-4.1-dev libasound2-dev libayatana-appindicator3-dev librsvg2-dev
```

### Compilar e testar

```bash
cargo test                                   # núcleo, CLI e WebAssembly
cargo clippy --all-targets -- -D warnings
cargo check --target wasm32-unknown-unknown -p ferro-wasm

cd apps/desktop
npm ci
npm run lint                                 # lint e formatação com Biome (TS, MJS e CSS)
npm test                                     # testes do frontend (unitários, contrato e contraste AA)
npm run build                                # compila TypeScript + bundle Vite
npm run test:e2e                             # verificação E2E/visual em 1536×960 e 1280×800
npm run tauri dev                            # abre a IDE em modo de desenvolvimento
npm run tauri build                          # gera os instaladores locais
```

A IDE fica fora dos membros padrão do workspace porque depende das bibliotecas
gráficas do sistema; use `cargo build -p ferro-desktop` para compilá-la
diretamente.

### Documentação

- [`docs/SOBRE.md`](docs/SOBRE.md): propósito educacional do projeto, autoria e contato.
- [`CONTRIBUTING.md`](CONTRIBUTING.md): como escolher e reservar uma issue,
  trabalhar em paralelo sem conflito e entregar o PR.
- [`docs/ARQUITETURA.md`](docs/ARQUITETURA.md): estrutura do compilador, da VM
  e da IDE.
- [`docs/FERRO-RUST.md`](docs/FERRO-RUST.md): exportação para Rust/Cargo,
  Slint e Macroquad, execução de workspaces Cargo e limites de execução.
- [`docs/DISTRIBUICAO.md`](docs/DISTRIBUICAO.md): como gerar e assinar os
  instaladores.

## Sobre o projeto e autoria

O **Ferro Studio** nasceu com motivação **educacional**: oferecer um ambiente
aberto, completo e em português para ensinar lógica de programação, construção
de aplicativos desktop e jogos 2D sem barreiras de configuração, preparando uma
transição natural para Rust e engenharia de software moderna.

Idealizado e mantido por **Jackson Wendel Santos Sá**, professor do **Centro
Paula Souza**:

- **E-mail institucional:** [jackson.sa@cps.sp.gov.br](mailto:jackson.sa@cps.sp.gov.br)
- **GitHub:** [@wendelmax](https://github.com/wendelmax)
- **Mais detalhes:** [`docs/SOBRE.md`](docs/SOBRE.md)

## Segurança

Programas `.fer` rodam na máquina virtual da IDE, com limites de tempo e de
memória; `Arquivos.*` fica restrito à pasta do programa e `Internet.*` vem
desligado por padrão. Já os arquivos `.rs`, os projetos Cargo e a opção
**Executar como Rust** são compilados para código nativo e rodam com as
permissões do seu usuário, sem isolamento. A IDE pede confirmação antes da
primeira execução; rode apenas código em que você confia.

## Licença

O Ferro Studio é distribuído sob a licença LGPL-3.0 (`LGPL-3.0-only`); o texto
completo está em [`LICENSE`](LICENSE).
