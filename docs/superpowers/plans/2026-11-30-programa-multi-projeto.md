# Programa multi-projeto Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Permitir que um `.programa` reúna vários `.projeto`, com referências entre eles, bibliotecas de lógica e bibliotecas de recursos com constantes tipadas, executáveis pela VM e exportáveis como workspace Cargo.

**Architecture:** A tabela única `ferro-formatos` passa a reconhecer `.programa` e `.projeto`; `ferro-tela` valida os manifestos; `ferro-service` carrega o grafo, resolve caminhos com segurança e produz diagnósticos com arquivo de origem. O frontend reporta namespaces de biblioteca em `LowerOptions`, a HIR liga os projetos em um único `Program`, e bytecode/VM ganham valores de recurso. `ferro-rust` gera um workspace Cargo com um crate por projeto; Tauri, CLI e ajuda expõem o modelo.

**Tech Stack:** Rust (edition 2024, workspace com `default-members` sem `ferro-desktop`), TypeScript/Vite no frontend do desktop, Tauri, `node:test` nos testes do frontend, pseudo-XAML em `ferro-tela`.

**Spec:** `docs/superpowers/specs/2026-11-30-programa-multi-projeto-design.md`

## Global Constraints

- Extensões canônicas: `.programa` (contêiner) e `.projeto` (manifestos de projeto). Não existe alias `.ferproj`; abrir `.ferproj` deve informar a renomeação.
- Uma raiz aberta contém no máximo um `.programa`. Segundo `.programa` é erro de validação com a lista de arquivos encontrados.
- Chave de projeto é `[A-Za-z_][A-Za-z0-9_]*`, única no programa; `Nome` dentro do `.projeto` é nome de exibição.
- Chaves reservadas (erro de validação): `Matematica`, `Texto`, `Util`, `Tipos`, `Calendario`, `Arquivos`, `Json`, `Internet`, `Graficos`, `Teclado`, `Mouse`, `Sons`, `Telas`, `Opcao`, `Resultado`.
- `Tipo` aceito pelo validador: `Desktop` (padrão), `Jogo` (Fase 1 do ADR 0022) e `Biblioteca` (novo). `.programa` aceita os três; `Finalidade`: `Logica` e `Recursos` (obrigatória em biblioteca); `ProjetoInicial` pode ser `Desktop` ou `Jogo`, nunca biblioteca; `Recurso Tipo`: `Imagem` e `Som`.
- `Jogo` é executável de primeira classe em `.programa`, com `Entrada` e `<Janela>` preservados e acesso a bibliotecas de lógica/recursos. Jogos/scripts simples continuam como `.fer` avulsos, sem manifesto automático. Exportação Rust/Macroquad de jogos em workspace e `CLI elaborado` ficam para a issue #387.
- Sem sintaxe `use`: código de biblioteca é acessado por nome qualificado (`Regras.calcular`, `Sprites.jogador`).
- Um projeto referenciado por dois projetos do mesmo programa é carregado e analisado uma única vez.
- Biblioteca de lógica não pode referenciar projeto executável; biblioteca de recursos pode referenciar biblioteca de lógica.
- `Arquivos.*` e ativos multimídia usam a raiz do `.programa` como limite; `Permissoes` vem somente do projeto executável, nunca da biblioteca.
- Preferências por workspace (`preference_key`) continuam ligadas à raiz do programa; não existem chaves de preferência por projeto nesta entrega.
- Playground web, `.ferlib`, registro de pacotes, dependências remotas e sintaxe `use` ficam fora desta entrega.
- Todo `Caminho`/`Arquivo` é relativo à raiz do programa, sem `..`, sem componente absoluto e sem symlink em qualquer componente; a validação é repetida no backend antes de ler, copiar ou exportar.
- Mensagens e ajuda em português; erros no `stderr`, relatórios no `stdout`, com `ExitCode::FAILURE` em falha.
- Comandos Cargo continuam com 20 s de compilação, 3 s de execução, 1 MiB de saída e consentimento explícito: `cargo_project.rs:14`, `ferro_run.rs:22-23`.
- Após mexer na tabela de formatos, rodar `UPDATE_FILE_FORMATS=1 cargo test -p ferro-formatos` e commitar `apps/desktop/src/file-formats.generated.ts` atualizado.
- Verificação final: `cargo test --locked --workspace --exclude ferro-desktop`, `cargo clippy --locked --workspace --exclude ferro-desktop --all-targets -- -D warnings`, `cargo fmt --all -- --check`, `npm test` e `npm run build` em `apps/desktop`, e `cargo test -p ferro-desktop --lib --features tauri/custom-protocol --config 'profile.dev.package."*".opt-level=0'`.

## Review Focus

1. Arquivo `.ferproj` antigo: deve abrir com mensagem de renomeação, sem ser aceito como manifesto. Teste: `renames_ferproj_extension_without_legacy_alias` (Task 1).
2. Chave de projeto igual a namespace embutido (`Texto`, `Graficos`): deve ser rejeitada na validação e o embutido deve vencer na resolução. Testes: `rejects_builtin_namespace_keys` (Task 4) e `builtin_namespace_wins_over_project_key` (Task 5).
3. `Sprites.jogador` usado sem `<Referencia>` declarada: erro deve apontar a referência faltante e oferecer correção. Testes: `reports_missing_reference_with_quick_fix` (Task 4) e `resource_without_reference_reports_missing_reference` (Task 6).
4. `Caminho`/`Arquivo` com `..`, absoluto ou symlink: nenhuma leitura, cópia ou exportação pode seguir o caminho. Testes: `rejects_unsafe_manifest_paths` (Task 4), `rejects_resource_path_outside_program_root` (Task 7) e `rejects_unsafe_project_paths` (Task 9).
5. Dois `.programa` na raiz, `ProjetoInicial` apontando para biblioteca, inexistente ou jogo sem `Entrada`/`<Janela>`: erro claro, com lista de arquivos ou chave; jogo válido como inicial deve executar pela VM. Testes: `rejects_multiple_programa_files_and_library_initial`, `rejects_unknown_initial_project`, `accepts_game_as_initial_project` (Task 4) e `runs_a_game_initial_project` (Task 8).

---

### Task 1: Tabela única de formatos e renomeação da extensão

**Files:**
- Modify: `crates/ferro-formatos/src/lib.rs:18-106,235-260,306-398`
- Modify: `apps/desktop/src/file-formats.generated.ts` (regenerado)
- Modify: `apps/desktop/src/workspace-explorer.ts:71,87,227,348,467,1001`
- Modify: `apps/desktop/src/designer/screen-files.ts:88-97`, `apps/desktop/src/document-language.ts:6`
- Modify: `apps/desktop/index.html:123-125`, `apps/desktop/src/main.ts:1358-1367`
- Modify: `apps/desktop/src/commands/ide-shortcuts.ts:78-80`
- Modify: `apps/desktop/src/api.ts:198-215,406,447-450`
- Modify: `apps/desktop/src-tauri/src/workspace.rs:96,123,2914,3041,3558-3570` e mensagens derivadas
- Modify: `apps/desktop/src-tauri/src/executables.rs:253-274,511-532`
- Modify: `apps/desktop/src-tauri/src/installers.rs:28`, `screen_window.rs:36`
- Modify: `crates/ferro-cli/src/main.rs:255-257,286,547`, `crates/ferro-cli/tests/cli.rs:285,313`
- Test: `crates/ferro-formatos/src/lib.rs` (testes internos), `crates/ferro-cli/tests/cli.rs`, `apps/desktop/tests/document-language.test.mjs:27-31`, `apps/desktop/tests/workspace-explorer.test.mjs:220-332`

**Interfaces:**
- Consumes: `ferro_formatos::{Kind, FORMATS, classify, classify_path, extension}`; `Kind::is_markup()`.
- Produces: `Kind::Programa` com `id() == "programa"`; `Kind::Manifest` com `extension() == "projeto"`; `is_markup()` cobre `Design | Manifest | Programa`; `.ferproj` não pertence a `legacy` de nenhum formato.

- [ ] **Step 1: Escrever testes que fixam as extensões**

Em `crates/ferro-formatos/src/lib.rs`, acrescentar:
```rust
#[test]
fn project_and_program_extensions_are_canonical() {
    assert_eq!(extension(Kind::Manifest), "projeto");
    assert_eq!(extension(Kind::Programa), "programa");
    assert_eq!(classify("Meu.programa").unwrap().kind(), Kind::Programa);
    assert_eq!(classify("meu.PROJETO").unwrap().kind(), Kind::Manifest);
    assert!(classify("antigo.ferproj").is_none());
    assert!(Kind::Programa.is_markup());
}
```

Em `crates/ferro-cli/tests/cli.rs`, acrescentar:
```rust
#[test]
fn renames_ferproj_extension_without_legacy_alias() {
    let out = cli().args(["validar", "antigo.ferproj"]).output().unwrap();
    assert_eq!(out.status.code(), Some(1)); // ExitCode::FAILURE
    assert!(String::from_utf8_lossy(&out.stderr).contains("extensão renomeada: use .projeto"));
}
```

- [ ] **Step 2: Rodar e confirmar falha**

Run: `cargo test -p ferro-formatos project_and_program_extensions_are_canonical && cargo test -p ferro-cli --test cli renames_ferproj_extension_without_legacy_alias`
Expected: FAIL — `Kind::Programa` não existe e `.ferproj` ainda é aceito.

- [ ] **Step 3: Implementar a mudança da tabela e regenerar a TS**

Adicionar `Programa` ao enum e a `Programa { extension: "programa", label: "Programa", mime: "application/xml" }` em `FORMATS`; trocar `extension: "ferproj"` por `"projeto"` em `Kind::Manifest`, mantendo `legacy: &[]`. Incluir `Programa` em `is_markup` e no `id`. Rodar `UPDATE_FILE_FORMATS=1 cargo test -p ferro-formatos`, que reescreve `apps/desktop/src/file-formats.generated.ts`.

- [ ] **Step 4: Atualizar literais e mensagens**

