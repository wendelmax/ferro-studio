# Arquitetura do Ferro Studio

## 1. Decisão de framework: Tauri v2

### Contexto

O Ferro Studio é uma IDE com:

- editor de código com syntax highlighting, autocomplete e erros inline;
- abas e árvore de arquivos;
- console de entrada/saída;
- depurador com breakpoints e inspeção;
- ajuda integrada e exemplos;
- bibliotecas de gráficos/jogos.

### Alternativas

| | Tauri v2 | iced | egui |
|---|---|---|---|
| Editor de código | CodeMirror 6 | construir do zero | imaturável para IDE |
| Layout de IDE | HTML/CSS flexível | limitado | limitado |
| Núcleo Rust | total | total | total |
| Ecossistema | enorme (web) | pequeno | médio |
| Depurador/console | painéis DOM dedicados | manual | manual |
| Consistência | WebView varia por SO | nativa | nativa |

**Decisão: Tauri v2.** A UI da IDE é o maior custo do port e é exatamente onde a
webview economiza meses de trabalho. iced seria adequado para um app nativo de
dados densos (como o Sniffnet), não para um editor de código completo.

### Consequências

- Duas linguagens no repositório: Rust (núcleo) + TypeScript (frontend).
- Necessário lidar com diferenças de WebView (WebView2/WebKitGTK/WKWebView).
- Dados de alta frequência (diagnósticos, output do console) devem ser
  agrupados (_batching_) antes de cruzar o IPC.

## 2. Workspace

> **Migração concluída (ADR 0016):** os crates do dialeto clássico (`ferro-syntax`,
> `ferro-semantics`) e `tests/corpus/` foram removidos na Fase 6. Spans e
> diagnósticos agora vivem em `ferro-hir`.

```
crates/
  ferro-formatos/     # tabela única dos formatos de arquivo do Ferro Studio
  ferro-hir/          # representação intermediária tipada, spans e diagnósticos compartilhados
  ferro-frontend/     # lexer, parser, formatador e verificação de tipos do Ferro (.fer)
  ferro-bytecode/     # instruções e compilador HIR -> bytecode
  ferro-vm/           # VM, depurador, protocolo gráfico, stdlib e bibliotecas FERRO
  ferro-executor/     # executor autônomo de apps empacotados (VM + Slint + janela gráfica)
  ferro-rust/         # geração de código Rust, projetos Cargo, Slint e Macroquad, e source maps
  ferro-wasm/         # núcleo FERRO sem dependências externas para WebAssembly (console, telas e jogos)
  ferro-service/      # fachada da IDE com erros tipados (thiserror) e contratos TS gerados (service-types.generated.ts)
  ferro-projeto/      # parser, validação, grafo e formatação de manifestos .projeto e .programa
  ferro-tela/         # parser, esquema, validação e formatação de .design (Slint) e .cena (cenas 2D)
  ferro-empacotador/  # geração de executáveis autônomos e instaladores nativos (.msi, .deb, .tar.gz, .app)
  ferro-cli/          # executável `ferro`
apps/
  desktop/
    src-tauri/        # comandos e eventos Tauri v2, workspace (cap-std), áudio/gráficos
    src/              # frontend modularizado por domínio (api, commands, designer, editor, files, help, language, layout, learning, run, shell, state, styles, themes, workspace) + Biome + CodeMirror 6
  shared/             # módulos compartilhados do Designer Visual entre IDE e Web Playground
  web-playground/     # playground web estático usando ferro-wasm
```

### Programas e projetos Ferro

O `.programa` registra as chaves dos projetos `.projeto` da raiz e o
`ProjetoInicial`. O `.projeto` declara o tipo, seus filhos `<Referencia>` e,
quando aplicável, `<Janela>` ou `<Recurso>`. O
[ADR 0025](adr/0025-programa-multi-projeto.md) inclui um exemplo de manifesto.
Um `.fer` avulso não precisa de nenhum dos dois formatos.

