mod debug;
mod desktop;
mod help_texts;
mod programa;
mod run;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ferro_hir::{Diagnostic, Severity};

const FERRO_STARTER: &str = "funcao inicio() {\n    seja mutavel idade: inteiro = 16;\n    idade += 1;\n    escreva(idade);\n}\n";

use ferro_formatos::Kind;

pub(crate) fn is_ferro_file(path: &Path) -> bool {
    ferro_formatos::kind_of(path, &[Kind::Source]).is_some()
}

fn is_programa(path: &Path) -> bool {
    ferro_formatos::kind_of(path, &[Kind::Programa]).is_some()
}

/// O único `.programa` da pasta, se houver.
fn programa_file_in(dir: &Path) -> Option<PathBuf> {
    let mut found = fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| ferro_formatos::kind_of(path, &[Kind::Programa]).is_some());
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

fn programa_root(path: &Path) -> Result<&Path, String> {
    if !fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file()) {
        return Err(format!(
            "{}: arquivo .programa não encontrado ou inválido",
            path.display()
        ));
    }
    Ok(path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new(".")))
}

pub(crate) fn is_legacy_file(path: &Path) -> bool {
    ferro_formatos::is_retired_path(path)
}

pub(crate) fn report_unsupported_extension(path: &Path) -> ExitCode {
    if is_legacy_file(path) {
        eprintln!(
            "{}: arquivos legados .por/.pex não são suportados no Ferro Studio; use arquivos {}",
            path.display(),
            ferro_formatos::describe(&[Kind::Source])
        );
    } else if is_renamed_project_extension(path) {
        eprintln!("{}: extensão renomeada: use .projeto", path.display());
    } else {
        eprintln!(
            "{}: extensão não suportada (use {})",
            path.display(),
            ferro_formatos::describe_alternatives(&[
                Kind::Source,
                Kind::Design,
                Kind::Manifest,
                Kind::Programa
            ])
        );
    }
    ExitCode::FAILURE
}