Substituir `.ferproj` por `.projeto` nos arquivos listados em **Files**, exceto onde a mensagem deve orientar sobre a renomeação: em `classify("antigo.ferproj") == None`, os comandos `validar`/`formatar`/abrir projeto devem dizer `"extensão renomeada: use .projeto"`. Preservar a flag `ferro novo --jogo`, o atributo `Tipo="Jogo"` e `<Janela>` em todos os literais e testes de CLI. Trocar o filtro `add_filter("Projeto Ferro (.ferproj)", &["ferproj"])` por `add_filter("Projeto Ferro (.projeto)", &["projeto"])` em `workspace_open_project`; o filtro `.programa` entra na Task 9, junto com `workspace_open_programa`, para não anunciar um tipo de arquivo que este comando ainda não abre. Renomear o teste `a_pasta_do_ferproj_vira_o_projeto` para `a_pasta_do_projeto_vira_o_workspace` sem alterar sua asserção.

- [ ] **Step 5: Rodar os testes afetados**

Run: `cargo test -p ferro-formatos && cargo test -p ferro-cli --test cli && npm test --prefix apps/desktop`
Expected: PASS; `ts_table_is_current` passa com a TS regenerada.

- [ ] **Step 6: Commit**

```bash
git add crates/ferro-formatos crates/ferro-cli apps/desktop
git commit -m "feat: adota extensões .programa e .projeto"
```

### Task 2: Manifestos `.programa` e filhos de `.projeto`

**Files:**
- Create: `crates/ferro-tela/src/programa.rs`
- Create: `crates/ferro-tela/tests/programa.rs`
- Modify: `crates/ferro-tela/tests/project.rs`
- Modify: `crates/ferro-tela/src/lib.rs:1-20`, `crates/ferro-tela/src/project.rs:31-42,86-112,387-410`

**Interfaces:**
- Consumes: `ferro_tela::parse::Document/Element/Attribute` (o parser usado por `analyze_manifest`), `ferro_hir::Span` (já usado por `ferro-tela`).
- Produces (tipos canônicos em `ferro_tela::project`, reexportados por `ferro_tela::programa`):
```rust
pub enum ProjectKind { Desktop, Game, Library }
pub enum Purpose { Logic, Resources }
pub enum ResourceKind { Image, Sound }
pub struct ResourceDecl { pub name: String, pub path: String, pub kind: ResourceKind }
pub struct ProgramaProject { pub key: String, pub path: String }
pub struct ProgramaManifest {
    pub name: String,
    pub version: String,
    pub format: u32,
    pub initial: String,
    pub projects: Vec<ProgramaProject>,
}
pub struct ProgramaManifestAnalysis {
    pub manifest: Option<ProgramaManifest>,
    pub diagnostics: Vec<ferro_hir::Diagnostic>,
}
pub fn analyze_programa_manifest(source: &str) -> ProgramaManifestAnalysis;
```
`ferro_tela::project::Manifest` já tem `kind: ProjectKind` (`Desktop`/`Game`), `game: Option<GameProject>` (com `Entrada` e `GameWindow`) e os campos atuais; ganha `pub purpose: Option<Purpose>`, `pub references: Vec<String>`, `pub resources: Vec<ResourceDecl>`. Templates e projetos isolados continuam com `kind: Desktop` ou `Game`, `purpose: None`, listas vazias. `ProjectKind::Library` é acrescentado sem remover `Game`.

- [ ] **Step 1: Escrever testes do `.programa`**

Em `crates/ferro-tela/tests/programa.rs`:
```rust
#[test]
fn parses_programa_manifest() {
    let analysis = analyze_programa_manifest(
        "<Programa Nome=\"Aventura\" Formato=\"1\" ProjetoInicial=\"App\">\
         <Projeto Nome=\"App\" Caminho=\"App/app.projeto\" />\
         <Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" />\
         </Programa>",
    );
    assert!(analysis.diagnostics.is_empty());
    let m = analysis.manifest.unwrap();
    assert_eq!(m.initial, "App");
    assert_eq!(m.projects[1].key, "Regras");
}

#[test]
fn rejects_unsupported_manifest_children() {
    let analysis = analyze_programa_manifest(
        "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\">\
         <Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Outro /></Programa>",
    );
    assert!(analysis.diagnostics.iter().any(|d| d.code == "programa.unknown-child"));
}
```
```rust
#[test]
fn rejects_duplicate_invalid_and_missing_program_entries() {
    let duplicate = analyze_programa_manifest(
        "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\">\
         <Projeto Nome=\"App\" Caminho=\"App/app.projeto\" />\
         <Projeto Nome=\"App\" Caminho=\"Outro/app.projeto\" /></Programa>",
    );
    assert!(duplicate.diagnostics.iter().any(|d| d.code == "programa.duplicate-key"));

    let invalid = analyze_programa_manifest(
        "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\">\
         <Projeto Nome=\"1App\" Caminho=\"App/app.projeto\" /></Programa>",
    );
    assert!(invalid.diagnostics.iter().any(|d| d.code == "programa.invalid-key"));

    let unsafe_path = analyze_programa_manifest(
        "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\">\
         <Projeto Nome=\"App\" Caminho=\"../fora/app.projeto\" /></Programa>",
    );
    assert!(unsafe_path.diagnostics.iter().any(|d| d.code == "programa.invalid-path"));

    let missing = analyze_programa_manifest(
        "<Programa Nome=\"A\" Formato=\"1\"><Projeto Nome=\"App\" /></Programa>",
    );
    assert_eq!(
        missing.diagnostics.iter().filter(|d| d.code == "programa.missing-attribute").count(),
        2,
    );
}
```

Em `crates/ferro-tela/tests/project.rs`:
```rust
#[test]
fn accepts_new_children_and_keeps_the_game_window() {
    let ok = analyze_manifest(
        "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\">\
         <Referencia Projeto=\"Regras\" />\
         <Recurso Nome=\"jogador\" Arquivo=\"recursos/jogador.png\" Tipo=\"Imagem\" /></Projeto>",
    );
    assert!(ok.diagnostics.is_empty());
    let m = ok.manifest.unwrap();
    assert_eq!(m.references, ["Regras"]);
    assert_eq!(m.resources[0].path, "recursos/jogador.png");

    let bad = analyze_manifest(
        "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\"><Outro /></Projeto>",
    );
    assert!(bad.diagnostics.iter().any(|d| d.code == "projeto.unknown-child"));

    let no_purpose = analyze_manifest("<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" />");
    assert!(no_purpose.diagnostics.iter().any(|d| d.code == "projeto.missing-purpose"));

    let duplicate = analyze_manifest(
        "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\">\
         <Referencia Projeto=\"Regras\" /><Referencia Projeto=\"Regras\" /></Projeto>",
    );
    assert!(duplicate.diagnostics.iter().any(|d| d.code == "projeto.duplicate-reference"));

    let game = analyze_manifest(
        "<Projeto Tipo=\"Jogo\" Nome=\"Meu Jogo\" Entrada=\"principal.fer\">\
         <Janela Titulo=\"Jogo\" Largura=\"800\" Altura=\"600\" Fps=\"60\" /></Projeto>",
    );
    assert!(game.diagnostics.is_empty());
    let game = game.manifest.unwrap();
    assert_eq!(game.game.unwrap().window.title, "Jogo");
}
```

- [ ] **Step 2: Rodar e confirmar falha**

Run: `cargo test -p ferro-tela --test programa && cargo test -p ferro-tela --test project accepts_new_children_and_keeps_the_game_window`
Expected: FAIL — módulo `programa` não existe e filhos novos não são aceitos.

- [ ] **Step 3: Implementar o parser de programa**

Criar `ferro-tela/src/programa.rs` seguindo o mesmo padrão de `project.rs:65-220`: validar raiz `<Programa>`, atributos conhecidos (`Nome`, `Versao`, `Formato`, `ProjetoInicial`), `Formato == 1`, filhos apenas `<Projeto>` com `Nome` e `Caminho`, sem texto solto. Usar os códigos `programa.*` do passo 1. Reexportar em `lib.rs`.

- [ ] **Step 4: Estender `analyze_manifest` com os novos filhos e atributos**

Em `project.rs`, acrescentar `Finalidade` a `ATTRIBUTES` (`Tipo` e `Entrada` já existem); estender `ProjectKind` com `Library`, mantendo `Game`, e acrescentar os campos novos a `Manifest` sem tocar em `game`. Em `manifest()`, preservar o ramo atual de `<Janela>` para `Tipo="Jogo"` (códigos `projeto.duplicate-window`, `projeto.window-not-allowed`, `projeto.attribute-for-other-kind`), aceitar também `<Referencia Projeto="Chave" />` e `<Recurso Nome Arquivo Tipo />` como filhos e trocar o erro genérico por `projeto.unknown-child`; os códigos novos são `projeto.duplicate-reference`, `projeto.invalid-reference`, `projeto.duplicate-resource`, `projeto.invalid-resource-type`, `projeto.invalid-resource-path`. Atualizar a ajuda de `projeto.invalid-kind` para `Desktop`, `Jogo` ou `Biblioteca`. Validar `Finalidade` obrigatória se `Tipo="Biblioteca"` (`projeto.missing-purpose`) e valores desconhecidos (`projeto.invalid-purpose`, `projeto.invalid-type`). Testes em `crates/ferro-tela/tests/project.rs` com o mesmo estilo de `erros_do_manifesto`, incluindo a regressão do jogo com `<Janela>` e `--jogo`.

- [ ] **Step 5: Rodar e commitar**

Run: `cargo test -p ferro-tela && cargo clippy -p ferro-tela --all-targets -- -D warnings`
Expected: PASS.
```bash
git add crates/ferro-tela
git commit -m "feat: valida manifestos .programa e referências de projeto"
```

### Task 3: `SourceId` nos spans e diagnóstico com arquivo de origem

**Files:**
- Modify: `crates/ferro-hir/src/lib.rs:9-34`, `crates/ferro-hir/src/diagnostic.rs:59-73`
- Modify: `crates/ferro-frontend/src/lower.rs:7-74`, `crates/ferro-frontend/src/lexer.rs:73-78,337-349`, `crates/ferro-frontend/src/parser/mod.rs:64-105`
- Modify: `crates/ferro-service/src/lib.rs:80-92,430-443`, `crates/ferro-service/src/run.rs:114-135,175-179`
- Test: `crates/ferro-frontend/tests/parser.rs`, `crates/ferro-service/tests/servico.rs`, `crates/ferro-service/tests/ferro_debugger.rs`

