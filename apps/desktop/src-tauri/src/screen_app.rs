//! Executar uma tela com o mesmo motor do app gerado: o `ferro-executor`
//! (Slint + VM) como processo filho. A IDE copia o projeto para uma pasta
//! temporária com o que está no editor (mesmo sem salvar), abre a tela pedida
//! e manda a saída de `escreva` e os erros para o console.
//!
//! Sem o executor nesta instalação, a tela não roda (os instaladores sempre
//! o trazem; em desenvolvimento, `cargo build -p ferro-executor`).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::workspace::WorkspaceSession;

static NEXT: AtomicU32 = AtomicU32::new(1);

/// Mensagem quando a instalação não tem o executor do sistema atual.
pub(crate) const MISSING_EXECUTOR: &str = "Esta instalação da IDE não tem o executor (ferro-executor) que roda as telas e os jogos. Reinstale o Ferro Studio; em desenvolvimento, rode `cargo build -p ferro-executor`.";

#[derive(Clone, Serialize)]
struct ScreenOutput {
    label: String,
    text: String,
    error: bool,
}

fn copy_project(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to)
        .map_err(|error| format!("Não foi possível preparar a execução: {error}"))?;
    let entries = std::fs::read_dir(from)
        .map_err(|error| format!("Não foi possível ler o projeto: {error}"))?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if text.starts_with('.') || text == "dist" || text == "target" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            copy_project(&path, &to.join(&name))?;
        } else {
            std::fs::copy(&path, to.join(&name))
                .map_err(|error| format!("Não foi possível preparar a execução: {error}"))?;
        }
    }
    Ok(())
}

/// Lê o fluxo do processo e manda para o console da IDE.
fn forward(app: AppHandle, label: String, mut stream: impl Read + Send + 'static, error: bool) {
    std::thread::spawn(move || {
        let mut buffer = [0u8; 4096];
        let mut pending = Vec::new();
        loop {
            match stream.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(count) => {
                    pending.extend_from_slice(&buffer[..count]);
                    // Só manda texto UTF-8 completo.
                    let valid = match std::str::from_utf8(&pending) {
                        Ok(_) => pending.len(),
                        Err(problem) => problem.valid_up_to(),
                    };
                    if valid > 0 {
                        let text = String::from_utf8_lossy(&pending[..valid]).into_owned();
                        pending.drain(..valid);
                        let _ = app.emit_to(
                            "main",
                            "screen-run:output",
                            ScreenOutput {
                                label: label.clone(),
                                text,
                                error,
                            },
                        );
                    }
                }
            }
        }
    });
}

/// Roda a tela pelo executor. `Ok(None)` quando a instalação não tem o
/// executor.
pub(crate) fn start(
    app: &AppHandle,
    session: &WorkspaceSession,
    design_source: &str,
    code_source: &str,
    workspace_id: &str,
    design_path: &str,
) -> Result<Option<String>, String> {
    let Some(executor) = crate::executables::host_executor(app) else {
        return Ok(None);
    };
    let (folder, manifest) = crate::workspace::screen_project(session, workspace_id, design_path)?;
    let root = std::fs::canonicalize(session.root(workspace_id)?)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let design_abs = root.join(design_path);
    let relative = design_abs
        .strip_prefix(&folder)
        .map_err(|_| "A tela não está na pasta do projeto.".to_string())?
        .to_path_buf();
    let window = ferro_tela::parse(design_source)
        .ok()
        .and_then(|document| document.root.control_name().map(|name| name.value.clone()))
        .ok_or_else(|| "A janela da tela precisa de um `Nome`.".to_string())?;

    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let temp = std::env::temp_dir().join(format!("ferro-ide-{}-{number}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    copy_project(&folder, &temp)?;
    // O que está no editor vale, mesmo sem salvar.
    let write = |path: PathBuf, text: &str| {
        std::fs::write(&path, text)
            .map_err(|error| format!("Não foi possível preparar a execução: {error}"))
    };
    write(temp.join(&relative), design_source)?;
    write(temp.join(relative.with_extension("fer")), code_source)?;
    if manifest.is_none() {
        write(
            temp.join("Tela.projeto"),
            &format!("<Projeto Nome=\"{window}\" Versao=\"0.1.0\" JanelaInicial=\"{window}\" />\n"),
        )?;
    }

    let mut command = Command::new(&executor);
    ferro_executor::remoto::no_console_window(&mut command);
    command
        .arg("--projeto")
        .arg(&temp)
        .arg("--tela")
        .arg(&window)
        .arg("--arquivos")
        .arg(&folder);
    launch(app, &mut command, number, Some(temp))
}

/// O executor valida e prepara seu próprio snapshot do programa inteiro,
/// incluindo bibliotecas e recursos. O manifesto original mantém a raiz
/// de `Arquivos` no programa, e não na cópia nem no projeto filho.
pub(crate) fn start_programa(
    app: &AppHandle,
    path: &Path,
    project: &str,
) -> Result<String, String> {
    ferro_executor::programa::check(path)?;
    let executor = crate::executables::host_executor(app).ok_or(MISSING_EXECUTOR)?;
    let mut command = Command::new(executor);
    ferro_executor::remoto::no_console_window(&mut command);
    command
        .arg("--programa")
        .arg(path)
        .arg("--projeto")
        .arg(project);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    launch(app, &mut command, number, None)?.ok_or_else(|| MISSING_EXECUTOR.into())
}

fn launch(
    app: &AppHandle,
    command: &mut Command,
    number: u32,
    temp: Option<PathBuf>,
) -> Result<Option<String>, String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Não foi possível abrir a tela: {error}"))?;
    let label = format!("screen-app-{number}");
    if let Some(stdout) = child.stdout.take() {
        forward(app.clone(), label.clone(), stdout, false);
    }
    if let Some(stderr) = child.stderr.take() {
        forward(app.clone(), label.clone(), stderr, true);
    }
    let closing_app = app.clone();
    let closing_label = label.clone();
    std::thread::spawn(move || {
        let _ = child.wait();
        if let Some(temp) = temp {
            let _ = std::fs::remove_dir_all(temp);
        }
        let _ = closing_app.emit_to("main", "screen-run:closed", closing_label);
    });
    Ok(Some(label))
}
