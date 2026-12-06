use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use crate::{Position, SourceMapQuality, position::LineIndex};
use ferro_rust::{GeneratedRust, SourceMapQuality as RustSourceMapQuality, SourceMapSegment};

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(1);
const MAX_SOURCE_BYTES: usize = 1_048_576;
const MAX_RUST_ARGUMENT_BYTES: usize = 64 * 1024;
const MAX_WINDOWS_RUST_ARGUMENT_BYTES: usize = 8 * 1024;
const MAX_RUNTIME_OUTPUT_BYTES: usize = 1_048_576;
const MAX_RUNTIME_INPUT_LINE_BYTES: usize = 1_048_576;
pub(crate) const RUNTIME_LIMIT: Duration = Duration::from_secs(3);
pub(crate) const COMPILATION_LIMIT: Duration = Duration::from_secs(20);
const RUST_SOURCE_CHECK_LIMIT: Duration = Duration::from_secs(5);
const RUSTFMT_LIMIT: Duration = Duration::from_secs(5);
const STRING_BUDGET_EXIT_CODE: i32 = 78;

type InputHandler<'a> = dyn FnMut(&str) -> Result<String, String> + 'a;
type OutputHandler<'a> = dyn FnMut(&str) + 'a;

/// Erro tipado na execução, verificação ou formatação via toolchain Rust/Ferro.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ToolchainError {
    #[error("Não foi possível proteger os arquivos temporários: {reason}")]
    ProtectTempDir { reason: String },
    #[error("Não foi possível criar a pasta temporária: {reason}")]
    CreateTempDir { reason: String },
    #[error("Não foi possível reservar uma pasta temporária para a execução.")]
    TempDirExhausted,
    #[error("O arquivo {kind} excede o limite de 1 MiB para {action}.")]
    SourceTooLarge {
        kind: &'static str,
        action: &'static str,
    },
    #[error("Rustc não foi encontrado. Instale a toolchain Rust para executar `{target}`.")]
    RustcNotFound { target: &'static str },
    #[error("rustfmt não foi encontrado. Instale com `rustup component add rustfmt`.")]
    RustfmtNotFound,
    #[error("Não foi possível {action}: {reason}")]
    TempWrite {
        action: &'static str,
        reason: String,
    },
    #[error("Não foi possível iniciar {tool}: {reason}")]
    SpawnTool { tool: &'static str, reason: String },
    #[error("A análise Rust excedeu o limite de 5 segundos.")]
    CheckTimedOut,
    #[error("A saída da análise Rust excedeu o limite de 1 MiB.")]
    CheckOutputLimit,
    #[error("A análise Rust foi interrompida.")]
    CheckInterrupted,
    #[error("rustc encerrou a análise sem fornecer diagnósticos.")]
    CheckNoDiagnostics,
    #[error("rustfmt excedeu o limite de 5 segundos.")]
    FormatTimedOut,
    #[error("A saída do rustfmt excedeu o limite de 1 MiB.")]
    FormatOutputLimit,
    #[error("A formatação Rust foi interrompida.")]
    FormatInterrupted,
    #[error("{0}")]
    FormatFailed(String),
    #[error("rustfmt retornou texto que não é UTF-8 válido.")]
    FormatInvalidUtf8,
    #[error("{0}")]
    FerroExport(String),
    #[error("O programa Rust aceita no máximo 256 argumentos.")]
    TooManyArguments,
    #[error("Argumentos Rust não podem conter NUL.")]
    ArgumentContainsNul,
    #[error("Os argumentos Rust excedem o limite total de {max_kib} KiB.")]
    ArgumentsTooLarge { max_kib: usize },
    #[error("{0}")]
    UnsupportedLimitReason(&'static str),
    #[error("Cancelamento inesperado no executor Ferro.")]
    UnexpectedCancel,
    #[error("{stream} do processo não foi capturado")]
    MissingPipe { stream: &'static str },
    #[error("{0}")]
    InputCallback(String),
    #[error("A entrada excede o limite de 1 MiB por linha.")]
    InputTooLong,
    #[error("O canal de entrada do programa não está disponível.")]
    InputUnavailable,
    #[error("Não foi possível enviar a entrada: {reason}")]
    SendInput { reason: String },
    #[error("Não foi possível recolher o processo: {reason}")]
    WaitProcess { reason: String },
    #[error("Não foi possível acompanhar o processo: {reason}")]
    PollProcess { reason: String },
    #[error("A captura de {stream} falhou inesperadamente.")]
    CaptureOutput { stream: &'static str },
    #[error("Não foi possível capturar a saída do processo: {reason}")]
    PipeRead { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum FerroRustRunResult {
    Executed {
        stdout: String,
        stderr: String,
        exit_code: Option<i32>,
    },
    CompileError {
        diagnostics: Vec<FerroRustCompileDiagnostic>,
        stderr: String,
    },
    CompileLimit {
        stderr: String,
        reason: RustSourceLimitReason,
    },
    RuntimeLimit {
        stdout: String,
        stderr: String,
        reason: FerroRustRuntimeLimitReason,
    },
    Cancelled {
        phase: FerroRustRunPhase,
        stdout: String,
        stderr: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FerroRustRunPhase {
    Compilation,
    Runtime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FerroRustRuntimeLimitReason {
    Time,
    Output,
    StringMemory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RustSourceRunResult {
    Executed {
        stdout: String,
        stderr: String,
        exit_code: Option<i32>,
    },
    CompileError {
        diagnostics: Vec<RustSourceCompileDiagnostic>,
        stderr: String,
    },
    CompileLimit {
        stderr: String,
        reason: RustSourceLimitReason,
    },
    RuntimeLimit {
        stdout: String,
        stderr: String,
        reason: RustSourceLimitReason,
    },
    Cancelled {
        phase: RustSourceRunPhase,
        stdout: String,
        stderr: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RustSourceRunPhase {
    Compilation,
    Runtime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RustSourceLimitReason {
    Time,
    Output,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RustSourceCompileDiagnostic {
    pub severity: String,
    pub code: Option<String>,
    pub message: String,
    pub rendered: Option<String>,
    pub start: Position,
    pub end: Position,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProcessLimitReason {
    Time,
    Output,
    StringMemory,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FerroRustCompileDiagnostic {
    pub severity: String,
    pub code: Option<String>,
    pub message: String,
    pub rendered: Option<String>,
    pub generated_start: Option<Position>,
    pub generated_end: Option<Position>,
    pub source_start: Option<Position>,
    pub source_end: Option<Position>,
    pub quality: SourceMapQuality,
}

struct TemporaryDirectory(PathBuf);

impl TemporaryDirectory {
    fn create() -> Result<Self, ToolchainError> {
        let root = std::env::temp_dir();
        for _ in 0..32 {
            let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
            let path = root.join(format!("ferro-rust-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).map_err(
                            |error| {
                                let _ = fs::remove_dir(&path);
                                ToolchainError::ProtectTempDir {
                                    reason: error.to_string(),
                                }
                            },
                        )?;
                    }
                    return Ok(Self(path));
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => {
                    return Err(ToolchainError::CreateTempDir {
                        reason: error.to_string(),
                    });
                }
            }
        }
        Err(ToolchainError::TempDirExhausted)
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn rust_toolchain_available() -> bool {
    Command::new("rustc")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

/// Analisa um arquivo Rust isolado com rustc sem executar o programa.
pub fn check_rust_source(source: &str) -> Result<Vec<RustSourceCompileDiagnostic>, ToolchainError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(ToolchainError::SourceTooLarge {
            kind: "Rust",
            action: "análise",
        });
    }
    let temporary = TemporaryDirectory::create()?;
    let source_path = temporary.0.join("buffer.rs");
    fs::write(&source_path, source).map_err(|error| ToolchainError::TempWrite {
        action: "preparar a fonte Rust temporária",
        reason: error.to_string(),
    })?;

    let mut command = Command::new("rustc");
    configure_process_tree(&mut command);
    let child = command
        .arg("--edition=2021")
        .arg("--crate-type=lib")
        .arg("--crate-name=ferro_editor_check")
        .arg("--error-format=json")
        .arg("--emit=metadata")
        .arg("--out-dir")
        .arg(&temporary.0)
        .arg(&source_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| ToolchainError::SpawnTool {
            tool: "rustc; instale a toolchain Rust",
            reason: error.to_string(),
        })?;
    let output = supervise(child, RUST_SOURCE_CHECK_LIMIT, None)?;
    if let Some(reason) = output.limit {
        return Err(match reason {
            ProcessLimitReason::Time => ToolchainError::CheckTimedOut,
            ProcessLimitReason::Output => ToolchainError::CheckOutputLimit,
            ProcessLimitReason::StringMemory | ProcessLimitReason::Cancelled => {
                ToolchainError::CheckInterrupted
            }
        });
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    let diagnostics = parse_rust_source_diagnostics(&stderr, source);
    if output.status == Some(0) || !diagnostics.is_empty() {
        Ok(diagnostics)
    } else {
        Err(ToolchainError::CheckNoDiagnostics)
    }
}

/// Retorna se o formatador oficial de Rust está instalado e pode ser iniciado.
pub fn rustfmt_available() -> bool {
    Command::new("rustfmt")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

/// Formata uma fonte Rust 2021 isolada sem alterar arquivos do usuário.
pub fn format_rust_source(source: &str) -> Result<String, ToolchainError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(ToolchainError::SourceTooLarge {
            kind: "Rust",
            action: "formatação",
        });
    }
    if !rustfmt_available() {
        return Err(ToolchainError::RustfmtNotFound);
    }

    let temporary = TemporaryDirectory::create()?;
    let source_path = temporary.0.join("buffer.rs");
    let config_path = temporary.0.join("rustfmt.toml");
    fs::write(&source_path, source).map_err(|error| ToolchainError::TempWrite {
        action: "preparar a fonte Rust temporária",
        reason: error.to_string(),
    })?;
    fs::write(&config_path, "").map_err(|error| ToolchainError::TempWrite {
        action: "preparar a configuração do rustfmt",
        reason: error.to_string(),
    })?;

    let mut command = Command::new("rustfmt");
    configure_process_tree(&mut command);
    let child = command
        .arg("--quiet")
        .arg("--emit")
        .arg("stdout")
        .arg("--edition")
        .arg("2021")
        .arg("--config-path")
        .arg(&config_path)
        .arg(&source_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| ToolchainError::SpawnTool {
            tool: "rustfmt",
            reason: error.to_string(),
        })?;
    let output = supervise(child, RUSTFMT_LIMIT, None)?;
    if let Some(reason) = output.limit {
        return Err(match reason {
            ProcessLimitReason::Time => ToolchainError::FormatTimedOut,
            ProcessLimitReason::Output => ToolchainError::FormatOutputLimit,
            ProcessLimitReason::StringMemory | ProcessLimitReason::Cancelled => {
                ToolchainError::FormatInterrupted
            }
        });
    }
    if output.status != Some(0) {
        let diagnostic = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(ToolchainError::FormatFailed(if diagnostic.is_empty() {
            "rustfmt não conseguiu formatar o arquivo Rust.".into()
        } else {
            format!("rustfmt não conseguiu formatar o arquivo Rust: {diagnostic}")
        }));
    }
    let formatted =
        String::from_utf8(output.stdout).map_err(|_| ToolchainError::FormatInvalidUtf8)?;
    Ok(formatted.replace("\r\n", "\n"))
}

/// Compila e executa apenas o Rust gerado pelo subset validado de Ferro.
pub fn run_ferro_rs(source: &str) -> Result<FerroRustRunResult, ToolchainError> {
    let cancel = AtomicBool::new(false);
    run_ferro_rs_with_cancel(source, &cancel)
}

/// Compila e executa Ferro observando um token de cancelamento.
pub fn run_ferro_rs_with_cancel(
    source: &str,
    cancel: &AtomicBool,
) -> Result<FerroRustRunResult, ToolchainError> {
    run_ferro_rs_internal(source, cancel, None, None)
}

/// Compila e executa Ferro, encaminhando pedidos de leia e saída anterior ao pedido.
pub fn run_ferro_rs_with_io<I, O>(
    source: &str,
    cancel: &AtomicBool,
    mut on_input: I,
    mut on_output: O,
) -> Result<FerroRustRunResult, ToolchainError>
where
    I: FnMut(&str) -> Result<String, String>,
    O: FnMut(&str),
{
    run_ferro_rs_internal(source, cancel, Some(&mut on_input), Some(&mut on_output))
}

fn run_ferro_rs_internal(
    source: &str,
    cancel: &AtomicBool,
    on_input: Option<&mut InputHandler<'_>>,
    on_output: Option<&mut OutputHandler<'_>>,
) -> Result<FerroRustRunResult, ToolchainError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(ToolchainError::SourceTooLarge {
            kind: "Ferro",
            action: "compilação",
        });
    }
    if !rust_toolchain_available() {
        return Err(ToolchainError::RustcNotFound { target: ".fer" });
    }
    let generated = ferro_rust::export_ferro_rs_with_map(source).map_err(|diagnostics| {
        ToolchainError::FerroExport(diagnostics.first().map_or_else(
            || "Corrija os erros do Ferro antes de executar.".to_string(),
            |diagnostic| {
                let index = LineIndex::new(source);
                let diagnostic = crate::describe(&index, diagnostic);
                format!(
                    "{} (linha {}, coluna {}).",
                    diagnostic.message, diagnostic.start.line, diagnostic.start.column
                )
            },
        ))
    })?;

    compile_and_run_generated(&generated, source, Some(cancel), on_input, on_output)
}

/// Compiles and runs one standalone Rust 2021 source file with fixed rustc arguments.
pub fn run_rust_source(source: &str) -> Result<RustSourceRunResult, ToolchainError> {
    let cancel = AtomicBool::new(false);
    run_rust_source_with_cancel(source, &cancel)
}

/// Compila e executa uma fonte Rust, observando o sinal de cancelamento entre ciclos do supervisor.
pub fn run_rust_source_with_cancel(
    source: &str,
    cancel: &AtomicBool,
) -> Result<RustSourceRunResult, ToolchainError> {
    run_rust_source_with_args_and_cancel(source, &[], cancel)
}

/// Compila e executa Rust com argumentos de processo validados, sem shell.
pub fn run_rust_source_with_args_and_cancel(
    source: &str,
    args: &[String],
    cancel: &AtomicBool,
) -> Result<RustSourceRunResult, ToolchainError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(ToolchainError::SourceTooLarge {
            kind: "Rust",
            action: "compilação",
        });
    }
    validate_rust_arguments(args)?;
    if !rust_toolchain_available() {
        return Err(ToolchainError::RustcNotFound { target: ".rs" });
    }

    let temporary = TemporaryDirectory::create()?;
    let source_path = temporary.0.join("program.rs");
    let executable_path = temporary.0.join(if cfg!(windows) {
        "program.exe"
    } else {
        "program"
    });
    fs::write(&source_path, source).map_err(|error| ToolchainError::TempWrite {
        action: "gravar o Rust temporário",
        reason: error.to_string(),
    })?;

    let mut compiler = Command::new("rustc");
    configure_process_tree(&mut compiler);
    let compilation = compiler
        .arg("--edition=2021")
        .arg("--error-format=json")
        .arg("--crate-name=ferro_student")
        .arg(&source_path)
        .arg("-o")
        .arg(&executable_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| ToolchainError::SpawnTool {
            tool: "rustc",
            reason: error.to_string(),
        })?;
    let compilation = supervise(compilation, COMPILATION_LIMIT, Some(cancel))?;
    let compile_stdout = String::from_utf8_lossy(&compilation.stdout).into_owned();
    let compile_stderr = String::from_utf8_lossy(&compilation.stderr).into_owned();
    if let Some(reason) = compilation.limit {
        if reason == ProcessLimitReason::Cancelled {
            return Ok(RustSourceRunResult::Cancelled {
                phase: RustSourceRunPhase::Compilation,
                stdout: compile_stdout,
                stderr: compile_stderr,
            });
        }
        return Ok(RustSourceRunResult::CompileLimit {
            stderr: if compile_stdout.is_empty() {
                compile_stderr
            } else {
                format!("{compile_stdout}{compile_stderr}")
            },
            reason: source_limit_reason(reason)?,
        });
    }
    if compilation.status != Some(0) {
        let diagnostics = parse_rust_source_diagnostics(&compile_stderr, source);
        return Ok(RustSourceRunResult::CompileError {
            diagnostics,
            stderr: compile_stderr,
        });
    }

    let mut executable = Command::new(&executable_path);
    configure_process_tree(&mut executable);
    let execution = executable
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| ToolchainError::SpawnTool {
            tool: "o programa Rust",
            reason: error.to_string(),
        })?;
    let execution = supervise(execution, RUNTIME_LIMIT, Some(cancel))?;
    let stdout = String::from_utf8_lossy(&execution.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&execution.stderr).into_owned();
    if let Some(reason) = execution.limit {
        if reason == ProcessLimitReason::Cancelled {
            return Ok(RustSourceRunResult::Cancelled {
                phase: RustSourceRunPhase::Runtime,
                stdout,
                stderr,
            });
        }
        return Ok(RustSourceRunResult::RuntimeLimit {
            stdout,
            stderr,
            reason: source_limit_reason(reason)?,
        });
    }
    Ok(RustSourceRunResult::Executed {
        stdout,
        stderr: if compile_stderr.is_empty() {
            stderr
        } else {
            format!("{compile_stderr}{stderr}")
        },
        exit_code: execution.status,
    })
}

pub(crate) fn validate_rust_arguments(args: &[String]) -> Result<(), ToolchainError> {
    let max_bytes = if cfg!(windows) {
        MAX_WINDOWS_RUST_ARGUMENT_BYTES
    } else {
        MAX_RUST_ARGUMENT_BYTES
    };
    validate_rust_arguments_with_limit(args, max_bytes)
}

fn validate_rust_arguments_with_limit(
    args: &[String],
    max_bytes: usize,
) -> Result<(), ToolchainError> {
    if args.len() > 256 {
        return Err(ToolchainError::TooManyArguments);
    }
    if args.iter().any(|arg| arg.contains('\0')) {
        return Err(ToolchainError::ArgumentContainsNul);
    }
    let argument_bytes = args.iter().fold(0usize, |total, argument| {
        total.saturating_add(argument.len())
    });
    if argument_bytes > max_bytes {
        return Err(ToolchainError::ArgumentsTooLarge {
            max_kib: max_bytes / 1024,
        });
    }
    Ok(())
}

fn source_limit_reason(
    reason: ProcessLimitReason,
) -> Result<RustSourceLimitReason, ToolchainError> {
    match reason {
        ProcessLimitReason::Time => Ok(RustSourceLimitReason::Time),
        ProcessLimitReason::Output => Ok(RustSourceLimitReason::Output),
        ProcessLimitReason::StringMemory => Err(ToolchainError::UnsupportedLimitReason(
            "Limite de memória exclusivo do Ferro.",
        )),
        ProcessLimitReason::Cancelled => Err(ToolchainError::UnsupportedLimitReason(
            "Cancelamento não é limite de execução.",
        )),
    }
}

fn compile_and_run_generated(
    generated: &GeneratedRust,
    source: &str,
    cancel: Option<&AtomicBool>,
    on_input: Option<&mut InputHandler<'_>>,
    on_output: Option<&mut OutputHandler<'_>>,
) -> Result<FerroRustRunResult, ToolchainError> {
    let temporary = TemporaryDirectory::create()?;
    let source_path = temporary.0.join("program.rs");
    let executable_path = temporary.0.join(if cfg!(windows) {
        "program.exe"
    } else {
        "program"
    });
    fs::write(&source_path, &generated.code).map_err(|error| ToolchainError::TempWrite {
        action: "gravar o Rust temporário",
        reason: error.to_string(),
    })?;

    let mut compiler = Command::new("rustc");
    configure_process_tree(&mut compiler);
    let compilation = compiler
        .arg("--edition=2021")
        .arg("--error-format=json")
        .arg("--crate-name=ferro_rs_program")
        .arg(&source_path)
        .arg("-o")
        .arg(&executable_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| ToolchainError::SpawnTool {
            tool: "rustc",
            reason: error.to_string(),
        })?;
    let compilation = supervise(compilation, COMPILATION_LIMIT, cancel)?;
    let compile_stdout = String::from_utf8_lossy(&compilation.stdout).into_owned();
    let compile_stderr = String::from_utf8_lossy(&compilation.stderr).into_owned();
    if let Some(reason) = compilation.limit {
        if reason == ProcessLimitReason::Cancelled {
            return Ok(FerroRustRunResult::Cancelled {
                phase: FerroRustRunPhase::Compilation,
                stdout: compile_stdout,
                stderr: compile_stderr,
            });
        }
        let reason = source_limit_reason(reason)?;
        return Ok(FerroRustRunResult::CompileLimit {
            stderr: if compile_stdout.is_empty() {
                compile_stderr
            } else {
                format!("{compile_stdout}{compile_stderr}")
            },
            reason,
        });
    }
    if compilation.status != Some(0) {
        let stderr = compile_stderr;
        let diagnostics =
            parse_rustc_diagnostics(&stderr, &generated.code, source, &generated.mappings);
        return Ok(FerroRustRunResult::CompileError {
            diagnostics,
            stderr,
        });
    }

    let mut executable = Command::new(&executable_path);
    configure_process_tree(&mut executable);
    if on_input.is_some() {
        executable
            .env("FERRO_STUDIO_INPUT_PROTOCOL", "1")
            .stdin(Stdio::piped());
    }
    let execution = executable
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| ToolchainError::SpawnTool {
            tool: "o programa compilado",
            reason: error.to_string(),
        })?;
    let execution = supervise_with_io(execution, RUNTIME_LIMIT, cancel, on_input, on_output)?;
    let stdout = String::from_utf8_lossy(&execution.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&execution.stderr).into_owned();
    if let Some(reason) = execution.limit {
        if reason == ProcessLimitReason::Cancelled {
            return Ok(FerroRustRunResult::Cancelled {
                phase: FerroRustRunPhase::Runtime,
                stdout,
                stderr,
            });
        }
        return Ok(FerroRustRunResult::RuntimeLimit {
            stdout,
            stderr,
            reason: match reason {
                ProcessLimitReason::Time => FerroRustRuntimeLimitReason::Time,
                ProcessLimitReason::Output => FerroRustRuntimeLimitReason::Output,
                ProcessLimitReason::StringMemory => FerroRustRuntimeLimitReason::StringMemory,
                ProcessLimitReason::Cancelled => {
                    return Err(ToolchainError::UnexpectedCancel);
                }
            },
        });
    }
    Ok(FerroRustRunResult::Executed {
        stdout,
        stderr,
        exit_code: execution.status,
    })
}

pub(crate) struct SupervisedOutput {
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
    pub(crate) status: Option<i32>,
    pub(crate) limit: Option<ProcessLimitReason>,
}

enum ProcessMessage {
    Output(bool, Vec<u8>),
    InputRequest(String),
}

#[cfg(unix)]
pub(crate) fn configure_process_tree(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

#[cfg(not(unix))]
pub(crate) fn configure_process_tree(_command: &mut Command) {}

#[cfg(unix)]
struct ProcessTreeSupervisor;

#[cfg(unix)]
impl ProcessTreeSupervisor {
    fn new(_child: &Child) -> Self {
        Self
    }

    fn terminate(&self, child: &mut Child) {
        let process_group = -(child.id() as i32);
        // SAFETY: the child was started in its own process group above; a negative
        // PID targets only that group and SIGKILL cannot invoke user code.
        unsafe {
            libc::kill(process_group, libc::SIGKILL);
        }
        let _ = child.kill();
    }
}

#[cfg(windows)]
struct WindowsProcessJob(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl WindowsProcessJob {
    fn assign(child: &Child) -> Option<Self> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW};

        // SAFETY: null security attributes/name are valid and the returned job
        // handle is checked before any subsequent Windows API call.
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() {
            return None;
        }
        // SAFETY: child exposes a live process handle; the job handle is valid.
        let assigned = unsafe { AssignProcessToJobObject(handle, child.as_raw_handle() as _) };
        if assigned == 0 {
            // SAFETY: this function owns the valid handle returned above.
            unsafe { windows_sys::Win32::Foundation::CloseHandle(handle) };
            return None;
        }
        Some(Self(handle))
    }

    fn terminate(&self) -> bool {
        // SAFETY: this object owns a valid job handle until Drop.
        unsafe { windows_sys::Win32::System::JobObjects::TerminateJobObject(self.0, 1) != 0 }
    }
}

#[cfg(windows)]
impl Drop for WindowsProcessJob {
    fn drop(&mut self) {
        self.terminate();
        // SAFETY: this object owns the handle returned by CreateJobObjectW.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

#[cfg(windows)]
struct ProcessTreeSupervisor(Option<WindowsProcessJob>);

#[cfg(windows)]
impl ProcessTreeSupervisor {
    fn new(child: &Child) -> Self {
        Self(WindowsProcessJob::assign(child))
    }

    fn terminate(&self, child: &mut Child) {
        use std::os::windows::ffi::OsStringExt;
        if self.0.as_ref().is_some_and(WindowsProcessJob::terminate) {
            let _ = child.kill();
            return;
        }
        let mut system_directory = [0u16; 512];
        // SAFETY: the buffer is writable and its length matches the provided capacity.
        let length = unsafe {
            windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(
                system_directory.as_mut_ptr(),
                system_directory.len() as u32,
            )
        } as usize;
        let directory = (length > 0 && length < system_directory.len())
            .then(|| std::ffi::OsString::from_wide(&system_directory[..length]));
        let directory = directory.or_else(|| std::env::var_os("SystemRoot"));
        if let Some(directory) = directory {
            let mut taskkill = std::path::PathBuf::from(directory);
            if taskkill.file_name() != Some(std::ffi::OsStr::new("System32")) {
                taskkill.push("System32");
            }
            taskkill.push("taskkill.exe");
            let _ = Command::new(taskkill)
                .args(["/T", "/F", "/PID"])
                .arg(child.id().to_string())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        let _ = child.kill();
    }
}

#[cfg(not(any(unix, windows)))]
struct ProcessTreeSupervisor;

#[cfg(not(any(unix, windows)))]
impl ProcessTreeSupervisor {
    fn new(_child: &Child) -> Self {
        Self
    }

    fn terminate(&self, child: &mut Child) {
        let _ = child.kill();
    }
}

pub(crate) fn supervise(
    child: Child,
    time_limit: Duration,
    cancel: Option<&AtomicBool>,
) -> Result<SupervisedOutput, ToolchainError> {
    supervise_with_io(child, time_limit, cancel, None, None)
}

fn supervise_with_io(
    mut child: Child,
    time_limit: Duration,
    cancel: Option<&AtomicBool>,
    mut on_input: Option<&mut InputHandler<'_>>,
    mut on_output: Option<&mut OutputHandler<'_>>,
) -> Result<SupervisedOutput, ToolchainError> {
    let process_tree = ProcessTreeSupervisor::new(&child);
    let mut stdin = if on_input.is_some() {
        child.stdin.take()
    } else {
        None
    };
    let stdout = child
        .stdout
        .take()
        .ok_or(ToolchainError::MissingPipe { stream: "stdout" })?;
    let stderr = child
        .stderr
        .take()
        .ok_or(ToolchainError::MissingPipe { stream: "stderr" })?;
    let (sender, receiver) = mpsc::channel::<ProcessMessage>();
    let captured = Arc::new(AtomicUsize::new(0));
    let exceeded = Arc::new(AtomicBool::new(false));
    let pipe_error = Arc::new(Mutex::new(None));
    let out_thread = pipe_reader(
        stdout,
        true,
        true,
        sender.clone(),
        captured.clone(),
        exceeded.clone(),
        pipe_error.clone(),
    );
    let err_thread = pipe_reader(
        stderr,
        false,
        false,
        sender,
        captured,
        exceeded.clone(),
        pipe_error.clone(),
    );
    let started = Instant::now();
    let mut excluded_wait = Duration::ZERO;
    let mut stdout_bytes = Vec::new();
    let mut stderr_bytes = Vec::new();
    let mut limit = None;
    let status = 'supervise: loop {
        while let Ok(message) = receiver.try_recv() {
            match message {
                ProcessMessage::Output(is_stdout, bytes) => {
                    if is_stdout {
                        stdout_bytes.extend(bytes);
                    } else {
                        stderr_bytes.extend(bytes);
                    }
                }
                ProcessMessage::InputRequest(expected) => {
                    let Some(handler) = on_input.as_deref_mut() else {
                        stderr_bytes.extend_from_slice(
                            format!("Entrada solicitada pelo programa: {expected}\n").as_bytes(),
                        );
                        continue;
                    };
                    if let Some(handler) = on_output.as_deref_mut()
                        && !stdout_bytes.is_empty()
                    {
                        let text = String::from_utf8_lossy(&stdout_bytes).into_owned();
                        handler(&text);
                        stdout_bytes.clear();
                    }
                    let wait_started = Instant::now();
                    let line = match handler(&expected) {
                        Ok(line) => line,
                        Err(error) => {
                            process_tree.terminate(&mut child);
                            let _ = child.wait();
                            return Err(ToolchainError::InputCallback(error));
                        }
                    };
                    excluded_wait += wait_started.elapsed();
                    if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
                        limit = Some(ProcessLimitReason::Cancelled);
                        process_tree.terminate(&mut child);
                        break 'supervise child
                            .wait()
                            .map_err(|error| ToolchainError::WaitProcess {
                                reason: error.to_string(),
                            })?
                            .code();
                    }
                    if line.len() > MAX_RUNTIME_INPUT_LINE_BYTES {
                        process_tree.terminate(&mut child);
                        let _ = child.wait();
                        return Err(ToolchainError::InputTooLong);
                    }
                    let Some(input) = stdin.as_mut() else {
                        process_tree.terminate(&mut child);
                        let _ = child.wait();
                        return Err(ToolchainError::InputUnavailable);
                    };
                    input
                        .write_all(line.as_bytes())
                        .and_then(|_| input.write_all(b"\n"))
                        .and_then(|_| input.flush())
                        .map_err(|error| ToolchainError::SendInput {
                            reason: error.to_string(),
                        })?;
                }
            }
        }
        if exceeded.load(Ordering::Relaxed) {
            limit = Some(ProcessLimitReason::Output);
            process_tree.terminate(&mut child);
            break child
                .wait()
                .map_err(|error| ToolchainError::WaitProcess {
                    reason: error.to_string(),
                })?
                .code();
        }
        if pipe_error
            .lock()
            .expect("erro do pipe deve estar acessível")
            .is_some()
        {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        if started.elapsed().saturating_sub(excluded_wait) >= time_limit {
            limit = Some(ProcessLimitReason::Time);
            process_tree.terminate(&mut child);
            break child
                .wait()
                .map_err(|error| ToolchainError::WaitProcess {
                    reason: error.to_string(),
                })?
                .code();
        }
        if let Some(status) = child
            .try_wait()
            .map_err(|error| ToolchainError::PollProcess {
                reason: error.to_string(),
            })?
        {
            break status.code();
        }
        if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
            limit = Some(ProcessLimitReason::Cancelled);
            process_tree.terminate(&mut child);
            break child
                .wait()
                .map_err(|error| ToolchainError::WaitProcess {
                    reason: error.to_string(),
                })?
                .code();
        }
        thread::sleep(Duration::from_millis(5));
    };
    process_tree.terminate(&mut child);
    out_thread
        .join()
        .map_err(|_| ToolchainError::CaptureOutput { stream: "stdout" })?;
    err_thread
        .join()
        .map_err(|_| ToolchainError::CaptureOutput { stream: "stderr" })?;
    if let Some(reason) = pipe_error
        .lock()
        .expect("erro do pipe deve estar acessível")
        .take()
    {
        return Err(ToolchainError::PipeRead { reason });
    }
    while let Ok(message) = receiver.try_recv() {
        if let ProcessMessage::Output(is_stdout, bytes) = message {
            if is_stdout {
                stdout_bytes.extend(bytes);
            } else {
                stderr_bytes.extend(bytes);
            }
        }
    }
    if limit.is_none() && status == Some(STRING_BUDGET_EXIT_CODE) {
        limit = Some(ProcessLimitReason::StringMemory);
    }
    Ok(SupervisedOutput {
        stdout: stdout_bytes,
        stderr: stderr_bytes,
        status,
        limit,
    })
}

fn pipe_reader<R: Read + Send + 'static>(
    mut pipe: R,
    is_stdout: bool,
    detect_input_requests: bool,
    sender: mpsc::Sender<ProcessMessage>,
    captured: Arc<AtomicUsize>,
    exceeded: Arc<AtomicBool>,
    pipe_error: Arc<Mutex<Option<String>>>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        let mut line = Vec::new();
        loop {
            let read = match pipe.read(&mut buffer) {
                Ok(read) => read,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    *pipe_error
                        .lock()
                        .expect("erro do pipe deve estar acessível") = Some(error.to_string());
                    break;
                }
            };
            if read == 0 {
                if !line.is_empty() {
                    let _ = send_pipe_line(
                        &line,
                        is_stdout,
                        detect_input_requests,
                        &sender,
                        &captured,
                        &exceeded,
                    );
                }
                break;
            }
            if detect_input_requests {
                for byte in &buffer[..read] {
                    line.push(*byte);
                    if *byte == b'\n' || line.len() >= 8192 {
                        let _ = send_pipe_line(
                            &line,
                            is_stdout,
                            detect_input_requests,
                            &sender,
                            &captured,
                            &exceeded,
                        );
                        line.clear();
                    }
                }
                continue;
            }
            let previous = captured.fetch_add(read, Ordering::Relaxed);
            let allowed = read.min(MAX_RUNTIME_OUTPUT_BYTES.saturating_sub(previous));
            if allowed < read {
                exceeded.store(true, Ordering::Relaxed);
            }
            if allowed > 0
                && sender
                    .send(ProcessMessage::Output(
                        is_stdout,
                        buffer[..allowed].to_vec(),
                    ))
                    .is_err()
            {
                break;
            }
            if allowed < read {
                break;
            }
        }
    })
}

fn send_pipe_line(
    bytes: &[u8],
    is_stdout: bool,
    detect_input_requests: bool,
    sender: &mpsc::Sender<ProcessMessage>,
    captured: &AtomicUsize,
    exceeded: &AtomicBool,
) -> Result<(), ()> {
    const INPUT_PREFIX: &[u8] = b"\x1eFERRO_INPUT:";
    if detect_input_requests
        && let Some(start) = bytes
            .windows(INPUT_PREFIX.len())
            .position(|window| window == INPUT_PREFIX)
        && let Some(end) = bytes[start + INPUT_PREFIX.len()..]
            .iter()
            .position(|byte| *byte == 0x1e)
            .map(|end| start + INPUT_PREFIX.len() + end)
    {
        if start > 0 {
            let _ = send_pipe_line(
                &bytes[..start],
                is_stdout,
                false,
                sender,
                captured,
                exceeded,
            );
        }
        let expected =
            String::from_utf8_lossy(&bytes[start + INPUT_PREFIX.len()..end]).into_owned();
        let mut suffix_start = end + 1;
        if bytes.get(suffix_start) == Some(&b'\r') {
            suffix_start += 1;
        }
        if bytes.get(suffix_start) == Some(&b'\n') {
            suffix_start += 1;
        }
        if bytes.len() > suffix_start {
            let _ = send_pipe_line(
                &bytes[suffix_start..],
                is_stdout,
                false,
                sender,
                captured,
                exceeded,
            );
        }
        return sender
            .send(ProcessMessage::InputRequest(expected))
            .map_err(|_| ());
    }
    let previous = captured.fetch_add(bytes.len(), Ordering::Relaxed);
    let allowed = bytes
        .len()
        .min(MAX_RUNTIME_OUTPUT_BYTES.saturating_sub(previous));
    if allowed < bytes.len() {
        exceeded.store(true, Ordering::Relaxed);
    }
    if allowed > 0 {
        sender
            .send(ProcessMessage::Output(is_stdout, bytes[..allowed].to_vec()))
            .map_err(|_| ())?;
    }
    Ok(())
}

fn parse_rustc_diagnostics(
    stderr: &str,
    generated: &str,
    source: &str,
    mappings: &[SourceMapSegment],
) -> Vec<FerroRustCompileDiagnostic> {
    let generated_index = LineIndex::new(generated);
    let source_index = LineIndex::new(source);
    stderr
        .lines()
        .take(1000)
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|value| {
            value.get("$message_type").and_then(Value::as_str) == Some("diagnostic")
                || value.get("message").and_then(Value::as_str).is_some()
                    && value.get("level").and_then(Value::as_str).is_some()
        })
        .take(100)
        .map(|value| {
            let message = value
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Falha ao compilar o Rust gerado.")
                .to_string();
            let severity = value
                .get("level")
                .and_then(Value::as_str)
                .unwrap_or("error")
                .to_string();
            let code = value
                .pointer("/code/code")
                .and_then(Value::as_str)
                .map(str::to_string);
            let rendered = value
                .get("rendered")
                .and_then(Value::as_str)
                .map(str::to_string);
            let primary = value
                .get("spans")
                .and_then(Value::as_array)
                .and_then(|spans| {
                    spans
                        .iter()
                        .find(|span| span.get("is_primary").and_then(Value::as_bool) == Some(true))
                })
                .and_then(|span| {
                    Some((
                        u32::try_from(span.get("byte_start")?.as_u64()?).ok()?,
                        u32::try_from(span.get("byte_end")?.as_u64()?).ok()?,
                    ))
                });
            let (generated_start, generated_end, source_start, source_end, quality) =
                if let Some((start, end)) = primary {
                    let mapping = mappings
                        .iter()
                        .filter(|mapping| {
                            mapping.generated.start <= start && mapping.generated.end >= end
                        })
                        .min_by_key(|mapping| mapping.generated.end - mapping.generated.start);
                    let source_range = mapping.and_then(|mapping| mapping.source);
                    (
                        Some(generated_index.position(start)),
                        Some(generated_index.position(end)),
                        source_range.map(|range| source_index.position(range.start)),
                        source_range.map(|range| source_index.position(range.end)),
                        mapping.map_or(SourceMapQuality::GeneratedOnly, |mapping| {
                            match mapping.quality {
                                RustSourceMapQuality::Exact => SourceMapQuality::Exact,
                                RustSourceMapQuality::Approximate => SourceMapQuality::Approximate,
                                RustSourceMapQuality::GeneratedOnly => {
                                    SourceMapQuality::GeneratedOnly
                                }
                            }
                        }),
                    )
                } else {
                    (None, None, None, None, SourceMapQuality::GeneratedOnly)
                };
            FerroRustCompileDiagnostic {
                severity,
                code,
                message,
                rendered,
                generated_start,
                generated_end,
                source_start,
                source_end,
                quality,
            }
        })
        .collect()
}

fn parse_rust_source_diagnostics(stderr: &str, source: &str) -> Vec<RustSourceCompileDiagnostic> {
    let index = LineIndex::new(source);
    stderr
        .lines()
        .take(1000)
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|value| {
            value.get("$message_type").and_then(Value::as_str) == Some("diagnostic")
                || value.get("message").and_then(Value::as_str).is_some()
                    && value.get("level").and_then(Value::as_str).is_some()
        })
        .take(100)
        .map(|value| {
            let (start, end) = value
                .get("spans")
                .and_then(Value::as_array)
                .and_then(|spans| {
                    spans
                        .iter()
                        .find(|span| span.get("is_primary").and_then(Value::as_bool) == Some(true))
                })
                .and_then(|span| {
                    Some((
                        u32::try_from(span.get("byte_start")?.as_u64()?).ok()?,
                        u32::try_from(span.get("byte_end")?.as_u64()?).ok()?,
                    ))
                })
                .map(|(start, end)| (index.position(start), index.position(end)))
                .unwrap_or_else(|| {
                    let start = index.position(0);
                    (start, start)
                });
            RustSourceCompileDiagnostic {
                severity: value
                    .get("level")
                    .and_then(Value::as_str)
                    .unwrap_or("error")
                    .to_string(),
                code: value
                    .pointer("/code/code")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                message: value
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Falha ao compilar Rust.")
                    .to_string(),
                rendered: value
                    .get("rendered")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                start,
                end,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{SourceMapQuality, parse_rustc_diagnostics};
    use ferro_rust::{
        GeneratedRust, SourceMapQuality as RustSourceMapQuality, SourceMapSegment, SourceRange,
    };

    #[test]
    fn rejects_arguments_over_the_windows_command_line_budget() {
        let args = vec!["x".repeat(8 * 1024 + 1)];

        assert!(super::validate_rust_arguments_with_limit(&args, 8 * 1024).is_err());
    }

    #[test]
    fn maps_rustc_primary_span_to_utf16_source_positions() {
        let generated_code = "fn main() { let value = String::from(\"😀\"); }\n";
        let source = "funcao inicio() { seja valor: cadeia = \"😀\"; }";
        let generated_start = generated_code.find("\"😀\"").unwrap() as u32;
        let generated_end = generated_start + "\"😀\"".len() as u32;
        let source_start = source.find("\"😀\"").unwrap() as u32;
        let source_end = source_start + "\"😀\"".len() as u32;
        let stderr = format!(
            r#"{{"$message_type":"diagnostic","message":"type mismatch","level":"error","code":{{"code":"E0308"}},"spans":[{{"byte_start":{generated_start},"byte_end":{generated_end},"is_primary":true}}],"rendered":"error[E0308]: type mismatch"}}"#
        );
        let mappings = [SourceMapSegment {
            generated: SourceRange {
                start: generated_start,
                end: generated_end,
            },
            source: Some(SourceRange {
                start: source_start,
                end: source_end,
            }),
            quality: RustSourceMapQuality::Exact,
        }];
        let diagnostics = parse_rustc_diagnostics(&stderr, generated_code, source, &mappings);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code.as_deref(), Some("E0308"));
        assert_eq!(diagnostics[0].quality, SourceMapQuality::Exact);
        assert_eq!(
            diagnostics[0].source_start.unwrap().offset as usize,
            source[..source_start as usize].encode_utf16().count()
        );
        assert_eq!(
            diagnostics[0].source_end.unwrap().offset as usize,
            source[..source_end as usize].encode_utf16().count()
        );
        assert_eq!(
            diagnostics[0].generated_end.unwrap().offset
                - diagnostics[0].generated_start.unwrap().offset,
            "\"😀\"".encode_utf16().count() as u32
        );
        assert_eq!(
            diagnostics[0].rendered.as_deref(),
            Some("error[E0308]: type mismatch")
        );
    }

    #[test]
    fn diagnostics_without_a_primary_span_remain_generated_only() {
        let diagnostics = parse_rustc_diagnostics(
            r#"{"message":"warning without span","level":"warning","spans":[]}"#,
            "fn main() {}\n",
            "funcao inicio() {}",
            &[],
        );
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0].source_start.is_none());
        assert!(diagnostics[0].generated_start.is_none());
        assert_eq!(diagnostics[0].quality, SourceMapQuality::GeneratedOnly);
    }

    #[test]
    fn chooses_the_smallest_enclosing_mapping_for_nested_source_ranges() {
        let generated = "fn main() { let x = 1 + 2; }";
        let start = generated.find("1 + 2").unwrap() as u32;
        let end = start + "1 + 2".len() as u32;
        let stderr = format!(
            r#"{{"message":"ambiguous expression","level":"error","spans":[{{"byte_start":{start},"byte_end":{end},"is_primary":true}}]}}"#
        );
        let mappings = [
            SourceMapSegment {
                generated: SourceRange {
                    start: 0,
                    end: generated.len() as u32,
                },
                source: Some(SourceRange { start: 0, end: 40 }),
                quality: RustSourceMapQuality::Approximate,
            },
            SourceMapSegment {
                generated: SourceRange { start, end },
                source: Some(SourceRange { start: 15, end: 20 }),
                quality: RustSourceMapQuality::Exact,
            },
        ];
        let diagnostics = parse_rustc_diagnostics(
            &stderr,
            generated,
            "0123456789012345678901234567890123456789",
            &mappings,
        );
        assert_eq!(diagnostics[0].quality, SourceMapQuality::Exact);
        assert_eq!(diagnostics[0].source_start.unwrap().offset, 15);
    }

    #[test]
    fn malformed_lines_are_ignored_and_unknown_json_fields_are_tolerated() {
        let stderr = "this is not JSON\n{\"message\":\"known diagnostic\",\"level\":\"error\",\"futureField\":42}\n";
        let diagnostics = parse_rustc_diagnostics(stderr, "fn main() {}\n", "", &[]);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].message, "known diagnostic");
        assert_eq!(diagnostics[0].quality, SourceMapQuality::GeneratedOnly);
    }

    #[test]
    fn compile_rejection_is_a_typed_outcome_with_raw_stderr() {
        let code = "fn main() { let _: i32 = \"no inteiro\"; }\n".to_owned();
        let start = code.find("\"no inteiro\"").unwrap() as u32;
        let end = start + "\"no inteiro\"".len() as u32;
        let source = "funcao inicio() { seja valor: inteiro = 1; }";
        let generated = GeneratedRust {
            code,
            mappings: vec![SourceMapSegment {
                generated: SourceRange { start, end },
                source: Some(SourceRange { start: 0, end: 9 }),
                quality: RustSourceMapQuality::Approximate,
            }],
        };
        let result =
            super::compile_and_run_generated(&generated, source, None, None, None).unwrap();
        match result {
            super::FerroRustRunResult::CompileError {
                diagnostics,
                stderr,
            } => {
                assert!(!stderr.is_empty());
                assert!(!diagnostics.is_empty());
                assert_eq!(diagnostics[0].quality, SourceMapQuality::Approximate);
                assert!(diagnostics[0].source_start.is_some());
            }
            super::FerroRustRunResult::Executed { .. } => {
                panic!("código Rust inválido não deveria executar")
            }
            super::FerroRustRunResult::RuntimeLimit { .. }
            | super::FerroRustRunResult::CompileLimit { .. }
            | super::FerroRustRunResult::Cancelled { .. } => {
                panic!("rejeição de compilação não deveria atingir limite de runtime")
            }
        }
    }

    #[test]
    fn tagged_run_result_serializes_the_typescript_contract() {
        let result = super::FerroRustRunResult::Executed {
            stdout: "17".into(),
            stderr: String::new(),
            exit_code: Some(0),
        };
        let value = serde_json::to_value(result).unwrap();
        assert_eq!(value["status"], "executed");
        assert_eq!(value["exitCode"], 0);
        assert!(value.get("exit_code").is_none());

        let limited = super::FerroRustRunResult::RuntimeLimit {
            stdout: "parcial".into(),
            stderr: String::new(),
            reason: super::FerroRustRuntimeLimitReason::StringMemory,
        };
        let value = serde_json::to_value(limited).unwrap();
        assert_eq!(value["status"], "runtime_limit");
        assert_eq!(value["reason"], "string_memory");
        assert_eq!(value["stdout"], "parcial");
    }
}