**Interfaces:**
- Consumes: `ferro_hir::Span`, `ferro_hir::Diagnostic`, `DiagnosticInfo`, `RunOptions`.
- Produces:
```rust
pub struct SourceId(pub u32);
impl SourceId { pub const DEFAULT: SourceId = SourceId(0); }

pub struct Span {
    pub source: SourceId,
    pub start: u32,
    pub end: u32,
}
impl Span {
    pub const fn new(start: u32, end: u32) -> Self; // source = DEFAULT
    pub const fn in_source(source: SourceId, start: u32, end: u32) -> Self;
}

// ferro-service::run
pub fn start_programa_with_host(
    sources: &BTreeMap<SourceId, (String, String)>, // (arquivo, texto)
    program: &ferro_hir::Program,
    breakpoints: &[(SourceId, u32)],
    options: RunOptions,
    observer: Arc<dyn RunObserver>,
    make_host: impl FnOnce(Arc<AtomicBool>) -> Box<dyn Host> + Send + 'static,
) -> Result<RunHandle, Vec<DiagnosticInfo>>;
impl RunHandle {
    pub fn set_breakpoints_in_sources(&self, breakpoints: &[(SourceId, u32)]);
}
```
`LowerOptions` ganha `pub source_id: SourceId`, com `Default::default()` = `SourceId::DEFAULT`. `Span::join` preserva `self.source`. `Diagnostic::render(&self, source: &str, file: &str)` continua inalterado. `DebugInfo` e `DebugFrameInfo` ganham `pub file: Option<String>`; `start_ferro_rs_with_host` preenche com `None`/arquivo único.

- [ ] **Step 1: Escrever teste de origem**

Em `crates/ferro-frontend/tests/parser.rs`:
```rust
#[test]
fn spans_carry_the_source_id_from_lower_options() {
    let options = LowerOptions {
        source_id: SourceId(7),
        ..LowerOptions::default()
    };
    let program = lower_with("funcao inicio() { desconhecido(); }", &options).unwrap_err();
    assert!(program.iter().all(|d| d.span.source == SourceId(7)));
}
```

Em `crates/ferro-service/tests/ferro_debugger.rs`:
```rust
#[test]
fn breakpoint_in_another_source_reports_its_file() {
    // fontes: SourceId(0)="App/app.fer", SourceId(3)="Regras/regras.fer"
    // breakpoint na linha da função em Regras/regras.fer
    assert_eq!(paused.file.as_deref(), Some("Regras/regras.fer"));
    assert!(paused.stack.iter().any(|frame| frame.file.as_deref() == Some("Regras/regras.fer")));
}
```

- [ ] **Step 2: Rodar e confirmar falha**

Run: `cargo test -p ferro-frontend --test parser spans_carry_the_source_id_from_lower_options`
Expected: FAIL — `SourceId` não existe.

- [ ] **Step 3: Implementar `SourceId` sem quebrar construtores existentes**

Adicionar o campo `source` a `Span` e os dois construtores; atualizar `join` e todos os `match` exaustivos sobre `Span` (se houver). Introduzir `lexer::lex_in(source, source_id)` e manter `lex(source)` como wrapper com `SourceId::DEFAULT`; `lower_with_warnings` chama `lex_in(source, options.source_id)` e passa `source_id` a `Parser::new_in`. `Parser::new` continua chamando `new_in(..., SourceId::DEFAULT)` para compatibilidade. `to_hir_span`/`syntax_span` permanecem identidade.

- [ ] **Step 4: Propagar o id até o diagnóstico serializado**

Em `ferro-service::describe_with`, usar `diagnostic.span.source` para escolher o `LineIndex` correto e preencher `DiagnosticInfo.file`. Em `run.rs`, `RunHandle` passa a guardar `Arc<BTreeMap<SourceId, (String, String)>>`: o construtor de fonte única registra `SourceId::DEFAULT`; `set_breakpoints_in_sources` usa `LineIndex` do texto de cada id; `set_breakpoints(&[u32], &str)` vira wrapper. `start_programa_with_host` compila o `Program` recebido, publica `DebugInfo.file`/`DebugFrameInfo.file` a partir do mapa e mantém os limites atuais. Atualizar `crates/ferro-cli/src/debug.rs:256-275` para construir spans com `SourceId::DEFAULT`.

- [ ] **Step 5: Rodar a suíte do núcleo**

Run: `cargo test -p ferro-frontend -p ferro-hir -p ferro-bytecode -p ferro-vm -p ferro-service --test ferro_debugger`
Expected: PASS — todos os testes antigos continuam usando `Span::new`.

- [ ] **Step 6: Commit**

```bash
git add crates/ferro-hir crates/ferro-frontend crates/ferro-service crates/ferro-cli
git commit -m "feat: identifica a fonte de cada span e diagnóstico"
```

### Task 4: Carregador seguro do grafo em `ferro-service`

**Files:**
- Create: `crates/ferro-service/src/programa.rs`
- Create: `crates/ferro-service/tests/programa.rs`
- Modify: `crates/ferro-service/src/lib.rs:10-21,80-100,430-443`
- Modify: `crates/ferro-service/Cargo.toml` (se `tempfile` ainda não for dev-dependency)

**Interfaces:**
- Consumes: `ferro_tela::programa::{analyze_programa_manifest, ProgramaManifest}`, `ferro_tela::project::{analyze_manifest, Manifest}`, `ferro_formatos::Kind`.
- Produces:
```rust
pub struct Project {
    pub key: String,
    pub dir: PathBuf,
    pub manifest: ferro_tela::project::Manifest,
    pub references: Vec<String>,
}
pub struct SourceFile {
    pub id: ferro_hir::SourceId,
    pub project: String,
    pub path: PathBuf,
    pub text: String,
}
pub struct Programa {
    pub root: PathBuf,
    pub name: String,
    pub initial: String,
    pub order: Vec<String>,
    pub projects: BTreeMap<String, Project>,
    pub sources: Vec<SourceFile>,
}
pub fn load_programa(root: &Path) -> Result<Programa, Vec<ferro_hir::Diagnostic>>;
pub fn diagnose_programa(root: &Path) -> Vec<DiagnosticInfo>;
impl Programa {
    pub fn resources_for(&self, project_key: &str) -> &[ferro_tela::project::ResourceDecl];
    pub fn initial_project(&self) -> &Project;
}
```
`DiagnosticInfo` ganha `pub file: Option<String>`; `QuickFix` ganha `AddReference { project: String }`. `ferro_service::describe_with(index: &LineIndex, diagnostic: &ferro_hir::Diagnostic, file: Option<&str>) -> DiagnosticInfo`; `describe` delega com `file: None`.

- [ ] **Step 1: Escrever testes do carregador**

Em `crates/ferro-service/tests/programa.rs`, montar pastas temporárias com `.programa`, `.projeto` e arquivos `.fer`. Use um helper `fixture(files: &[(&str, &str)]) -> TempDir` que grava cada par `(caminho relativo, conteúdo)`; as asserções abaixo usam esse helper e `ferro_tela::project::ProjectKind`.

