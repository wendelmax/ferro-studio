use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ferro_run::{
    COMPILATION_LIMIT, ProcessLimitReason, RUNTIME_LIMIT, ToolchainError, configure_process_tree,
    supervise, validate_rust_arguments,
};
use crate::{Position, position::LineIndex};

const MAX_CARGO_OUTPUT_BYTES: usize = 1_048_576;

/// Erro tipado ao inspecionar, verificar, testar ou executar um projeto Cargo.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CargoProjectError {
    #[error("Não foi possível acessar Cargo.toml: {reason}")]
    ManifestAccess { reason: String },
    #[error("Cargo.toml não pode ser um link simbólico.")]
    ManifestSymlink,
    #[error("Cargo.toml precisa ser um arquivo regular do projeto.")]
    ManifestNotRegularFile,
    #[error("Não foi possível acessar o projeto Rust: {reason}")]
    ProjectAccess { reason: String },
    #[error("A pasta do projeto Cargo não está disponível.")]
    ProjectDirUnavailable,
    #[error("Não foi possível acessar o arquivo Rust: {reason}")]
    SourceAccess { reason: String },
    #[error("O arquivo Rust precisa estar dentro do projeto Cargo aberto.")]
    SourceOutsideProject,
    #[error("Não foi possível iniciar Cargo; instale Rust/Cargo: {reason}")]
    SpawnCargo { reason: String },
    #[error("Não foi possível iniciar o programa Cargo: {reason}")]
    SpawnProgram { reason: String },
    #[error("Descoberta de alvos Cargo cancelada.")]
    MetadataCancelled,
    #[error("A descoberta de alvos Cargo excedeu 20 segundos.")]
    MetadataTimedOut,
    #[error("A saída de metadata Cargo excedeu 1 MiB.")]
    MetadataOutputLimit,
    #[error("Não foi possível identificar os alvos do projeto Cargo: {stderr}")]
    MetadataFailed { stderr: String },
    #[error("Cargo retornou metadata inválida: {reason}")]
    InvalidMetadata { reason: String },
    #[error("Cargo não retornou os pacotes do workspace.")]
    MissingMetadataPackages,
    #[error("O alvo binário selecionado não pertence a este projeto Cargo.")]
    UnknownTarget,
    #[error("Não foi possível ler a fonte Rust para mapear spans: {reason}")]
    ReadSourceForDiagnostics { reason: String },
    #[error(transparent)]
    Toolchain(#[from] ToolchainError),
}

