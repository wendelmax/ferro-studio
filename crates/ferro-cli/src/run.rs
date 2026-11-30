//! Subcomando `executar`: análise completa, compilação e execução na VM
//! para programas Ferro (`.fer`) e para um `.programa` (o projeto de partida
//! com as bibliotecas ligadas). Quem usa Graficos, Teclado, Mouse ou Sons
//! roda na janela de jogo (Macroquad), a mesma do executor.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ferro_hir::{Diagnostic, Span};
use ferro_vm::{StdIo, Vm};

const USAGE: &str = "uso: ferro executar [--bytecode] <arquivo.fer>\n       ferro executar [--projeto <chave>] <arquivo.programa | pasta do programa>";

/// O módulo usa a janela gráfica (Graficos, Teclado, Mouse ou Sons)?
fn uses_window(module: &ferro_bytecode::Module) -> bool {
    module.natives.iter().any(|native| {
        matches!(
            native.library.as_str(),
            "FerroGraficos" | "FerroTeclado" | "FerroMouse" | "FerroSons"
        )
    })
}

/// Roda o módulo: no terminal, ou na janela de jogo quando ele a usa.
/// `game_window` é a `<Janela>` de um projeto de jogo.
fn execute(
    module: ferro_bytecode::Module,
    working_dir: Option<PathBuf>,
    game_window: Option<(String, i32, i32)>,
) -> Result<Result<(), ferro_vm::RuntimeError>, String> {
    if !uses_window(&module) {
        let mut io = StdIo;
        let mut vm = Vm::new(&module, &mut io);
        if let Some(dir) = working_dir {
            vm = vm.with_working_dir(dir);
        }
        return Ok(vm.run());
    }
    ferro_executor::grafico::run(move |host, interrupt| {
        let mut io = StdIo;
        let mut vm = Vm::new(&module, &mut io)
            .with_host(host)
            .with_interrupt(interrupt);
        if let Some(dir) = working_dir {
            vm = vm.with_working_dir(dir);
        }
        if let Some((title, width, height)) = game_window {
            vm = vm.with_game_window(title, width, height);
        }
        vm.run()
    })
    // Fechar a janela encerra o programa sem erro.
    .map(|(result, closed)| if closed { Ok(()) } else { result })
}

use crate::{is_ferro_file, read_source, report_unsupported_extension};