```rust
#[test]
fn resolves_transitive_references_in_topological_order() {
    let root = fixture(&[
        ("app.programa", "<Programa Nome=\"Aventura\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /><Projeto Nome=\"TextoUtil\" Caminho=\"TextoUtil/texto.projeto\" /></Programa>"),
        ("App/app.projeto", "<Projeto Nome=\"App\" JanelaInicial=\"J\"><Referencia Projeto=\"Regras\" /></Projeto>"),
        ("Regras/regras.projeto", "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\"><Referencia Projeto=\"TextoUtil\" /></Projeto>"),
        ("TextoUtil/texto.projeto", "<Projeto Nome=\"Texto Util\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />"),
    ]);
    let programa = load_programa(root.path()).unwrap();
    assert_eq!(programa.order, ["TextoUtil", "Regras", "App"]);
    assert_eq!(programa.sources.iter().filter(|s| s.project == "TextoUtil").count(), 1);
}

#[test]
fn rejects_cycles_with_the_cycle_path() {
    let root = fixture(&[
        ("app.programa", "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"A\"><Projeto Nome=\"A\" Caminho=\"A/a.projeto\" /><Projeto Nome=\"B\" Caminho=\"B/b.projeto\" /></Programa>"),
        ("A/a.projeto", "<Projeto Nome=\"A\" JanelaInicial=\"J\"><Referencia Projeto=\"B\" /></Projeto>"),
        ("B/b.projeto", "<Projeto Nome=\"B\" Tipo=\"Biblioteca\" Finalidade=\"Logica\"><Referencia Projeto=\"A\" /></Projeto>"),
    ]);
    let errors = load_programa(root.path()).unwrap_err();
    assert_eq!(errors[0].code, "programa.cycle");
    assert!(errors[0].message.contains("A -> B -> A"));
}

#[test]
fn loads_a_shared_library_only_once() {
    let root = fixture(&[
        ("app.programa", "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /><Projeto Nome=\"Comum\" Caminho=\"Comum/comum.projeto\" /></Programa>"),
        ("App/app.projeto", "<Projeto Nome=\"App\" JanelaInicial=\"J\"><Referencia Projeto=\"Regras\" /><Referencia Projeto=\"Comum\" /></Projeto>"),
        ("Regras/regras.projeto", "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\"><Referencia Projeto=\"Comum\" /></Projeto>"),
        ("Comum/comum.projeto", "<Projeto Nome=\"Comum\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />"),
    ]);
    let programa = load_programa(root.path()).unwrap();
    assert_eq!(programa.order.iter().filter(|k| **k == "Comum").count(), 1);
}

#[test]
fn rejects_unsafe_manifest_paths() {
    let root = fixture(&[
        ("app.programa", "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"../fora/app.projeto\" /></Programa>"),
    ]);
    let errors = load_programa(root.path()).unwrap_err();
    assert!(errors.iter().any(|d| d.code == "programa.invalid-path"));
}

#[test]
fn rejects_builtin_namespace_keys() {
    let root = fixture(&[
        ("app.programa", "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Texto\" Caminho=\"Texto/texto.projeto\" /></Programa>"),
        ("App/app.projeto", "<Projeto Nome=\"App\" JanelaInicial=\"J\" />"),
        ("Texto/texto.projeto", "<Projeto Nome=\"Texto\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />"),
    ]);
    let errors = load_programa(root.path()).unwrap_err();
    assert!(errors.iter().any(|d| d.code == "programa.builtin-key" && d.help.as_deref().is_some_and(|h| h.contains("TextoUtil"))));
}

#[test]
fn rejects_multiple_programa_files_and_library_initial() {
    let two = fixture(&[
        ("a.programa", "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /></Programa>"),
        ("b.programa", "<Programa Nome=\"B\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /></Programa>"),
    ]);
    let errors = load_programa(two.path()).unwrap_err();
    assert_eq!(errors[0].code, "programa.multiple");
    assert!(errors[0].message.contains("a.programa") && errors[0].message.contains("b.programa"));

    let library = fixture(&[
        ("app.programa", "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"Regras\"><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /></Programa>"),
        ("Regras/regras.projeto", "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />"),
    ]);
    let errors = load_programa(library.path()).unwrap_err();
    assert_eq!(errors[0].code, "programa.initial-not-executable");
}

#[test]
fn accepts_game_as_initial_project() {
    let root = fixture(&[
        ("app.programa", "<Programa Nome=\"Aventura\" Formato=\"1\" ProjetoInicial=\"Jogo\"><Projeto Nome=\"Jogo\" Caminho=\"Jogo/jogo.projeto\" /><Projeto Nome=\"Sprites\" Caminho=\"Sprites/sprites.projeto\" /></Programa>"),
        ("Jogo/jogo.projeto", "<Projeto Nome=\"Jogo\" Tipo=\"Jogo\" Entrada=\"principal.fer\"><Referencia Projeto=\"Sprites\" /><Janela Titulo=\"Jogo\" Largura=\"800\" Altura=\"600\" Fps=\"60\" /></Projeto>"),
        ("Jogo/principal.fer", "funcao inicio() { seja img = Sprites.jogador; }"),
        ("Jogo/outro.fer", "funcao inicio() {}"),
        ("Sprites/sprites.projeto", "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\" />"),
    ]);
    let programa = load_programa(root.path()).unwrap();
    assert_eq!(programa.initial_project().manifest.kind, ProjectKind::Game);
    assert_eq!(programa.initial_project().manifest.game.as_ref().unwrap().window.title, "Jogo");
    assert_eq!(programa.sources.iter().filter(|s| s.project == "Jogo").count(), 1);
    assert!(programa.sources.iter().any(|s| s.path.ends_with("principal.fer")));
}

#[test]
fn rejects_unknown_initial_project() {
    let root = fixture(&[
        ("app.programa", "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"Inexistente\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /></Programa>"),
        ("App/app.projeto", "<Projeto Nome=\"App\" JanelaInicial=\"J\" />"),
    ]);
    let errors = load_programa(root.path()).unwrap_err();
    assert_eq!(errors[0].code, "programa.unknown-initial");
    assert!(errors[0].help.as_deref().is_some_and(|h| h.contains("App")));
}

#[test]
fn unknown_reference_suggests_a_close_key() {
    let root = fixture(&[
        ("app.programa", "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /></Programa>"),
        ("App/app.projeto", "<Projeto Nome=\"App\" JanelaInicial=\"J\"><Referencia Projeto=\"Regra\" /></Projeto>"),
        ("Regras/regras.projeto", "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />"),
    ]);
    let errors = load_programa(root.path()).unwrap_err();
    assert_eq!(errors[0].code, "programa.unknown-reference");
    assert!(errors[0].help.as_deref().is_some_and(|h| h.contains("Regras")));
}

#[test]
fn reports_missing_reference_with_quick_fix() {
    let root = fixture(&[
        ("app.programa", "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Sprites\" Caminho=\"Sprites/sprites.projeto\" /></Programa>"),
        ("App/app.projeto", "<Projeto Nome=\"App\" JanelaInicial=\"J\" />"),
        ("Sprites/sprites.projeto", "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\"><Recurso Nome=\"jogador\" Arquivo=\"recursos/jogador.png\" Tipo=\"Imagem\" /></Projeto>"),
        ("Sprites/recursos/jogador.png", "png"),
        ("App/app.fer", "funcao inicio() { seja img = Sprites.jogador; }"),
    ]);
    let diagnostics = diagnose_programa(root.path());
    let missing = diagnostics.iter().find(|d| d.code == "programa.missing-reference").unwrap();
    assert_eq!(missing.file.as_deref(), Some("App/app.projeto"));
    assert!(matches!(missing.fix, Some(QuickFix::AddReference { .. })));
}
```

- [ ] **Step 2: Rodar e confirmar falha**

Run: `cargo test -p ferro-service --test programa`
Expected: FAIL — módulo não existe.

- [ ] **Step 3: Implementar validação e grafo**

`load_programa`: (1) listar `*.programa` na raiz — zero devolve erro `programa.not-found`, dois ou mais `programa.multiple` com a lista ordenada; (2) `analyze_programa_manifest`, validando `ProjetoInicial` inexistente com `programa.unknown-initial` e sugestão da chave mais próxima; (3) para cada `<Projeto>`, validar `Caminho` com `Component::Normal` apenas, `symlink_metadata` em cada componente, `canonicalize` e `starts_with(root)`; (4) `analyze_manifest` em cada `.projeto`; (5) validar chaves (reservadas usam `programa.builtin-key` com sugestão), `ProjetoInicial` `Desktop` ou `Jogo` (`programa.initial-not-executable`), `Tipo`×`Finalidade`, biblioteca de lógica não referenciar executável (`programa.library-reference`), biblioteca de recursos referenciar apenas biblioteca de lógica; para `Tipo="Jogo"`, exigir `Entrada` e `<Janela>` já validados por `analyze_manifest` e conferir que o arquivo de `Entrada` existe dentro da raiz; (6) DFS com marcação branca/cinza/preta para ordem topológica e ciclo (`programa.cycle`, mensagem com `A -> B -> A`); (7) coletar `.fer` recursivamente de cada projeto, exceto os dentro de `recursos/`, atribuindo `SourceId` sequencial a partir de 0 — em projeto `Jogo`, coletar somente o arquivo de `Entrada` como fonte executável; (8) para cada `<Recurso>`, validar `Arquivo` com as mesmas regras de caminho, limitadas à pasta do projeto (`programa.invalid-resource-path`). Referência a chave inexistente usa `programa.unknown-reference` com sugestão de nome próximo; uso de recurso sem `<Referencia>` usa `programa.missing-reference` no manifesto do consumidor. Implementar `initial_project()` devolvendo `&self.projects[&self.initial]`.

- [ ] **Step 4: Adaptar diagnósticos**

Acrescentar `file` e `help_topic: Option<String>` a `DiagnosticInfo` com `#[serde(skip_serializing_if = "Option::is_none")]` e `AddReference` a `QuickFix`; implementar `describe_with`, que preenche ambos como `None`. Nenhum chamador atual muda de assinatura: `describe` delega com `file: None`, `help_topic: None`. Ao converter diagnósticos do carregador/linker, `help_topic` deve apontar para `ferro:programa`, `ferro:projeto`, `ferro:referencia`, `ferro:bibliotecas` ou `ferro:constante-recurso` conforme o código; `desconhecido` e `missing-reference` usam `ferro:referencia`, `link-*` usa `ferro:bibliotecas`.

- [ ] **Step 5: Rodar, commitar**

Run: `cargo test -p ferro-service --test programa && cargo test -p ferro-service --test servico`
Expected: PASS.
```bash
git add crates/ferro-service
git commit -m "feat: carrega grafo de projetos com validação de caminhos"
```

### Task 5: Biblioteca de lógica com namespaces e linking

**Files:**
- Modify: `crates/ferro-frontend/src/lower.rs:37-54`, `crates/ferro-frontend/src/parser/expr.rs:209-237`, `crates/ferro-frontend/src/parser/mod.rs`
- Modify: `crates/ferro-hir/src/lib.rs:217-225,358-422`
- Create: `crates/ferro-hir/src/link.rs`
- Test: `crates/ferro-frontend/tests/semantics.rs`, `crates/ferro-hir/src/link.rs` (testes internos), `crates/ferro-service/tests/programa.rs`

**Interfaces:**
- Consumes: `LowerOptions.source_id`, `Programa`, `SourceFile`.
- Produces:
```rust
pub struct NamespaceFunction {
    pub name: String,
    pub parameters: Vec<Type>,
    pub return_type: Option<Type>,
}
pub struct Namespace { pub name: String, pub functions: Vec<NamespaceFunction> }
// LowerOptions::namespaces: Vec<Namespace>
pub enum ExprKind {
    // ... variantes existentes ...
    LibraryCall { project: String, name: String, arguments: Vec<Expr> },
}
pub fn link(libraries: &[(String, Program)], main: Program) -> Result<Program, Vec<Diagnostic>>;

// ferro-service::programa
pub struct AnalyzedPrograma {
    pub program: ferro_hir::Program,
    pub sources: BTreeMap<SourceId, (String, String)>, // (arquivo, texto)
}
pub fn analyze_programa_sources(programa: &Programa) -> Result<AnalyzedPrograma, Vec<Diagnostic>>;
pub fn inspect_programa_sources(programa: &Programa, analyzed: &AnalyzedPrograma) -> Vec<DiagnosticInfo>;
```
`link` devolve um único `Program` com `body` do `main`, `functions` rebaseados, `LibraryCall` substituído por `Call { function: FunctionId }`. Erros: `ferro.link-duplicate-symbol`, `ferro.link-missing-symbol`. `inspect_programa_sources` usa `Permissoes` do projeto inicial para avisos `design.missing-permission` em qualquer fonte, com `QuickFix::AddPermission` e `file` do arquivo da biblioteca.

- [ ] **Step 1: Escrever testes de resolução qualificada**

Em `crates/ferro-frontend/tests/semantics.rs`:
```rust
#[test]
fn resolves_qualified_library_function_and_checks_types() {
    let options = LowerOptions {
        namespaces: vec![Namespace {
            name: "Regras".into(),
            functions: vec![NamespaceFunction {
                name: "calcular".into(),
                parameters: vec![Type::Integer],
                return_type: Some(Type::Integer),
            }],
        }],
        ..LowerOptions::default()
    };
    let p = lower_with("funcao inicio() { escreva(Regras.calcular(2)); }", &options).unwrap();
    assert!(format!("{:?}", p).contains("LibraryCall"));
    let wrong = lower_with("funcao inicio() { escreva(Regras.calcular(\"x\")); }", &options).unwrap_err();
    assert!(wrong.iter().any(|d| d.code == "ferro.stdlib-call-type-mismatch"));
}

#[test]
fn builtin_namespace_wins_over_project_key() {
    let options = LowerOptions {
        namespaces: vec![Namespace {
            name: "Texto".into(),
            functions: vec![NamespaceFunction {
                name: "inexistente".into(),
                parameters: vec![],
                return_type: None,
            }],
        }],
        ..LowerOptions::default()
    };
    assert!(lower_with("funcao inicio() { escreva(Texto.maiusculas(\"a\")); }", &options).is_ok());
}
```