/// `.ferproj` virou `.projeto`: a extensão não tem alias e o comando devolve a
/// orientação de renomeação em vez de aceitar o arquivo antigo.
fn is_renamed_project_extension(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.to_lowercase().ends_with(".ferproj"))
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    if args.len() == 2 && matches!(args[1].as_str(), "-h" | "--help") {
        return help_command(&args[..1]);
    }

    match args.first().map(String::as_str) {
        Some("valida" | "validar") => return validate_command(&args[1..]),
        Some("ajuda") => return help_command(&args[1..]),
        Some("--help" | "-h") => {
            print_usage();
            return ExitCode::SUCCESS;
        }
        Some("sintaxe") => {
            print_syntax();
            return ExitCode::SUCCESS;
        }
        Some("--version" | "-V") => {
            println!("ferro {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some("executar") => return execute_command(&args[1..]),
        Some("depurar") => return debug::main(&args[1..]),
        Some("testar") => return test_command(&args[1..]),
        Some("formatar") => return format_command(&args[1..]),
        Some("novo") => return new_command(&args[1..]),
        Some("exportar-rust") => return export_rust_command(&args[1..]),
        Some("exportar-cargo") => return export_cargo_command(&args[1..]),
        Some("exportar-web") => return export_web_command(&args[1..]),
        _ => {}
    }

    if args.is_empty() {
        print_usage();
        return ExitCode::SUCCESS;
    }

    // Atalho para o caso mais comum: executar diretamente um arquivo Ferro.
    // Diretórios e arquivos de projeto continuam sendo validação.
    if is_ferro_file(Path::new(&args[0])) {
        return run::main(&args);
    }

    validate_command(&args)
}

fn execute_command(args: &[String]) -> ExitCode {
    let Some(first) = args.first() else {
        return run::main(args);
    };
    // A pasta de um programa vale pelo `.programa` dela.
    let programa_file = Path::new(first)
        .is_dir()
        .then(|| programa_file_in(Path::new(first)))
        .flatten();
    let path = programa_file.as_deref().unwrap_or(Path::new(first));
    let result = match ferro_formatos::kind_of(path, &[Kind::Programa, Kind::Manifest]) {
        Some(Kind::Programa) => {
            let project = match args {
                [_] => None,
                [_, flag, key] if flag == "--projeto" && !key.starts_with('-') => {
                    Some(key.as_str())
                }
                _ => {
                    eprintln!("uso: ferro executar <arquivo.programa> [--projeto <chave>]");
                    return ExitCode::FAILURE;
                }
            };
            programa_root(path).and_then(|root| ferro_executor::programa::run(path, project, root))
        }
        Some(Kind::Manifest) if args.len() == 1 => ferro_executor::janela::run_manifest(path),
        Some(Kind::Manifest) => {
            eprintln!("uso: ferro executar <arquivo.projeto>");
            return ExitCode::FAILURE;
        }
        _ => return run::main(args),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn test_command(args: &[String]) -> ExitCode {
    if args.is_empty() || args.len() > 2 {
        eprintln!("uso: ferro testar <arquivo.licao> [<arquivo.fer>]");
        return ExitCode::FAILURE;
    }

    let lesson_path = Path::new(&args[0]);
    if ferro_formatos::kind_of(lesson_path, &[Kind::Lesson]).is_none() {
        eprintln!("{}: esperado um arquivo .licao", lesson_path.display());
        return ExitCode::FAILURE;
    }

    let raw = match read_source(lesson_path) {
        Ok(raw) => raw,
        Err(error) => {
            eprintln!("{}: não foi possível ler: {error}", lesson_path.display());
            return ExitCode::FAILURE;
        }
    };

    let definition = match ferro_service::parse_ferro_exercise_json(&raw) {
        Ok(def) => def,
        Err(error) => {
            eprintln!("{}: {error}", lesson_path.display());
            return ExitCode::FAILURE;
        }
    };

    let source = if args.len() == 2 {
        let source_path = Path::new(&args[1]);
        if !is_ferro_file(source_path) {
            return report_unsupported_extension(source_path);
        }
        match read_source(source_path) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("{}: não foi possível ler: {error}", source_path.display());
                return ExitCode::FAILURE;
            }
        }
    } else {
        definition.starter_code.clone()
    };

    let eval = ferro_service::evaluate_ferro_exercise(&definition, &source);
    println!("Lição: {} ({})", definition.title, eval.exercise_id);
    for diag in &eval.diagnostics {
        eprintln!("{diag}");
    }
    for case in &eval.cases {
        if case.passed {
            println!("  [OK] {}", case.name);
        } else if let Some(err) = &case.error {
            println!("  [FALHOU] {} — {}", case.name, err);
        } else {
            println!(
                "  [FALHOU] {} — esperado {:?}, obtido {:?}",
                case.name, case.expected_output, case.actual_output
            );
        }
    }
    println!("Resultado: {}/{} casos passaram", eval.passed, eval.total);

    if eval.status == ferro_service::FerroExerciseStatus::Passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn validate_command(args: &[String]) -> ExitCode {
    let mut paths = Vec::new();
    let mut quiet = false;

    for arg in args {
        match arg.as_str() {
            "-q" | "--quiet" => quiet = true,
            _ => paths.push(PathBuf::from(arg)),
        }
    }

    if paths.is_empty() {
        paths.push(PathBuf::from("."));
    }

    let mut files = Vec::new();
    for path in paths {
        if !path.is_dir() && !is_ferro_file(&path) && !desktop::is_markup_file(&path) {
            return report_unsupported_extension(&path);
        }
        if path.is_dir() {
            collect_files(&path, &mut files);
        } else {
            files.push((path, true));
        }
    }
    let files = programa::validation_files(files);

    if files.is_empty() {
        eprintln!(
            "nenhum arquivo {} encontrado",
            ferro_formatos::describe_alternatives(&[
                Kind::Source,
                Kind::Design,
                Kind::Manifest,
                Kind::Programa
            ])
        );
        return ExitCode::FAILURE;
    }

    let mut total = 0usize;
    let mut failed = 0usize;
    let mut total_errors = 0usize;
    let mut total_warnings = 0usize;

    for file in files {
        total += 1;

        if is_programa(&file) {
            match programa_root(&file) {
                Ok(root) => {
                    let mut errors = 0;
                    for diagnostic in ferro_service::programa::diagnose_programa(root) {
                        let name = diagnostic
                            .file
                            .as_deref()
                            .unwrap_or(file.to_str().unwrap_or("programa"));
                        if diagnostic.severity == ferro_service::Level::Error {
                            errors += 1;
                            eprintln!("{name}: erro[{}]: {}", diagnostic.code, diagnostic.message);
                        } else {
                            total_warnings += 1;
                            if !quiet {
                                println!("{name}: aviso: {}", diagnostic.message);
                            }
                        }
                    }
                    if errors == 0
                        && let Ok(loaded) = ferro_service::programa::load_programa(root)
                    {
                        for error in programa::source_errors(&loaded) {
                            eprintln!("{error}");
                            errors += 1;
                        }
                    }
                    total_errors += errors;
                    if errors != 0 {
                        failed += 1;
                    } else if !quiet {
                        println!("{}: programa válido", file.display());
                    }
                }
                Err(error) => {
                    eprintln!("{error}");
                    failed += 1;
                    total_errors += 1;
                }
            }
            continue;
        }

        let source = match read_source(&file) {
            Ok(source) => source,
            Err(error) => {
                eprintln!("{}: não foi possível ler: {}", file.display(), error);
                failed += 1;
                continue;
            }
        };

        let diagnostics: Vec<Diagnostic> = if desktop::is_markup_file(&file) {
            desktop::diagnose(&file, &source)
        } else {
            // O code-behind de uma tela (`Nome.fer` ao lado de `Nome.design`)
            // enxerga os tipos da tela e não precisa de `inicio`.
            let options = desktop::code_behind_design(&file)
                .map(|design| ferro_tela::codebehind::lower_options(&design))
                .unwrap_or_default();
            match ferro_frontend::lower_with_warnings(&source, &options) {
                Ok((_, warnings)) => warnings,
                Err(diagnostics) => diagnostics,
            }
        };

        let errors = diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count();
        let warnings = diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Warning)
            .count();

        total_errors += errors;
        total_warnings += warnings;

        if errors > 0 {
            failed += 1;
            println!("{}: {} erro(s)", file.display(), errors);
            for diagnostic in &diagnostics {
                println!(
                    "  {}",
                    diagnostic.render(&source, &file.display().to_string())
                );
            }
        } else if !quiet {
            println!("{}: ok", file.display());
        }
    }

    println!();
    println!(
        "{} arquivo(s), {} com erro(s), {} erro(s), {} aviso(s)",
        total, failed, total_errors, total_warnings
    );

    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn new_command(args: &[String]) -> ExitCode {
    if args
        .first()
        .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        return help_command(&["novo".to_owned()]);
    }
    if args.first().is_some_and(|arg| arg == "--desktop") {
        return desktop::new_project(&args[1..], false);
    }
    if args.first().is_some_and(|arg| arg == "--jogo") {
        return desktop::new_project(&args[1..], true);
    }
    if args.first().is_some_and(|arg| arg == "--programa") {
        return desktop::new_programa(&args[1..]);
    }
    if args.first().is_some_and(|arg| arg == "--biblioteca") {
        return desktop::new_library(&args[1..]);
    }
    if args.len() != 1 || args[0] == "-h" || args[0] == "--help" {
        eprintln!(
            "uso: ferro novo <arquivo.fer>\n     ferro novo --desktop <pasta> [--nome \"Nome do aplicativo\"] [--exemplo contador]\n     ferro novo --jogo <pasta> [--nome \"Nome do jogo\"]\n     ferro novo --programa <pasta> [--jogo | --console]\n     ferro novo --biblioteca <pasta> [--finalidade logica|recursos|jogo]"
        );
        return ExitCode::FAILURE;
    }
    let mut path = PathBuf::from(&args[0]);
    if path.extension().is_none() {
        path.set_extension(ferro_formatos::extension(Kind::Source));
    }
    if !is_ferro_file(&path) {
        eprintln!(
            "{}: o comando `novo` cria apenas arquivos {}",
            path.display(),
            ferro_formatos::describe(&[Kind::Source])
        );
        return ExitCode::FAILURE;
    }
    if path.exists() {
        eprintln!("{}: o arquivo já existe", path.display());
        return ExitCode::FAILURE;
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
        && let Err(error) = fs::create_dir_all(parent)
    {
        eprintln!("{}: não foi possível criar pasta: {error}", path.display());
        return ExitCode::FAILURE;
    }
    match fs::write(&path, FERRO_STARTER) {
        Ok(()) => {
            println!("{}: criado", path.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{}: não foi possível gravar: {error}", path.display());
            ExitCode::FAILURE
        }
    }
}

fn help_command(args: &[String]) -> ExitCode {
    if args.is_empty() {
        print_usage();
        return ExitCode::SUCCESS;
    }
    if args.len() != 1 {
        eprintln!("uso: ferro ajuda [comando | tópico]");
        return ExitCode::FAILURE;
    }
    if let Some(text) = help_texts::topic(&args[0]) {
        println!("{text}");
        return ExitCode::SUCCESS;
    }
    let usage = match args[0].as_str() {
        "valida" | "validar" => {
            "uso: ferro valida [--quiet] [<arquivo.fer | .programa | .projeto | diretório>...]"
        }
        "executar" => {
            "uso: ferro executar [--bytecode] <arquivo.fer>\n     ferro executar <arquivo.programa | pasta do programa> [--projeto <chave>]\n     ferro executar <arquivo.projeto>"
        }
        "depurar" => "uso: ferro depurar [--ponto <linha>]... <arquivo.fer>",
        "testar" => "uso: ferro testar <arquivo.licao> [<arquivo.fer>]",
        "novo" => {
            "uso: ferro novo <arquivo.fer> | --desktop <pasta> [--nome <nome>] | --jogo <pasta> [--nome <nome>]\n     ferro novo --programa <pasta> [--jogo | --console]\n     ferro novo --biblioteca <pasta> [--finalidade logica|recursos|jogo]"
        }
        "formatar" => {
            "uso: ferro formatar [--check] <arquivo.fer | .design | .projeto | .programa>"
        }
        "exportar-rust" => "uso: ferro exportar-rust <arquivo.fer>",
        "exportar-cargo" => {
            "uso: ferro exportar-cargo <arquivo.fer | tela.design | arquivo.programa | pasta do programa> <pasta>\n     ProjetoInicial Jogo (arquivo .programa ou pasta): jogo nativo Macroquad\n     ProjetoInicial Desktop ou Console: workspace Cargo completo"
        }
        "exportar-web" => {
            "uso: ferro exportar-web <pasta raiz do programa> <pasta-destino>\n     exporta o jogo de partida para WebAssembly (WASM)"
        }
        "sintaxe" => "uso: ferro sintaxe",
        "ajuda" | "--help" | "-h" => "uso: ferro ajuda [comando | tópico]",
        "--version" | "-V" => "uso: ferro --version",
        other => {
            eprintln!("comando desconhecido: {other}");
            return ExitCode::FAILURE;
        }
    };
    println!("{usage}");
    ExitCode::SUCCESS
}

fn format_command(args: &[String]) -> ExitCode {
    let mut check_only = false;
    let mut file: Option<&str> = None;
    for arg in args {
        match arg.as_str() {
            "--check" => check_only = true,
            _ if file.is_none() => file = Some(arg.as_str()),
            other => {
                eprintln!("argumento inesperado: {other}");
                return ExitCode::FAILURE;
            }
        }
    }
    let Some(file) = file else {
        eprintln!("uso: ferro formatar [--check] <arquivo.fer | .design | .projeto | .programa>");
        return ExitCode::FAILURE;
    };
    let path = Path::new(file);
    if desktop::is_markup_file(path) {
        return match read_source(path) {
            Ok(source) => desktop::format_markup(path, &source, check_only),
            Err(error) => {
                eprintln!("{file}: não foi possível ler: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if !is_ferro_file(path) {
        return report_unsupported_extension(path);
    }
    let source = match read_source(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("{file}: não foi possível ler: {error}");
            return ExitCode::FAILURE;
        }
    };

    let options = desktop::code_behind_design(path)
        .map(|design| ferro_tela::codebehind::lower_options(&design))
        .unwrap_or_default();
    let edits: Option<Vec<(usize, usize, String)>> = ferro_frontend::format_with(&source, &options)
        .map(|edits| {
            edits
                .into_iter()
                .map(|edit| (edit.from, edit.to, edit.insert))
                .collect()
        });

    let Some(edits) = edits else {
        eprintln!("{file}: não foi possível formatar (corrija os erros do programa primeiro)");
        return ExitCode::FAILURE;
    };

    if edits.is_empty() {
        println!("{file}: já formatado");
        return ExitCode::SUCCESS;
    }
    if check_only {
        eprintln!("{file}: precisa de formatação");
        return ExitCode::FAILURE;
    }

    let formatted = match apply_utf16_edits(&source, edits) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("{file}: erro interno ao aplicar formatação: {error}");
            return ExitCode::FAILURE;
        }
    };
    match fs::write(path, formatted) {
        Ok(()) => {
            println!("{file}: formatado");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{file}: não foi possível gravar: {error}");
            ExitCode::FAILURE
        }
    }
}

fn export_rust_command(args: &[String]) -> ExitCode {
    if args.len() != 1 || args[0] == "-h" || args[0] == "--help" {
        eprintln!("uso: ferro exportar-rust <arquivo.fer>");
        return ExitCode::FAILURE;
    }
    let file = &args[0];
    let path = Path::new(file);
    if !is_ferro_file(path) {
        return report_unsupported_extension(path);
    }
    let source = match read_source(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("{file}: não foi possível ler: {error}");
            return ExitCode::FAILURE;
        }
    };

    match ferro_rust::export_ferro_rs(&source) {
        Ok(code) => {
            print!("{code}");
            ExitCode::SUCCESS
        }
        Err(diagnostics) => {
            for diagnostic in diagnostics {
                eprintln!("{}", diagnostic.render(&source, file));
            }
            ExitCode::FAILURE
        }
    }
}

fn export_cargo_command(args: &[String]) -> ExitCode {
    if args.len() != 2 || args.iter().any(|arg| arg == "-h" || arg == "--help") {
        eprintln!(
            "uso: ferro exportar-cargo <arquivo.fer | tela.design | arquivo.programa | pasta do programa> <pasta-destino>"
        );
        return ExitCode::FAILURE;
    }
    let file = &args[0];
    let target_dir = Path::new(&args[1]);
    let path = Path::new(file);
    if is_programa(path) {
        // Jogo de partida: o binário Macroquad, como o Exportar da IDE. Os
        // outros programas viram o workspace Cargo com todos os membros.
        if let Ok(root) = programa_root(path)
            && matches!(ferro_service::export_programa_game(root), Ok(Some(_)))
        {
            return export_game_command(root, target_dir);
        }
        let result = (|| {
            let root = programa_root(path)?;
            let programa = ferro_service::programa::load_programa(root).map_err(|errors| {
                errors
                    .into_iter()
                    .map(|diagnostic| diagnostic.message)
                    .collect::<Vec<_>>()
                    .join("\n")
            })?;
            let exported =
                ferro_service::programa::export_cargo(&programa).map_err(|e| e.to_string())?;
            ferro_rust::programa::write_programa_cargo(&exported, target_dir)
        })();
        return match result {
            Ok(()) => {
                println!("{}: workspace Cargo gerado", target_dir.display());
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    if ferro_formatos::kind_of(path, &[Kind::Design]).is_some() {
        return export_screen_command(path, target_dir);
    }
    // A pasta de um programa vale pelo `.programa` dela.
    if path.is_dir()
        && let Some(file) = programa_file_in(path)
    {
        return export_cargo_command(&[file.to_string_lossy().into_owned(), args[1].clone()]);
    }
    if path.is_dir() {
        return export_game_command(path, target_dir);
    }
    if !is_ferro_file(path) {
        return report_unsupported_extension(path);
    }
    if target_dir.join("Cargo.toml").exists() {
        eprintln!(
            "{}: já existe um Cargo.toml na pasta de destino",
            target_dir.display()
        );
        return ExitCode::FAILURE;
    }
    let source = match read_source(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("{file}: não foi possível ler: {error}");
            return ExitCode::FAILURE;
        }
    };
    let package_name = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("programa-ferro");
    let project = match ferro_rust::export_ferro_rs_cargo_project(&source, package_name) {
        Ok(project) => project,
        Err(diagnostics) => {
            for diagnostic in diagnostics {
                eprintln!("{}", diagnostic.render(&source, file));
            }
            return ExitCode::FAILURE;
        }
    };
    match ferro_rust::write_cargo_project(&project, target_dir) {
        Ok(()) => {
            println!(
                "{}: projeto Cargo \"{}\" gerado",
                target_dir.display(),
                project.package_name
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!(
                "{}: não foi possível gravar projeto Cargo: {error}",
                target_dir.display()
            );
            ExitCode::FAILURE
        }
    }
}

/// `exportar-cargo` de um jogo em `.programa`: o projeto de partida e as
/// bibliotecas ligados num jogo Rust com Macroquad, com os recursos das
/// bibliotecas copiados nos mesmos caminhos.
fn export_game_command(dir: &Path, target_dir: &Path) -> ExitCode {
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    if target_dir.join("Cargo.toml").exists() {
        eprintln!(
            "{}: já existe um Cargo.toml na pasta de destino",
            target_dir.display()
        );
        return ExitCode::FAILURE;
    }
    let report = |diagnostics: Vec<ferro_service::DiagnosticInfo>| {
        for d in diagnostics {
            eprintln!(
                "{}:{}:{}: {}",
                d.file.as_deref().unwrap_or(""),
                d.start.line,
                d.start.column,
                d.message
            );
        }
        ExitCode::FAILURE
    };
    let project = match ferro_service::export_programa_game(dir) {
        Ok(Some(project)) => project,
        Ok(None) => {
            eprintln!(
                "{}: por enquanto, a exportação de um programa é para jogos (projeto de partida `Tipo=\"Jogo\"`)",
                dir.display()
            );
            return ExitCode::FAILURE;
        }
        Err(diagnostics) => return report(diagnostics),
    };
    match ferro_rust::write_cargo_project(&project, target_dir) {
        Ok(()) => {
            println!(
                "{}: jogo \"{}\" gerado (Rust + Macroquad)",
                target_dir.display(),
                project.package_name
            );
            println!("  cd {} && cargo run --release", target_dir.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!(
                "{}: não foi possível gravar o projeto: {error}",
                target_dir.display()
            );
            ExitCode::FAILURE
        }
    }
}

/// Exporta o jogo de partida de um `.programa` para WebAssembly.
fn export_web_command(args: &[String]) -> ExitCode {
    if args.len() != 2 || args.iter().any(|arg| arg == "-h" || arg == "--help") {
        eprintln!("uso: ferro exportar-web <pasta raiz do programa> <pasta-destino>");
        return ExitCode::FAILURE;
    }
    let path = Path::new(&args[0]);
    let root = if path.is_dir() {
        if programa_file_in(path).is_some() {
            path
        } else {
            eprintln!(
                "{}: não há um arquivo .programa nesta pasta",
                path.display()
            );
            return ExitCode::FAILURE;
        }
    } else {
        if !is_programa(path) {
            return report_unsupported_extension(path);
        }
        match programa_root(path) {
            Ok(root) => root,
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::FAILURE;
            }
        }
    };
    let target_dir = Path::new(&args[1]);
    if target_dir.join("dist/index.html").exists() {
        eprintln!(
            "{}: já existe um jogo Web exportado na pasta de destino",
            target_dir.display()
        );
        return ExitCode::FAILURE;
    }
    let report = |diagnostics: Vec<ferro_service::DiagnosticInfo>| {
        for d in diagnostics {
            eprintln!(
                "{}:{}:{}: {}",
                d.file.as_deref().unwrap_or(""),
                d.start.line,
                d.start.column,
                d.message
            );
        }
        ExitCode::FAILURE
    };
    let exported = match ferro_service::export_programa_game_web(root) {
        Ok(Some(exported)) => exported,
        Ok(None) => {
            eprintln!(
                "{}: a exportação Web requer um programa com projeto de partida do tipo Jogo",
                root.display()
            );
            return ExitCode::FAILURE;
        }
        Err(diagnostics) => return report(diagnostics),
    };
    match ferro_service::write_web_game(&exported, target_dir) {
        Ok(()) => {
            println!(
                "{}: jogo WebAssembly \"{}\" gerado em {}",
                target_dir.display(),
                exported.package_name,
                target_dir.join("dist").display()
            );
            println!(
                "  python3 -m http.server 8000 --directory {}",
                target_dir.join("dist").display()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!(
                "{}: não foi possível gravar o jogo Web: {error}",
                target_dir.display()
            );
            ExitCode::FAILURE
        }
    }
}

/// `exportar-cargo` de uma tela: o `.design` e o code-behind ao lado dele
/// viram um projeto Cargo com Slint (ADR 0018, seção 6).
fn export_screen_command(design_path: &Path, target_dir: &Path) -> ExitCode {
    if target_dir.join("Cargo.toml").exists() {
        eprintln!(
            "{}: já existe um Cargo.toml na pasta de destino",
            target_dir.display()
        );
        return ExitCode::FAILURE;
    }
    let code_path = design_path.with_extension("fer");
    let (design, code) = match (read_source(design_path), read_source(&code_path)) {
        (Ok(design), Ok(code)) => (design, code),
        (Err(error), _) => {
            eprintln!("{}: não foi possível ler: {error}", design_path.display());
            return ExitCode::FAILURE;
        }
        (_, Err(error)) => {
            eprintln!(
                "{}: não foi possível ler o código da tela: {error}",
                code_path.display()
            );
            return ExitCode::FAILURE;
        }
    };
    // A pasta do projeto: numa tela em pasta (`Nome.tela/Nome.design`), a de cima.
    let folder = ferro_projeto::project::project_folder_of(design_path);
    let folder = if folder.as_os_str().is_empty() {
        Path::new(".")
    } else {
        folder
    };
    let name = folder
        .file_name()
        .and_then(|name| name.to_str())
        .or_else(|| design_path.file_stem().and_then(|stem| stem.to_str()))
        .unwrap_or("tela-ferro");
    let project = match ferro_rust::export_screen_cargo_project(&design, &code, name) {
        Ok(project) => project,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let written = (|| -> std::io::Result<()> {
        for (relative, content) in &project.files {
            let target = target_dir.join(relative);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(target, content)?;
        }
        for image in &project.images {
            let target = target_dir.join("ui").join(image);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(folder.join(image), target)?;
        }
        Ok(())
    })();
    match written {
        Ok(()) => {
            println!(
                "{}: projeto Cargo \"{}\" gerado com a tela em Slint",
                target_dir.display(),
                project.package_name
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!(
                "{}: não foi possível gravar projeto Cargo: {error}",
                target_dir.display()
            );
            ExitCode::FAILURE
        }
    }
}

fn apply_utf16_edits(source: &str, edits: Vec<(usize, usize, String)>) -> Result<String, String> {
    let mut units: Vec<u16> = source.encode_utf16().collect();
    for (from, to, insert) in edits.into_iter().rev() {
        units.splice(from..to, insert.encode_utf16());
    }
    String::from_utf16(&units).map_err(|error| error.to_string())
}

fn print_usage() {
    println!(
        "ferro {}\n\
         \n\
         Uso:\n\
           ferro <arquivo.fer>                                executa na VM\n\
           ferro validar [--quiet] [<arquivo | diretório>...] valida .fer, .projeto ou .programa; padrão: pasta atual\n\
           ferro novo <arquivo.fer>                           cria um modelo .fer\n\
           ferro novo --desktop <pasta> [--nome <nome>]       cria um projeto desktop\n\
           ferro novo --desktop <pasta> --exemplo contador    cria o projeto de exemplo\n\
           ferro novo --jogo <pasta> [--nome <nome>]          cria um projeto de jogo 2D\n\
           ferro novo --programa <pasta> [--jogo | --console] cria um programa multi-projeto\n\
           ferro novo --biblioteca <pasta> [--finalidade logica|recursos|jogo]\n\
           ferro formatar [--check] <arquivo>                 formata .fer, .design, .projeto ou .programa\n\
           ferro exportar-rust <arquivo.fer>                  imprime o Rust gerado\n\
           ferro exportar-cargo <arquivo.fer> <pasta>         gera um projeto Cargo pronto\n\
           ferro exportar-cargo <tela.design> <pasta>         gera um projeto Cargo com a tela em Slint\n\
           ferro exportar-cargo <arquivo.programa | pasta> <pasta>\n\
                                                             gera jogo Macroquad se ProjetoInicial for Jogo,\n\
                                                             ou workspace Cargo completo para Desktop/Console\n\
           ferro exportar-web <pasta do programa> <pasta>    gera jogo WebAssembly estático para a Web\n\
           ferro executar [--bytecode] <arquivo.fer>          executa um programa na VM\n\
           ferro executar <arquivo.programa | pasta> [--projeto <chave>]\n\
           ferro executar <arquivo.projeto>                   executa um projeto na VM\n\
           ferro depurar [--ponto <linha>]... <arquivo.fer>   depura um programa interativamente\n\
           ferro testar <arquivo.licao> [<arquivo.fer>]        avalia uma lição .licao\n\
           ferro sintaxe                                     mostra uma referência da linguagem Ferro\n\
           ferro ajuda [comando | tópico]                    tópicos: arquivo-ferro-avulso, programa, projeto,\n\
                                                             referencia, bibliotecas, constante-recurso, jogos-e-cli\n\
           ferro --version                                   mostra a versão instalada\n\
         \n\
         Opções da validação:\n\
           -q, --quiet   só mostra arquivos com erro\n\
           -h, --help    mostra esta ajuda\n\
         \n\
         {}",
        env!("CARGO_PKG_VERSION"),
        ferro_rust::programa::rust_run_unavailable_message(
            ferro_projeto::project::ProjectKind::Game
        )
        .expect("jogos ainda não têm exportação Rust")
    );
}

fn print_syntax() {
    println!(
        "Sintaxe Ferro (referência resumida)\n\
         \n\
         funcao inicio() {{\n\
             seja nome: cadeia = \"mundo\";\n\
             escreval(\"Olá, {{nome}}!\");\n\
         }}\n\
         \n\
         Tipos: inteiro, real, logico, caracter, cadeia, vetor<T>, Opcao<T>, Resultado<T, E>.\n\
         Compostos: registro, enum, contrato/implemente.\n\
         Declarações: seja nome = valor; | seja mutavel nome: Tipo = valor;\n\
         Controle: se/senao, enquanto, faca ... enquanto, para, escolha/caso, pare, continue.\n\
         Funções: funcao nome(parametro: Tipo) -> Tipo {{ ... }} (sem retorno: omita -> Tipo)\n\
         Erros: propague Opcao/Resultado com ? ou trate com escolha/caso.\n\
         Bibliotecas padrão: Matematica, Texto, Tipos, Util, Calendario, Arquivos, Json, Internet, Graficos, Teclado, Mouse, Sons.\n\
         Comentários: // linha ou /* bloco */\n\
         Consulte a Ajuda do Ferro Studio para a referência completa."
    );
}

fn collect_files(path: &Path, files: &mut Vec<(PathBuf, bool)>) {
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            collect_files(&path, files);
        } else if (kind.is_file() || (kind.is_symlink() && path.is_file()))
            && (is_ferro_file(&path) || desktop::is_markup_file(&path))
        {
            files.push((path, false));
        }
    }
}

pub(crate) fn read_source(path: &Path) -> std::io::Result<String> {
    let bytes = fs::read(path)?;

    match String::from_utf8(bytes.clone()) {
        Ok(mut text) => {
            if text.starts_with('\u{feff}') {
                text.remove(0);
            }
            Ok(text)
        }
        Err(_) => Ok(bytes.iter().map(|&byte| byte as char).collect()),
    }
}
