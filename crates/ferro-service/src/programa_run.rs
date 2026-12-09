//! Executar um `.programa`: o projeto de partida com as bibliotecas ligadas,
//! pela VM. É o que a IDE, a linha de comando e o executor usam quando o
//! arquivo aberto pertence a um programa.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use ferro_formatos::Kind;
use ferro_hir::{Expr, ExprKind, Program, SourceId, Stmt, StmtKind, StringPart};
use ferro_projeto::project::ProjectKind;
use ferro_vm::Host;

use crate::programa::{
    AnalyzedPrograma, Programa, analyze_programa_sources, load_programa,
    load_programa_with_scene_override,
};
use crate::run::{RunHandle, RunObserver, RunOptions, Sources};
use crate::{DiagnosticInfo, LineIndex, describe_with};

/// Quantas pastas acima do arquivo procurar o `.programa`.
const MAX_DEPTH: usize = 6;

/// A pasta do `.programa` que contém `dir` (ela mesma ou uma acima).
pub fn programa_root_of(dir: &Path) -> Option<PathBuf> {
    dir.ancestors().take(MAX_DEPTH + 1).find_map(|folder| {
        let entries = std::fs::read_dir(folder).ok()?;
        entries
            .flatten()
            .any(|entry| {
                entry.file_type().is_ok_and(|kind| kind.is_file())
                    && entry
                        .path()
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| {
                            e.eq_ignore_ascii_case(ferro_formatos::extension(Kind::Programa))
                        })
            })
            .then(|| folder.to_path_buf())
    })
}

/// Um programa pronto para rodar: ligado, com o texto de cada fonte e as
/// opções do projeto de partida.
pub struct PreparedPrograma {
    pub programa: Programa,
    pub analyzed: AnalyzedPrograma,
    /// A fonte do arquivo aberto, para os pontos de parada.
    pub edited: Option<SourceId>,
}

impl PreparedPrograma {
    /// O projeto de partida é um jogo: título, largura e altura da `<Janela>`.
    pub fn game_window(&self) -> Option<(String, i32, i32)> {
        let initial = self.programa.initial_project();
        (initial.manifest.kind == ProjectKind::Game)
            .then_some(initial.manifest.game.as_ref())
            .flatten()
            .map(|game| {
                (
                    game.window.title.clone(),
                    game.window.width,
                    game.window.height,
                )
            })
    }

    /// Se a execução deve passar pelo programa: o projeto de partida é um jogo
    /// ou o arquivo aberto é do projeto de partida.
    pub fn runs_initial(&self, file: &Path) -> bool {
        let initial = self.programa.initial_project();
        matches!(
            initial.manifest.kind,
            ProjectKind::Game | ProjectKind::Console
        ) || same_or_inside(file, &initial.dir)
    }

    /// Indica se alguma fonte analisada do programa inicial realmente usa o
    /// namespace derivado do nome da cena selecionada.
    pub fn scene_is_referenced(&self, relative_scene: &Path) -> bool {
        let Some(name) = relative_scene.file_stem().and_then(|name| name.to_str()) else {
            return false;
        };
        program_references_scene(&self.analyzed.program, &self.analyzed.sources, name)
    }
}

fn program_references_scene(program: &Program, sources: &Sources, scene_name: &str) -> bool {
    program
        .body
        .iter()
        .any(|stmt| stmt_references_scene(stmt, sources, scene_name))
        || program.functions.iter().any(|function| {
            function
                .body
                .iter()
                .any(|stmt| stmt_references_scene(stmt, sources, scene_name))
                || function
                    .tail_expression
                    .as_ref()
                    .is_some_and(|expr| expr_references_scene(expr, sources, scene_name))
        })
}

fn span_references_scene(span: ferro_hir::Span, sources: &Sources, scene_name: &str) -> bool {
    let Some((_, source)) = sources.get(&span.source) else {
        return false;
    };
    let start = span.start as usize;
    let end = span.end as usize;
    source.get(start..end).is_some_and(|text| {
        text.starts_with(scene_name) && text.as_bytes().get(scene_name.len()) == Some(&b'.')
    })
}