`ferro-projeto` lê e valida os manifestos `.projeto`/`.programa`; `ferro-tela` lê e valida `.design` e `.cena`; `ferro-service` carrega o grafo e expõe os namespaces das bibliotecas. A HIR liga as fontes alcançáveis e conserva o `SourceId` de cada diagnóstico. A IDE mantém uma raiz no Explorador, inclusive quando muda o projeto de partida da sessão. A VM é o padrão; `ferro-rust` exporta o `.programa` como workspace Cargo ou, em fluxo separado, liga jogo e bibliotecas num único projeto nativo Macroquad, e `ferro-wasm` + `game-runner.js` permitem exportação web em 1 clique sem exigir Rust/Cargo.

## 3. Núcleo da linguagem

### Lexer/parser

- `logos` para o lexer (rápido, derivado, spans em bytes).
- Parser recursivo descendente escrito à mão.
- AST tipada, com `Span` em todos os nós.
- Recuperação de erro para a IDE continuar mostrando diagnósticos.
- Extensão sobre a sintaxe básica: aceita trechos sem `funcao inicio()` apenas quando especificado pelo contexto editorial (exemplos e fragmentos de ajuda).

A escolha de lexer `logos` + parser recursivo descendente escrito à mão é deliberada: a IDE precisa de árvore de sintaxe tolerante, recuperação de erros, spans precisos em bytes/UTF-16 e diagnósticos didáticos em português.

### Análise semântica (`ferro-frontend` + `ferro-hir`)

- Tabela de símbolos e escopos léxicos (módulo, função, bloco);
- Verificação de tipos explícitos, inferência em `seja` e imutabilidade por padrão (`seja mutavel`);
- Checagem de `registro`, `enum`, `escolha` exaustivo, `Opcao<T>`, `Resultado<T, E>` e operador `?`;
- Resolução de referências entre projetos (`.projeto` / `.programa`) e bibliotecas padrão do Ferro;
- Diagnósticos compartilhados com `Span` em `ferro-hir` e recuperação de erros para manter a IDE responsiva.

A HIR tipada alimenta diretamente o compilador de bytecode (`ferro-bytecode`) e,
opcionalmente, o gerador Rust (`ferro-rust`).

### Telas, cenas e empacotamento (`ferro-formatos`, `ferro-projeto`, `ferro-tela`, `ferro-empacotador`, `ferro-executor`)

- `ferro-formatos`: tabela única de extensões canônicas (`.fer`, `.rs`, `.licao`, `.design`, `.cena`, `.projeto`, `.programa`) e extensões retiradas (com geração/verificação automática de `file-formats.generated.ts`);
- `ferro-projeto`: manifestos `.projeto` e `.programa` (grafo de dependências e recursos);
- `ferro-tela`: parser, esquema e validação das telas desktop (`.design`) e cenas 2D (`.cena`);
- `ferro-empacotador`: empacotamento de executáveis únicos e instaladores nativos (`.msi`, `.deb`, `.tar.gz`, `.app`);
- `ferro-executor`: binário autônomo com VM Ferro + runtime **Slint** para telas desktop + janela gráfica para jogos 2D, usado tanto na IDE quanto nos executáveis únicos gerados sem exigir Rust instalado;
- `ferro-rust`: exportação opcional para projetos Cargo, interfaces **Slint** (`.slint`) e jogos nativos com **Macroquad**.

### Runtime: por que bytecode

O depurador precisa pausar, inspecionar e continuar a execução. Um interpretador
recursivo (`eval`) dificulta isso em Rust (sem geradores estáveis). A escolha é
compilar a AST para **bytecode** com:

- pilha de operandos e _frames_ de chamada explícitos;
- `source map` instrução → span;
- instruções de linha para breakpoints;
- possibilidade de `step`, `pause`, `continue` e `inspect`.

Isso também melhora desempenho e isola o runtime do parser.

#### Como está implementado (VM e bytecode)