Em `crates/ferro-hir/src/link.rs`:
```rust
#[test]
fn rejects_duplicate_symbols_and_library_entry_points() {
    let errors = link(&[("Regras".into(), calcular_program()), ("Regras".into(), calcular_program())], main_program()).unwrap_err();
    assert!(errors.iter().any(|d| d.code == "ferro.link-duplicate-symbol"));

    let errors = link(&[("Regras".into(), library_with_entry_body())], main_program()).unwrap_err();
    assert!(errors.iter().any(|d| d.code == "ferro.link-library-entry"));
}

#[test]
fn rejects_duplicate_symbols_between_files_of_the_same_project() {
    let root = fixture(&[
        ("app.programa", "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /></Programa>"),
        ("App/app.projeto", "<Projeto Nome=\"App\" JanelaInicial=\"J\" />"),
        ("App/a.fer", "funcao calcular() -> inteiro { 1 }"),
        ("App/b.fer", "funcao calcular() -> inteiro { 2 }"),
    ]);
    let programa = load_programa(root.path()).unwrap();
    let errors = analyze_programa_sources(&programa).unwrap_err();
    assert!(errors.iter().any(|d| d.code == "ferro.link-duplicate-symbol"));
}
```

Em `crates/ferro-service/tests/programa.rs`:
```rust
#[test]
fn analyzes_transitive_library_once_and_uses_initial_permissions() {
    let root = fixture(&[
        ("app.programa", "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /><Projeto Nome=\"Comum\" Caminho=\"Comum/comum.projeto\" /></Programa>"),
        ("App/app.projeto", "<Projeto Nome=\"App\" JanelaInicial=\"J\" Permissoes=\"Dialogo\"><Referencia Projeto=\"Regras\" /></Projeto>"),
        ("App/app.fer", "funcao inicio() { escreva(Regras.calcular(2)); }"),
        ("Regras/regras.projeto", "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\"><Referencia Projeto=\"Comum\" /></Projeto>"),
        ("Regras/regras.fer", "funcao calcular(n: inteiro) -> inteiro { n * Comum.dobro(n) }"),
        ("Comum/comum.projeto", "<Projeto Nome=\"Comum\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />"),
        ("Comum/comum.fer", "funcao dobro(n: inteiro) -> inteiro { n * 2 }"),
    ]);
    let programa = load_programa(root.path()).unwrap();
    let analyzed = analyze_programa_sources(&programa).unwrap();
    assert_eq!(analyzed.sources.len(), 3);
    assert!(format!("{:?}", analyzed.program).contains("Call"));

    let diagnostics = inspect_programa_sources(&programa, &analyzed);
    assert!(diagnostics.iter().all(|d| d.code != "design.missing-permission"));
}

#[test]
fn library_permission_error_points_to_library_file_and_fixes_initial_project() {
    let root = fixture(&[
        ("app.programa", "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /></Programa>"),
        ("App/app.projeto", "<Projeto Nome=\"App\" JanelaInicial=\"J\" Permissoes=\"Dialogo\"><Referencia Projeto=\"Regras\" /></Projeto>"),
        ("App/app.fer", "funcao inicio() { escreva(Regras.avisar()); }"),
        ("Regras/regras.projeto", "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />"),
        ("Regras/regras.fer", "funcao avisar() { AreaTransferencia.copiar(\"x\"); }"),
    ]);
    let programa = load_programa(root.path()).unwrap();
    let analyzed = analyze_programa_sources(&programa).unwrap();
    let warning = inspect_programa_sources(&programa, &analyzed)
        .into_iter()
        .find(|d| d.code == "design.missing-permission")
        .unwrap();
    assert_eq!(warning.file.as_deref(), Some("Regras/regras.fer"));
    assert!(matches!(warning.fix, Some(QuickFix::AddPermission { .. })));
}
```

- [ ] **Step 2: Rodar e confirmar falha**

Run: `cargo test -p ferro-frontend --test semantics resolves_qualified_library_function_and_checks_types`
Expected: FAIL — `Namespace` não existe.

- [ ] **Step 3: Implementar resolução no parser**

Acrescentar `namespaces` a `LowerOptions`. Em `expr.rs:215-237`, manter a ordem: binding local primeiro (somente sem qualificador), namespace embutido depois, namespace de projeto por último. Quando o identificador casa com `options.namespaces`, verificar o membro na tabela, comparar aridade/tipos com as mesmas mensagens `ferro.stdlib-call-*` e emitir `ExprKind::LibraryCall`. `Chave.simbolo` sempre resolve para o projeto; `Texto.maiusculas` continua resolvendo para o embutido.

- [ ] **Step 4: Implementar `link`**

Criar `ferro-hir/src/link.rs`: rebasear `BindingId`, `FunctionId` e `TypeId` de cada biblioteca somando o offset acumulado; reescrever `Expr`/`Stmt` recursivamente; construir mapa `(chave, source_name) -> FunctionId`; substituir `LibraryCall` por `Call`; rejeitar símbolo duplicado na mesma chave. Reexportar em `lib.rs`. Biblioteca com `body` não vazio é erro `ferro.link-library-entry`.

- [ ] **Step 5: Ligar ao carregador e executar na VM**

`analyze_programa_sources` faz `lower_with` de cada `SourceFile` com `source_id` e `namespaces` derivados das bibliotecas alcançáveis, chama `link` uma única vez por biblioteca e devolve `AnalyzedPrograma`. Para jogo, a única fonte do projeto inicial é `Entrada`, já filtrada por `load_programa`. `inspect_programa_sources` roda `missing_permissions` em cada fonte com as `Permissoes` do projeto inicial. Teste em `crates/ferro-service/tests/programa.rs` compila `analyzed.program` com `ferro_bytecode::compile_ferro`, executa na VM com `Io` de memória e asserta a saída da função da biblioteca.

- [ ] **Step 6: Rodar e commitar**

Run: `cargo test -p ferro-frontend -p ferro-hir -p ferro-service`
Expected: PASS.
```bash
git add crates/ferro-frontend crates/ferro-hir crates/ferro-service
git commit -m "feat: resolve e liga bibliotecas de lógica"
```

### Task 6: Biblioteca de recursos com constantes tipadas

**Files:**
- Modify: `crates/ferro-hir/src/lib.rs:57-74,358-422`, `crates/ferro-hir/src/lib.rs:116-153,430-505`
- Modify: `crates/ferro-frontend/src/lower.rs:37-54`, `crates/ferro-frontend/src/parser/stdlib.rs:122-322`, `crates/ferro-frontend/src/parser/constants.rs:223-241`
- Modify: `crates/ferro-bytecode/src/op.rs:11-32,149-153,246-256`, `crates/ferro-bytecode/src/ferro.rs:933-1077`
- Modify: `crates/ferro-vm/src/value.rs:34-103`, `crates/ferro-vm/src/stdlib/graficos.rs:713-737`, `crates/ferro-vm/src/stdlib/sons.rs:61-88`, `crates/ferro-vm/src/stdlib/mod.rs:153-201`, `crates/ferro-vm/src/ferro_libs/multimedia.rs:84-104`
- Modify: `crates/ferro-rust/src/codegen/types.rs:49-58`
- Modify: `crates/ferro-service/src/programa.rs`
- Test: `crates/ferro-vm/tests/ferro_core.rs`, `crates/ferro-bytecode/tests/ferro_compiler.rs`, `crates/ferro-frontend/tests/parser.rs`

**Interfaces:**
- Consumes: `Namespace`, `ExprKind`, `Programa::resources_for`.
- Produces:
```rust
pub enum ResourceKind { Image, Sound }
pub struct ResourceRef { pub path: String, pub kind: ResourceKind }
pub enum Type { /* ... */ Resource(ResourceKind) }
pub enum ExprKind { /* ... */ Resource(ResourceRef) }
pub struct NamespaceConstant { pub name: String, pub ty: Type, pub resource: Option<ResourceRef> }
// Namespace::constants: Vec<NamespaceConstant>
pub enum ValueType { /* ... */ Recurso }
pub enum Value { /* ... */ Resource(std::rc::Rc<ferro_hir::ResourceRef>) }
pub enum Op { /* ... */ LoadResource(u32) }
// Module::resources: Vec<ResourceRef>
```

- [ ] **Step 1: Escrever teste de ponta a ponta na VM**

Em `crates/ferro-vm/tests/ferro_core.rs`, reaproveitando o host de mock de `executes_ferro_multimedia_bridge_with_mock_host_and_workspace_confinement`:
```rust
#[test]
fn loads_a_typed_resource_constant_and_keeps_string_paths() {
    let options = LowerOptions {
        namespaces: vec![Namespace {
            name: "Sprites".into(),
            functions: vec![],
            constants: vec![NamespaceConstant {
                name: "jogador".into(),
                ty: Type::Resource(ResourceKind::Image),
                resource: Some(ResourceRef {
                    path: "recursos/jogador.png".into(),
                    kind: ResourceKind::Image,
                }),
            }],
        }],
        ..LowerOptions::default()
    };
    let hir = lower_with(
        "funcao inicio() { seja img = Sprites.jogador; seja _ = Graficos.carregar_imagem(img); }",
        &options,
    ).unwrap();
    assert!(format!("{:?}", hir).contains("Resource"));
    let module = compile_ferro(&hir).unwrap();
    let mut io = RecordingIo::default();
    assert!(Vm::new(&module, &mut io).run().is_ok());

    let old = lower_with(
        "funcao inicio() { seja _ = Graficos.carregar_imagem(\"recursos/outro.png\"); }",
        &LowerOptions::default(),
    );
    assert!(old.is_ok());
}
```