fn expr_references_scene(expr: &Expr, sources: &Sources, scene_name: &str) -> bool {
    if span_references_scene(expr.span, sources, scene_name) {
        return true;
    }
    match &expr.kind {
        ExprKind::Call { arguments, .. }
        | ExprKind::HostCall { arguments, .. }
        | ExprKind::LibraryCall { arguments, .. }
        | ExprKind::VectorLiteral(arguments) => arguments
            .iter()
            .any(|expr| expr_references_scene(expr, sources, scene_name)),
        ExprKind::ContractCall {
            receiver,
            arguments,
            ..
        } => {
            expr_references_scene(receiver, sources, scene_name)
                || arguments
                    .iter()
                    .any(|expr| expr_references_scene(expr, sources, scene_name))
        }
        ExprKind::RecordLiteral { fields, .. }
        | ExprKind::EnumConstructor {
            payload: fields, ..
        } => fields
            .iter()
            .any(|expr| expr_references_scene(expr, sources, scene_name)),
        ExprKind::Field { value, .. }
        | ExprKind::Parenthesized(value)
        | ExprKind::Try { operand: value }
        | ExprKind::Unary { operand: value, .. } => {
            expr_references_scene(value, sources, scene_name)
        }
        ExprKind::Index { index, .. } | ExprKind::VectorGet { index, .. } => {
            expr_references_scene(index, sources, scene_name)
        }
        ExprKind::InterpolatedString { parts } => parts.iter().any(|part| match part {
            StringPart::Literal(..) => false,
            StringPart::Expression(expr, _) => expr_references_scene(expr, sources, scene_name),
        }),
        ExprKind::Binary { left, right, .. } => {
            expr_references_scene(left, sources, scene_name)
                || expr_references_scene(right, sources, scene_name)
        }
        ExprKind::Resource(..)
        | ExprKind::Binding(..)
        | ExprKind::Length { .. }
        | ExprKind::VectorPop { .. }
        | ExprKind::Integer(..)
        | ExprKind::Real(..)
        | ExprKind::Boolean(..)
        | ExprKind::String(..)
        | ExprKind::Read { .. }
        | ExprKind::Character(..) => false,
    }
}

fn stmt_references_scene(stmt: &Stmt, sources: &Sources, scene_name: &str) -> bool {
    match &stmt.kind {
        StmtKind::Expression(expr)
        | StmtKind::Assign { value: expr, .. }
        | StmtKind::FieldAssign { value: expr, .. }
        | StmtKind::Return { value: Some(expr) }
        | StmtKind::VectorPush { value: expr, .. } => {
            expr_references_scene(expr, sources, scene_name)
        }
        StmtKind::Declare { initializer, .. } => initializer
            .as_ref()
            .is_some_and(|expr| expr_references_scene(expr, sources, scene_name)),
        StmtKind::Choose { value, arms } => {
            expr_references_scene(value, sources, scene_name)
                || arms.iter().any(|arm| {
                    arm.body
                        .iter()
                        .any(|stmt| stmt_references_scene(stmt, sources, scene_name))
                })
        }
        StmtKind::Call { arguments, .. }
        | StmtKind::HostCall { arguments, .. }
        | StmtKind::LibraryCall { arguments, .. }
        | StmtKind::Write(arguments) => arguments
            .iter()
            .any(|expr| expr_references_scene(expr, sources, scene_name)),
        StmtKind::If {
            condition,
            then_branch,
            else_branch,
        } => {
            expr_references_scene(condition, sources, scene_name)
                || then_branch
                    .iter()
                    .any(|stmt| stmt_references_scene(stmt, sources, scene_name))
                || else_branch.as_ref().is_some_and(|branch| {
                    branch
                        .iter()
                        .any(|stmt| stmt_references_scene(stmt, sources, scene_name))
                })
        }
        StmtKind::While { condition, body } | StmtKind::DoWhile { body, condition } => {
            expr_references_scene(condition, sources, scene_name)
                || body
                    .iter()
                    .any(|stmt| stmt_references_scene(stmt, sources, scene_name))
        }
        StmtKind::For {
            initializer,
            condition,
            step,
            body,
        } => {
            stmt_references_scene(initializer, sources, scene_name)
                || expr_references_scene(condition, sources, scene_name)
                || stmt_references_scene(step, sources, scene_name)
                || body
                    .iter()
                    .any(|stmt| stmt_references_scene(stmt, sources, scene_name))
        }
        StmtKind::Return { value: None }
        | StmtKind::Read { .. }
        | StmtKind::LoopControl { .. }
        | StmtKind::IndexAssign { .. }
        | StmtKind::VectorPop { .. } => false,
    }
}

