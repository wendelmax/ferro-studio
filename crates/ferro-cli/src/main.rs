mod debug;
mod desktop;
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
            ferro_formatos::describe_alternatives(&[Kind::Source, Kind::Design, Kind::Manifest])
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
        Some("executar") => return run::main(&args[1..]),
        Some("depurar") => return debug::main(&args[1..]),
        Some("formatar") => return format_command(&args[1..]),
        Some("novo") => return new_command(&args[1..]),
        Some("exportar-rust") => return export_rust_command(&args[1..]),
        Some("exportar-cargo") => return export_cargo_command(&args[1..]),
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

    let mut files: Vec<PathBuf> = Vec::new();
    for path in paths {
        if !path.is_dir() && !is_ferro_file(&path) && !desktop::is_markup_file(&path) {
            return report_unsupported_extension(&path);
        }
        collect_files(&path, &mut files);
    }

    if files.is_empty() {
        eprintln!(
            "nenhum arquivo {} encontrado",
            ferro_formatos::describe_alternatives(&[Kind::Source, Kind::Design, Kind::Manifest])
        );
        return ExitCode::FAILURE;
    }

    let mut total = 0usize;
    let mut failed = 0usize;
    let mut total_errors = 0usize;
    let mut total_warnings = 0usize;

    // Os arquivos de um `.programa` são validados juntos: referências,
    // bibliotecas ligadas e constantes de recurso.
    let mut programas: Vec<PathBuf> = Vec::new();
    files.retain(|file| {
        let root = file.parent().and_then(|dir| {
            ferro_service::programa_root_of(if dir.as_os_str().is_empty() {
                Path::new(".")
            } else {
                dir
            })
        });
        match root {
            Some(root) => {
                if !programas.contains(&root) {
                    programas.push(root);
                }
                false
            }
            None => true,
        }
    });
    for root in &programas {
        total += 1;
        let diagnostics = match ferro_service::prepare_programa(root, None) {
            Ok(_) => Vec::new(),
            Err(diagnostics) => diagnostics,
        };
        let errors = diagnostics
            .iter()
            .filter(|d| matches!(d.severity, ferro_service::Level::Error))
            .count();
        total_errors += errors;
        total_warnings += diagnostics.len() - errors;
        let shown = root.display();
        if errors > 0 {
            failed += 1;
            println!("{shown} (programa): {errors} erro(s)");
            for d in &diagnostics {
                let file = d.file.as_deref().unwrap_or("");
                println!(
                    "  {}/{file}:{}:{}: {}[{}]: {}",
                    shown,
                    d.start.line,
                    d.start.column,
                    if matches!(d.severity, ferro_service::Level::Error) {
                        "erro"
                    } else {
                        "aviso"
                    },
                    d.code,
                    d.message
                );
                if let Some(help) = &d.help {
                    println!("  ajuda: {help}");
                }
            }
        } else if !quiet {
            println!("{shown} (programa): ok");
        }
    }

    for file in files {
        total += 1;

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
    if args.len() != 1 || args[0] == "-h" || args[0] == "--help" {
        eprintln!(
            "uso: ferro novo <arquivo.fer>\n     ferro novo --desktop <pasta> [--nome \"Nome do aplicativo\"] [--exemplo contador]\n     ferro novo --jogo <pasta> [--nome \"Nome do jogo\"]"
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
        eprintln!("uso: ferro ajuda [comando]");
        return ExitCode::FAILURE;
    }
    let usage = match args[0].as_str() {
        "valida" | "validar" => "uso: ferro valida [--quiet] [<arquivo.fer | diretório>...]",
        "executar" => {
            "uso: ferro executar [--bytecode] <arquivo.fer | arquivo.programa | pasta> [--projeto <chave>]"
        }
        "depurar" => "uso: ferro depurar [--ponto <linha>]... <arquivo.fer>",
        "novo" => {
            "uso: ferro novo <arquivo.fer> | --desktop <pasta> [--nome <nome>] | --jogo <pasta> [--nome <nome>]"
        }
        "formatar" => "uso: ferro formatar [--check] <arquivo.fer | .design | .projeto>",
        "exportar-rust" => "uso: ferro exportar-rust <arquivo.fer>",
        "exportar-cargo" => {
            "uso: ferro exportar-cargo <arquivo.fer | tela.design | pasta do .programa> <pasta>"
        }
        "sintaxe" => "uso: ferro sintaxe",
        "ajuda" | "--help" | "-h" => "uso: ferro ajuda [comando]",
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
        eprintln!("uso: ferro formatar [--check] <arquivo.fer | .design | .projeto>");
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
            "uso: ferro exportar-cargo <arquivo.fer|tela.design|pasta do .programa> <pasta-destino>"
        );
        return ExitCode::FAILURE;
    }
    let file = &args[0];
    let target_dir = Path::new(&args[1]);
    let path = Path::new(file);
    if ferro_formatos::kind_of(path, &[Kind::Design]).is_some() {
        return export_screen_command(path, target_dir);
    }
    // Um jogo: a pasta (ou o arquivo) de um `.programa` com jogo de partida.
    let programa_dir = if path.is_dir() {
        Some(path.to_path_buf())
    } else if ferro_formatos::kind_of(path, &[Kind::Programa]).is_some() {
        path.parent().map(Path::to_path_buf)
    } else {
        None
    };
    if let Some(dir) = programa_dir {
        return export_game_command(&dir, target_dir);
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
    let folder = ferro_tela::project::project_folder_of(design_path);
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
           ferro valida [<arquivo | diretório>...]            valida; sem caminho usa a pasta atual\n\
           ferro novo <arquivo.fer>                           cria um modelo .fer\n\
           ferro novo --desktop <pasta> [--nome <nome>]       cria um projeto desktop\n\
           ferro novo --desktop <pasta> --exemplo contador    cria o projeto de exemplo\n\
           ferro novo --jogo <pasta> [--nome <nome>]          cria um projeto de jogo 2D\n\
           ferro formatar [--check] <arquivo>                 formata .fer, .design ou .projeto\n\
           ferro exportar-rust <arquivo.fer>                  imprime o Rust gerado\n\
           ferro exportar-cargo <arquivo.fer> <pasta>         gera um projeto Cargo pronto\n\
           ferro exportar-cargo <tela.design> <pasta>         gera um projeto Cargo com a tela em Slint\n\
           ferro exportar-cargo <pasta do .programa> <pasta>  gera um jogo Rust com Macroquad\n\
           ferro executar [--bytecode] <arquivo.fer>          executa um programa na VM\n\
           ferro executar <pasta do .programa>               executa o projeto de partida do programa\n\
           ferro depurar [--ponto <linha>]... <arquivo.fer>   depura um programa interativamente\n\
           ferro sintaxe                                     mostra uma referência da linguagem Ferro\n\
           ferro --version                                   mostra a versão instalada\n\
         \n\
         Opções da validação:\n\
           -q, --quiet   só mostra arquivos com erro\n\
           -h, --help    mostra esta ajuda",
        env!("CARGO_PKG_VERSION")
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
         Tipos: inteiro, real, logico, caracter, cadeia, vetor<T> e vazio.\n\
         Declarações: seja nome = valor; | seja mutavel nome: Tipo = valor;\n\
         Controle: se/senao, enquanto, para, escolha/caso, pare, continue.\n\
         Funções: funcao nome(parametro: Tipo) -> Tipo {{ ... }}\n\
         Comentários: // linha ou /* bloco */\n\
         Consulte a Ajuda do Ferro Studio para a referência completa."
    );
}

fn collect_files(path: &Path, files: &mut Vec<PathBuf>) {
    if path.is_dir() {
        let Ok(entries) = fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten() {
            collect_files(&entry.path(), files);
        }
    } else if is_ferro_file(path) || desktop::is_markup_file(path) {
        files.push(path.to_path_buf());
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