Em `crates/ferro-service/tests/programa.rs`:
```rust
#[test]
fn resource_without_reference_reports_missing_reference() {
    let root = fixture(&[
        ("app.programa", "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Sprites\" Caminho=\"Sprites/sprites.projeto\" /></Programa>"),
        ("App/app.projeto", "<Projeto Nome=\"App\" JanelaInicial=\"J\" />"),
        ("App/app.fer", "funcao inicio() { seja img = Sprites.jogador; }"),
        ("Sprites/sprites.projeto", "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\"><Recurso Nome=\"jogador\" Arquivo=\"recursos/jogador.png\" Tipo=\"Imagem\" /></Projeto>"),
        ("Sprites/recursos/jogador.png", "png"),
    ]);
    let diagnostics = diagnose_programa(root.path());
    let missing = diagnostics.iter().find(|d| d.code == "programa.missing-reference").unwrap();
    assert_eq!(missing.file.as_deref(), Some("App/app.projeto"));
    assert!(matches!(missing.fix, Some(QuickFix::AddReference { project }) if project == "Sprites"));
}

#[test]
fn game_initial_can_use_resource_constants() {
    let root = fixture(&[
        ("app.programa", "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"Jogo\"><Projeto Nome=\"Jogo\" Caminho=\"Jogo/jogo.projeto\" /><Projeto Nome=\"Sprites\" Caminho=\"Sprites/sprites.projeto\" /></Programa>"),
        ("Jogo/jogo.projeto", "<Projeto Nome=\"Jogo\" Tipo=\"Jogo\" Entrada=\"principal.fer\"><Referencia Projeto=\"Sprites\" /><Janela Titulo=\"Jogo\" Largura=\"800\" Altura=\"600\" Fps=\"60\" /></Projeto>"),
        ("Jogo/principal.fer", "funcao inicio() { seja img = Sprites.jogador; seja _ = Graficos.carregar_imagem(img); }"),
        ("Sprites/sprites.projeto", "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\"><Recurso Nome=\"jogador\" Arquivo=\"recursos/jogador.png\" Tipo=\"Imagem\" /></Projeto>"),
        ("Sprites/recursos/jogador.png", "png"),
    ]);
    let programa = load_programa(root.path()).unwrap();
    let analyzed = analyze_programa_sources(&programa).unwrap();
    assert!(format!("{:?}", analyzed.program).contains("Resource"));
}
```

- [ ] **Step 2: Rodar e confirmar falha**

Run: `cargo test -p ferro-vm --test ferro_core loads_a_typed_resource_constant_and_keeps_string_paths && cargo test -p ferro-service --test programa game_initial_can_use_resource_constants`
Expected: FAIL — variantes não existem.

- [ ] **Step 3: Adicionar os tipos e a emissão de bytecode**

`Type::Resource`, `ResourceRef`, `ExprKind::Resource` em `ferro-hir`; `NamespaceConstant` e `Namespace.constants` em `LowerOptions`. Atualizar todos os `match` exaustivos listados em **Files** (`type_shape`, `vector_element`, `classic_type`, `debug_type`, `debug_type_label`, `type_label`, `ferro_type_name`, `ferro-rust/src/codegen/types.rs`) com `Resource => &'static str` no Rust gerado. Em `ferro-bytecode`, `ValueType::Recurso`, `Op::LoadResource`, `Module.resources` e emissão em `compile_expr` para `ExprKind::Resource`.

- [ ] **Step 4: Aceitar recursos nas nativas e confinar o caminho**

`Value::Resource` com `type_name() == "recurso"`; `Value::default_for(ValueType::Recurso)` devolve `Value::Resource(Rc::new(ResourceRef { path: String::new(), kind: ResourceKind::Image }))` e as nativas recusam `path` vazio com mensagem de recurso não configurado. Em `graficos.rs:713` e `sons.rs:61`, aceitar `Value::Str` (como hoje) ou `Value::Resource` e resolver `path` pela raiz do programa registrada no `NativeContext` (acrescentar `pub fn set_root(&mut self, root: PathBuf)`; sem chamada, mantém o diretório atual). Atualizar `ferro_libs/multimedia.rs:84-104` para usar a mesma raiz.

- [ ] **Step 5: Gerar namespaces de recursos no carregador**

Em `ferro-service::programa::analyze_programa_sources`, para cada biblioteca `Finalidade::Recursos`, converter `programa.resources_for(&chave)` em `NamespaceConstant { name, ty: Type::Resource(kind), resource: Some(ResourceRef { path: "<caminho relativo à raiz>", kind }) }`, sem gerar arquivo `.fer`. A validação de referência faltante já vive em `load_programa`; o teste `resource_without_reference_reports_missing_reference` garante que o erro aparece antes da análise.

- [ ] **Step 6: Rodar e commitar**

Run: `cargo test -p ferro-hir -p ferro-frontend -p ferro-bytecode -p ferro-vm -p ferro-service`
Expected: PASS.
```bash
git add crates/ferro-hir crates/ferro-frontend crates/ferro-bytecode crates/ferro-vm crates/ferro-service
git commit -m "feat: adiciona constantes de recurso tipadas"
```

### Task 7: Exportação do programa como workspace Cargo

**Files:**
- Create: `crates/ferro-rust/src/programa.rs`
- Create: `crates/ferro-rust/tests/programa_export.rs`
- Modify: `crates/ferro-rust/Cargo.toml` (serde com `derive`, se ainda não houver)
- Modify: `crates/ferro-rust/src/lib.rs:1-8`, `crates/ferro-rust/src/screen.rs:307-322`
- Modify: `crates/ferro-service/src/programa.rs`
- Modify: `apps/desktop/src-tauri/src/screen_window.rs:38-92,125-155`, `apps/desktop/src-tauri/src/lib.rs:998-1019`
- Test: `apps/desktop/tests/workspace-cargo-export.test.mjs`

**Interfaces:**
- Consumes: `Programa`, `ScreenCargoProject`, `export_ferro_rs_with_options`.
- Produces (em `ferro-rust`, sem dependência de `ferro-service`):
```rust
pub struct ProgramaCrate {
    pub key: String,
    pub package_name: String,
    pub kind: ferro_tela::project::ProjectKind,
    pub purpose: Option<ferro_tela::project::Purpose>,
    pub screens: Vec<(String, String, String)>, // (nome, design, código)
    pub sources: Vec<(String, String)>,         // (caminho relativo, código)
    pub references: Vec<String>,
    pub resources: Vec<(String, String, ferro_hir::ResourceKind)>, // (nome, caminho, tipo)
    pub initial_window: Option<String>,
    pub game_window: Option<ferro_tela::project::GameWindow>,
}
#[derive(serde::Serialize)]
pub struct ExportedPrograma {
    pub files: Vec<(String, String)>,
    pub assets: Vec<(String, Vec<u8>)>,
}
pub fn export_programa_cargo(root: &Path, crates: &[ProgramaCrate], initial: &str) -> Result<ExportedPrograma, String>;
pub fn write_programa_cargo(project: &ExportedPrograma, dir: &Path) -> Result<(), String>;
pub fn export_library_rs(sources: &[&str]) -> Result<String, Vec<ferro_hir::Diagnostic>>;
pub fn rust_run_unavailable_message(kind: ProjectKind) -> Option<&'static str>; // Some(...) para Game; None para Desktop/Library
```
`ferro_service::programa::export_description(&Programa) -> Result<Vec<ProgramaCrate>, String>` converte o modelo carregado, usando `cargo_package_name` para nomes de crates.

- [ ] **Step 1: Escrever teste do workspace gerado**

Em `crates/ferro-rust/tests/programa_export.rs`, definir localmente os helpers `root`, `crates`, `with_resource` e `game_crates` com os valores usados nos testes (`game_crates()`: um crate `Jogo` com `kind: Game`, `sources: [("principal.fer", ...)]`, `game_window` com título `Jogo`, largura 800, altura 600 e fps 60, referência `Sprites`; um crate `Sprites` com `purpose: Resources` e recurso `jogador` em `recursos/jogador.png`):
```rust
#[test]
fn exports_three_crates_with_path_dependencies_and_assets() {
    let exported = export_programa_cargo(&root, &crates, "App").unwrap();
    let root = exported.files.iter().find(|(p, _)| p == "Cargo.toml").unwrap().1;
    assert!(root.contains("[workspace]"));
    assert!(root.contains("members = [\"App\", \"Regras\", \"Sprites\"]"));
    let app = exported.files.iter().find(|(p, _)| p == "App/Cargo.toml").unwrap().1;
    assert!(app.contains("Regras = { path = \"../Regras\" }"));
    assert!(exported.files.iter().any(|(p, c)| p == "Sprites/src/lib.rs" && c.contains("pub const jogador")));
    assert!(exported.assets.iter().any(|(p, _)| p == "Sprites/assets/jogador.png"));
}
```
```rust
#[test]
fn exports_game_crate_without_binary_and_reports_rust_unavailable() {
    let crates = game_crates();
    let exported = export_programa_cargo(&root, &crates, "Jogo").unwrap();
    assert!(exported.files.iter().any(|(p, c)| p == "Jogo/src/lib.rs" && c.contains("principal")));
    assert!(exported.files.iter().all(|(p, _)| p != "Jogo/src/main.rs"));
    let message = ferro_rust::programa::rust_run_unavailable_message(ProjectKind::Game).unwrap();
    assert!(message.contains("exportação Macroquad"));
}

#[test]
fn rejects_resource_path_outside_program_root() {
    let crates = with_resource("segredo", "../segredo.png", ResourceKind::Image);
    let error = export_programa_cargo(&root, &crates, "App").unwrap_err();
    assert!(error.contains("programa.invalid-resource-path"));
}
```

- [ ] **Step 2: Rodar e confirmar falha**

Run: `cargo test -p ferro-rust --test programa_export`
Expected: FAIL — módulo `programa` não existe.

- [ ] **Step 3: Implementar geração e escrita**

`programa.rs`: raiz com `[workspace] members`, `resolver = "2"`; crate `App` via `cargo_files` de `screen.rs` com `[dependencies]` das bibliotecas por `path`, na ordem do grafo; projeto `Jogo` gera crate com fontes e recursos, sem `src/main.rs` Macroquad nesta entrega, e a IDE/CLI informam que “Executar como Rust” não está disponível para jogos; crates `Logica` via `export_library_rs`; crates `Recursos` via `lib.rs` com `pub const <nome>: &'static str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/<arquivo>");` e `pub static <nome>_bytes: &[u8] = include_bytes!("assets/<arquivo>");` para `Imagem` (para `Som`, só a constante de caminho), sem arquivo `.fer` gerado. `export_programa_cargo` valida cada recurso contra `root` antes de ler bytes; `write_programa_cargo` recusa destino com `Cargo.toml` e grava com rollback. Unificar `edition = "2024"` e o sanitizador `cargo_package_name` de `ferro-rust::lib.rs` nos crates gerados. Implementar `rust_run_unavailable_message`: `Some("... exportação Macroquad ...")` para `ProjectKind::Game`, `None` para os demais. O aviso de consentimento Cargo da IDE passa a dizer que o comando compila o workspace gerado.

