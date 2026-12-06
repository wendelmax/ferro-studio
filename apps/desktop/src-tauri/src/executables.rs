//! Gerar executável e lançar release de programas `.fer`.
//!
//! O executável é o executor da VM Ferro (`ferro-executor`, um por sistema)
//! com o programa gravado no fim (veja o crate `ferro-executor`). Não precisa
//! de Rust instalado: a IDE leva os executores prontos em `executores/` nos
//! recursos do instalador. Em desenvolvimento, vale o executor do sistema
//! atual compilado no mesmo `target/`.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use ferro_executor::EmbeddedProgram;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::workspace::WorkspaceSession;

/// Sistemas para os quais a IDE gera executáveis.
pub(crate) struct Target {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) arch: &'static str,
    pub(crate) os: &'static str,
}

const TARGETS: &[Target] = &[
    Target {
        id: "windows-x64",
        label: "Windows (x64)",
        arch: "x86_64",
        os: "windows",
    },
    Target {
        id: "windows-arm64",
        label: "Windows (ARM64)",
        arch: "aarch64",
        os: "windows",
    },
    Target {
        id: "linux-x64",
        label: "Linux (x64)",
        arch: "x86_64",
        os: "linux",
    },
    Target {
        id: "linux-arm64",
        label: "Linux (ARM64)",
        arch: "aarch64",
        os: "linux",
    },
    Target {
        id: "macos-arm64",
        label: "macOS (Apple Silicon)",
        arch: "aarch64",
        os: "apple",
    },
    Target {
        id: "macos-x64",
        label: "macOS (Intel)",
        arch: "x86_64",
        os: "apple",
    },
];

impl Target {
    fn is_windows(&self) -> bool {
        self.os == "windows"
    }

    pub(crate) fn executable_name(&self, stem: &str) -> String {
        if self.is_windows() {
            format!("{stem}.exe")
        } else {
            stem.to_string()
        }
    }

    /// Nome do executor nos recursos da IDE: `ferro-executor-linux-x64`.
    fn executor_resource(&self) -> String {
        self.executable_name(&format!("ferro-executor-{}", self.id))
    }
}

/// O alvo do sistema para o qual esta IDE foi compilada.
fn host_target() -> Option<&'static Target> {
    target_for_triple(env!("FERRO_TARGET"))
}

fn target_for_triple(triple: &str) -> Option<&'static Target> {
    TARGETS
        .iter()
        .find(|target| triple.starts_with(target.arch) && triple.contains(target.os))
}

pub(crate) fn find_target(id: &str) -> Result<&'static Target, String> {
    TARGETS
        .iter()
        .find(|target| target.id == id)
        .ok_or_else(|| format!("Sistema desconhecido: {id}"))
}

/// Onde está o executor de `target`, se a IDE o tiver.
pub(crate) fn find_executor(app: &AppHandle, target: &Target) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(resources) = app.path().resource_dir() {
        candidates.push(
            resources
                .join("executores")
                .join(target.executor_resource()),
        );
    }
    if host_target().is_some_and(|host| host.id == target.id) {
        if let Some(path) = std::env::var_os("FERRO_EXECUTOR") {
            candidates.push(PathBuf::from(path));
        }
        // Em desenvolvimento: o executor compilado no mesmo `target/` da IDE.
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            let name = target.executable_name("ferro-executor");
            candidates.push(dir.join(&name));
            candidates.push(dir.join("..").join("executor").join(&name));
            candidates.push(dir.join("..").join("release").join(&name));
        }
    }
    candidates.into_iter().find(|path| path.is_file())
}

/// O executor do sistema atual, para rodar as telas na IDE com o mesmo motor
/// do app gerado.
pub(crate) fn host_executor(app: &AppHandle) -> Option<PathBuf> {
    let executor = host_target().and_then(|target| find_executor(app, target))?;
    let cache = app.path().app_cache_dir().ok();
    Some(runnable_executor(executor, cache.as_deref()))
}

/// O executor pronto para rodar. Se veio sem o bit de execução (instaladores
/// até a v0.10.0), tenta dar a permissão no lugar; se a pasta não deixa (o
/// AppImage é montado só para leitura e o `.deb` instala como root), roda uma
/// cópia executável no cache da IDE.
#[cfg(unix)]
fn runnable_executor(executor: PathBuf, cache: Option<&Path>) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    if is_runnable(&executor)
        || fs::set_permissions(&executor, fs::Permissions::from_mode(0o755)).is_ok()
            && is_runnable(&executor)
    {
        return executor;
    }
    match cache {
        Some(cache) => runnable_copy(&executor, cache).unwrap_or(executor),
        None => executor,
    }
}