fn same_or_inside(file: &Path, dir: &Path) -> bool {
    let file = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    file.starts_with(dir)
}

/// Carrega e liga o programa de `root`. `edited` traz o arquivo aberto no
/// editor com o texto ainda não salvo. `Ok(None)`: o arquivo não faz parte do
/// programa (um `.fer` avulso dentro da pasta), e roda sozinho como antes.
pub fn prepare_programa(
    root: &Path,
    edited: Option<(&Path, &str)>,
) -> Result<Option<PreparedPrograma>, Vec<DiagnosticInfo>> {
    prepare_programa_with(root, edited, None)
}

/// Prepara um jogo usando o conteúdo não salvo de uma cena aberta no editor.
pub fn prepare_programa_with_scene(
    root: &Path,
    relative_scene: &Path,
    scene_source: &str,
) -> Result<Option<PreparedPrograma>, Vec<DiagnosticInfo>> {
    prepare_programa_with_scene_and_sources(root, relative_scene, scene_source, &[])
}

/// Como [`prepare_programa_with_scene`], aplicando os buffers `.fer` abertos
/// no workspace antes de analisar e executar o grafo.
pub fn prepare_programa_with_scene_and_sources(
    root: &Path,
    relative_scene: &Path,
    scene_source: &str,
    source_overrides: &[(PathBuf, String)],
) -> Result<Option<PreparedPrograma>, Vec<DiagnosticInfo>> {
    let programa = load_programa_with_scene_override(root, relative_scene, scene_source)?;
    prepare_loaded_programa_with_source_overrides(programa, None, source_overrides)
}

/// Como [`prepare_programa`], rodando outro projeto executável no lugar do
/// `ProjetoInicial` (`ferro executar --projeto <chave>`).
pub fn prepare_programa_with(
    root: &Path,
    edited: Option<(&Path, &str)>,
    initial: Option<&str>,
) -> Result<Option<PreparedPrograma>, Vec<DiagnosticInfo>> {
    let mut programa = match load_programa(root) {
        Ok(programa) => programa,
        Err(_) => return Err(crate::programa::diagnose_programa(root)),
    };
    if let Some(key) = initial {
        let message = match programa.projects.get(key) {
            None => {
                let keys: Vec<&str> = programa.projects.keys().map(String::as_str).collect();
                Some(format!(
                    "O programa não tem o projeto `{key}`. Projetos: {}.",
                    keys.join(", ")
                ))
            }
            Some(project) if project.manifest.kind == ProjectKind::Library => Some(format!(
                "O projeto `{key}` é uma biblioteca e não pode ser executado."
            )),
            Some(_) => None,
        };
        if let Some(message) = message {
            return Err(vec![describe_with(
                &LineIndex::new(""),
                &ferro_hir::Diagnostic::error(
                    "programa.initial-not-executable",
                    message,
                    ferro_hir::Span::default(),
                ),
                None,
            )]);
        }
        programa.initial = key.to_owned();
    }
    prepare_loaded_programa(programa, edited)
}

/// Prepara o grafo já validado, inclusive com a escolha de partida da sessão.
pub fn prepare_loaded_programa(
    programa: Programa,
    edited: Option<(&Path, &str)>,
) -> Result<Option<PreparedPrograma>, Vec<DiagnosticInfo>> {
    prepare_loaded_programa_with_source_overrides(programa, edited, &[])
}