- [ ] **Step 4: Expor no Tauri e testar o contrato**

Acrescentar em `screen_window.rs`:
```rust
#[tauri::command]
pub async fn programa_export_cargo(
    app: AppHandle,
    session: tauri::State<'_, crate::workspace::WorkspaceSession>,
    workspace_id: String,
    programa_path: String,
) -> Result<Option<ferro_rust::ExportedPrograma>, String>
```
(use o tipo serializável concreto `ferro_rust::ExportedPrograma`). Registrar em `generate_handler!` (`lib.rs:998-1019`). Em `apps/desktop/tests/workspace-cargo-export.test.mjs`, declarar o contrato: nome do comando, presença de `--manifest-path` nos comandos Cargo e nenhum `sh -c`.

- [ ] **Step 5: Rodar e commitar**

Run: `cargo test -p ferro-rust -p ferro-service && npm test --prefix apps/desktop`
Expected: PASS.
```bash
git add crates/ferro-rust crates/ferro-service apps/desktop
git commit -m "feat: exporta programas como workspace Cargo"
```

### Task 8: CLI e executor para `.programa`

**Files:**
- Modify: `crates/ferro-cli/Cargo.toml:12-19`, `crates/ferro-cli/src/main.rs:40-69,85-239,241-288,355-430`, `crates/ferro-cli/src/desktop.rs:62-172`
- Modify: `crates/ferro-executor/Cargo.toml`, `crates/ferro-executor/src/lib.rs:118-138`, `crates/ferro-executor/src/main.rs:67-145`, `crates/ferro-executor/src/janela.rs:143-193`
- Create: `crates/ferro-executor/src/programa.rs`
- Test: `crates/ferro-cli/tests/cli.rs`, `crates/ferro-executor/src/programa.rs` (testes internos)

**Interfaces:**
- Consumes: `ferro_service::programa::{load_programa, diagnose_programa, export_description}`, `ferro_executor::programa::run`.
- Produces:
```rust
// ferro_executor::programa
pub fn check(programa: &Path) -> Result<(), String>;
pub fn run(programa: &Path, project: Option<&str>, files_dir: &Path) -> Result<(), String>;
```
`ferro_executor::Package::is_programa(&self) -> bool`; `Package::write_to` continua rejeitando componentes não-`Normal`.

- [ ] **Step 1: Escrever testes de CLI**

Em `crates/ferro-cli/tests/cli.rs`:
```rust
#[test]
fn creates_validates_runs_and_exports_a_programa() {
    // ferro novo --programa <pasta>
    // ferro validar <pasta>/app.programa  -> "programa válido"
    // ferro executar <pasta>/app.programa -> saída da janela inicial sem rustc
    // ferro exportar-cargo <pasta>/app.programa <destino> -> Cargo.toml com [workspace]
}

#[test]
fn creates_a_library_project_and_formats_both_manifests() {
    // ferro novo --biblioteca <pasta> --finalidade logica
    // ferro formatar --check <.programa> e <.projeto>
}

#[test]
fn standalone_fer_files_keep_running_without_a_manifest() {
    // ferro novo ola.fer; ferro executar ola.fer -> "Olá" (regressão)
}

#[test]
fn game_project_manifest_and_cli_flag_survive_the_rename() {
    // ferro novo --jogo <pasta>; validar/executar <slug>.projeto com <Janela>
}

#[test]
fn runs_a_game_initial_project() {
    // ferro novo --programa <pasta> --jogo; validar app.programa com ProjetoInicial="Jogo"
    // ferro executar app.programa -> abre a janela 2D com <Janela> e sprite da biblioteca
    // ferro exportar-cargo app.programa <destino> -> workspace sem binário Macroquad
}
```

- [ ] **Step 2: Rodar e confirmar falha**

Run: `cargo test -p ferro-cli --test cli creates_validates_runs_and_exports_a_programa`
Expected: FAIL — flags não existem.

- [ ] **Step 3: Implementar os subcomandos**

`novo --programa <pasta>` cria `<slug>.programa` + `App/app.projeto` (Desktop, com `JanelaPrincipal.design`/`.fer` via `desktop_template`) e prints caminhos; `novo --programa <pasta> --jogo` cria o mesmo contêiner com `Jogo/jogo.projeto` (`Tipo="Jogo"`, `Entrada` e `<Janela>`) como `ProjetoInicial`; `novo --biblioteca <pasta> [--finalidade logica|recursos]` cria manifesto de biblioteca. `novo --jogo` e o manifesto com `<Janela>` continuam intactos após a renomeação para `.projeto`. `validar <arquivo.programa>` chama `diagnose_programa` e imprime `"{n} erro(s), {m} aviso(s)"`. `executar <arquivo.programa> [--projeto <chave>]` chama `ferro_executor::programa::run`. `formatar` aceita `Kind::Programa` e `Kind::Manifest`; acrescentar `ferro-service` e `ferro-executor` às dependências da CLI.

- [ ] **Step 4: Implementar execução no executor**

`programa::run` carrega com `ferro_service::programa::load_programa`, escolhe `ProjetoInicial` ou `--projeto` (Desktop ou Jogo), usa `analyze_programa_sources` para os módulos de biblioteca, copia a raiz do programa e as fontes/resources para `temp_dir()/ferro-programa-<hash>` e registra essa raiz no `NativeContext` (`set_root`). Para `Desktop`, roda via `janela::run_screen`. Para `Jogo`, usa `ferro_executor::grafico::run` com o módulo analisado, `with_working_dir(root)`, `with_game_window(título, largura, altura)` lidos de `manifest.game.window` e o host gráfico; a VM é sempre o caminho de execução. `--projeto` com biblioteca é erro.  `check` valida manifestos, grafo e recursos sem executar. Em `main.rs`, `--programa <arquivo>` despacha para `programa::run`; `Package::is_programa` reconhece o manifesto como primeiro arquivo do pacote. `project_package` mantém `.programa` primeiro quando a pasta é um programa (teste em `janela.rs`).

- [ ] **Step 5: Rodar e commitar**

Run: `cargo test -p ferro-cli --test cli && cargo test -p ferro-executor`
Expected: PASS.
```bash
git add crates/ferro-cli crates/ferro-executor
git commit -m "feat: CLI e executor entendem programas multi-projeto"
```

### Task 9: IDE — Explorador, criação, execução e fechamento

**Files:**
- Modify: `apps/desktop/src-tauri/src/workspace.rs:1191-1275,1303-1337,2877-3164`
- Modify: `apps/desktop/src-tauri/src/lib.rs:998-1019`
- Modify: `apps/desktop/src-tauri/src/screen_app.rs:113-129`
- Modify: `apps/desktop/src/api.ts:363-467`, `apps/desktop/src/workspace/explorer.ts:71,348-583,1254-1263`, `apps/desktop/src/diagnostics.ts:14-94`, `apps/desktop/src/main.ts:710-725`
- Modify: `apps/desktop/src/workspace-explorer.ts:75-134,277-287`, `apps/desktop/src/state/tab.ts:11-52`
- Modify: `apps/desktop/index.html:571-588`, `apps/desktop/src/run/dispatcher.ts:23-43`
- Modify: untracked `docs/superpowers/specs/2026-11-30-close-work-autosave-design.md:24-30`
- Create: `apps/desktop/tests/diagnostics.test.mjs`
- Test: `apps/desktop/src-tauri/src/workspace.rs` (testes internos), `apps/desktop/tests/workspace-explorer.test.mjs`, `apps/desktop/tests/close-work.test.mjs`, `apps/desktop/tests/diagnostics.test.mjs`

**Interfaces:**
- Consumes: `ferro_service::programa::{load_programa, diagnose_programa}`, `WorkspaceSession`.
- Produces (comandos Tauri):
```rust
#[tauri::command] pub async fn workspace_open_programa(app: AppHandle, session: State<'_, WorkspaceSession>) -> Result<Option<OpenedPrograma>, String>;
#[tauri::command] pub fn workspace_programa_info(workspace_id: String, session: State<'_, WorkspaceSession>) -> Result<Option<ProgramaInfo>, String>;
#[tauri::command] pub fn workspace_add_reference(workspace_id: String, project_key: String, reference: String, session: State<'_, WorkspaceSession>) -> Result<ProgramaInfo, String>;
#[tauri::command] pub fn workspace_remove_reference(workspace_id: String, project_key: String, reference: String, session: State<'_, WorkspaceSession>) -> Result<ProgramaInfo, String>;
#[tauri::command] pub fn workspace_set_initial(workspace_id: String, project_key: String, session: State<'_, WorkspaceSession>) -> Result<ProgramaInfo, String>;
#[tauri::command] pub fn workspace_close_project(workspace_id: String, project_key: String, session: State<'_, WorkspaceSession>) -> Result<ProgramaInfo, String>;
#[tauri::command] pub async fn programa_run_start(app: AppHandle, session: State<'_, WorkspaceSession>, workspace_id: String, programa_path: String) -> Result<String, String>;
```
`ProgramaInfo { name, initial, projects: Vec<ProgramaInfoProject> }` descreve o programa e sua lista de projetos; `ProgramaInfoProject { key, display_name, kind, purpose, references, is_initial }` é serializado em camelCase. `kind` inclui `game`, e a barra de execução desabilita “Executar como Rust” quando o inicial é jogo, com mensagem sobre a Fase 2 do ADR 0022. `projectKey?: string` é acrescentado a `Tab`.

- [ ] **Step 1: Escrever testes de backend e frontend**

Em `workspace.rs`:
```rust
#[test]
fn rejects_unsafe_project_paths() { /* Caminho com .. e symlink dentro do .programa */ }
```
Em `apps/desktop/tests/workspace-explorer.test.mjs`, estender para exigir que `explorerTree` produza um nó de programa com filhos `<chave>` e que a referência apareça como subdivisão; em `close-work.test.mjs`, exigir textos “Fechar programa” e “Fechar projeto” com semânticas diferentes. Em `apps/desktop/tests/diagnostics.test.mjs`, exigir que um diagnóstico com `file` abra a aba do arquivo correspondente antes de aplicar o `offset`.