#[cfg(unix)]
fn is_runnable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

/// Cópia executável de `executor` em `cache/executores/`, reaproveitada
/// enquanto o tamanho bater com o original.
#[cfg(unix)]
fn runnable_copy(executor: &Path, cache: &Path) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let copy = cache.join("executores").join(executor.file_name()?);
    let same = fs::metadata(&copy)
        .and_then(|copied| Ok(copied.len() == fs::metadata(executor)?.len()))
        .unwrap_or(false);
    if same && is_runnable(&copy) {
        return Some(copy);
    }
    fs::create_dir_all(cache.join("executores"))
        .and_then(|()| fs::copy(executor, &copy))
        .and_then(|_| fs::set_permissions(&copy, fs::Permissions::from_mode(0o755)))
        .ok()?;
    Some(copy)
}

#[cfg(not(unix))]
fn runnable_executor(executor: PathBuf, _cache: Option<&Path>) -> PathBuf {
    executor
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutableTarget {
    id: &'static str,
    label: &'static str,
    available: bool,
    host: bool,
}

#[tauri::command]
pub fn executable_targets(app: AppHandle) -> Vec<ExecutableTarget> {
    let host = host_target().map(|target| target.id);
    TARGETS
        .iter()
        .map(|target| ExecutableTarget {
            id: target.id,
            label: target.label,
            available: find_executor(&app, target).is_some(),
            host: host == Some(target.id),
        })
        .collect()
}

/// Onde o programa está: num projeto aberto, num arquivo salvo ou em lugar nenhum.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProgramLocation {
    workspace_id: Option<String>,
    file_path: Option<String>,
}

/// A pasta onde ficam os executáveis: `dist/` na raiz do projeto ou ao lado
/// do arquivo; sem nenhum dos dois, a pasta que o usuário escolher.
pub(crate) fn output_base(
    app: &AppHandle,
    session: &WorkspaceSession,
    location: &ProgramLocation,
) -> Result<Option<PathBuf>, String> {
    if let Some(id) = &location.workspace_id {
        return Ok(Some(session.root(id)?.join("dist")));
    }
    if let Some(parent) = location
        .file_path
        .as_deref()
        .and_then(|path| Path::new(path).parent())
    {
        return Ok(Some(parent.join("dist")));
    }
    let Some(selected) = app
        .dialog()
        .file()
        .set_title("Escolha onde gravar o executável")
        .blocking_pick_folder()
    else {
        return Ok(None);
    };
    selected
        .into_path()
        .map(Some)
        .map_err(|error| format!("Não foi possível acessar a pasta selecionada: {error}"))
}

/// Nome do executável a partir do arquivo: `Minha Calculadora.fer` → `Minha-Calculadora`.
pub(crate) fn executable_stem(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let base = base.strip_suffix(".fer").unwrap_or(base);
    let mut stem = String::new();
    for character in base.trim().chars() {
        if character.is_alphanumeric() || character == '-' || character == '_' {
            stem.push(character);
        } else if (character.is_whitespace() || character == '.') && !stem.ends_with('-') {
            stem.push('-');
        }
    }
    let stem = stem.trim_matches('-').to_string();
    if stem.is_empty() {
        "programa".into()
    } else {
        stem
    }
}

pub(crate) fn valid_version(version: &str) -> Result<&str, String> {
    let version = version.trim();
    if version.is_empty()
        || version.len() > 40
        || !version.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_')
        })
    {
        return Err("Use uma versão como 1.0.0 (letras, números, ponto e hífen).".into());
    }
    Ok(version)
}

pub(crate) fn write_executable(path: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes)
        .map_err(|error| format!("Não foi possível gravar {}: {error}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(|error| {
            format!(
                "Não foi possível tornar {} executável: {error}",
                path.display()
            )
        })?;
    }
    Ok(())
}

/// O que vai dentro do app: o programa de console ou o projeto com janelas.
pub(crate) struct AppSource {
    pub(crate) package: ferro_executor::Package,
    pub(crate) stem: String,
    pub(crate) window: bool,
    /// Nome para mostrar (o `Nome` do `.projeto`, ou o do programa).
    pub(crate) title: String,
    /// O `Icone` do `.projeto` (PNG), quando há.
    pub(crate) icon: Option<Vec<u8>>,
}