pub fn main(args: &[String]) -> ExitCode {
    let (args, program_args) = match args.iter().position(|a| a == "--") {
        Some(at) => (&args[..at], args[at + 1..].to_vec()),
        None => (args, Vec::new()),
    };
    let mut listing = false;
    let mut file = None;
    let mut project = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--bytecode" => listing = true,
            "--projeto" => match rest.next() {
                Some(key) => project = Some(key.as_str()),
                None => {
                    eprintln!("{USAGE}");
                    return ExitCode::FAILURE;
                }
            },
            _ if file.is_none() => file = Some(arg.as_str()),
            other => {
                eprintln!("argumento inesperado: {other}");
                return ExitCode::FAILURE;
            }
        }
    }
    let Some(file) = file else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };

    let path = Path::new(file);
    let programa_dir = if path.is_dir() {
        Some(path.to_path_buf())
    } else if ferro_formatos::kind_of(path, &[ferro_formatos::Kind::Programa]).is_some() {
        Some(
            path.parent()
                .filter(|dir| !dir.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .to_path_buf(),
        )
    } else {
        None
    };
    if let Some(dir) = programa_dir {
        if !program_args.is_empty() {
            eprintln!(
                "{file}: parâmetros de linha de comando ainda não são suportados num programa"
            );
            return ExitCode::FAILURE;
        }
        return run_programa(&dir, project, listing);
    }
    if project.is_some() {
        eprintln!("{file}: --projeto vale para um .programa");
        return ExitCode::FAILURE;
    }
    if !is_ferro_file(path) {
        return report_unsupported_extension(path);
    }
    if !program_args.is_empty() {
        eprintln!(
            "{file}: parâmetros de linha de comando ainda não são suportados em funcao inicio() de .fer"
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

    let program = match ferro_frontend::lower(&source) {
        Ok(program) => program,
        Err(diagnostics) => {
            for diagnostic in diagnostics {
                eprintln!("{}", diagnostic.render(&source, file));
            }
            return ExitCode::FAILURE;
        }
    };
    let module = match ferro_bytecode::compile_ferro(&program) {
        Ok(module) => module,
        Err(error) => {
            let span = Span::new(error.span.start, error.span.end);
            let diagnostic = Diagnostic::error("ferro.compile-error", error.message, span);
            eprintln!("{}", diagnostic.render(&source, file));
            return ExitCode::FAILURE;
        }
    };

    if listing {
        print_listing(&module);
        return ExitCode::SUCCESS;
    }

    // `Arquivos.*` e as imagens e sons partem da pasta do programa.
    let working_dir = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(Path::to_path_buf);
    match execute(module, working_dir, None) {
        Ok(Ok(())) => ExitCode::SUCCESS,
        Ok(Err(error)) => {
            println!();
            let diagnostic = Diagnostic::error("exec.error", error.message, error.span);
            eprintln!("{}", diagnostic.render(&source, file));
            for (function, span) in error.trace.iter().skip(1) {
                let (line, column) = ferro_hir::line_col(&source, span.start);
                eprintln!("  chamado em {function} ({file}:{line}:{column})");
            }
            ExitCode::FAILURE
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// `ferro executar` de um `.programa`: o projeto de partida (ou o de
/// `--projeto`) com as bibliotecas ligadas, a raiz do programa como pasta de
/// trabalho e, num jogo, a `<Janela>` do projeto.
fn run_programa(dir: &Path, project: Option<&str>, listing: bool) -> ExitCode {
    let prepared = match ferro_service::prepare_programa_with(dir, None, project) {
        Ok(Some(prepared)) => prepared,
        Ok(None) => {
            eprintln!("{}: o programa não tem fontes", dir.display());
            return ExitCode::FAILURE;
        }
        Err(diagnostics) => {
            for d in diagnostics {
                match &d.file {
                    Some(file) => eprintln!(
                        "{file}:{}:{}: erro[{}]: {}",
                        d.start.line, d.start.column, d.code, d.message
                    ),
                    None => eprintln!("erro[{}]: {}", d.code, d.message),
                }
                if let Some(help) = &d.help {
                    eprintln!("  ajuda: {help}");
                }
            }
            return ExitCode::FAILURE;
        }
    };
    let sources = prepared.analyzed.sources.clone();
    let render = |diagnostic: &Diagnostic| {
        let (file, text) = sources
            .get(&diagnostic.span.source)
            .cloned()
            .unwrap_or_default();
        diagnostic.render(&text, &file)
    };
    let module = match ferro_bytecode::compile_ferro(&prepared.analyzed.program) {
        Ok(module) => module,
        Err(error) => {
            let diagnostic = Diagnostic::error("ferro.compile-error", error.message, error.span);
            eprintln!("{}", render(&diagnostic));
            return ExitCode::FAILURE;
        }
    };
    if listing {
        print_listing(&module);
        return ExitCode::SUCCESS;
    }
    let root = prepared.programa.root.clone();
    match execute(module, Some(root), prepared.game_window()) {
        Ok(Ok(())) => ExitCode::SUCCESS,
        Ok(Err(error)) => {
            println!();
            let trace = error.trace.clone();
            let diagnostic = Diagnostic::error("exec.error", error.message, error.span);
            eprintln!("{}", render(&diagnostic));
            for (function, span) in trace.iter().skip(1) {
                let (file, text) = sources.get(&span.source).cloned().unwrap_or_default();
                let (line, column) = ferro_hir::line_col(&text, span.start);
                eprintln!("  chamado em {function} ({file}:{line}:{column})");
            }
            ExitCode::FAILURE
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn print_listing(module: &ferro_bytecode::Module) {
    for (index, function) in module.functions.iter().enumerate() {
        println!(
            "#{index} {} (parâmetros: {}, locais: {})",
            function.name,
            function.arity,
            function.locals.len()
        );
        for (ip, op) in function.code.iter().enumerate() {
            println!("  {ip:5}  {op:?}");
        }
        println!();
    }
    if !module.strings.is_empty() {
        println!("cadeias:");
        for (index, text) in module.strings.iter().enumerate() {
            println!("  {index:5}  {text:?}");
        }
    }
}