- [ ] **Step 2: Rodar e confirmar falha**

Run: `cargo test -p ferro-desktop --lib --features tauri/custom-protocol --config 'profile.dev.package."*".opt-level=0' rejects_unsafe_project_paths && npm test --prefix apps/desktop`
Expected: FAIL — comandos/nós não existem.

- [ ] **Step 3: Implementar os comandos no backend**

`workspace_open_programa`: filtro `.programa`, valida com `load_programa` e registra a raiz como workspace (mesma `WorkspaceSession::register`). `workspace_programa_info` e mutações revalidam o manifesto com `checked_file` e reescrevem via `write_relative_file`, rollback em falha. `programa_run_start` usa `ferro_executor::programa::run` em `spawn_blocking`; a cópia em `screen_app.rs:113-129` passa a incluir fontes e recursos das bibliotecas referenciadas. Registrar os sete comandos em `generate_handler!`. A opção “Programa” antiga vira “Programa simples (um arquivo)” apenas no rótulo do diálogo.

- [ ] **Step 4: Implementar o Explorador e as ações**

Em `api.ts`, wrappers para os novos comandos. Em `explorer.ts`, Manter `workspaceState` como raiz única; `openWorkspaceProject` passa a abrir `.programa` quando presente e `.projeto` caso contrário; diálogo ganha “Novo programa com projetos” (`kind: "programa-com-projetos"`) criando `.programa` e projeto Desktop ou Jogo (com `<Janela>`), além de bibliotecas opcionais. `explorerTree` desenha programa → projetos → arquivos, mantendo `groupScreens`. Barra de execução mostra `ProjetoInicial`, permite trocar apenas na sessão (`workspace_set_initial` sem gravar manifesto) e oferece a ação explícita “Executar como Rust” sobre o workspace exportado (`programa_export_cargo`; consentimento prévia e comandos Cargo com os limites atuais), desabilitada quando o projeto de partida é `Jogo`. `renderDiagnostics` recebe um `jump(file, offset)` que abre a aba do arquivo (`DiagnosticInfo.file`) antes de posicionar o cursor; sem `file`, mantém o comportamento atual. “Fechar projeto” remove abas com `workspaceId`+`projectKey` e esconde a árvore, sem apagar arquivos; “Fechar programa” fecha a raiz. Atalho de abrir projeto passa a dizer “Abrir programa/projeto”.

- [ ] **Step 5: Emendar a spec de autosave**

Em `docs/superpowers/specs/2026-11-30-close-work-autosave-design.md`, trocar “Fechar solução” por “Fechar programa”, distinguir “Fechar projeto” da raiz única, retirar “não mantém solução multi-raiz” e atualizar o “Fora de escopo”: ainda fora estão workspaces multi-raiz e portfólios, mas projetos aninhados de um `.programa` agora são entidades com fechamento próprio.

- [ ] **Step 6: Rodar e commitar**

Run: `npm test --prefix apps/desktop && npm run build --prefix apps/desktop && cargo test -p ferro-desktop --lib --features tauri/custom-protocol --config 'profile.dev.package."*".opt-level=0'`
Expected: PASS.
```bash
git add apps/desktop docs/superpowers/specs/2026-11-30-close-work-autosave-design.md
git commit -m "feat: IDE mostra e edita programas multi-projeto"
```

### Task 10: Ajuda integrada, ADRs e documentação

**Files:**
- Create: `apps/desktop/src/help-assets/topicos/programas/{arquivo-ferro-avulso,programa,projeto,referencia,bibliotecas,constante-recurso,jogos-e-cli}.html`
- Create: `crates/ferro-cli/src/help_texts.rs`
- Modify: `apps/desktop/src/ferro-help.ts:24-136`, `apps/desktop/src/help-navigation.ts:183-265`, `apps/desktop/src/help.ts:628-688`, `crates/ferro-cli/src/main.rs:241-270,537-579`
- Modify: `docs/adr/0018-projetos-desktop-ferro-com-designer-visual.md`, `docs/adr/0022-projetos-de-jogos-2d-ferro-e-exportacao-macroquad.md`, `docs/adr/0023-identidade-e-marca-ferro-studio.md:79-101`
- Create: `docs/adr/0025-programa-multi-projeto.md`
- Modify: `README.md`, `docs/ARQUITETURA.md`, `docs/FERRO-RUST.md`, `docs/UX.md`, `docs/DISTRIBUICAO.md`
- Modify: `apps/desktop/src/ferro-language.ts`, `apps/desktop/src/diagnostic-guidance.ts`
- Create: `apps/desktop/tests/diagnostic-guidance.test.mjs`
- Test: `apps/desktop/tests/ferro-language.test.mjs`, `apps/desktop/tests/help-navigation.test.mjs`, `apps/desktop/tests/help-examples-ferro.test.mjs`, `apps/desktop/tests/diagnostic-guidance.test.mjs`, `crates/ferro-cli/tests/cli.rs`

**Interfaces:**
- Consumes: IDs de ajuda `ferro:...`, `help-navigation::resolveHelpTopicForEditor`, `help.ts::mountHelp`.
- Produces: artigos com IDs `ferro:arquivo-ferro-avulso`, `ferro:programa`, `ferro:projeto`, `ferro:referencia`, `ferro:bibliotecas`, `ferro:constante-recurso`, `ferro:jogos-e-cli`; `ferro_cli::help_texts::topic(id: &str) -> Option<&'static str>` com os mesmos IDs, resumos em português.

- [ ] **Step 1: Escrever testes de ajuda**

Em `apps/desktop/tests/help-navigation.test.mjs`, estender `CONTEXTUAL_TOPIC_MAP` para `Programa`, `Projeto`, `Referencia`, `Biblioteca`, `Sprites.jogador`, com asserções dos IDs. Em `crates/ferro-cli/tests/cli.rs`:
```rust
#[test]
fn help_explains_the_program_model() {
    for topic in ["programa", "projeto", "referencia", "bibliotecas", "constante-recurso", "jogos-e-cli"] {
        let out = cli().args(["ajuda", topic]).output().unwrap();
        assert!(out.status.success());
        assert!(!out.stdout.is_empty());
    }
}
```
Acrescentar teste que cada ID em `FERRO_HELP_*` tenha arquivo HTML correspondente em `help-assets/topicos`. Em `apps/desktop/tests/ferro-language.test.mjs`, exigir que `Sprites.` complete `jogador` quando o programa carrega uma biblioteca de recursos; em `apps/desktop/tests/diagnostic-guidance.test.mjs`, exigir que códigos `programa.*` e `ferro.link-*` tenham `help_topic` ligado a um dos artigos novos. Em `crates/ferro-cli/tests/cli.rs`, acrescentar regressão:
```rust
#[test]
fn validating_a_directory_with_principal_fer_still_works() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("principal.fer"), "funcao inicio() {}").unwrap();
    let out = cli().args(["validar", dir.path().to_str().unwrap()]).output().unwrap();
    assert!(out.status.success());
}
```

- [ ] **Step 2: Rodar e confirmar falha**

Run: `npm test --prefix apps/desktop && cargo test -p ferro-cli --test cli help_explains_the_program_model`
Expected: FAIL — tópicos não existem.

- [ ] **Step 3: Escrever os artigos e ligar o F1**

Cada artigo segue `help-assets/README.md:7-13`: sintaxe em `data-type='sintaxe'`, exemplo completo em `data-type='exemplo'` com `<code class="codigo-ferro" data-file="...">` apontando para um `.fer` em `recursos/exemplos-ferro`. Adicionar os IDs a `ferro-help.ts`, grupo “Projetos e programas” em `help.ts:628-688` e entradas em `CONTEXTUAL_TOPIC_MAP`. F1 sobre `Programa`, `Projeto`, `Referencia`, `Biblioteca` abre o artigo; `Chave.simbolo` continua resolvendo para `ferro-lib:` quando for namespace embutido. `ferro-language.ts` passa a receber os namespaces/constantes do programa aberto e completa `Chave.` com funções e recursos (`Sprites.jogador`). `diagnostic-guidance.ts` usa `DiagnosticInfo.help_topic` para oferecer “Abrir ajuda” ligado ao artigo correspondente. `validar <pasta>` continua aceitando pasta com `principal.fer` sem manifesto (regressão acima). O artigo de jogos explica que `Tipo="Jogo"` funciona em projeto isolado e dentro de `.programa`, inclusive como projeto de partida com `<Janela>` e bibliotecas, e que a exportação Rust/Macroquad em workspace e a CLI elaborada ficam para a issue #387.

- [ ] **Step 4: Espelhar os textos na CLI e escrever ADRs**

`help_texts.rs` com resumos curtos para os mesmos IDs; `help_command` em `main.rs:241-270` passa a procurar `help_texts::topic` antes dos textos fixos e `print_usage` documenta as novas flags. Emendar ADR 0023 (`.ferws`→`.programa`, `.ferproj`→`.projeto`, ressalva da extensão genérica), ADR 0018 (extensão `.projeto` + filhos) e ADR 0022 (mantém `Status: Aceita; Fase 1 implementada`, `Tipo="Jogo"` e `<Janela>`; registra que jogos agora participam de `.programa` por VM, inclusive como projeto de partida, e que a exportação Macroquad em workspace e a CLI elaborada ficam para a issue #387). Criar ADR 0025 com `Status: Aceita`, `Data: 2026-11-30`, `Responsável: mantenedor do produto`, `Relacionados` e `Emendas`, referenciando o desenho. Atualizar README/ARQUITETURA/FERRO-RUST/UX/DISTRIBUICAO com os novos formatos e o exemplo de `.programa`.

- [ ] **Step 5: Rodar verificação final e commitar**

Run: `cargo test --locked --workspace --exclude ferro-desktop && cargo clippy --locked --workspace --exclude ferro-desktop --all-targets -- -D warnings && cargo fmt --all -- --check && npm test --prefix apps/desktop && npm run build --prefix apps/desktop && cargo test -p ferro-desktop --lib --features tauri/custom-protocol --config 'profile.dev.package."*".opt-level=0'`
Expected: PASS.
```bash
git add apps/desktop crates/ferro-cli docs
git commit -m "docs: ajuda e ADRs do programa multi-projeto"
```