/// Num projeto com `.projeto`, o app é o projeto inteiro (telas, código e
/// recursos); fora dele, o programa de console da aba.
pub(crate) fn app_source(
    session: &WorkspaceSession,
    location: &ProgramLocation,
    name: &str,
    source: &str,
) -> Result<AppSource, String> {
    if let Some(id) = &location.workspace_id {
        let root = session.root(id)?;
        // Um `.programa` vira app inteiro: todos os projetos, com o jogo de
        // partida e as bibliotecas.
        if let Some(programa_root) = ferro_service::programa_root_of(&root) {
            let programa = ferro_executor::janela::check_programa(&programa_root)?;
            let icon = programa
                .icon
                .as_deref()
                .and_then(|icon| fs::read(icon).ok());
            return Ok(AppSource {
                package: ferro_executor::janela::programa_package(&programa_root)?,
                stem: executable_stem(&programa.name),
                window: true,
                title: programa.name,
                icon,
            });
        }
        let has_manifest = fs::read_dir(&root).is_ok_and(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("projeto"))
            })
        });
        if has_manifest {
            let project = ferro_executor::janela::load_project(&root)?;
            ferro_executor::janela::check_project(&root)?;
            let icon = project
                .icon
                .as_deref()
                .and_then(|icon| fs::read(root.join(icon)).ok());
            return Ok(AppSource {
                package: ferro_executor::janela::project_package(&root)?,
                stem: executable_stem(&project.name),
                window: true,
                title: project.name.clone(),
                icon,
            });
        }
    }
    let graphics = ferro_executor::check_packageable(name, source)?;
    let program = EmbeddedProgram {
        name: name.rsplit(['/', '\\']).next().unwrap_or(name).to_string(),
        source: source.to_string(),
    };
    Ok(AppSource {
        package: ferro_executor::Package::program(&program),
        stem: executable_stem(name),
        window: graphics,
        title: executable_stem(name),
        icon: None,
    })
}

pub(crate) fn packaged(executor: &Path, app: &AppSource) -> Result<Vec<u8>, String> {
    let executor =
        fs::read(executor).map_err(|error| format!("Não foi possível ler o executor: {error}"))?;
    Ok(ferro_executor::embed_package(&executor, &app.package))
}

fn missing_executor(target: &Target) -> String {
    format!(
        "Esta instalação da IDE não tem o executor para {}. Os instaladores oficiais trazem os executores de todos os sistemas.",
        target.label
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltExecutable {
    path: String,
    folder: String,
    target: &'static str,
}

/// Gera o executável do programa para o sistema atual, em `dist/`.
#[tauri::command]
pub async fn build_executable(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
    source: String,
    name: String,
    location: Option<ProgramLocation>,
) -> Result<Option<BuiltExecutable>, String> {
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let location = location.unwrap_or_default();
        let source = app_source(&session, &location, &name, &source)?;
        let target =
            host_target().ok_or_else(|| "Este sistema ainda não gera executáveis.".to_string())?;
        let executor = find_executor(&app, target).ok_or_else(|| missing_executor(target))?;
        let Some(folder) = output_base(&app, &session, &location)? else {
            return Ok(None);
        };
        fs::create_dir_all(&folder).map_err(|error| {
            format!(
                "Não foi possível criar a pasta {}: {error}",
                folder.display()
            )
        })?;
        let path = folder.join(target.executable_name(&source.stem));
        write_executable(&path, &packaged(&executor, &source)?)?;
        Ok(Some(BuiltExecutable {
            path: path.to_string_lossy().into_owned(),
            folder: folder.to_string_lossy().into_owned(),
            target: target.label,
        }))
    })
    .await
    .map_err(|error| format!("Não foi possível gerar o executável: {error}"))?
}

fn readme(title: &str, stem: &str, target: &Target, window: bool) -> String {
    let how = match (target.os, window) {
        ("windows", true) => format!("Dê dois cliques em {stem}.exe."),
        ("windows", false) => {
            format!("Dê dois cliques em {stem}.exe, ou rode no Prompt de Comando:\n    {stem}.exe")
        }
        ("apple", _) => format!(
            "{}\n\nNa primeira vez, se o macOS bloquear o programa, clique nele com o botão direito e escolha Abrir.",
            if window {
                format!("Dê dois cliques em {stem}.")
            } else {
                format!("Abra o Terminal nesta pasta e rode:\n    ./{stem}")
            }
        ),
        (_, true) => format!("Dê dois cliques em {stem} (ou rode ./{stem} no terminal)."),
        (_, false) => format!("Abra o terminal nesta pasta e rode:\n    ./{stem}"),
    };
    let text = format!(
        "{title}\n\nFeito com o Ferro Studio para {}.\n\nComo executar\n-------------\n{how}\n\nCréditos\n--------\nInterface feita com Slint (https://slint.dev).\n",
        target.label
    );
    if target.is_windows() {
        text.replace('\n', "\r\n")
    } else {
        text
    }
}