/// Prepara um grafo já carregado aplicando o arquivo ativo e outros buffers
/// Ferro ainda não salvos. Todos os caminhos precisam identificar fontes do
/// próprio programa.
pub fn prepare_loaded_programa_with_source_overrides(
    mut programa: Programa,
    edited: Option<(&Path, &str)>,
    source_overrides: &[(PathBuf, String)],
) -> Result<Option<PreparedPrograma>, Vec<DiagnosticInfo>> {
    let mut edited_id = None;
    if let Some((path, text)) = edited {
        let wanted = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let source = programa.sources.iter_mut().find(|source| {
            source
                .path
                .canonicalize()
                .unwrap_or_else(|_| source.path.clone())
                == wanted
        });
        match source {
            Some(source) => {
                source.text = text.to_owned();
                edited_id = Some(source.id);
            }
            None => return Ok(None),
        }
    }
    for (path, text) in source_overrides {
        let wanted = if path.is_absolute() {
            path.canonicalize().unwrap_or_else(|_| path.clone())
        } else {
            programa
                .root
                .join(path)
                .canonicalize()
                .unwrap_or_else(|_| programa.root.join(path))
        };
        let Some(source) = programa.sources.iter_mut().find(|source| {
            source
                .path
                .canonicalize()
                .unwrap_or_else(|_| source.path.clone())
                == wanted
        }) else {
            return Ok(None);
        };
        source.text = text.clone();
    }
    let sources: Sources = programa
        .sources
        .iter()
        .map(|source| {
            let name = source
                .path
                .strip_prefix(&programa.root)
                .unwrap_or(&source.path)
                .to_string_lossy()
                .replace('\\', "/");
            (source.id, (name, source.text.clone()))
        })
        .collect();
    let analyzed = analyze_programa_sources(&programa).map_err(|diagnostics| {
        diagnostics
            .iter()
            .map(|diagnostic| {
                let (file, text) = sources
                    .get(&diagnostic.span.source)
                    .map(|(file, text)| (Some(file.as_str()), text.as_str()))
                    .unwrap_or((None, ""));
                describe_with(&LineIndex::new(text), diagnostic, file)
            })
            .collect::<Vec<_>>()
    })?;
    Ok(Some(PreparedPrograma {
        programa,
        analyzed,
        edited: edited_id,
    }))
}

/// Roda o projeto de partida. A raiz do programa é a pasta de trabalho
/// (`Arquivos.*` e as constantes de recurso partem dela); num jogo, a janela
/// vem da `<Janela>` do projeto. `breakpoints` são linhas do arquivo aberto.
pub fn start_prepared_programa(
    prepared: &PreparedPrograma,
    breakpoints: &[u32],
    mut options: RunOptions,
    observer: Arc<dyn RunObserver>,
    make_host: impl FnOnce(Arc<AtomicBool>) -> Box<dyn Host> + Send + 'static,
) -> Result<RunHandle, Vec<DiagnosticInfo>> {
    options.working_dir = Some(prepared.programa.root.clone());
    options.breakpoint_source_id = prepared.edited;
    if options.game_window.is_none() {
        options.game_window = prepared.game_window();
    }
    // As linhas do arquivo aberto valem para a fonte dele, não para a padrão.
    options.breakpoints.clear();
    let points: Vec<(SourceId, u32)> = match prepared.edited {
        Some(id) => breakpoints.iter().map(|&line| (id, line)).collect(),
        None => Vec::new(),
    };
    let arquivos = prepared
        .programa
        .initial_project()
        .manifest
        .permissions
        .iter()
        .any(|p| p == "Arquivos");
    crate::run::start_confined_programa_with_host(
        &prepared.analyzed.sources,
        &prepared.analyzed.program,
        &points,
        options,
        observer,
        make_host,
        arquivos,
    )
}

