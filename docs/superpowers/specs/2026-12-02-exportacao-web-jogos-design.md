# Exportação Web de jogos Ferro

**Estado:** aprovado pelo usuário
**Issue:** [#401 — Exportação Web (WASM) de jogos](https://github.com/wendelmax/ferro-studio/issues/401)

## Intenção

Permitir que um aluno exporte um projeto Ferro `Tipo="Jogo"` para uma pasta que possa ser compilada para WebAssembly e aberta no navegador. O modelo Jogo 2D e o Coletor de estrelas devem executar e aceitar entrada no navegador, sem threads de sistema ou dependência de arquivos externos do projeto em tempo de execução.

## Situação atual

A exportação de jogos existente cria um projeto Cargo nativo. O runtime põe `inicio()` numa thread de sistema e troca quadros, comandos e entrada por canais bloqueantes. `Util.aguarde`, `Teclado.ler_tecla` e `Mouse.ler_botao` também esperam bloqueando. Esse caminho não é apropriado ao navegador.

A ADR 0022 já descreve o ciclo `iniciar` / `atualizar` / `desenhar`, mas os projetos de jogo atuais ainda iniciam um laço em `inicio()`. O Coletor já separa `novo_jogo`, `atualizar` e `desenhar`; sua atualização de jogo, os auxiliares de som e o projeto Jogo 2D precisam ser adaptados ao contrato comum.

Macroquad oferece alvo `wasm32-unknown-unknown` e carrega o módulo com o loader JavaScript de Miniquad; o navegador deve receber os arquivos por HTTP, não por `file://`. Recursos do jogo serão embutidos na saída gerada, em vez de carregados de caminhos locais. Referência: [guia WebAssembly oficial do Macroquad](https://macroquad.rs/articles/wasm/).

## Abordagens consideradas

1. **Ciclo estruturado com execução cooperativa — escolhido.** A exportação Web exige funções de ciclo com assinaturas verificadas e o runtime chama uma vez `iniciar`, depois `atualizar` e `desenhar` em cada quadro do Macroquad. O alvo Web gera funções cooperativas; esperas e leituras bloqueantes cedem quadros do navegador, sem threads. Isso segue a ADR 0022 e permite manter os efeitos de som do Coletor.
2. **Threads WebAssembly.** Preserva os laços atuais, mas requer suporte a threads, memória compartilhada e configuração de isolamento do site. Acrescenta requisitos de hospedagem e se afasta do modelo pedagógico de estado e quadro explícitos.
3. **Transformação automática de qualquer laço em máquina de estados.** Poderia aceitar programas sem ciclo estruturado, mas aumenta muito o compilador, dificulta diagnósticos e oculta o fluxo de controle que a ADR procura ensinar.

## Decisões propostas

### Contrato de ciclo

O programa de partida precisa declarar funções públicas compatíveis com:

```ferro
funcao iniciar() -> Jogo
funcao atualizar(estado: Jogo, delta: real) -> Jogo
funcao desenhar(estado: Jogo) -> vazio
```

`Jogo` é o tipo concreto de estado do projeto. `delta` é o tempo do quadro em segundos. A exportação valida nome, quantidade e tipos dos parâmetros, o tipo de retorno e o tipo de estado compartilhado; incompatibilidades geram diagnósticos Ferro com a assinatura esperada. O `inicio()` permanece disponível para a execução nativa e não é a entrada do pacote Web.

O loop gerado mantém o valor devolvido por `iniciar`, obtém `delta` do Macroquad, atualiza o estado, desenha e cede o quadro ao navegador. O `inicio()` nativo do Coletor chama o mesmo trio de funções: mede `delta` entre chamadas de `Util.tempo_decorrido`, atualiza, desenha e espera 16 ms. Assim, o desktop e a Web compartilham estado, regras e desenho, com laços de execução próprios.

O alvo Web tem um runtime separado, de thread única, que não compila a thread Ferro, os canais bloqueantes, `Mutex` ou `Condvar` do runtime nativo. O codegen emite as funções Ferro do alvo Web como `async` e aguarda as chamadas Ferro entre si. O `main` assíncrono do Macroquad executa o trio de ciclo. `Util.aguarde`, `Teclado.ler_tecla` e `Mouse.ler_botao` usam futuras cooperativas que avançam `next_frame()` até a condição terminar; não ocupam uma thread nem congelam o navegador. `Graficos.renderizar` atualiza o último quadro em uma estrutura de thread única; enquanto uma futura aguarda, o runtime processa entrada/áudio e redesenha esse quadro antes de ceder outro quadro ao navegador.

### Empacotamento

- CLI: `ferro exportar-web <pasta-raiz-do-programa> <destino>`.
- IDE: ação **Exportar Web** para a raiz de um `.programa` cujo projeto de partida é um jogo.
- O destino contém um projeto Cargo, código Rust gerado, `index.html`, loader Miniquad local/pinado, recursos embutidos com `include_bytes!`, `construir-web.sh` e instruções curtas.
- O script compila com `cargo build --release --target wasm32-unknown-unknown` e organiza o `.wasm` e os arquivos da página numa pasta `dist/`. O usuário serve `dist/` por HTTP para executar.
- O áudio usa a implementação Web do Macroquad. Os recursos do jogo não exigem cópias em pastas locais ou requisições HTTP adicionais.

### Exemplo e documentação

- O modelo Jogo 2D gerado usa as três funções do contrato e estado explícito.
- O Coletor de estrelas migra seu inicializador para `iniciar`, ajusta `atualizar` para `delta` e preserva o laço atual apenas em `inicio()` para execução nativa.
- A ajuda explica assinatura, exportação, compilação, execução por HTTP e limitações Web; a ADR 0022 registra a Fase 4 entregue.

## Objetivos e não objetivos

**Objetivos:** CLI e ação da IDE; validação do ciclo; runtime WASM sem threads; recursos incorporados; compilação reprodutível; Modelo Jogo 2D e Coletor executáveis no navegador; documentação na ADR e ajuda.

**Fora de escopo:** jogos sem ciclo estruturado; editor ou playground Web; publicação/hospedagem automática; exportação de programas de console e telas; `file://`; executar Rust gerado como prévia pedagógica.

## Verificação de aceite

- Testes de análise cobrem ciclo ausente, assinaturas incorretas e tipo de estado incompatível, com diagnóstico estável em português.
- Testes do runtime Web cobrem avanço de quadro durante `Util.aguarde` e entrada bloqueante, sem thread ou canal síncrono; durante a espera, a última imagem continua visível.
- Testes de exportação conferem o projeto Cargo, a página, o script, o loader local e inclusão estática de recursos.
- CI instala `wasm32-unknown-unknown`, compila a saída do modelo e do Coletor, serve `dist/` por HTTP e roda ambos num navegador headless; o teste confirma a inicialização do canvas e evidência do quadro desenhado.
- A ajuda e a ADR 0022 documentam o fluxo completo.

## Limites e riscos conhecidos

- A assinatura do ciclo passa a ser um contrato da exportação Web; exemplos sem essas funções precisam de diagnóstico acionável.
- A execução cooperativa exige que todas as chamadas Ferro internas no artefato Web possam ceder ao Macroquad. O codegen assíncrono altera o Rust gerado apenas para esse alvo; a sintaxe e o comportamento da VM/native permanecem síncronos.
- O loader Miniquad precisa estar versionado junto do artefato e compatível com a versão Macroquad fixada no projeto Cargo.
- O build do WebAssembly requer o target Rust correspondente. A exportação gera o projeto e o script; não instala ferramentas no computador do aluno.