pub(crate) fn write_zip(
    path: &Path,
    folder: &str,
    files: &[(String, Vec<u8>, bool)],
) -> Result<(), String> {
    let file = fs::File::create(path)
        .map_err(|error| format!("Não foi possível criar {}: {error}", path.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let zip_error =
        |error: zip::result::ZipError| format!("Não foi possível montar o zip: {error}");
    for (name, bytes, executable) in files {
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(if *executable { 0o755 } else { 0o644 });
        zip.start_file(format!("{folder}/{name}"), options)
            .map_err(zip_error)?;
        zip.write_all(bytes)
            .map_err(|error| format!("Não foi possível montar o zip: {error}"))?;
    }
    zip.finish().map_err(zip_error)?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseResult {
    folder: String,
    /// Os zips gerados, um por sistema.
    archives: Vec<String>,
}

/// Gera `dist/<nome>-<versão>/` com um executável e um zip por sistema.
#[tauri::command]
pub async fn release_program(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
    source: String,
    name: String,
    version: String,
    targets: Vec<String>,
    location: Option<ProgramLocation>,
) -> Result<Option<ReleaseResult>, String> {
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let version = valid_version(&version)?.to_string();
        if targets.is_empty() {
            return Err("Escolha ao menos um sistema.".into());
        }
        let location = location.unwrap_or_default();
        let source = app_source(&session, &location, &name, &source)?;
        let mut chosen = Vec::new();
        for id in &targets {
            let target = find_target(id)?;
            let executor = find_executor(&app, target).ok_or_else(|| missing_executor(target))?;
            chosen.push((target, executor));
        }
        let Some(base) = output_base(&app, &session, &location)? else {
            return Ok(None);
        };
        let stem = source.stem.clone();
        let release = format!("{stem}-{version}");
        let folder = base.join(&release);
        if folder.exists() {
            return Err(format!(
                "Já existe a release {release} em {}. Mude a versão ou apague a pasta.",
                base.display()
            ));
        }
        fs::create_dir_all(&folder).map_err(|error| {
            format!(
                "Não foi possível criar a pasta {}: {error}",
                folder.display()
            )
        })?;
        let title = format!("{stem} {version}");
        let mut archives = Vec::new();
        for (target, executor) in chosen {
            let bytes = packaged(&executor, &source)?;
            let executable = target.executable_name(&stem);
            let target_folder = folder.join(target.id);
            fs::create_dir_all(&target_folder).map_err(|error| {
                format!(
                    "Não foi possível criar a pasta {}: {error}",
                    target_folder.display()
                )
            })?;
            write_executable(&target_folder.join(&executable), &bytes)?;
            let archive = folder.join(format!("{release}-{}.zip", target.id));
            write_zip(
                &archive,
                &release,
                &[
                    (executable, bytes, true),
                    (
                        "LEIA-ME.txt".into(),
                        readme(&title, &stem, target, source.window).into_bytes(),
                        false,
                    ),
                ],
            )?;
            archives.push(archive.to_string_lossy().into_owned());
        }
        Ok(Some(ReleaseResult {
            folder: folder.to_string_lossy().into_owned(),
            archives,
        }))
    })
    .await
    .map_err(|error| format!("Não foi possível gerar a release: {error}"))?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRelease {
    name: String,
    version: String,
}

/// Nome e versão do `.projeto` na raiz do projeto, para sugerir na release.
#[tauri::command]
pub fn executable_project_info(
    session: State<'_, WorkspaceSession>,
    workspace_id: String,
) -> Result<Option<ProjectRelease>, String> {
    let root = session.root(&workspace_id)?;
    let Ok(entries) = fs::read_dir(&root) else {
        return Ok(None);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("projeto"))
        {
            continue;
        }
        let Ok(source) = fs::read_to_string(&path) else {
            continue;
        };
        if let Some(manifest) = ferro_projeto::project::analyze_manifest(&source).manifest {
            return Ok(Some(ProjectRelease {
                name: manifest.name,
                version: manifest.version,
            }));
        }
    }
    Ok(None)
}

/// Mostra a pasta no gerenciador de arquivos do sistema.
#[tauri::command]
pub async fn reveal_folder(path: String) -> Result<(), String> {
    let folder = PathBuf::from(&path);
    if !folder.is_dir() {
        return Err("A pasta não existe mais.".into());
    }
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    tauri::async_runtime::spawn_blocking(move || {
        std::process::Command::new(program).arg(folder).spawn()
    })
    .await
    .map_err(|error| error.to_string())?
    .map(|_| ())
    .map_err(|error| format!("Não foi possível abrir a pasta: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn executor_sem_permissao_roda_por_uma_copia_no_cache() {
        // O caminho do AppImage (só leitura) e do `.deb` (dono root): a permissão
        // não muda no lugar e a IDE roda uma cópia executável no cache.
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let executor = temp.path().join("ferro-executor-linux-x64");
        fs::write(&executor, b"#!/bin/sh\n").unwrap();
        fs::set_permissions(&executor, fs::Permissions::from_mode(0o644)).unwrap();
        let cache = temp.path().join("cache");

        let copia = runnable_copy(&executor, &cache).unwrap();
        assert_eq!(
            copia,
            cache.join("executores").join("ferro-executor-linux-x64")
        );
        assert_eq!(
            fs::metadata(&copia).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert_eq!(fs::read(&copia).unwrap(), b"#!/bin/sh\n");
        // Da segunda vez, reaproveita a cópia; se o original mudar, copia de novo.
        assert_eq!(runnable_copy(&executor, &cache), Some(copia.clone()));
        fs::write(&executor, b"#!/bin/sh\necho novo\n").unwrap();
        runnable_copy(&executor, &cache).unwrap();
        assert_eq!(fs::read(&copia).unwrap(), b"#!/bin/sh\necho novo\n");
    }

    #[test]
    #[cfg(unix)]
    fn executor_sem_permissao_numa_pasta_gravavel_ganha_o_bit_no_lugar() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let executor = temp.path().join("ferro-executor-linux-x64");
        fs::write(&executor, b"x").unwrap();
        fs::set_permissions(&executor, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(runnable_executor(executor.clone(), None), executor);
        assert_eq!(
            fs::metadata(&executor).unwrap().permissions().mode() & 0o777,
            0o755
        );
    }

    #[test]
    fn nome_do_executavel_vem_do_arquivo() {
        assert_eq!(executable_stem("calculadora.fer"), "calculadora");
        assert_eq!(
            executable_stem("/aula/Minha Calculadora.fer"),
            "Minha-Calculadora"
        );
        assert_eq!(executable_stem("ção.v2.fer"), "ção-v2");
        assert_eq!(executable_stem("???.fer"), "programa");
    }

    #[test]
    fn alvo_do_sistema_pelo_triple() {
        assert_eq!(
            target_for_triple("x86_64-unknown-linux-gnu").map(|t| t.id),
            Some("linux-x64")
        );
        assert_eq!(
            target_for_triple("aarch64-apple-darwin").map(|t| t.id),
            Some("macos-arm64")
        );
        assert_eq!(
            target_for_triple("x86_64-pc-windows-msvc").map(|t| t.id),
            Some("windows-x64")
        );
        assert_eq!(
            target_for_triple("riscv64gc-unknown-linux-gnu").map(|t| t.id),
            None
        );
        assert_eq!(
            find_target("windows-x64").unwrap().executor_resource(),
            "ferro-executor-windows-x64.exe"
        );
    }

    #[test]
    fn versao_da_release() {
        assert_eq!(valid_version(" 1.2.0 ").unwrap(), "1.2.0");
        assert!(valid_version("").is_err());
        assert!(valid_version("1.0/../x").is_err());
    }

    #[test]
    fn zip_da_release_tem_o_executavel_e_o_leia_me() {
        let dir = std::env::temp_dir().join(format!("ferro-release-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("calc-1.0.0-linux-x64.zip");
        let target = find_target("linux-x64").unwrap();
        write_zip(
            &path,
            "calc-1.0.0",
            &[
                ("calc".into(), b"binario".to_vec(), true),
                (
                    "LEIA-ME.txt".into(),
                    readme("calc 1.0.0", "calc", target, false).into_bytes(),
                    false,
                ),
            ],
        )
        .unwrap();
        let mut archive = zip::ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
        let executable = archive.by_name("calc-1.0.0/calc").unwrap();
        assert_eq!(executable.unix_mode().map(|mode| mode & 0o777), Some(0o755));
        drop(executable);
        assert!(archive.by_name("calc-1.0.0/LEIA-ME.txt").is_ok());
        let _ = fs::remove_dir_all(&dir);
    }
}