fn validated_manifest(project_root: &Path) -> Result<PathBuf, CargoProjectError> {
    let manifest = project_root.join("Cargo.toml");
    let metadata = std::fs::symlink_metadata(&manifest).map_err(|error| {
        CargoProjectError::ManifestAccess {
            reason: error.to_string(),
        }
    })?;
    if metadata.file_type().is_symlink() {
        return Err(CargoProjectError::ManifestSymlink);
    }
    if !metadata.is_file() {
        return Err(CargoProjectError::ManifestNotRegularFile);
    }
    Ok(manifest)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CargoProjectRunResult {
    pub status: String,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub phase: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CargoProjectDiagnostic {
    pub severity: String,
    pub code: Option<String>,
    pub message: String,
    pub rendered: Option<String>,
    pub start: Position,
    pub end: Position,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CargoProjectCheckResult {
    pub status: String,
    pub diagnostics: Vec<CargoProjectDiagnostic>,
    pub stderr: String,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CargoProjectTestResult {
    pub status: String,
    pub passed: usize,
    pub failed: usize,
    pub ignored: usize,
    pub failures: Vec<String>,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CargoRunTarget {
    pub package_name: String,
    pub target_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CargoRunTargets {
    pub targets: Vec<CargoRunTarget>,
    pub default_target: Option<CargoRunTarget>,
}

pub fn cargo_available() -> bool {
    Command::new("cargo")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Reads local Cargo workspace metadata without resolving dependencies or running build scripts.
pub fn cargo_run_targets_with_cancel(
    project_root: &Path,
    cancel: &AtomicBool,
) -> Result<CargoRunTargets, CargoProjectError> {
    let project_root =
        std::fs::canonicalize(project_root).map_err(|error| CargoProjectError::ProjectAccess {
            reason: error.to_string(),
        })?;
    if !project_root.is_dir() {
        return Err(CargoProjectError::ProjectDirUnavailable);
    }
    let manifest = validated_manifest(&project_root)?;

    let mut command = Command::new("cargo");
    configure_process_tree(&mut command);
    let child = command
        .arg("metadata")
        .arg("--no-deps")
        .arg("--offline")
        .arg("--format-version")
        .arg("1")
        .arg("--manifest-path")
        .arg(&manifest)
        .current_dir(&project_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| CargoProjectError::SpawnCargo {
            reason: error.to_string(),
        })?;
    let output = supervise(child, COMPILATION_LIMIT, Some(cancel))?;
    if let Some(reason) = output.limit {
        return Err(match reason {
            ProcessLimitReason::Cancelled => CargoProjectError::MetadataCancelled,
            ProcessLimitReason::Time => CargoProjectError::MetadataTimedOut,
            ProcessLimitReason::Output | ProcessLimitReason::StringMemory => {
                CargoProjectError::MetadataOutputLimit
            }
        });
    }
    if output.status != Some(0) {
        return Err(CargoProjectError::MetadataFailed {
            stderr: bounded_output(&output.stderr),
        });
    }
    let metadata: Value = serde_json::from_slice(&output.stdout).map_err(|error| {
        CargoProjectError::InvalidMetadata {
            reason: error.to_string(),
        }
    })?;
    let packages = metadata
        .get("packages")
        .and_then(Value::as_array)
        .ok_or(CargoProjectError::MissingMetadataPackages)?;
    let mut targets = packages
        .iter()
        .flat_map(|package| {
            let package_name = package
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            package
                .get("targets")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|target| {
                    target
                        .get("kind")
                        .and_then(Value::as_array)
                        .is_some_and(|kinds| kinds.iter().any(|kind| kind.as_str() == Some("bin")))
                })
                .filter_map(move |target| {
                    Some(CargoRunTarget {
                        package_name: package_name.to_owned(),
                        target_name: target.get("name")?.as_str()?.to_owned(),
                    })
                })
        })
        .collect::<Vec<_>>();
    targets.sort_by(|left, right| {
        (&left.package_name, &left.target_name).cmp(&(&right.package_name, &right.target_name))
    });

    let root_manifest = manifest.to_string_lossy();
    let root_package = packages.iter().find(|package| {
        package.get("manifest_path").and_then(Value::as_str) == Some(root_manifest.as_ref())
    });
    let default_member_ids = metadata
        .get("workspace_default_members")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let default_package = root_package.or_else(|| {
        if default_member_ids.len() != 1 {
            return None;
        }
        let id = default_member_ids[0].as_str()?;
        packages
            .iter()
            .find(|package| package.get("id").and_then(Value::as_str) == Some(id))
    });
    let default_target = default_package.and_then(|package| {
        let package_name = package.get("name")?.as_str()?;
        let package_targets = targets
            .iter()
            .filter(|target| target.package_name == package_name)
            .collect::<Vec<_>>();
        let default_run = package.get("default_run").and_then(Value::as_str);
        let selected = if let Some(default_run) = default_run {
            package_targets
                .iter()
                .find(|target| target.target_name == default_run)
                .copied()
        } else if package_targets.len() == 1 {
            package_targets.first().copied()
        } else {
            None
        }?;
        Some(selected.clone())
    });
    Ok(CargoRunTargets {
        targets,
        default_target,
    })
}

/// Runs Cargo's project-aware compiler diagnostics without starting the program.
/// Cargo may execute build scripts and procedural macros; callers must obtain consent.
pub fn check_cargo_project_with_cancel(
    project_root: &Path,
    source_path: &Path,
    cancel: &AtomicBool,
) -> Result<CargoProjectCheckResult, CargoProjectError> {
    let project_root =
        std::fs::canonicalize(project_root).map_err(|error| CargoProjectError::ProjectAccess {
            reason: error.to_string(),
        })?;
    let source_path =
        std::fs::canonicalize(source_path).map_err(|error| CargoProjectError::SourceAccess {
            reason: error.to_string(),
        })?;
    if !project_root.is_dir() || !source_path.is_file() || !source_path.starts_with(&project_root) {
        return Err(CargoProjectError::SourceOutsideProject);
    }
    let manifest = validated_manifest(&project_root)?;

    let mut command = Command::new("cargo");
    configure_process_tree(&mut command);
    let child = command
        .arg("check")
        .arg("--message-format=json")
        .arg("--manifest-path")
        .arg(&manifest)
        .current_dir(&project_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| CargoProjectError::SpawnCargo {
            reason: error.to_string(),
        })?;
    let output = supervise(child, COMPILATION_LIMIT, Some(cancel))?;
    let rendered = cargo_rendered_diagnostics(&output.stdout);
    let stderr = [bounded_output(&output.stderr), rendered]
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if let Some(reason) = output.limit {
        return Ok(CargoProjectCheckResult {
            status: if reason == ProcessLimitReason::Cancelled {
                "cancelled"
            } else {
                "check_limit"
            }
            .into(),
            diagnostics: Vec::new(),
            stderr,
            reason: Some(
                match reason {
                    ProcessLimitReason::Time => "time",
                    ProcessLimitReason::Output => "output",
                    ProcessLimitReason::StringMemory => "memory",
                    ProcessLimitReason::Cancelled => "cancelled",
                }
                .into(),
            ),
        });
    }
    let diagnostics = cargo_source_diagnostics(&output.stdout, &project_root, &source_path)?;
    Ok(CargoProjectCheckResult {
        status: if output.status == Some(0) {
            "checked"
        } else {
            "check_error"
        }
        .into(),
        diagnostics,
        stderr,
        reason: None,
    })
}

/// Executa `cargo test` para um projeto Cargo supervisionado por tempo, saída e cancelamento.
/// Cargo pode executar scripts de build, macros procedurais e código de teste; exige consentimento explícito.
pub fn test_cargo_project_with_cancel(
    project_root: &Path,
    cancel: &AtomicBool,
) -> Result<CargoProjectTestResult, CargoProjectError> {
    let project_root =
        std::fs::canonicalize(project_root).map_err(|error| CargoProjectError::ProjectAccess {
            reason: error.to_string(),
        })?;
    if !project_root.is_dir() {
        return Err(CargoProjectError::ProjectDirUnavailable);
    }
    let manifest = validated_manifest(&project_root)?;

    let mut command = Command::new("cargo");
    configure_process_tree(&mut command);
    let child = command
        .arg("test")
        .arg("--color=never")
        .arg("--manifest-path")
        .arg(&manifest)
        .current_dir(&project_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| CargoProjectError::SpawnCargo {
            reason: error.to_string(),
        })?;
    let output = supervise(child, COMPILATION_LIMIT + RUNTIME_LIMIT, Some(cancel))?;
    let stdout = bounded_output(&output.stdout);
    let stderr = bounded_output(&output.stderr);
    if let Some(reason) = output.limit {
        return Ok(CargoProjectTestResult {
            status: if reason == ProcessLimitReason::Cancelled {
                "cancelled"
            } else {
                "test_limit"
            }
            .into(),
            passed: 0,
            failed: 0,
            ignored: 0,
            failures: Vec::new(),
            stdout,
            stderr,
            exit_code: output.status,
            reason: Some(
                match reason {
                    ProcessLimitReason::Time => "time",
                    ProcessLimitReason::Output => "output",
                    ProcessLimitReason::StringMemory => "memory",
                    ProcessLimitReason::Cancelled => "cancelled",
                }
                .into(),
            ),
        });
    }
    let (passed, failed, ignored, failures) = parse_cargo_test_output(&stdout);
    let status = if output.status == Some(0) {
        "passed"
    } else if failed > 0 || !failures.is_empty() {
        "failed"
    } else {
        "build_error"
    };
    Ok(CargoProjectTestResult {
        status: status.into(),
        passed,
        failed,
        ignored,
        failures,
        stdout,
        stderr,
        exit_code: output.status,
        reason: None,
    })
}

fn parse_cargo_test_output(stdout: &str) -> (usize, usize, usize, Vec<String>) {
    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut ignored = 0usize;
    let mut failures = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("test ") {
            if rest.ends_with(" ... ok") {
                passed += 1;
            } else if let Some(name) = rest.strip_suffix(" ... FAILED") {
                failed += 1;
                failures.push(format!("Teste falhou: {}", name.trim()));
            } else if rest.ends_with(" ... ignored") || rest.contains(" ... ignored, ") {
                ignored += 1;
            }
        }
    }
    (passed, failed, ignored, failures)
}

/// Compila e executa o binário padrão de um projeto Cargo sem shell.
/// Cargo e os scripts/dependências do projeto executam com as permissões do usuário.
pub fn run_cargo_project_with_cancel(
    project_root: &Path,
    cancel: &AtomicBool,
) -> Result<CargoProjectRunResult, CargoProjectError> {
    run_cargo_project_target_with_cancel(project_root, None, cancel)
}

pub fn run_cargo_project_target_with_cancel(
    project_root: &Path,
    target: Option<&CargoRunTarget>,
    cancel: &AtomicBool,
) -> Result<CargoProjectRunResult, CargoProjectError> {
    run_cargo_project_target_with_args_and_cancel(project_root, target, &[], cancel)
}

/// Compila e executa um alvo Cargo com argumentos de processo validados, sem shell.
pub fn run_cargo_project_target_with_args_and_cancel(
    project_root: &Path,
    target: Option<&CargoRunTarget>,
    args: &[String],
    cancel: &AtomicBool,
) -> Result<CargoProjectRunResult, CargoProjectError> {
    validate_rust_arguments(args)?;
    let project_root =
        std::fs::canonicalize(project_root).map_err(|error| CargoProjectError::ProjectAccess {
            reason: error.to_string(),
        })?;
    if !project_root.is_dir() {
        return Err(CargoProjectError::ProjectDirUnavailable);
    }
    let manifest = validated_manifest(&project_root)?;
    if let Some(target) = target {
        let available = cargo_run_targets_with_cancel(&project_root, cancel)?;
        if !available.targets.contains(target) {
            return Err(CargoProjectError::UnknownTarget);
        }
    }

    let mut build = Command::new("cargo");
    configure_process_tree(&mut build);
    let mut build = build
        .arg("build")
        .arg("--message-format=json")
        .arg("--manifest-path")
        .arg(&manifest);
    if let Some(target) = target {
        build = build
            .arg("--package")
            .arg(&target.package_name)
            .arg("--bin")
            .arg(&target.target_name);
    }
    let child = build
        .current_dir(&project_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| CargoProjectError::SpawnCargo {
            reason: error.to_string(),
        })?;
    let build = supervise(child, COMPILATION_LIMIT, Some(cancel))?;
    let build_stdout = String::new();
    let build_stderr = bounded_output(&build.stderr);
    let build_messages = cargo_rendered_diagnostics(&build.stdout);
    if let Some(reason) = build.limit {
        return Ok(limit_result(
            reason,
            "compilation",
            build_stdout,
            build_stderr,
        ));
    }
    if build.status != Some(0) {
        return Ok(CargoProjectRunResult {
            status: "build_error".into(),
            stdout: build_stdout,
            stderr: [build_stderr, build_messages]
                .into_iter()
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>()
                .join("\n"),
            exit_code: build.status,
            phase: Some("compilation".into()),
            reason: None,
        });
    }

    let mut run = Command::new("cargo");
    configure_process_tree(&mut run);
    let mut run = run
        .arg("run")
        .arg("--quiet")
        .arg("--manifest-path")
        .arg(&manifest);
    if let Some(target) = target {
        run = run
            .arg("--package")
            .arg(&target.package_name)
            .arg("--bin")
            .arg(&target.target_name);
    }
    if !args.is_empty() {
        run = run.arg("--").args(args);
    }
    let child = run
        .current_dir(&project_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| CargoProjectError::SpawnProgram {
            reason: error.to_string(),
        })?;
    let execution = supervise(child, RUNTIME_LIMIT, Some(cancel))?;
    let stdout = bounded_output(&execution.stdout);
    let stderr = bounded_output(&execution.stderr);
    if let Some(reason) = execution.limit {
        return Ok(limit_result(reason, "runtime", stdout, stderr));
    }
    Ok(CargoProjectRunResult {
        status: if execution.status == Some(0) {
            "executed"
        } else {
            "run_error"
        }
        .into(),
        stdout: [build_messages, stdout]
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        stderr,
        exit_code: execution.status,
        phase: Some("runtime".into()),
        reason: None,
    })
}

fn bounded_output(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_CARGO_OUTPUT_BYTES)]).into_owned()
}

fn cargo_rendered_diagnostics(messages: &[u8]) -> String {
    messages
        .split(|byte| *byte == b'\n')
        .filter_map(|line| serde_json::from_slice::<serde_json::Value>(line).ok())
        .filter(|message| {
            message.get("reason").and_then(|value| value.as_str()) == Some("compiler-message")
        })
        .filter_map(|message| {
            message
                .get("message")
                .and_then(|diagnostic| diagnostic.get("rendered"))
                .and_then(|value| value.as_str())
                .map(str::to_owned)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn cargo_source_diagnostics(
    messages: &[u8],
    project_root: &Path,
    source_path: &Path,
) -> Result<Vec<CargoProjectDiagnostic>, CargoProjectError> {
    let source = std::fs::read_to_string(source_path).map_err(|error| {
        CargoProjectError::ReadSourceForDiagnostics {
            reason: error.to_string(),
        }
    })?;
    let index = LineIndex::new(&source);
    let mut diagnostics = Vec::new();
    for message in messages
        .split(|byte| *byte == b'\n')
        .take(100_000)
        .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
        .filter(|message| message.get("reason").and_then(Value::as_str) == Some("compiler-message"))
        .take(1000)
    {
        let Some(compiler_message) = message.get("message") else {
            continue;
        };
        let primary = compiler_message
            .get("spans")
            .and_then(Value::as_array)
            .and_then(|spans| {
                spans
                    .iter()
                    .find(|span| span.get("is_primary").and_then(Value::as_bool) == Some(true))
            });
        let Some(primary) = primary else {
            continue;
        };
        let Some(file_name) = primary.get("file_name").and_then(Value::as_str) else {
            continue;
        };
        let diagnostic_path = Path::new(file_name);
        let diagnostic_path = if diagnostic_path.is_absolute() {
            diagnostic_path.to_path_buf()
        } else {
            project_root.join(diagnostic_path)
        };
        if std::fs::canonicalize(diagnostic_path).ok().as_deref() != Some(source_path) {
            continue;
        }
        let Some(byte_start) = primary.get("byte_start").and_then(Value::as_u64) else {
            continue;
        };
        let Some(byte_end) = primary.get("byte_end").and_then(Value::as_u64) else {
            continue;
        };
        let Ok(byte_start) = u32::try_from(byte_start) else {
            continue;
        };
        let Ok(byte_end) = u32::try_from(byte_end) else {
            continue;
        };
        diagnostics.push(CargoProjectDiagnostic {
            severity: compiler_message
                .get("level")
                .and_then(Value::as_str)
                .unwrap_or("error")
                .to_string(),
            code: compiler_message
                .pointer("/code/code")
                .and_then(Value::as_str)
                .map(str::to_owned),
            message: compiler_message
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Erro de compilação Cargo.")
                .to_string(),
            rendered: compiler_message
                .get("rendered")
                .and_then(Value::as_str)
                .map(str::to_owned),
            start: index.position(byte_start),
            end: index.position(byte_end),
        });
    }
    Ok(diagnostics)
}

fn limit_result(
    reason: ProcessLimitReason,
    phase: &str,
    stdout: String,
    stderr: String,
) -> CargoProjectRunResult {
    let cancelled = reason == ProcessLimitReason::Cancelled;
    CargoProjectRunResult {
        status: if cancelled {
            "cancelled"
        } else if phase == "compilation" {
            "build_limit"
        } else {
            "runtime_limit"
        }
        .into(),
        stdout,
        stderr,
        exit_code: None,
        phase: Some(phase.into()),
        reason: Some(
            match reason {
                ProcessLimitReason::Time => "time",
                ProcessLimitReason::Output => "output",
                ProcessLimitReason::StringMemory => "memory",
                ProcessLimitReason::Cancelled => "cancelled",
            }
            .into(),
        ),
    }
}