- `ferro-bytecode`: `Op` é um `enum` Rust (não bytes). Cada `Function` tem
  `code`, `spans` paralelos (mapa de fonte) e `locals` com nome/tipo de cada
  slot, para o inspetor de variáveis. Uma função sintética `<programa>`
  inicializa as globais em ordem e chama `inicio`.
- O compilador usa tipos estáticos onde o destino é conhecido (declaração,
  atribuição, parâmetro, retorno, `leia`) para emitir `Convert`; as operações
  são resolvidas pela VM pelas tags dos valores.
- Alvos de escrita (`v[i] += x`, `m[i][j]++`) avaliam vetor e índices uma vez,
  em temporários, em ordem determinística.
- `ferro-vm`: VM de pilha com quadros explícitos e execução em fatias
  (`Vm::step(n)`), sinal de interrupção (`interrupt_handle`), orçamentos de
  tempo/memória/saída e erro com pilha de chamadas. E/S passa pelo trait `Io`
  (`StdIo`, `BufferIo` e canal da IDE).
- `ferro-rust`: lowering tipado e geração de Rust para o subconjunto descrito
  em `docs/FERRO-RUST.md`; retorna diagnóstico com span no primeiro recurso
  sem suporte.
- Parâmetro `&` guarda um `Reference` (slot da pilha, global ou elemento);
  vetores são `Rc<RefCell<..>>` compartilhados.
- `inteiro` de 32 bits com *wrap-around*; divisão/resto inteiro por zero é erro
  e `real` segue IEEE-754.
- `inicio(cadeia params[])` recebe os parâmetros de execução configurados na
  IDE ou na linha de comando.

#### Como está implementado (fase 5)

`ferro_vm::debug::DebugControl` é compartilhado entre a thread da IDE e a
thread da VM. A VM verifica o controle antes de cada instrução: se o span da
instrução estiver dentro de um ponto de parada, ou se houve pedido de pausa,
publica um `PausedInfo` (span, pilha e variáveis) e bloqueia numa `Condvar`.
O callback de publicação roda com o bloqueio do controle tomado, o que fecha a
janela de corrida entre avisar a IDE e registrar a espera: um comando enviado
pela IDE só é processado depois que a VM está efetivamente parada.

Comandos: `Continue` segue até o próximo ponto de parada, `StepInto` para na
primeira instrução fora do comando corrente (entrando em chamadas), `StepOver`
ignora quadros mais profundos e `StepOut` só para em um chamador. A comparação
com o span inteiro da linha evita parar várias vezes nas instruções de um mesmo
comando; o quadro sintético `<programa>` é ignorado porque usa o span de todo o
arquivo.

O inspetor lê globais de `Module::globals` e locais de `Function::locals`
usando `base` do quadro corrente; vetores e matrizes são expandidos até 100
elementos. `ferro-service` converte spans em posições UTF-16 do editor e
expõe `RunHandle::{pause, continue_run, step_*, set_breakpoints}`; a camada
Tauri traduz isso em comandos `debug_*` e no evento `run:paused`.

### Bibliotecas padrão

| `Matematica`, `Texto`, `Util`, `Tipos`, `Calendario` | Rust puro (`ferro-vm/src/stdlib`) |
| `Arquivos` | `std::fs` com sandbox por workspace/permissões |
| `Internet` | `ureq` (síncrono, com permissão explícita no `.projeto`) |
| `Sons` | `rodio` (nativo) e Web Audio API (`game-runner.js` no WASM) |
| `Teclado`, `Mouse`, `Graficos` | host functions ligadas à janela do executor (`ferro-executor`) ou canvas 2D (`ferro-wasm`) |

## 4. IDE (Tauri v2)

### Frontend

- **Vite + TypeScript** organizado em módulos de domínio (`api/`, `commands/`, `designer/`, `editor/`, `files/`, `help/`, `language/`, `layout/`, `learning/`, `run/`, `shell/`, `state/`, `styles/`, `themes/`, `workspace/`), validado por **Biome** (`biome.json`) e contratos IPC gerados (`service-types.generated.ts`, `file-formats.generated.ts`).
- **CodeMirror 6**:
  - destaque de sintaxe para Ferro (`.fer`), marcação de telas/cenas e Rust (`@codemirror/lang-rust`);
  - `@codemirror/lint` para diagnósticos do backend;
  - autocomplete via catálogo/serviço;
  - busca, dobramento e multi-cursor nativos.
