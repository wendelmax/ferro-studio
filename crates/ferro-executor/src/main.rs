//! O executor: roda o programa Ferro gravado no próprio executável.

use std::process::ExitCode;

use ferro_vm::{StdIo, Vm};

fn main() -> ExitCode {
    let code = run();
    pause_if_own_console();
    code
}

fn run() -> ExitCode {
    let program = match std::env::current_exe()
        .map_err(|error| format!("Não foi possível localizar o executável: {error}"))
        .and_then(|path| ferro_executor::read_embedded(&path))
    {
        Ok(Some(program)) => program,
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
            return ExitCode::FAILURE;
        }
    };

    let module = match ferro_executor::compile(&program.name, &program.source) {
        Ok(module) => module,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };

    let mut io = StdIo;
    let mut vm = Vm::new(&module, &mut io).with_args(std::env::args().skip(1).collect());
    // Como na IDE: os caminhos relativos de `Arquivos` partem da pasta do programa.
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(std::path::Path::to_path_buf))
    {
        vm = vm.with_working_dir(dir);
    }
    match vm.run() {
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

/// No Windows, aberto com dois cliques, o console fecha assim que o programa
/// termina; espera um Enter para dar tempo de ler a saída.
#[cfg(windows)]
fn pause_if_own_console() {
    unsafe extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    }
    let mut processes = [0u32; 2];
    // SAFETY: o buffer tem `processes.len()` posições, como a função exige.
    let attached = unsafe { GetConsoleProcessList(processes.as_mut_ptr(), processes.len() as u32) };
    if attached == 1 {
        println!();
        println!("Pressione Enter para fechar.");
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
    }
}

#[cfg(not(windows))]
fn pause_if_own_console() {}
