//! O executor: roda o programa Ferro gravado no próprio executável. Um
//! programa de console roda no terminal; um projeto com janelas abre a
//! `JanelaInicial` com o Slint.
//!
//! Sem programa gravado, `ferro-executor --projeto <pasta>` roda o projeto da
//! pasta: é como a IDE executa as telas, com o mesmo motor do app gerado.

use std::path::Path;
#[cfg(feature = "janelas")]
use std::path::PathBuf;
use std::process::ExitCode;

use ferro_vm::{StdIo, Vm};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(feature = "janelas")]
    if let [flag, args @ ..] = args.as_slice()
        && flag == "--programa"
    {
        return run_programa_args(args);
    }
    #[cfg(feature = "janelas")]
    if args.first().map(String::as_str) == Some("--projeto") {
        return run_project_args(&args[1..]);
    }
    // A janela gráfica a serviço da IDE, que roda a VM (e o depurador).
    #[cfg(feature = "janelas")]
    if args.first().map(String::as_str) == Some(ferro_executor::remoto::SERVE_FLAG) {
        return report(ferro_executor::grafico::serve_stdio());
    }

    let exe = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("Não foi possível localizar o executável: {error}");
            return ExitCode::FAILURE;
        }
    };
    let package = match ferro_executor::read_package(&exe) {
        Ok(Some(package)) => package,
        Ok(None) => {
            eprintln!(
                "ferro-executor {}: este é o executor do Ferro Studio, sem programa gravado.\n\
                 Gere o executável de um programa .fer na IDE (Compilar → Gerar executável).",
                env!("CARGO_PKG_VERSION")
            );
            return ExitCode::FAILURE;
        }
        Err(message) => {
            eprintln!("{message}");
            pause_if_own_console();
            return ExitCode::FAILURE;
        }
    };
    let exe_dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();

    #[cfg(feature = "janelas")]
    if package.is_programa() {
        hide_own_console();
        return report(ferro_executor::programa::run_package(&package, &exe_dir));
    }

    #[cfg(feature = "janelas")]
    if package.is_window_app() {
        hide_own_console();
        return run_window_app(&package, &exe_dir);
    }

    let code = match package.console_program() {
        Ok(program) => run_console(&program, args, &exe_dir),
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    };
    pause_if_own_console();
    code
}

#[cfg(feature = "janelas")]
fn run_programa_args(args: &[String]) -> ExitCode {
    let (path, project) = match args {
        [path] if !path.starts_with('-') => (Path::new(path), None),
        [path, flag, key]
            if !path.starts_with('-') && flag == "--projeto" && !key.starts_with('-') =>
        {
            (Path::new(path), Some(key.as_str()))
        }
        _ => {
            eprintln!("uso: ferro-executor --programa <arquivo> [--projeto <chave>]");
            return ExitCode::FAILURE;
        }
    };
    let files_dir = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    report(ferro_executor::programa::run(path, project, files_dir))
}

/// `--projeto <pasta> [--tela <Nome>] [--arquivos <pasta>]`: roda o projeto
/// da pasta. `--tela` abre essa tela no lugar da `JanelaInicial`; `--arquivos`
/// é a base do `Arquivos` (a pasta do projeto, quando a IDE roda uma cópia).
#[cfg(feature = "janelas")]
fn run_project_args(args: &[String]) -> ExitCode {
    let usage = "uso: ferro-executor --projeto <pasta> [--tela <Nome>] [--arquivos <pasta>]";
    let Some(dir) = args.first().map(PathBuf::from) else {
        eprintln!("{usage}");
        return ExitCode::FAILURE;
    };
    let mut screen = None;
    let mut files_dir = dir.clone();
    let mut rest = args[1..].iter();
    while let Some(flag) = rest.next() {
        match (flag.as_str(), rest.next()) {
            ("--tela", Some(name)) => screen = Some(name.clone()),
            ("--arquivos", Some(path)) => files_dir = PathBuf::from(path),
            _ => {
                eprintln!("{usage}");
                return ExitCode::FAILURE;
            }
        }
    }
    if has_programa(&dir) {
        return run_game_programa(&dir);
    }
    if is_game_project(&dir) {
        return run_game_project(&dir);
    }
    report(ferro_executor::janela::run_screen(
        &dir,
        screen.as_deref(),
        &files_dir,
    ))
}