/// O jogo de um `.programa` exportado para Rust com Macroquad: o projeto de
/// partida e as bibliotecas ligados, e os recursos das bibliotecas com os
/// caminhos que o código usa. `Ok(None)`: o projeto de partida não é jogo.
pub fn export_programa_game(
    root: &Path,
) -> Result<Option<ferro_rust::ExportedCargoProject>, Vec<DiagnosticInfo>> {
    let Some(prepared) = prepare_programa(root, None)? else {
        return Ok(None);
    };
    export_prepared_game(&prepared)
}

/// Pacote estático WebAssembly pronto para ser servido por HTTP em `dist/`
/// sem exigir Rust/Cargo na máquina do usuário.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedWebGame {
    pub package_name: String,
    pub files: Vec<(String, Vec<u8>)>,
}

/// Grava os arquivos do jogo WebAssembly exportado em `target_dir`.
pub fn write_web_game(exported: &ExportedWebGame, target_dir: &Path) -> std::io::Result<()> {
    for (relative, bytes) in &exported.files {
        let path = target_dir.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, bytes)?;
    }
    Ok(())
}

/// O jogo de um `.programa` exportado para WebAssembly estático (sem Rust/Cargo).
pub fn export_programa_game_web(
    root: &Path,
) -> Result<Option<ExportedWebGame>, Vec<DiagnosticInfo>> {
    let Some(prepared) = prepare_programa(root, None)? else {
        return Ok(None);
    };
    export_prepared_game_web(&prepared)
}

pub fn export_prepared_game(
    prepared: &PreparedPrograma,
) -> Result<Option<ferro_rust::ExportedCargoProject>, Vec<DiagnosticInfo>> {
    let Some((title, width, height)) = prepared.game_window() else {
        return Ok(None);
    };
    let resources = collect_game_resources(prepared)?;
    let window = ferro_rust::GameWindow {
        title,
        width,
        height,
    };
    let exported = ferro_rust::export_game_cargo_project(
        &prepared.analyzed.program,
        &window,
        &prepared.programa.name,
        resources,
    );
    exported
        .map(Some)
        .map_err(|diagnostics| map_ferro_diagnostics(prepared, &diagnostics))
}

pub fn export_prepared_game_web(
    prepared: &PreparedPrograma,
) -> Result<Option<ExportedWebGame>, Vec<DiagnosticInfo>> {
    let Some((title, width, height)) = prepared.game_window() else {
        return Ok(None);
    };
    if let Err(diagnostics) = ferro_rust::validate_web_game_cycle(&prepared.analyzed.program) {
        return Err(map_ferro_diagnostics(prepared, &diagnostics));
    }
    let module = ferro_bytecode::compile_ferro(&prepared.analyzed.program).map_err(|error| {
        let diagnostic =
            ferro_hir::Diagnostic::error("programa.web-compile", error.message, error.span);
        map_ferro_diagnostics(prepared, &[diagnostic])
    })?;
    let resources = collect_game_resources(prepared)?;
    let resource_paths: Vec<&str> = resources.iter().map(|(p, _)| p.as_str()).collect();
    let game_json = serde_json::to_vec(&serde_json::json!({
        "title": title,
        "width": width,
        "height": height,
        "resources": resource_paths,
        "module": module,
    }))
    .map_err(|error| {
        vec![describe_with(
            &LineIndex::new(""),
            &ferro_hir::Diagnostic::error(
                "programa.web-serialize",
                format!("Não foi possível serializar o bytecode do jogo: {error}"),
                ferro_hir::Span::default(),
            ),
            None,
        )]
    })?;

    let package_name = sanitize_package_name(&prepared.programa.name);
    let index_html = web_game_index_html(&title);
    let readme = format!(
        "# {package_name}\n\nJogo Ferro exportado para WebAssembly.\n\n## Executar\n\nA pasta `dist/` já contém o jogo pronto para rodar no navegador, sem necessidade de instalar Rust ou Cargo.\nSirva `dist/` por HTTP, por exemplo:\n\n```bash\npython3 -m http.server 8000 --directory dist\n```\n\nAbra `http://localhost:8000`. O navegador precisa receber a página por HTTP; abrir `index.html` como `file://` não funciona.\n"
    );

    let mut files = vec![
        ("README.md".to_owned(), readme.into_bytes()),
        ("dist/index.html".to_owned(), index_html.into_bytes()),
        (
            "dist/game-runner.js".to_owned(),
            include_bytes!("../assets/game-runner.js").to_vec(),
        ),
        (
            "dist/ferro_wasm.wasm".to_owned(),
            include_bytes!("../assets/ferro_wasm.wasm").to_vec(),
        ),
        ("dist/game.json".to_owned(), game_json),
    ];
    for (path, bytes) in resources {
        files.push((format!("dist/{path}"), bytes));
    }
    Ok(Some(ExportedWebGame {
        package_name,
        files,
    }))
}