- **Console integrado em DOM** (entrada/saída e `leia`, sem dependência de xterm.js).
- Layout: barra de atividades | explorador | editor com abas, designer visual de telas e editor de cenas 2D | inspector lateral (`Aprender`, `Bibliotecas`/`Modelos`, estrutura e variáveis) | painel inferior (console, testes, mensagens, depuração).

### Backend (comandos Tauri)

```rust
#[tauri::command]
fn check(source: String) -> Vec<DiagnosticInfo>;

#[tauri::command]
fn run(source: String, args: Vec<String>, path: Option<String>, breakpoints: Vec<u32>) -> u32;

#[tauri::command]
fn send_input(id: u32, line: String);

#[tauri::command]
fn stop(id: u32);

#[tauri::command]
fn debug_continue(id: u32); // também debug_pause, debug_step_*, debug_set_breakpoints
```

Eventos de uma execução (todos com `id`): `run:output`, `run:clear`,
`run:input`, `run:paused` e `run:finished`. Diagnósticos são entregues pelo
próprio `check`, sem evento separado.

### Editor e análise incremental

Primeira versão: reanalisar o arquivo inteiro com _debounce_ (ex.: 150 ms).
Depois, se necessário, caching por arquivo e parsing incremental.

## 5. Estado das entregas

- **Núcleo da linguagem (`ferro-hir`, `ferro-frontend`, `ferro-bytecode`, `ferro-vm`):** concluído, com suporte a tipos explícitos, inferência em `seja`, `registro`, `enum`, `escolha` exaustivo, `Opcao<T>`, `Resultado<T, E>`, `?`, bibliotecas padrão e multimídia.
- **IDE e depurador (`apps/desktop`, `ferro-service`):** concluídos, com Tauri v2, CodeMirror 6, depurador por bytecode, Designer Visual, Editor de Cenas (`.cena`), assistente de autoria `.licao` e empacotamento nativo (`ferro-empacotador`).
- **Web (`ferro-wasm`, `apps/web-playground`):** concluído, incluindo compartilhamento por URL, painel recolhível de Referência, prévia de tela `Contador` e exportação estática de jogos 2D para WebAssembly em 1 clique.

## 6. Estratégia de validação

1. **Testes de contrato e exemplos:** suítes Rust (`cargo test`), exemplos `.fer`, exercícios `.licao` (`ferro testar`), projetos de exemplo e fixtures do compilador/VM.
2. **Paridade Rust ↔ TypeScript e Biome:** verificação automática de `file-formats.generated.ts`, `service-types.generated.ts`, contratos IPC e `biome ci`.
3. **Frontend e E2E visual:** `npm test` (740+ testes Node), `tsc --noEmit`, `vite build` e verificação E2E visual em `1536×960` e `1280×800`, além de smoke test em Chromium headless para exportação web de jogos.
4. **Testes de recuperação:** garantir que erros de sintaxe/tipo não escondam diagnósticos seguintes.

## 7. Riscos

| Risco | Mitigação |
|---|---|
| Semântica sutil (conversões, referências) | testes diferenciais desde o início |
| Gráficos/jogos (Java2D) | fase separada; canvas via host functions |
| Performance em programas grandes | bytecode + análise sob demanda |
| WebView inconsistente | testar nos 3 SOs; evitar APIs específicas |
| Escopo grande demais | portar por camadas, com MVP executável cedo |
| Licença | manter LGPL-3.0 e atribuição ao projeto original |

## 8. Licença

O Ferro Studio é distribuído sob a licença LGPL-3.0 (`LGPL-3.0-only`). O texto
completo está no arquivo [`LICENSE`](../LICENSE).