#[cfg(feature = "janelas")]
fn report(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// O app com janelas: os arquivos do projeto vão para uma pasta temporária
/// (uma por versão do app), de onde o Slint lê as telas e as imagens.
#[cfg(feature = "janelas")]
fn run_window_app(package: &ferro_executor::Package, exe_dir: &Path) -> ExitCode {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (path, bytes) in &package.files {
        for byte in path.as_bytes().iter().chain(bytes) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    let dir = std::env::temp_dir().join(format!("ferro-app-{hash:016x}"));
    if let Err(message) = package.write_to(&dir) {
        eprintln!("{message}");
        return ExitCode::FAILURE;
    }
    if has_programa(&dir) {
        return run_game_programa(&dir);
    }
    if is_game_project(&dir) {
        return run_game_project(&dir);
    }
    report(ferro_executor::janela::run(&dir, exe_dir))
}

/// A pasta tem um `.programa`?
#[cfg(feature = "janelas")]
fn has_programa(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("programa"))
        })
    })
}

/// Um `.programa` com jogo de partida: o jogo e as bibliotecas ligados, na
/// janela gráfica da `<Janela>`, com a raiz do programa como base dos caminhos.
#[cfg(feature = "janelas")]
fn run_game_programa(dir: &Path) -> ExitCode {
    if let Err(message) = ferro_executor::janela::check_programa(dir) {
        eprintln!("{message}");
        return ExitCode::FAILURE;
    }
    let prepared = match ferro_service::prepare_programa(dir, None) {
        Ok(Some(prepared)) => prepared,
        _ => {
            eprintln!("Não foi possível carregar o programa.");
            return ExitCode::FAILURE;
        }
    };
    let Some((title, width, height)) = prepared.game_window() else {
        eprintln!("O projeto de partida não é um jogo.");
        return ExitCode::FAILURE;
    };
    let module = match ferro_bytecode::compile_ferro(&prepared.analyzed.program) {
        Ok(module) => module,
        Err(error) => {
            eprintln!("{}", error.message);
            return ExitCode::FAILURE;
        }
    };
    let sources = prepared.analyzed.sources.clone();
    let dir = dir.to_path_buf();
    let run = ferro_executor::grafico::run(move |host, interrupt| {
        let mut io = StdIo;
        Vm::new(&module, &mut io)
            .with_working_dir(dir)
            .with_game_window(title, width, height)
            .with_host(host)
            .with_interrupt(interrupt)
            .run()
    });
    match run {
        Ok((_, true)) | Ok((Ok(()), false)) => ExitCode::SUCCESS,
        Ok((Err(error), false)) => {
            println!();
            let (file, text) = sources.get(&error.span.source).cloned().unwrap_or_default();
            let diagnostic = ferro_hir::Diagnostic::error("exec.error", error.message, error.span);
            eprintln!("{}", diagnostic.render(&text, &file));
            ExitCode::FAILURE
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// A pasta tem um `.projeto` com `Tipo="Jogo"`?
#[cfg(feature = "janelas")]
fn is_game_project(dir: &Path) -> bool {
    ferro_executor::janela::load_project(dir).is_ok_and(|project| project.game.is_some())
}

/// Um projeto de jogo: a `Entrada` roda na janela gráfica com a `<Janela>` do
/// manifesto, e os caminhos (`recursos/...`) partem da pasta do projeto.
#[cfg(feature = "janelas")]
fn run_game_project(dir: &Path) -> ExitCode {
    let project = match ferro_executor::janela::load_project(dir) {
        Ok(project) => project,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let Some(game) = project.game else {
        eprintln!("O projeto não é um jogo.");
        return ExitCode::FAILURE;
    };
    let source = match std::fs::read_to_string(dir.join(&game.entry)) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("Não foi possível ler {}: {error}", game.entry);
            return ExitCode::FAILURE;
        }
    };
    let program = ferro_executor::EmbeddedProgram {
        name: game.entry.clone(),
        source,
    };
    let module = match ferro_executor::compile(&program.name, &program.source) {
        Ok(module) => module,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let dir = dir.to_path_buf();
    let window = game.window;
    let run = ferro_executor::grafico::run(move |host, interrupt| {
        let mut io = StdIo;
        Vm::new(&module, &mut io)
            .with_working_dir(dir)
            .with_game_window(window.title, window.width, window.height)
            .with_host(host)
            .with_interrupt(interrupt)
            .run()
    });
    match run {
        Ok((_, true)) => ExitCode::SUCCESS,
        Ok((result, false)) => report_run(&program, result),
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run_console(
    program: &ferro_executor::EmbeddedProgram,
    args: Vec<String>,
    exe_dir: &Path,
) -> ExitCode {
    let module = match ferro_executor::compile(&program.name, &program.source) {
        Ok(module) => module,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    #[cfg(feature = "janelas")]
    if ferro_executor::uses_graphics(&module) {
        return run_graphics(program, module, args, exe_dir);
    }
    let mut io = StdIo;
    // Como na IDE: os caminhos relativos de `Arquivos` partem da pasta do programa.
    let mut vm = Vm::new(&module, &mut io)
        .with_args(args)
        .with_working_dir(exe_dir);
    report_run(program, vm.run())
}

/// Um jogo (Graficos, Teclado, Mouse, Sons): a VM numa thread e a janela
/// gráfica na principal.
#[cfg(feature = "janelas")]
fn run_graphics(
    program: &ferro_executor::EmbeddedProgram,
    module: ferro_bytecode::Module,
    args: Vec<String>,
    exe_dir: &Path,
) -> ExitCode {
    let exe_dir = exe_dir.to_path_buf();
    let run = ferro_executor::grafico::run(move |host, interrupt| {
        let mut io = StdIo;
        Vm::new(&module, &mut io)
            .with_args(args)
            .with_working_dir(exe_dir)
            .with_host(host)
            .with_interrupt(interrupt)
            .run()
    });
    match run {
        // Fechar a janela encerra o jogo: não é um erro.
        Ok((_, true)) => ExitCode::SUCCESS,
        Ok((result, false)) => report_run(program, result),
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn report_run(
    program: &ferro_executor::EmbeddedProgram,
    result: Result<(), ferro_vm::RuntimeError>,
) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            println!();
            let diagnostic = ferro_hir::Diagnostic::error("exec.error", error.message, error.span);
            eprintln!("{}", diagnostic.render(&program.source, &program.name));
            for (function, span) in error.trace.iter().skip(1) {
                let (line, column) = ferro_hir::line_col(&program.source, span.start);
                eprintln!("  chamado em {function} ({}:{line}:{column})", program.name);
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
unsafe extern "system" {
    fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    fn FreeConsole() -> i32;
}

/// Aberto com dois cliques, o Windows cria um console só para este processo.
#[cfg(windows)]
fn own_console() -> bool {
    let mut processes = [0u32; 2];
    // SAFETY: o buffer tem `processes.len()` posições, como a função exige.
    let attached = unsafe { GetConsoleProcessList(processes.as_mut_ptr(), processes.len() as u32) };
    attached == 1
}

/// No Windows, aberto com dois cliques, o console fecha assim que o programa
/// termina; espera um Enter para dar tempo de ler a saída.
#[cfg(windows)]
fn pause_if_own_console() {
    if own_console() {
        println!();
        println!("Pressione Enter para fechar.");
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
    }
}

/// Um app com janelas aberto com dois cliques não precisa do console preto.
#[cfg(all(windows, feature = "janelas"))]
fn hide_own_console() {
    if own_console() {
        // SAFETY: só desliga o processo do console que ele mesmo ganhou.
        unsafe { FreeConsole() };
    }
}

#[cfg(not(windows))]
fn pause_if_own_console() {}

#[cfg(all(not(windows), feature = "janelas"))]
fn hide_own_console() {}