fn sanitize_package_name(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if (ch == '-' || ch == '_' || ch == ' ') && !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
        format!("ferro_{out}")
    } else {
        out
    }
}

fn web_game_index_html(title: &str) -> String {
    let escaped_title = title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;");
    format!(
        "<!doctype html>\n<html lang=\"pt-BR\">\n<head>\n  <meta charset=\"utf-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n  <title>{escaped_title}</title>\n  <style>html,body{{margin:0;width:100%;height:100%;overflow:hidden;background:#111;color:white;font:16px sans-serif;display:grid;place-items:center}}#game{{max-width:100%;max-height:100%;display:block;background:#000}}#start{{position:fixed;inset:0;display:grid;place-items:center;background:#111;color:white;border:0;font:inherit;cursor:pointer}}</style>\n</head>\n<body>\n  <canvas id=\"game\" tabindex=\"1\"></canvas>\n  <button id=\"start\" type=\"button\">Iniciar jogo</button>\n  <script src=\"./game-runner.js\"></script>\n  <script>const start = () => {{ document.querySelector('#start')?.remove(); document.body.dataset.ferroStarted = 'true'; const canvas = document.querySelector('#game'); canvas.focus(); window.FerroWebGame.run(canvas).catch((err) => console.error(err)); }}; document.querySelector('#start').addEventListener('click', start); if (new URLSearchParams(location.search).has('ferro-smoke')) start();</script>\n</body>\n</html>\n"
    )
}

fn map_ferro_diagnostics(
    prepared: &PreparedPrograma,
    diagnostics: &[ferro_hir::Diagnostic],
) -> Vec<DiagnosticInfo> {
    diagnostics
        .iter()
        .map(|diagnostic| {
            let (file, text) = prepared
                .analyzed
                .sources
                .get(&diagnostic.span.source)
                .map(|(file, text)| (Some(file.as_str()), text.as_str()))
                .unwrap_or((None, ""));
            describe_with(&LineIndex::new(text), diagnostic, file)
        })
        .collect()
}

fn collect_game_resources(
    prepared: &PreparedPrograma,
) -> Result<Vec<(String, Vec<u8>)>, Vec<DiagnosticInfo>> {
    let mut resources = Vec::new();
    for project in prepared.programa.projects.values() {
        for resource in &project.manifest.resources {
            let path = project.dir.join(&resource.path);
            let relative = path
                .strip_prefix(&prepared.programa.root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let bytes = std::fs::read(&path).map_err(|error| {
                vec![describe_with(
                    &LineIndex::new(""),
                    &ferro_hir::Diagnostic::error(
                        "programa.resource-read",
                        format!("Não foi possível ler `{relative}`: {error}"),
                        ferro_hir::Span::default(),
                    ),
                    None,
                )]
            })?;
            resources.push((relative, bytes));
        }
    }
    // As fontes de `carregar_fonte("...")`, com o caminho que o código usa.
    for (_, text) in prepared.analyzed.sources.values() {
        for path in ferro_rust::game_font_literals(text) {
            let file = prepared.programa.root.join(&path);
            let inside = std::path::Path::new(&path)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)));
            if inside
                && !resources.iter().any(|(p, _)| *p == path)
                && let Ok(bytes) = std::fs::read(&file)
            {
                resources.push((path, bytes));
            }
        }
    }
    Ok(resources)
}
