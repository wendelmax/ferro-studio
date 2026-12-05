use ferro_formatos::Kind;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

pub(crate) mod programa;
use programa::{
    ProgramaSession, ProgramaTemplateOptions, create_multi_project_in, load_workspace_programa,
};

#[derive(Default)]
struct WorkspaceState {
    next_id: u64,
    roots: HashMap<String, PathBuf>,
    directories: HashMap<String, cap_std::fs::Dir>,
    ids: HashMap<PathBuf, String>,
    programas: HashMap<String, ProgramaSession>,
}

#[derive(Default, Clone)]
pub struct WorkspaceSession(Arc<Mutex<WorkspaceState>>);

/// Pasta do projeto de uma tela e o texto do `.projeto` dela, quando houver,
/// a partir do caminho do `.design` no workspace (ADR 0018, permissões). A
/// tela pode estar solta ou na pasta dela (Emenda 6).
pub(crate) fn screen_project(
    session: &WorkspaceSession,
    workspace_id: &str,
    design_path: &str,
) -> Result<(PathBuf, Option<String>), String> {
    let root = fs::canonicalize(session.root(workspace_id)?)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let design = checked_file(&root, Path::new(design_path), false)?;
    // Numa tela em pasta (`Nome.tela/Nome.design`), o projeto é a pasta de cima.
    let folder = ferro_projeto::project::project_folder_of(&design).to_path_buf();
    if folder.as_os_str().is_empty() {
        return Err("A tela não está numa pasta.".into());
    }
    let manifest = match project_manifest(&folder)?.as_ref() {
        Some(path) => Some(
            fs::read_to_string(path)
                .map_err(|error| format!("Não foi possível ler o manifesto: {error}"))?,
        ),
        None => None,
    };
    Ok((folder, manifest))
}

/// O `.projeto` da pasta do projeto (o primeiro em ordem alfabética).
fn project_manifest(folder: &Path) -> Result<Option<PathBuf>, String> {
    let mut manifests: Vec<PathBuf> = fs::read_dir(folder)
        .map_err(|error| format!("Não foi possível ler a pasta da tela: {error}"))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && ferro_formatos::classify_path(path)
                    .is_some_and(|m| m.kind() == ferro_formatos::Kind::Manifest)
        })
        .collect();
    manifests.sort();
    Ok(manifests.into_iter().next())
}

/// Resolve o mesmo arquivo na preparação e na gravação da correção rápida.
fn permission_manifest(root: &Path, design: &Path) -> Result<PathBuf, String> {
    if !ferro_formatos::classify_path(design).is_some_and(|format| format.kind() == Kind::Design) {
        return Err("A permissão precisa pertencer ao projeto de uma tela .design.".into());
    }
    let manifest = if let Some((_, graph)) = load_workspace_programa(root)? {
        programa::project_for_path(&graph, design)
            .filter(|project| project.manifest.kind == ferro_projeto::project::ProjectKind::Desktop)
            .map(|project| project.path.clone())
            .ok_or("Não foi possível identificar o .projeto Desktop desta tela.")?
    } else {
        let folder = ferro_projeto::project::project_folder_of(design);
        project_manifest(folder)?.ok_or("A tela não está num projeto com .projeto.")?
    };
    checked_file(root, Path::new(&relative_path(root, &manifest)?), false)
}

fn add_permission_in(
    root: &Path,
    design: &Path,
    expected_manifest: &str,
    module: &str,
) -> Result<WorkspacePermissionAdded, String> {
    let manifest = permission_manifest(root, design)?;
    let manifest_path = relative_path(root, &manifest)?;
    if manifest_path != expected_manifest {
        return Err("O manifesto da tela mudou. Tente a correção rápida novamente.".into());
    }
    let source = fs::read_to_string(&manifest)
        .map_err(|error| format!("Não foi possível ler o .projeto: {error}"))?;
    let updated =
        ferro_projeto::project::add_permission(&source, module).map_err(|e| e.to_string())?;
    if updated != source {
        write_relative_file(root, Path::new(&manifest_path), &updated)?;
    }
    Ok(WorkspacePermissionAdded {
        manifest_path,
        source: updated,
    })
}

impl WorkspaceSession {
    fn register(&self, root: PathBuf) -> Result<String, String> {
        let directory = cap_std::fs::Dir::open_ambient_dir(&root, cap_std::ambient_authority())
            .map_err(|error| format!("Não foi possível fixar a pasta do projeto: {error}"))?;
        let mut state = self.0.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(id) = state.ids.get(&root) {
            return Ok(id.clone());
        }
        state.next_id += 1;
        let next_id = state.next_id;
        let id = format!("workspace-{next_id}");
        state.ids.insert(root.clone(), id.clone());
        state.roots.insert(id.clone(), root);
        state.directories.insert(id.clone(), directory);
        Ok(id)
    }

    pub(crate) fn root(&self, id: &str) -> Result<PathBuf, String> {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .roots
            .get(id)
            .cloned()
            .ok_or_else(|| {
                "Esta pasta não está mais aberta. Abra-a novamente para continuar.".into()
            })
    }

    fn close(&self, id: &str) -> Result<(), String> {
        let mut state = self.0.lock().unwrap_or_else(|error| error.into_inner());
        let root = state.roots.remove(id).ok_or_else(|| {
            "Esta pasta não está mais aberta. Abra-a novamente para continuar.".to_string()
        })?;
        state.directories.remove(id);
        state.programas.remove(id);
        if state
            .ids
            .get(&root)
            .is_some_and(|registered_id| registered_id == id)
        {
            state.ids.remove(&root);
        }
        Ok(())
    }

    fn directory(&self, id: &str) -> Result<cap_std::fs::Dir, String> {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .directories
            .get(id)
            .ok_or_else(|| {
                "Esta pasta não está mais aberta. Abra-a novamente para continuar.".to_string()
            })?
            .try_clone()
            .map_err(|error| format!("Não foi possível acessar a pasta aberta: {error}"))
    }
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorkspaceEntry {
    Folder {
        name: String,
        path: String,
        entries: Vec<WorkspaceEntry>,
    },
    File {
        name: String,
        path: String,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceListing {
    id: String,
    name: String,
    preference_key: String,
    entries: Vec<WorkspaceEntry>,
}

/// Projeto criado por um modelo e já aberto.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopProjectCreated {
    listing: WorkspaceListing,
    /// Arquivo para abrir no editor, relativo à pasta do projeto: a tela
    /// inicial ou o programa principal.
    open_path: String,
}

/// Programa de console que o modelo *Programa* cria.
const PROGRAM_FILE: &str = "principal.fer";

/// O nome só entra no comentário: dentro do texto, aspas e chaves teriam de
/// ser escapadas.
fn program_template(name: &str) -> ferro_projeto::project::Template {
    ferro_projeto::project::Template {
        assets: Vec::new(),
        files: vec![ferro_projeto::project::TemplateFile {
            path: PROGRAM_FILE.to_owned(),
            content: format!(
                "// {name}: execute com Shift+F6 e veja a saída no Console.\n\
                 funcao inicio() {{\n    \
                 escreval(\"Olá, mundo!\");\n\
                 }}\n",
            ),
        }],
        directories: Vec::new(),
    }
}

/// Nome do projeto que também serve de nome da pasta.
fn desktop_project_folder_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    ferro_projeto::project::validate_project_name(trimmed)
        .map_err(|e| e.to_string())
        .map_err(|message| format!("{message}."))?;
    if trimmed.starts_with('.') || trimmed.ends_with('.') {
        return Err("O nome do projeto não pode começar nem terminar com ponto.".into());
    }
    if let Some(invalid) = trimmed
        .chars()
        .find(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err(format!(
            "O nome do projeto vira o nome da pasta e não pode ter `{invalid}`."
        ));
    }
    Ok(trimmed.to_owned())
}

/// Cria a pasta `parent/name` com o modelo de projeto desktop (ou com um
/// projeto de exemplo, como o contador). A pasta não pode existir; se algo
/// falhar depois de criá-la, ela é removida.
fn create_desktop_project_in(
    parent: &Path,
    name: &str,
    example: Option<&str>,
) -> Result<PathBuf, String> {
    let folder_name = desktop_project_folder_name(name)?;
    let template = match example {
        Some(id) => {
            ferro_projeto::project::example_template(id, &folder_name).map_err(|e| e.to_string())?
        }
        None => {
            ferro_projeto::project::desktop_template(&folder_name).map_err(|e| e.to_string())?
        }
    };
    create_project_in(parent, &folder_name, &template)
}

/// Cria a pasta `parent/name` com o modelo *Programa*: um `principal.fer`
/// com a função `inicio`, sem manifesto nem telas.
fn create_program_project_in(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let folder_name = desktop_project_folder_name(name)?;
    create_project_in(parent, &folder_name, &program_template(&folder_name))
}

fn create_project_in(
    parent: &Path,
    folder_name: &str,
    template: &ferro_projeto::project::Template,
) -> Result<PathBuf, String> {
    let parent = fs::canonicalize(parent)
        .map_err(|_| "A pasta escolhida não está disponível.".to_string())?;
    if !parent.is_dir() {
        return Err("A seleção não é uma pasta.".into());
    }
    let folder = parent.join(folder_name);
    fs::create_dir(&folder).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!("Já existe uma pasta chamada \"{folder_name}\" nesse local.")
        } else {
            format!("Não foi possível criar a pasta do projeto: {error}")
        }
    })?;
    let written = (|| -> std::io::Result<()> {
        for directory in &template.directories {
            fs::create_dir(folder.join(directory))?;
        }
        for file in &template.files {
            use std::io::Write as _;
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(folder.join(&file.path))?
                .write_all(file.content.as_bytes())?;
        }
        for asset in &template.assets {
            use std::io::Write as _;
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(folder.join(&asset.path))?
                .write_all(asset.content)?;
        }
        Ok(())
    })();
    if let Err(error) = written {
        let _ = fs::remove_dir_all(&folder);
        return Err(format!(
            "Não foi possível criar os arquivos do projeto: {error}"
        ));
    }
    Ok(folder)
}

fn workspace_preference_key(root: &Path) -> String {
    let canonical = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let digest = Sha256::digest(canonical.to_string_lossy().as_bytes());
    let hex = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!("sha256-{hex}")
}

const LAST_WORKSPACE_FILE: &str = "last-workspace.json";

fn save_last_workspace(config_dir: &Path, root: &Path) -> Result<(), String> {
    let root = fs::canonicalize(root)
        .map_err(|error| format!("Não foi possível salvar a pasta do projeto: {error}"))?;
    let root = root.to_str().ok_or_else(|| {
        "O caminho do projeto não pode ser representado nesta interface.".to_string()
    })?;
    let encoded = serde_json::to_vec(root)
        .map_err(|error| format!("Não foi possível salvar a pasta do projeto: {error}"))?;
    fs::create_dir_all(config_dir)
        .map_err(|error| format!("Não foi possível acessar as preferências da IDE: {error}"))?;

    let saved_path = config_dir.join(LAST_WORKSPACE_FILE);
    let temporary_path = config_dir.join(format!("{LAST_WORKSPACE_FILE}.tmp"));
    fs::write(&temporary_path, encoded)
        .map_err(|error| format!("Não foi possível salvar a pasta do projeto: {error}"))?;
    match fs::rename(&temporary_path, &saved_path) {
        Ok(()) => Ok(()),
        Err(error) if saved_path.exists() => {
            fs::remove_file(&saved_path).map_err(|remove_error| {
                format!("Não foi possível atualizar a pasta salva: {remove_error}")
            })?;
            fs::rename(&temporary_path, &saved_path).map_err(|rename_error| {
                format!("Não foi possível salvar a pasta do projeto: {rename_error}; {error}")
            })
        }
        Err(error) => Err(format!(
            "Não foi possível salvar a pasta do projeto: {error}"
        )),
    }
}

fn load_last_workspace(config_dir: &Path) -> Result<Option<PathBuf>, String> {
    let saved_path = config_dir.join(LAST_WORKSPACE_FILE);
    let encoded = match fs::read(&saved_path) {
        Ok(encoded) => encoded,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "Não foi possível ler as preferências da IDE: {error}"
            ));
        }
    };
    let Ok(path) = serde_json::from_slice::<String>(&encoded) else {
        clear_last_workspace(config_dir)?;
        return Ok(None);
    };
    if path.is_empty() {
        clear_last_workspace(config_dir)?;
        return Ok(None);
    }
    let path = PathBuf::from(path);
    if !path.is_absolute() {
        clear_last_workspace(config_dir)?;
        return Ok(None);
    }
    Ok(Some(path))
}

fn clear_last_workspace(config_dir: &Path) -> Result<(), String> {
    match fs::remove_file(config_dir.join(LAST_WORKSPACE_FILE)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Não foi possível limpar a preferência de projeto: {error}"
        )),
    }
}

fn restore_saved_workspace(
    session: &WorkspaceSession,
    config_dir: &Path,
) -> Result<Option<WorkspaceListing>, String> {
    let Some(saved_root) = load_last_workspace(config_dir)? else {
        return Ok(None);
    };
    let Ok(root) = fs::canonicalize(saved_root) else {
        clear_last_workspace(config_dir)?;
        return Ok(None);
    };
    if !root.is_dir() {
        clear_last_workspace(config_dir)?;
        return Ok(None);
    }
    let entries = list_entries(&root)?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto")
        .to_string();
    let preference_key = workspace_preference_key(&root);
    let id = session.register(root)?;
    Ok(Some(WorkspaceListing {
        id,
        name,
        preference_key,
        entries,
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFile {
    path: String,
    relative_path: String,
    source: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFilePath {
    path: String,
    relative_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRenameResult {
    listing: WorkspaceListing,
    file: WorkspaceFilePath,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceDeleteResult {
    listing: WorkspaceListing,
    file: WorkspaceFilePath,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceExportResult {
    project_name: String,
    file_count: usize,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CargoScaffoldExportResult {
    project_dir: String,
    manifest_path: String,
    main_path: String,
    package_name: String,
}

fn copy_selected_files_from_dir_with_hook(
    source: &cap_std::fs::Dir,
    source_root_path: &Path,
    project_name: &str,
    destination_parent: &Path,
    selected_paths: &[String],
    mut before_copy: impl FnMut(&str) -> Result<(), String>,
) -> Result<WorkspaceExportResult, String> {
    if selected_paths.is_empty() {
        return Err("Selecione ao menos um arquivo para exportar.".into());
    }

    let source_root_path = fs::canonicalize(source_root_path)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let destination_parent = fs::canonicalize(destination_parent)
        .map_err(|_| "A pasta de destino não está mais disponível.".to_string())?;
    if !path_matches_directory_handle(&source_root_path, source) {
        return Err(
            "A pasta aberta mudou desde que o projeto foi carregado. Abra-a novamente.".into(),
        );
    }
    if !destination_parent.is_dir() {
        return Err("A origem ou o destino não é uma pasta disponível.".into());
    }
    if destination_parent.starts_with(&source_root_path) {
        return Err("Escolha uma pasta de destino fora do projeto aberto.".into());
    }
    let selected_paths: BTreeSet<_> = selected_paths.iter().cloned().collect();
    let mut inputs = Vec::with_capacity(selected_paths.len());
    for relative in &selected_paths {
        inputs.push((
            relative.clone(),
            open_selected_file(source, &source_root_path, relative)?,
        ));
    }

    let destination =
        cap_std::fs::Dir::open_ambient_dir(&destination_parent, cap_std::ambient_authority())
            .map_err(|error| format!("Não foi possível abrir a pasta de destino: {error}"))?;
    destination.create_dir(project_name).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!("Já existe uma pasta chamada ‘{project_name}’ no destino escolhido.")
        } else {
            format!("Não foi possível criar a pasta exportada: {error}")
        }
    })?;
    let exported = destination
        .open_dir(project_name)
        .map_err(|error| format!("Não foi possível acessar a pasta exportada: {error}"))?;

    let mut created_files: Vec<(cap_std::fs::Dir, OsString)> = Vec::new();
    let mut created_directories: Vec<(cap_std::fs::Dir, OsString)> = Vec::new();
    let copy_result = (|| {
        for (relative, mut input) in inputs {
            before_copy(&relative)?;
            let relative_path = Path::new(&relative);
            let parent = if let Some(parent_path) = relative_path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
            {
                open_or_create_export_parent(&exported, parent_path, &mut created_directories)
                    .map_err(|error| {
                        format!("Não foi possível criar a subpasta de ‘{relative}’: {error}")
                    })?
            } else {
                exported.try_clone().map_err(|error| {
                    format!("Não foi possível acessar a pasta exportada: {error}")
                })?
            };
            let file_name = relative_path
                .file_name()
                .ok_or_else(|| "O caminho do arquivo é inválido.".to_string())?
                .to_os_string();
            let mut options = cap_std::fs::OpenOptions::new();
            options.write(true).create_new(true);
            let mut output = parent.open_with(&file_name, &options).map_err(|error| {
                format!("Não foi possível criar o arquivo exportado ‘{relative}’ sem sobrescrever: {error}")
            })?;
            created_files.push((parent, file_name));
            std::io::copy(&mut input, &mut output)
                .map_err(|error| format!("Não foi possível copiar ‘{relative}’: {error}"))?;
        }
        Ok(())
    })();

    if let Err(error) = copy_result {
        if let Err(cleanup_error) = rollback_export(
            &destination,
            project_name,
            exported,
            created_files,
            created_directories,
        ) {
            return Err(format!(
                "{error} A limpeza da cópia parcial também falhou: {cleanup_error}"
            ));
        }
        return Err(error);
    }

    Ok(WorkspaceExportResult {
        project_name: project_name.to_string(),
        file_count: selected_paths.len(),
    })
}

fn open_selected_file(
    source: &cap_std::fs::Dir,
    source_root_path: &Path,
    relative: &str,
) -> Result<cap_std::fs::File, String> {
    open_selected_file_with_hook(source, source_root_path, relative, |_| Ok(()))
}

fn open_selected_file_with_hook(
    source: &cap_std::fs::Dir,
    source_root_path: &Path,
    relative: &str,
    mut after_metadata: impl FnMut(&Path) -> Result<(), String>,
) -> Result<cap_std::fs::File, String> {
    let relative_path = Path::new(relative);
    if relative_path.as_os_str().is_empty()
        || relative_path.is_absolute()
        || relative_path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("O caminho do arquivo é inválido.".into());
    }

    let components: Vec<_> = relative_path.components().collect();
    let mut current = source
        .try_clone()
        .map_err(|error| format!("Não foi possível acessar o projeto: {error}"))?;
    let mut checked_path = source_root_path.to_path_buf();
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(name) = component else {
            return Err("O caminho do arquivo é inválido.".into());
        };
        let metadata = current
            .symlink_metadata(name)
            .map_err(|_| "O arquivo não está mais disponível.".to_string())?;
        checked_path.push(name);
        if metadata.file_type().is_symlink() {
            return Err("Links simbólicos não podem ser exportados.".into());
        }
        let is_last = index + 1 == components.len();
        let path_metadata = fs::symlink_metadata(&checked_path)
            .map_err(|_| "O arquivo selecionado mudou durante a validação.".to_string())?;
        if path_metadata.file_type().is_symlink() {
            return Err("Links simbólicos não podem ser exportados.".into());
        }
        let validated_handle = open_path_handle(&checked_path, !is_last)
            .map_err(|_| "O arquivo selecionado mudou durante a validação.".to_string())?;
        if is_last {
            if !metadata.is_file()
                || !(supported_program(relative_path)
                    || is_exercise(relative_path)
                    || supported_markup(relative_path))
            {
                return Err(format!(
                    "O explorador só exporta arquivos {}.",
                    all_extensions()
                ));
            }
            after_metadata(relative_path)?;
            let file = current
                .open(name)
                .map_err(|_| "O arquivo selecionado não pode ser lido.".to_string())?;
            let opened_handle = file
                .try_clone()
                .map(cap_std::fs::File::into_std)
                .map_err(|_| "O arquivo selecionado não pode ser lido.".to_string())?;
            if !same_file_identity(&validated_handle, &opened_handle) {
                return Err(
                    "O arquivo mudou durante a validação. Atualize o Explorador e tente novamente."
                        .into(),
                );
            }
            return Ok(file);
        }
        if !metadata.is_dir() {
            return Err("O caminho do arquivo é inválido.".into());
        }
        after_metadata(relative_path)?;
        let opened = current
            .open_dir(name)
            .map_err(|_| "A subpasta selecionada não está mais disponível.".to_string())?;
        let opened_handle = opened
            .try_clone()
            .map_err(|_| "A subpasta selecionada não está mais disponível.".to_string())?
            .into_std_file();
        if !same_file_identity(&validated_handle, &opened_handle) {
            return Err(
                "A pasta mudou durante a validação. Atualize o Explorador e tente novamente."
                    .into(),
            );
        }
        current = opened;
    }
    Err("O caminho do arquivo é inválido.".into())
}

fn open_path_handle(path: &Path, directory: bool) -> std::io::Result<fs::File> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        let mut options = fs::OpenOptions::new();
        options.read(true).custom_flags(
            FILE_FLAG_OPEN_REPARSE_POINT
                | if directory {
                    FILE_FLAG_BACKUP_SEMANTICS
                } else {
                    0
                },
        );
        options.open(path)
    }
    #[cfg(not(windows))]
    {
        let _ = directory;
        fs::File::open(path)
    }
}

fn open_or_create_export_parent(
    root: &cap_std::fs::Dir,
    relative: &Path,
    created: &mut Vec<(cap_std::fs::Dir, OsString)>,
) -> std::io::Result<cap_std::fs::Dir> {
    let mut current = root.try_clone()?;
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "caminho de subpasta inválido",
            ));
        };
        let name = name.to_os_string();
        match current.symlink_metadata(&name) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    "o caminho de destino existe e não é uma pasta segura",
                ));
            }
            Ok(_) => current = current.open_dir(&name)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let parent = current.try_clone()?;
                current.create_dir(&name)?;
                created.push((parent, name.clone()));
                current = current.open_dir(&name)?;
            }
            Err(error) => return Err(error),
        }
    }
    Ok(current)
}

fn rollback_export(
    parent: &cap_std::fs::Dir,
    project_name: &str,
    exported: cap_std::fs::Dir,
    created_files: Vec<(cap_std::fs::Dir, OsString)>,
    created_directories: Vec<(cap_std::fs::Dir, OsString)>,
) -> Result<(), String> {
    let mut errors = Vec::new();
    for (directory, name) in created_files.iter().rev() {
        if let Err(error) = directory.remove_file(name)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            errors.push(error.to_string());
        }
    }
    for (directory, name) in created_directories.iter().rev() {
        if let Err(error) = directory.remove_dir(name)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            errors.push(error.to_string());
        }
    }
    if errors.is_empty() {
        if same_directory_identity(parent, project_name, &exported) {
            drop(exported);
            drop(created_files);
            drop(created_directories);
            if let Err(error) = parent.remove_dir(project_name) {
                errors.push(error.to_string());
            }
        } else {
            errors.push(
                "a pasta de destino não corresponde mais à criada pela exportação; o conteúdo externo foi preservado"
                    .into(),
            );
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn path_matches_directory_handle(path: &Path, directory: &cap_std::fs::Dir) -> bool {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return false;
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return false;
    }
    let Ok(path_handle) = open_path_handle(path, true) else {
        return false;
    };
    let Ok(handle) = directory
        .try_clone()
        .map(|directory| directory.into_std_file())
    else {
        return false;
    };
    same_file_identity(&path_handle, &handle)
}

fn same_directory_identity(
    parent: &cap_std::fs::Dir,
    name: &str,
    expected: &cap_std::fs::Dir,
) -> bool {
    let Ok(entry_metadata) = parent.symlink_metadata(name) else {
        return false;
    };
    if entry_metadata.file_type().is_symlink() || !entry_metadata.is_dir() {
        return false;
    }
    let Ok(actual) = parent.open_dir(name).map(cap_std::fs::Dir::into_std_file) else {
        return false;
    };
    let Ok(expected) = expected
        .try_clone()
        .map(|directory| directory.into_std_file())
    else {
        return false;
    };
    same_file_identity(&actual, &expected)
}

#[cfg(unix)]
fn same_file_identity(left: &fs::File, right: &fs::File) -> bool {
    use std::os::unix::fs::MetadataExt;
    let (Ok(left), Ok(right)) = (left.metadata(), right.metadata()) else {
        return false;
    };
    left.dev() == right.dev() && left.ino() == right.ino()
}

#[cfg(windows)]
fn same_file_identity(left: &fs::File, right: &fs::File) -> bool {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;

    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[repr(C)]
    struct FileInformation {
        attributes: u32,
        creation_time: FileTime,
        last_access_time: FileTime,
        last_write_time: FileTime,
        volume_serial_number: u32,
        file_size_high: u32,
        file_size_low: u32,
        number_of_links: u32,
        file_index_high: u32,
        file_index_low: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandle(file: *mut c_void, information: *mut FileInformation) -> i32;
    }

    fn identity(file: &fs::File) -> Option<(u32, u32, u32)> {
        let mut information = std::mem::MaybeUninit::<FileInformation>::uninit();
        // SAFETY: the handle is live for this call and the pointer refers to a correctly sized output struct.
        let succeeded = unsafe {
            GetFileInformationByHandle(file.as_raw_handle().cast(), information.as_mut_ptr())
        };
        if succeeded == 0 {
            return None;
        }
        // SAFETY: GetFileInformationByHandle initialized the output struct on success.
        let information = unsafe { information.assume_init() };
        Some((
            information.volume_serial_number,
            information.file_index_high,
            information.file_index_low,
        ))
    }

    identity(left)
        .zip(identity(right))
        .is_some_and(|(left, right)| left == right)
}

#[cfg(not(any(unix, windows)))]
fn same_file_identity(_left: &fs::File, _right: &fs::File) -> bool {
    false
}

// O que é cada arquivo vem da tabela única de formatos (ADR 0023, Emenda 2).

fn is_legacy_extension(path: &Path) -> bool {
    ferro_formatos::is_retired_path(path)
}

fn file_kind(path: &Path) -> Option<Kind> {
    ferro_formatos::classify_path(path).map(|m| m.kind())
}

/// Tudo o que o explorador lista, abre, renomeia, exporta e exclui.
fn supported_source(path: &Path) -> bool {
    file_kind(path).is_some()
}

/// Marcação de projetos desktop (ADR 0018): o desenho de uma tela e o
/// manifesto.
fn supported_markup(path: &Path) -> bool {
    file_kind(path).is_some_and(Kind::is_markup)
}

fn supported_program(path: &Path) -> bool {
    file_kind(path).is_some_and(Kind::is_program)
}

/// Extensões de tudo o que o explorador aceita, para mensagens.
fn all_extensions() -> String {
    ferro_formatos::describe(&ferro_formatos::all_kinds())
}

/// Subpasta existente do workspace (`""` é a raiz), sem links simbólicos.
fn checked_folder(root: &Path, folder: &str) -> Result<PathBuf, String> {
    let root = fs::canonicalize(root)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let mut candidate = root.clone();
    for segment in folder.split('/').filter(|segment| !segment.is_empty()) {
        let path = Path::new(segment);
        if !matches!(path.components().next(), Some(Component::Normal(_)))
            || path.components().count() != 1
        {
            return Err("A pasta é inválida.".into());
        }
        candidate.push(segment);
        let metadata = fs::symlink_metadata(&candidate)
            .map_err(|_| "A pasta não está mais disponível.".to_string())?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err("A pasta é inválida.".into());
        }
    }
    Ok(candidate)
}

/// Cria a tela `name` na pasta `project`: `name.tela/` com o `.design` e o
/// `.fer` (ADR 0018, Emenda 6). Devolve o caminho do `.design`.
fn create_screen_in(project: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    let files = ferro_projeto::project::screen_template(name, name).map_err(|e| e.to_string())?;
    if ferro_projeto::project::find_screen(project, name).is_some() {
        return Err(format!("O projeto já tem a tela `{name}`."));
    }
    let folder = project.join(ferro_projeto::project::screen_folder(name));
    fs::create_dir(&folder).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!("Já existe a pasta `{name}.tela`.")
        } else {
            format!("Não foi possível criar a pasta da tela: {error}")
        }
    })?;
    let written = files.iter().try_for_each(|file| {
        use std::io::Write as _;
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(project.join(&file.path))?
            .write_all(file.content.as_bytes())
    });
    if let Err(error) = written {
        let _ = fs::remove_dir_all(&folder);
        return Err(format!(
            "Não foi possível criar os arquivos da tela: {error}"
        ));
    }
    Ok(project.join(&files[0].path))
}

/// Põe uma tela solta (`Nome.design` com o `Nome.fer` ao lado) na pasta
/// `Nome.tela`. Sem `.fer`, cria o código da tela. Devolve os arquivos
/// movidos, de onde para onde, já com o `.design` primeiro.
fn convert_screen_in(design: &Path) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let name = design
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| "O nome da tela é inválido.".to_string())?;
    ferro_projeto::project::validate_screen_name(name).map_err(|e| e.to_string())?;
    let project = design
        .parent()
        .ok_or_else(|| "A tela não está numa pasta.".to_string())?;
    if ferro_projeto::project::project_folder_of(design) != project {
        return Err(format!("A tela `{name}` já está na pasta `{name}.tela`."));
    }
    let folder = project.join(ferro_projeto::project::screen_folder(name));
    fs::create_dir(&folder).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!("Já existe a pasta `{name}.tela`; mova ou apague a outra antes de converter.")
        } else {
            format!("Não foi possível criar a pasta da tela: {error}")
        }
    })?;
    let code = design.with_extension("fer");
    let mut moves = vec![(
        design.to_path_buf(),
        folder.join(format!("{name}.{}", ferro_tela::FILE_EXTENSION)),
    )];
    if code.is_file() {
        moves.push((code, folder.join(format!("{name}.fer"))));
    }
    let mut done: Vec<&(PathBuf, PathBuf)> = Vec::new();
    for pair in &moves {
        if let Err(error) = fs::rename(&pair.0, &pair.1) {
            for (from, to) in done.iter().rev() {
                let _ = fs::rename(to, from);
            }
            let _ = fs::remove_dir(&folder);
            return Err(format!(
                "Não foi possível mover {}: {error}",
                pair.0.display()
            ));
        }
        done.push(pair);
    }
    if moves.len() == 1 {
        let code = folder.join(format!("{name}.fer"));
        if let Err(error) = fs::write(&code, ferro_projeto::project::code_behind_template(name)) {
            eprintln!("Não foi possível criar {}: {error}", code.display());
        }
    }
    Ok(moves)
}

/// Resultado de renomear uma tela: arquivos movidos (de onde para onde) e
/// arquivos que ficaram no lugar com o texto trocado.
#[derive(Debug)]
struct ScreenRename {
    moved: Vec<(PathBuf, PathBuf)>,
    changed: Vec<PathBuf>,
}

/// Renomeia uma tela (ADR 0018, Emenda 6): a pasta `Nome.tela`, os dois
/// arquivos, o `Nome` da `<Janela>`, o tipo da janela no `.fer`, os
/// `Telas.abrir("Nome")` das outras telas e a `JanelaInicial` do `.projeto`.
/// Tudo é preparado antes de mexer no disco; a tela solta continua solta.
fn rename_screen_in(design: &Path, new_name: &str) -> Result<ScreenRename, String> {
    use ferro_projeto::project;
    let new_name = new_name.trim();
    project::validate_screen_name(new_name).map_err(|e| e.to_string())?;
    let old = design
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| "O nome da tela é inválido.".to_string())?
        .to_owned();
    if old == new_name {
        return Err(format!("A tela já se chama `{new_name}`."));
    }
    let project_folder = project::project_folder_of(design).to_path_buf();
    let bundle = design
        .parent()
        .filter(|parent| *parent != project_folder)
        .map(Path::to_path_buf);
    if project::find_screen(&project_folder, new_name).is_some()
        || project_folder
            .join(project::screen_folder(new_name))
            .exists()
    {
        return Err(format!("O projeto já tem a tela `{new_name}`."));
    }
    let code = design.with_extension("fer");
    let read = |path: &Path| {
        fs::read_to_string(path)
            .map_err(|error| format!("Não foi possível ler {}: {error}", path.display()))
    };
    let set_root = |source: &str, attribute: &str, value: &str| {
        ferro_tela::edit::edit_source(
            source,
            &[ferro_tela::edit::Edit::SetAttribute {
                path: Vec::new(),
                name: attribute.into(),
                value: value.into(),
            }],
        )
        .map_err(|error| error.to_string())
    };

    // 1. Os textos novos, sem tocar no disco.
    let mut writes: Vec<(PathBuf, String)> = vec![(
        design.to_path_buf(),
        set_root(&read(design)?, "Nome", new_name)?,
    )];
    if code.is_file() {
        let text = read(&code)?.replacen(
            &format!("// Código da tela {old}."),
            &format!("// Código da tela {new_name}."),
            1,
        );
        writes.push((
            code.clone(),
            ferro_service::rename_screen_in_code(&text, &old, new_name),
        ));
    }
    for other in project::list_screens(&project_folder) {
        if other.name == old || !other.code.is_file() {
            continue;
        }
        let text = read(&other.code)?;
        let renamed = ferro_service::rename_screen_in_code(&text, &old, new_name);
        if renamed != text {
            writes.push((other.code, renamed));
        }
    }
    let manifests = fs::read_dir(&project_folder)
        .map_err(|error| format!("Não foi possível ler a pasta do projeto: {error}"))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && ferro_formatos::classify_path(path)
                    .is_some_and(|m| m.kind() == ferro_formatos::Kind::Manifest)
        });
    for manifest in manifests {
        let text = read(&manifest)?;
        let starts_here = project::analyze_manifest(&text)
            .manifest
            .is_some_and(|m| m.start_window == old);
        if starts_here {
            writes.push((manifest, set_root(&text, "JanelaInicial", new_name)?));
        }
    }

    // 2. Grava os textos e só então move os arquivos.
    for (path, text) in &writes {
        fs::write(path, text)
            .map_err(|error| format!("Não foi possível gravar {}: {error}", path.display()))?;
    }
    let file = |folder: &Path, ext: &str| folder.join(format!("{new_name}.{ext}"));
    let mut moved = Vec::new();
    let parts_folder = bundle.clone().unwrap_or_else(|| project_folder.clone());
    let mut parts = vec![(
        design.to_path_buf(),
        file(&parts_folder, ferro_tela::FILE_EXTENSION),
    )];
    if code.is_file() {
        parts.push((code.clone(), file(&parts_folder, "fer")));
    }
    for (from, to) in &parts {
        fs::rename(from, to)
            .map_err(|error| format!("Não foi possível renomear {}: {error}", from.display()))?;
    }
    if let Some(bundle) = &bundle {
        let target = project_folder.join(project::screen_folder(new_name));
        fs::rename(bundle, &target).map_err(|error| {
            format!(
                "Não foi possível renomear a pasta {}: {error}",
                bundle.display()
            )
        })?;
        for (from, to) in parts {
            moved.push((from, target.join(to.file_name().unwrap_or_default())));
        }
    } else {
        moved = parts;
    }
    let changed = writes
        .into_iter()
        .map(|(path, _)| path)
        .filter(|path| path != design && *path != code)
        .collect();
    Ok(ScreenRename { moved, changed })
}

fn listing_of(workspace_id: String, root: &Path) -> Result<WorkspaceListing, String> {
    Ok(WorkspaceListing {
        id: workspace_id,
        name: root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Projeto")
            .to_string(),
        preference_key: workspace_preference_key(root),
        entries: list_entries(root)?,
    })
}

fn file_path_of(root: &Path, path: &Path) -> Result<WorkspaceFilePath, String> {
    Ok(WorkspaceFilePath {
        path: path.to_str().map(str::to_string).ok_or_else(|| {
            "O caminho do arquivo não pode ser representado nesta interface.".to_string()
        })?,
        relative_path: relative_path(root, path)?,
    })
}

fn relative_path(root: &Path, path: &Path) -> Result<String, String> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| "O caminho está fora da pasta aberta.".to_string())?;
    relative
        .to_str()
        .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))
        .ok_or_else(|| "O nome do arquivo não pode ser representado nesta interface.".to_string())
}

fn list_folder(root: &Path, folder: &Path) -> Result<Vec<WorkspaceEntry>, String> {
    let entries = fs::read_dir(folder)
        .map_err(|error| format!("Não foi possível listar a pasta: {error}"))?;
    let mut ordered = BTreeMap::new();
    for entry in entries {
        let entry =
            entry.map_err(|error| format!("Não foi possível ler uma entrada da pasta: {error}"))?;
        let file_type = entry
            .file_type()
            .map_err(|error| format!("Não foi possível inspecionar uma entrada: {error}"))?;
        if file_type.is_symlink() || entry.file_name().to_str().is_none() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            let children = list_folder(root, &path)?;
            if !children.is_empty() {
                ordered.insert(entry.file_name(), (path, Some(children)));
            }
        } else if file_type.is_file() && supported_source(&path) {
            ordered.insert(entry.file_name(), (path, None));
        }
    }

    ordered
        .into_values()
        .map(|(path, children)| {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| {
                    "O nome do arquivo não pode ser representado nesta interface.".to_string()
                })?
                .to_string();
            let path = relative_path(root, &path)?;
            Ok(match children {
                Some(entries) => WorkspaceEntry::Folder {
                    name,
                    path,
                    entries,
                },
                None => WorkspaceEntry::File { name, path },
            })
        })
        .collect()
}

fn list_entries(root: &Path) -> Result<Vec<WorkspaceEntry>, String> {
    if !root.is_dir() {
        return Err("A pasta selecionada não está disponível.".into());
    }
    list_folder(root, root)
}

fn remove_file_from_listing(entries: &mut Vec<WorkspaceEntry>, relative_path: &str) {
    entries.retain_mut(|entry| match entry {
        WorkspaceEntry::File { path, .. } => path != relative_path,
        WorkspaceEntry::Folder { entries, .. } => {
            remove_file_from_listing(entries, relative_path);
            !entries.is_empty()
        }
    });
}

pub(crate) fn checked_file(
    root: &Path,
    relative: &Path,
    allow_exercise: bool,
) -> Result<PathBuf, String> {
    let candidate = checked_existing_file(root, relative)?;
    let metadata =
        fs::metadata(&candidate).map_err(|_| "O arquivo não está mais disponível.".to_string())?;
    if !metadata.is_file()
        || !(supported_program(&candidate)
            || supported_markup(&candidate)
            || allow_exercise && is_exercise(&candidate))
    {
        if is_legacy_extension(&candidate) {
            return Err("Arquivos legados .por e .pex não são suportados no Ferro Studio.".into());
        }
        return Err(format!(
            "O explorador só abre arquivos {}.",
            all_extensions()
        ));
    }
    Ok(candidate)
}

/// Caminho relativo existente dentro do workspace, recusando symlinks. A
/// checagem de extensão fica a cargo do serviço que consome o arquivo.
fn checked_existing_file(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    if relative.as_os_str().is_empty()
        || relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("O caminho do arquivo é inválido.".into());
    }
    let root = fs::canonicalize(root)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let mut candidate = root.clone();
    let components: Vec<_> = relative.components().collect();
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(name) = component else {
            return Err("O caminho do arquivo é inválido.".into());
        };
        candidate.push(name);
        let metadata = fs::symlink_metadata(&candidate)
            .map_err(|_| "O arquivo não está mais disponível.".to_string())?;
        if metadata.file_type().is_symlink() {
            return Err("Links simbólicos não podem ser abertos pelo explorador.".into());
        }
        if index + 1 < components.len() && !metadata.is_dir() {
            return Err("O caminho do arquivo é inválido.".into());
        }
    }
    let canonical = fs::canonicalize(&candidate)
        .map_err(|_| "O arquivo não está mais disponível.".to_string())?;
    if !canonical.starts_with(&root) {
        return Err("O arquivo está fora da pasta aberta.".into());
    }
    Ok(canonical)
}

/// Descobre o Cargo.toml mais próximo do arquivo Rust sem sair do workspace aberto.
pub(super) fn cargo_project_for_source(
    session: &WorkspaceSession,
    workspace_id: &str,
    relative_source: &str,
) -> Result<Option<PathBuf>, String> {
    cargo_project_and_source(session, workspace_id, relative_source)
        .map(|result| result.map(|(project, _source)| project))
}

pub(super) fn cargo_project_and_source(
    session: &WorkspaceSession,
    workspace_id: &str,
    relative_source: &str,
) -> Result<Option<(PathBuf, PathBuf)>, String> {
    let root = fs::canonicalize(session.root(workspace_id)?)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let source = checked_file(&root, Path::new(relative_source), false)?;
    if file_kind(&source) != Some(Kind::Rust) {
        return Err(format!(
            "A execução Cargo exige um arquivo {} do workspace.",
            ferro_formatos::describe(&[Kind::Rust])
        ));
    }
    let mut directory = source.parent();
    while let Some(candidate) = directory {
        let manifest = candidate.join("Cargo.toml");
        match fs::symlink_metadata(&manifest) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err("Cargo.toml não pode ser um link simbólico.".into());
            }
            Ok(metadata) if metadata.is_file() => {
                let canonical = fs::canonicalize(candidate)
                    .map_err(|_| "A pasta do projeto Cargo não está disponível.".to_string())?;
                if !canonical.starts_with(&root) {
                    return Err("O projeto Cargo está fora da pasta aberta.".into());
                }
                return Ok(Some((canonical, source)));
            }
            Ok(_) => return Err("Cargo.toml não é um arquivo regular.".into()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Não foi possível verificar Cargo.toml: {error}")),
        }
        if candidate == root {
            break;
        }
        directory = candidate.parent();
    }
    Ok(None)
}

fn is_exercise(path: &Path) -> bool {
    file_kind(path) == Some(Kind::Lesson)
}

fn write_relative_file(root: &Path, relative: &Path, source: &str) -> Result<(), String> {
    if !supported_program(relative) && !supported_markup(relative) {
        return Err(format!(
            "Apenas arquivos {} podem ser salvos pelo explorador.",
            ferro_formatos::describe(&[
                Kind::Source,
                Kind::Rust,
                Kind::Design,
                Kind::Scene,
                Kind::Manifest
            ])
        ));
    }
    let path = checked_file(root, relative, false)?;
    fs::write(path, source).map_err(|error| format!("Não foi possível salvar o arquivo: {error}"))
}

fn create_source_file_in_folder(
    root: &Path,
    file_name: &str,
    folder: Option<&str>,
) -> Result<String, String> {
    let relative = Path::new(file_name);
    if file_name.trim().is_empty()
        || file_name == "."
        || file_name == ".."
        || file_name.contains('/')
        || file_name.contains('\\')
        || relative.components().count() != 1
        || !matches!(relative.components().next(), Some(Component::Normal(_)))
    {
        return Err("Informe um nome de arquivo sem pastas.".into());
    }
    let scene_file = file_kind(relative) == Some(Kind::Scene);
    if !supported_program(relative) && !scene_file {
        return Err(format!(
            "O arquivo deve usar {}.",
            ferro_formatos::describe(&[Kind::Source, Kind::Rust, Kind::Scene])
        ));
    }

    let root = fs::canonicalize(root)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    if !root.is_dir() {
        return Err("A pasta aberta não está mais disponível.".into());
    }

    let mut created_directories = Vec::new();
    let result = (|| {
        let mut target_dir = root.clone();
        let mut normalized_segments: Vec<&str> = Vec::new();
        if let Some(raw_folder) = folder {
            let trimmed = raw_folder.trim();
            if !trimmed.is_empty() {
                if trimmed.contains('\\') {
                    return Err("Use '/' para separar subpastas.".into());
                }
                if trimmed.starts_with('/') || Path::new(trimmed).is_absolute() {
                    return Err("Informe uma subpasta relativa dentro do projeto.".into());
                }
                for segment in trimmed.trim_end_matches('/').split('/') {
                    if segment.is_empty() || segment == "." || segment == ".." {
                        return Err(
                            "Informe uma subpasta relativa válida dentro do projeto.".into()
                        );
                    }
                    let segment_path = Path::new(segment);
                    if segment_path.components().count() != 1
                        || !matches!(segment_path.components().next(), Some(Component::Normal(_)))
                    {
                        return Err(
                            "Informe uma subpasta relativa válida dentro do projeto.".into()
                        );
                    }
                    target_dir.push(segment);
                    match fs::symlink_metadata(&target_dir) {
                        Ok(metadata) if metadata.file_type().is_symlink() => {
                            return Err(
                                "Links simbólicos não podem ser usados como subpasta.".into()
                            );
                        }
                        Ok(metadata) if metadata.is_dir() => {}
                        Ok(_) => {
                            return Err("Já existe um arquivo com o mesmo nome da subpasta.".into());
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                            fs::create_dir(&target_dir).map_err(|create_error| {
                                format!("Não foi possível criar a subpasta: {create_error}")
                            })?;
                            created_directories.push(target_dir.clone());
                        }
                        Err(error) => {
                            return Err(format!("Não foi possível acessar a subpasta: {error}"));
                        }
                    }
                    normalized_segments.push(segment);
                }
                let canonical_dir = fs::canonicalize(&target_dir)
                    .map_err(|_| "Não foi possível acessar a subpasta criada.".to_string())?;
                if !canonical_dir.starts_with(&root) {
                    return Err("A subpasta está fora da pasta aberta.".into());
                }
                target_dir = canonical_dir;
            }
        }

        let path = target_dir.join(relative);
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    "Já existe um arquivo com esse nome.".into()
                } else {
                    format!("Não foi possível criar o arquivo: {error}")
                }
            })?;
        if scene_file {
            let stem = file_name
                .rsplit_once('.')
                .map_or(file_name, |(stem, _)| stem);
            let xml_name = stem
                .replace('&', "&amp;")
                .replace('"', "&quot;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            let mut dimensions = (800, 600);
            for ancestor in target_dir
                .ancestors()
                .take_while(|path| path.starts_with(&root))
            {
                let Ok(entries) = fs::read_dir(ancestor) else {
                    continue;
                };
                if let Some(manifest_path) = entries
                    .flatten()
                    .map(|entry| entry.path())
                    .find(|path| file_kind(path) == Some(Kind::Manifest))
                {
                    if let Ok(text) = fs::read_to_string(manifest_path)
                        && let Some(game) = ferro_projeto::project::analyze_manifest(&text)
                            .manifest
                            .and_then(|manifest| manifest.game)
                    {
                        dimensions = (game.window.width as u32, game.window.height as u32);
                    }
                    break;
                }
            }
            use std::io::Write as _;
            writeln!(
                file,
                "<Cena Nome=\"{xml_name}\" Largura=\"{}\" Altura=\"{}\" Formato=\"1\" />",
                dimensions.0, dimensions.1
            )
            .map_err(|error| format!("Não foi possível criar a cena: {error}"))?;
        }

        if normalized_segments.is_empty() {
            Ok(file_name.to_string())
        } else {
            Ok(format!("{}/{file_name}", normalized_segments.join("/")))
        }
    })();
    if result.is_err() {
        for directory in created_directories.iter().rev() {
            let _ = fs::remove_dir(directory);
        }
    }
    result
}

fn sanitize_cargo_package_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_ext = trimmed
        .strip_suffix(".fer")
        .or_else(|| trimmed.strip_suffix(".fer"))
        .or_else(|| trimmed.strip_suffix(".rs"))
        .or_else(|| trimmed.strip_suffix(".RS"))
        .unwrap_or(trimmed);

    let mut sanitized = String::new();
    let mut previous_underscore = false;
    for ch in without_ext.chars() {
        if ch.is_ascii_alphanumeric() {
            sanitized.push(ch.to_ascii_lowercase());
            previous_underscore = false;
        } else if (ch == '_' || ch == '-' || ch.is_whitespace())
            && !sanitized.is_empty()
            && !previous_underscore
        {
            sanitized.push('_');
            previous_underscore = true;
        }
    }
    while sanitized.ends_with('_') {
        sanitized.pop();
    }
    if sanitized.is_empty() {
        return "programa_ferro".to_string();
    }
    if sanitized
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_digit())
    {
        sanitized.insert_str(0, "programa_");
    }
    const RUST_KEYWORDS: &[&str] = &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
        "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move",
        "mut", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true",
        "type", "unsafe", "use", "where", "while",
    ];
    if RUST_KEYWORDS.contains(&sanitized.as_str()) {
        sanitized.push_str("_app");
    }
    sanitized
}

fn write_cargo_project_scaffold(
    destination_parent: &Path,
    raw_package_name: &str,
    rust_code: &str,
) -> Result<CargoScaffoldExportResult, String> {
    if rust_code.trim().is_empty() {
        return Err("Não há código Rust gerado para exportar.".into());
    }
    let parent = fs::canonicalize(destination_parent)
        .map_err(|_| "A pasta de destino não está disponível.".to_string())?;
    if !parent.is_dir() {
        return Err("A pasta de destino não é um diretório válido.".into());
    }
    let package_name = sanitize_cargo_package_name(raw_package_name);
    let project_dir = parent.join(&package_name);
    fs::create_dir(&project_dir).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!("Já existe uma pasta \"{package_name}\" no destino selecionado.")
        } else {
            format!("Não foi possível criar a pasta do projeto Cargo: {error}")
        }
    })?;

    let write_files = || -> Result<(PathBuf, PathBuf), String> {
        let src_dir = project_dir.join("src");
        fs::create_dir(&src_dir)
            .map_err(|error| format!("Não foi possível criar a pasta src/: {error}"))?;
        let manifest_path = project_dir.join("Cargo.toml");
        let manifest = format!(
            "[package]\nname = \"{package_name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n"
        );
        fs::write(&manifest_path, manifest)
            .map_err(|error| format!("Não foi possível gravar Cargo.toml: {error}"))?;
        let main_path = src_dir.join("main.rs");
        let main_source = if rust_code.ends_with('\n') {
            rust_code.to_string()
        } else {
            format!("{rust_code}\n")
        };
        fs::write(&main_path, main_source)
            .map_err(|error| format!("Não foi possível gravar src/main.rs: {error}"))?;
        Ok((manifest_path, main_path))
    };

    let (manifest_path, main_path) = match write_files() {
        Ok(paths) => paths,
        Err(error) => {
            let _ = fs::remove_dir_all(&project_dir);
            return Err(error);
        }
    };

    Ok(CargoScaffoldExportResult {
        project_dir: project_dir.to_string_lossy().into_owned(),
        manifest_path: manifest_path.to_string_lossy().into_owned(),
        main_path: main_path.to_string_lossy().into_owned(),
        package_name,
    })
}

fn rename_relative_file(root: &Path, relative: &Path, new_name: &str) -> Result<PathBuf, String> {
    let source = checked_file(root, relative, true)?;
    let name = Path::new(new_name);
    if new_name.trim().is_empty()
        || new_name == "."
        || new_name == ".."
        || new_name.contains('/')
        || new_name.contains('\\')
        || name.components().count() != 1
        || !matches!(name.components().next(), Some(Component::Normal(_)))
    {
        return Err("Informe um nome de arquivo sem pastas.".into());
    }
    if new_name.ends_with('.') || !supported_source(name) {
        return Err(format!(
            "O arquivo deve manter uma extensão {}.",
            ferro_formatos::describe_alternatives(&ferro_formatos::all_kinds())
        ));
    }

    // Renomear pode trocar a extensão antiga pela canônica do mesmo tipo,
    // mas não muda o tipo do arquivo.
    let source_format = ferro_formatos::classify_path(&source)
        .ok_or_else(|| "A extensão original do arquivo não é válida.".to_string())?;
    let new_format = ferro_formatos::classify_path(name)
        .ok_or_else(|| "A extensão do arquivo não é válida.".to_string())?;
    if source_format.kind() != new_format.kind() {
        return Err(format!(
            "A extensão deve continuar sendo .{}.",
            source_format.extension
        ));
    }

    let parent = source
        .parent()
        .ok_or_else(|| "O arquivo selecionado não pode ser renomeado.".to_string())?;
    let destination = parent.join(name);
    if source == destination {
        return Ok(source);
    }
    fs::hard_link(&source, &destination).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            "Já existe um arquivo com esse nome.".into()
        } else {
            format!("Não foi possível renomear o arquivo: {error}")
        }
    })?;
    if let Err(error) = fs::remove_file(&source) {
        let _ = fs::remove_file(&destination);
        return Err(format!("Não foi possível renomear o arquivo: {error}"));
    }
    fs::canonicalize(&destination)
        .map_err(|error| format!("Não foi possível acessar o arquivo renomeado: {error}"))
}

fn delete_relative_file_from_dir(
    directory: &cap_std::fs::Dir,
    root_path: &Path,
    relative: &Path,
) -> Result<PathBuf, String> {
    if relative.as_os_str().is_empty()
        || relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("O caminho do arquivo é inválido.".into());
    }

    let components: Vec<_> = relative.components().collect();
    let mut candidate = PathBuf::new();
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(name) = component else {
            return Err("O caminho do arquivo é inválido.".into());
        };
        candidate.push(name);
        let metadata = directory
            .symlink_metadata(&candidate)
            .map_err(|_| "O arquivo não está mais disponível.".to_string())?;
        if metadata.file_type().is_symlink() {
            return Err("Links simbólicos não podem ser excluídos pelo explorador.".into());
        }
        if index + 1 < components.len() && !metadata.is_dir() {
            return Err("O caminho do arquivo é inválido.".into());
        }
        if index + 1 == components.len() && (!metadata.is_file() || !supported_source(relative)) {
            return Err(format!(
                "O explorador só exclui arquivos {}.",
                all_extensions()
            ));
        }
    }

    let path = root_path.join(relative);
    path.to_str().ok_or_else(|| {
        "O caminho do arquivo não pode ser representado nesta interface.".to_string()
    })?;
    directory
        .remove_file(relative)
        .map_err(|error| format!("Não foi possível excluir o arquivo: {error}"))?;
    Ok(path)
}

#[tauri::command]
pub async fn workspace_open(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
) -> Result<Option<WorkspaceListing>, String> {
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Abrir pasta do projeto")
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let selected = selected
            .into_path()
            .map_err(|error| format!("Não foi possível abrir a pasta selecionada: {error}"))?;
        open_workspace_root(&app, &session, selected).map(Some)
    })
    .await
    .map_err(|error| format!("Não foi possível abrir a pasta do projeto: {error}"))?
}

/// Abre um projeto pelo `.projeto` (como abrir a solução no Visual Studio):
/// a pasta do manifesto vira o workspace. Devolve também o caminho relativo
/// do manifesto, para a IDE selecioná-lo no Explorador.
#[tauri::command]
pub async fn workspace_open_project(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
) -> Result<Option<OpenedProject>, String> {
    choose_workspace_manifest(app, session.inner().clone(), false).await
}

#[tauri::command]
pub async fn workspace_open_programa(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
) -> Result<Option<OpenedProject>, String> {
    choose_workspace_manifest(app, session.inner().clone(), true).await
}

async fn choose_workspace_manifest(
    app: AppHandle,
    session: WorkspaceSession,
    only_programa: bool,
) -> Result<Option<OpenedProject>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dialog = app.dialog().file().set_title(if only_programa {
            "Abrir programa"
        } else {
            "Abrir programa/projeto"
        });
        let dialog = if only_programa {
            dialog.add_filter("Programa Ferro (.programa)", &["programa"])
        } else {
            dialog.add_filter(
                "Programa/projeto Ferro (.programa, .projeto)",
                &["programa", "projeto"],
            )
        };
        let Some(selected) = dialog.blocking_pick_file() else {
            return Ok(None);
        };
        let manifest = selected
            .into_path()
            .map_err(|error| format!("Não foi possível abrir o projeto selecionado: {error}"))?;
        let (root, manifest_name) =
            if only_programa || ferro_formatos::kind_of(&manifest, &[Kind::Programa]).is_some() {
                programa::manifest_selection(&manifest)?
            } else {
                let (root, name) = project_root_for_manifest(&manifest)?;
                match load_workspace_programa(&root)? {
                    Some((path, _)) => (
                        root,
                        path.file_name()
                            .and_then(|name| name.to_str())
                            .ok_or("Nome de programa inválido.")?
                            .into(),
                    ),
                    None => (root, name),
                }
            };
        let workspace = open_workspace_root(&app, &session, root)?;
        Ok(Some(OpenedProject {
            workspace,
            manifest_path: manifest_name,
        }))
    })
    .await
    .map_err(|error| format!("Não foi possível abrir o projeto: {error}"))?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedProject {
    workspace: WorkspaceListing,
    manifest_path: String,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum RecentWorkspaceOpenResult {
    Opened {
        workspace: WorkspaceListing,
        manifest_path: Option<String>,
    },
    Unavailable {
        message: String,
    },
}

/// Reabre uma pasta ou projeto selecionado na lista de recentes.
#[tauri::command]
pub async fn workspace_open_recent(
    app: AppHandle,
    path: String,
    project: bool,
    session: State<'_, WorkspaceSession>,
) -> Result<RecentWorkspaceOpenResult, String> {
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let selected = PathBuf::from(path);
        if project {
            let root = match fs::canonicalize(&selected) {
                Ok(root) => root,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    return Ok(RecentWorkspaceOpenResult::Unavailable {
                        message: "O projeto não está mais disponível.".into(),
                    });
                }
                Err(error) => {
                    return Err(format!("Não foi possível acessar o projeto: {error}"));
                }
            };
            if !root.is_dir() {
                return Ok(RecentWorkspaceOpenResult::Unavailable {
                    message: "A pasta do projeto não está mais disponível.".into(),
                });
            }
            let manifest = match load_workspace_programa(&root)? {
                Some((path, _)) => Some(path),
                None => project_manifest(&root)?,
            };
            let Some(manifest) = manifest else {
                let renomeada = fs::read_dir(&root)
                    .map(|entries| {
                        entries.flatten().any(|entry| {
                            entry
                                .path()
                                .extension()
                                .and_then(|extension| extension.to_str())
                                .is_some_and(|extension| extension.eq_ignore_ascii_case("ferproj"))
                        })
                    })
                    .unwrap_or(false);
                if renomeada {
                    return Ok(RecentWorkspaceOpenResult::Unavailable {
                        message: "extensão renomeada: use .projeto".into(),
                    });
                }
                return Ok(RecentWorkspaceOpenResult::Unavailable {
                    message: "O arquivo .projeto deste projeto não foi encontrado.".into(),
                });
            };
            let manifest_path = manifest
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| {
                    "O nome do manifesto não pode ser representado nesta interface.".to_string()
                })?
                .to_string();
            let workspace = open_workspace_root(&app, &session, root)?;
            Ok(RecentWorkspaceOpenResult::Opened {
                workspace,
                manifest_path: Some(manifest_path),
            })
        } else {
            let root = match fs::canonicalize(&selected) {
                Ok(root) => root,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    return Ok(RecentWorkspaceOpenResult::Unavailable {
                        message: "A pasta de trabalho não está mais disponível.".into(),
                    });
                }
                Err(error) => {
                    return Err(format!("Não foi possível acessar a pasta: {error}"));
                }
            };
            if !root.is_dir() {
                return Ok(RecentWorkspaceOpenResult::Unavailable {
                    message: "A pasta de trabalho não está mais disponível.".into(),
                });
            }
            let workspace = open_workspace_root(&app, &session, root)?;
            Ok(RecentWorkspaceOpenResult::Opened {
                workspace,
                manifest_path: None,
            })
        }
    })
    .await
    .map_err(|error| format!("Não foi possível reabrir o trabalho: {error}"))?
}
#[tauri::command]
pub fn workspace_root_path(
    workspace_id: String,
    session: State<'_, WorkspaceSession>,
) -> Result<String, String> {
    session
        .root(&workspace_id)?
        .to_str()
        .map(str::to_string)
        .ok_or_else(|| "O caminho da pasta não pode ser representado nesta interface.".into())
}

/// A pasta do projeto e o nome do manifesto escolhido.
fn project_root_for_manifest(manifest: &Path) -> Result<(PathBuf, String), String> {
    let extension = manifest
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if extension == "ferproj" {
        return Err(format!(
            "{}: extensão renomeada: use .projeto",
            manifest.display()
        ));
    }
    let is_manifest = extension == "projeto";
    if !is_manifest {
        return Err("Escolha o arquivo .projeto do projeto.".into());
    }
    let manifest = fs::canonicalize(manifest)
        .map_err(|error| format!("Não foi possível acessar o projeto selecionado: {error}"))?;
    if !manifest.is_file() {
        return Err("O projeto selecionado não é um arquivo.".into());
    }
    let name = manifest
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "O nome do projeto não pode ser representado nesta interface.".to_string())?
        .to_string();
    let root = manifest
        .parent()
        .ok_or_else(|| "O projeto não está numa pasta.".to_string())?
        .to_path_buf();
    Ok((root, name))
}

fn open_workspace_root(
    app: &AppHandle,
    session: &WorkspaceSession,
    selected: PathBuf,
) -> Result<WorkspaceListing, String> {
    let root = fs::canonicalize(selected)
        .map_err(|error| format!("Não foi possível acessar a pasta selecionada: {error}"))?;
    if !root.is_dir() {
        return Err("A seleção não é uma pasta.".into());
    }
    let entries = list_entries(&root)?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto")
        .to_string();
    if let Ok(config_dir) = app.path().app_config_dir()
        && let Err(error) = save_last_workspace(&config_dir, &root)
    {
        eprintln!("{error}");
    }
    let preference_key = workspace_preference_key(&root);
    let id = session.register(root)?;
    Ok(WorkspaceListing {
        id,
        name,
        preference_key,
        entries,
    })
}

/// Cria um projeto numa pasta escolhida pelo usuário e abre o projeto como
/// workspace. `kind` pode ser `"programa"`, `"console"`, `"janelas"` ou `"jogo"`.
/// Devolve `None` se o usuário cancelar a escolha.
#[tauri::command]
pub async fn workspace_create_desktop_project(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
    name: String,
    example: Option<String>,
    kind: Option<String>,
    programa: Option<ProgramaTemplateOptions>,
) -> Result<Option<DesktopProjectCreated>, String> {
    let (program, game) = desktop_project_kind(kind.as_deref())?;
    // Um exemplo de jogo é criado pelo próprio exemplo (manifesto de jogo).
    let example_is_game = example.as_deref().is_some_and(|id| {
        ferro_projeto::project::EXAMPLE_PROJECTS
            .iter()
            .any(|e| e.id == id && e.kind == ferro_projeto::project::ProjectKind::Game)
    });
    let game = game && !example_is_game;
    let requested_name = desktop_project_folder_name(&name)?;
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Salvar projeto")
            .set_file_name(&requested_name)
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let destination = selected
            .into_path()
            .map_err(|error| format!("Não foi possível usar o local selecionado: {error}"))?;
        let parent = destination
            .parent()
            .ok_or_else(|| "Escolha uma pasta para salvar o projeto.".to_string())?;
        let selected_name = destination
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| {
                "O nome do projeto não pode ser representado nesta interface.".to_string()
            })?;
        let name = desktop_project_folder_name(selected_name)?;
        // Aplicativo com janelas e jogo nascem num `.programa`, como projeto e
        // solução no Visual Studio. Os exemplos seguem o próprio modelo.
        let in_programa = example.is_none()
            && matches!(
                kind.as_deref(),
                None | Some("janelas")
                    | Some("jogo")
                    | Some("console")
                    | Some("programa-com-projetos")
            );
        if in_programa {
            let mut options = programa.unwrap_or(ProgramaTemplateOptions {
                // O jogo já vem com as regras e os sprites do modelo.
                logic: game,
                resources: game,
                ..ProgramaTemplateOptions::default()
            });
            // Se o nome do programa acompanhava o nome digitado do projeto,
            // mantém esse vínculo quando a pessoa altera o nome no seletor.
            if options.programa_name.as_deref() == Some(requested_name.as_str()) {
                options.programa_name = Some(name.clone());
            }
            if kind.as_deref() != Some("programa-com-projetos") {
                options.game = game;
            }
            // Console: o aplicativo de terminal, com as regras numa biblioteca.
            if kind.as_deref() == Some("console") {
                options.console = true;
                options.game = false;
                options.resources = false;
            }
            let (root, open_path) = create_multi_project_in(parent, &name, &options)?;
            let listing = open_workspace_root(&app, &session, root)?;
            return Ok(Some(DesktopProjectCreated { listing, open_path }));
        }
        let root = if program {
            create_program_project_in(parent, &name)?
        } else {
            create_desktop_project_in(parent, &name, example.as_deref())?
        };
        let root = fs::canonicalize(root)
            .map_err(|error| format!("Não foi possível acessar o projeto criado: {error}"))?;
        let entries = list_entries(&root)?;
        let folder_name = root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Projeto")
            .to_string();
        if let Ok(config_dir) = app.path().app_config_dir()
            && let Err(error) = save_last_workspace(&config_dir, &root)
        {
            eprintln!("{error}");
        }
        let preference_key = workspace_preference_key(&root);
        let id = session.register(root)?;
        Ok(Some(DesktopProjectCreated {
            listing: WorkspaceListing {
                id,
                name: folder_name,
                preference_key,
                entries,
            },
            open_path: if program {
                PROGRAM_FILE.to_owned()
            } else if game {
                // O modelo de jogo é um `.programa`: o ciclo fica no projeto Jogo.
                format!("Jogo/{}", ferro_projeto::project::DEFAULT_GAME_ENTRY)
            } else if let Some(path) = example.as_deref().and_then(|id| {
                ferro_projeto::project::EXAMPLE_PROJECTS
                    .iter()
                    .find(|e| e.id == id)
                    .and_then(ferro_projeto::project::example_open_path)
            }) {
                path.to_owned()
            } else {
                let window = ferro_projeto::project::DEFAULT_WINDOW;
                format!(
                    "{}/{window}.{}",
                    ferro_projeto::project::screen_folder(window),
                    ferro_tela::FILE_EXTENSION
                )
            },
        }))
    })
    .await
    .map_err(|error| format!("Não foi possível criar o projeto: {error}"))?
}

fn desktop_project_kind(kind: Option<&str>) -> Result<(bool, bool), String> {
    match kind {
        None | Some("janelas") => Ok((false, false)),
        Some("programa") => Ok((true, false)),
        Some("console") => Ok((false, false)),
        Some("jogo") => Ok((false, true)),
        Some("programa-com-projetos") => Ok((false, false)),
        Some(other) => Err(format!("Tipo de projeto desconhecido: `{other}`.")),
    }
}

#[tauri::command]
pub fn workspace_cargo_project_available(
    workspace_id: String,
    relative_source: String,
    session: State<'_, WorkspaceSession>,
) -> Result<bool, String> {
    cargo_project_for_source(&session, &workspace_id, &relative_source).map(|root| root.is_some())
}

#[tauri::command]
pub async fn workspace_restore(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
) -> Result<Option<WorkspaceListing>, String> {
    let session = session.inner().clone();
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("Não foi possível localizar as preferências da IDE: {error}"))?;
    tauri::async_runtime::spawn_blocking(move || restore_saved_workspace(&session, &config_dir))
        .await
        .map_err(|error| format!("Não foi possível restaurar o último projeto: {error}"))?
}

#[tauri::command]
pub fn workspace_close(
    app: AppHandle,
    workspace_id: String,
    session: State<'_, WorkspaceSession>,
) -> Result<(), String> {
    let root = session.root(&workspace_id)?;
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("Não foi possível localizar as preferências da IDE: {error}"))?;
    if let Some(saved_root) = load_last_workspace(&config_dir)? {
        let matches_root = fs::canonicalize(&root)
            .map(|canonical_root| canonical_root == saved_root)
            .unwrap_or(saved_root == root);
        if matches_root {
            clear_last_workspace(&config_dir)?;
        }
    }
    session.close(&workspace_id)
}

#[tauri::command]
pub fn workspace_read_file(
    workspace_id: String,
    relative_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceFile, String> {
    let root = session.root(&workspace_id)?;
    let relative = Path::new(&relative_path);
    let absolute = checked_file(&root, relative, true)?;
    let bytes =
        fs::read(&absolute).map_err(|error| format!("Não foi possível ler o arquivo: {error}"))?;
    let source = super::decode_text(bytes);
    let path = absolute.to_str().map(str::to_string).ok_or_else(|| {
        "O caminho do arquivo não pode ser representado nesta interface.".to_string()
    })?;
    let relative_path = relative
        .to_str()
        .ok_or_else(|| "O caminho do arquivo é inválido.".to_string())?
        .replace('\\', "/");
    Ok(WorkspaceFile {
        path,
        relative_path,
        source,
    })
}

fn image_mime(extension: &str) -> Result<&'static str, String> {
    Ok(match extension.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        _ => return Err("O arquivo escolhido não é uma imagem compatível.".into()),
    })
}

fn image_data_url(extension: &str, bytes: &[u8]) -> Result<String, String> {
    let mime = image_mime(extension)?;
    use base64::Engine as _;
    Ok(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

#[tauri::command]
pub fn workspace_image_data_url(
    workspace_id: String,
    relative_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<String, String> {
    let root = session.root(&workspace_id)?;
    let relative = Path::new(&relative_path);
    let absolute = checked_existing_file(&root, relative)?;
    let metadata = fs::metadata(&absolute)
        .map_err(|error| format!("Não foi possível ler a imagem: {error}"))?;
    if !metadata.is_file() {
        return Err("O caminho escolhido não aponta para um arquivo.".into());
    }
    if metadata.len() > 32 * 1024 * 1024 {
        return Err("A imagem é grande demais para a prévia do designer (limite: 32 MB).".into());
    }
    let extension = relative
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    image_mime(extension)?;
    let bytes =
        fs::read(&absolute).map_err(|error| format!("Não foi possível ler a imagem: {error}"))?;
    image_data_url(extension, &bytes)
}

#[tauri::command]
pub fn workspace_write_file(
    workspace_id: String,
    relative_path: String,
    source: String,
    session: State<'_, WorkspaceSession>,
) -> Result<(), String> {
    let root = session.root(&workspace_id)?;
    write_relative_file(&root, Path::new(&relative_path), &source)
}

#[tauri::command]
pub fn workspace_refresh(
    workspace_id: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceListing, String> {
    let root = session.root(&workspace_id)?;
    let entries = list_entries(&root)?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto")
        .to_string();
    Ok(WorkspaceListing {
        id: workspace_id,
        name,
        preference_key: workspace_preference_key(&root),
        entries,
    })
}

#[tauri::command]
pub fn workspace_create_file(
    workspace_id: String,
    file_name: String,
    folder: Option<String>,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceListing, String> {
    let root = session.root(&workspace_id)?;
    create_source_file_in_folder(&root, &file_name, folder.as_deref())?;
    let entries = list_entries(&root)?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto")
        .to_string();
    Ok(WorkspaceListing {
        id: workspace_id,
        name,
        preference_key: workspace_preference_key(&root),
        entries,
    })
}

/// Tela criada ou convertida: a listagem nova e os arquivos que mudaram de
/// lugar (para as abas abertas acompanharem).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceScreenResult {
    listing: WorkspaceListing,
    /// O `.design` da tela, relativo ao workspace.
    design_path: String,
    moved: Vec<WorkspaceMovedFile>,
}

/// Tela renomeada: além dos arquivos movidos, os que só mudaram de texto
/// (código de outras telas, `.projeto`), para as abas abertas recarregarem.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceScreenRenamed {
    #[serde(flatten)]
    screen: WorkspaceScreenResult,
    changed: Vec<String>,
}

/// Renomeia uma tela e tudo o que usa o nome dela no projeto.
#[tauri::command]
pub fn workspace_rename_screen(
    workspace_id: String,
    design_path: String,
    new_name: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceScreenRenamed, String> {
    let root = fs::canonicalize(session.root(&workspace_id)?)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let design = checked_file(&root, Path::new(&design_path), false)?;
    let renamed = rename_screen_in(&design, &new_name)?;
    let moved = renamed
        .moved
        .iter()
        .map(|(from, to)| {
            Ok(WorkspaceMovedFile {
                from: relative_path(&root, from)?,
                to: file_path_of(&root, to)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let changed = renamed
        .changed
        .iter()
        .map(|path| relative_path(&root, path))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(WorkspaceScreenRenamed {
        screen: WorkspaceScreenResult {
            design_path: moved[0].to.relative_path.clone(),
            listing: listing_of(workspace_id, &root)?,
            moved,
        },
        changed,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceMovedFile {
    from: String,
    to: WorkspaceFilePath,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspacePermissionAdded {
    /// O `.projeto`, relativo ao workspace.
    manifest_path: String,
    source: String,
}

/// Correção rápida *Adicionar a permissão ao projeto* (Ctrl+.).
#[tauri::command]
pub fn workspace_permission_target(
    workspace_id: String,
    design_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceFilePath, String> {
    let root = session.root(&workspace_id)?;
    let design = checked_file(&root, Path::new(&design_path), false)?;
    file_path_of(&root, &permission_manifest(&root, &design)?)
}

#[tauri::command]
pub fn workspace_add_permission(
    workspace_id: String,
    design_path: String,
    module: String,
    manifest_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspacePermissionAdded, String> {
    let root = fs::canonicalize(session.root(&workspace_id)?)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let design = checked_file(&root, Path::new(&design_path), false)?;
    add_permission_in(&root, &design, &manifest_path, &module)
}

/// *Nova tela*: cria `Nome.tela/` na pasta `folder` do workspace.
#[tauri::command]
pub fn workspace_create_screen(
    workspace_id: String,
    folder: Option<String>,
    name: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceScreenResult, String> {
    let root = fs::canonicalize(session.root(&workspace_id)?)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let project = checked_folder(&root, folder.as_deref().unwrap_or(""))?;
    let design = create_screen_in(&project, &name)?;
    Ok(WorkspaceScreenResult {
        design_path: relative_path(&root, &design)?,
        listing: listing_of(workspace_id, &root)?,
        moved: Vec::new(),
    })
}

/// Converte uma tela solta para a pasta `Nome.tela` (Emenda 6).
#[tauri::command]
pub fn workspace_convert_screen(
    workspace_id: String,
    design_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceScreenResult, String> {
    let root = fs::canonicalize(session.root(&workspace_id)?)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let design = checked_file(&root, Path::new(&design_path), false)?;
    let moves = convert_screen_in(&design)?;
    let moved = moves
        .iter()
        .map(|(from, to)| {
            Ok(WorkspaceMovedFile {
                from: relative_path(&root, from)?,
                to: file_path_of(&root, to)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(WorkspaceScreenResult {
        design_path: moved[0].to.relative_path.clone(),
        listing: listing_of(workspace_id, &root)?,
        moved,
    })
}

#[tauri::command]
pub fn workspace_rename_file(
    workspace_id: String,
    relative_path: String,
    new_name: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceRenameResult, String> {
    let root = session.root(&workspace_id)?;
    let new_path = rename_relative_file(&root, Path::new(&relative_path), &new_name)?;
    let root = fs::canonicalize(&root)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let entries = list_entries(&root)?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto")
        .to_string();
    let path = new_path.to_str().map(str::to_string).ok_or_else(|| {
        "O caminho do arquivo não pode ser representado nesta interface.".to_string()
    })?;
    let new_relative_path = self::relative_path(&root, &new_path)?;
    Ok(WorkspaceRenameResult {
        listing: WorkspaceListing {
            id: workspace_id,
            name,
            preference_key: workspace_preference_key(&root),
            entries,
        },
        file: WorkspaceFilePath {
            path,
            relative_path: new_relative_path,
        },
    })
}

#[tauri::command]
pub fn workspace_delete_file(
    workspace_id: String,
    relative_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceDeleteResult, String> {
    let root = session.root(&workspace_id)?;
    let root_directory = cap_std::fs::Dir::open_ambient_dir(&root, cap_std::ambient_authority())
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto")
        .to_string();
    let pre_delete_entries = list_entries(&root)?;
    let deleted_path =
        delete_relative_file_from_dir(&root_directory, &root, Path::new(&relative_path))?;
    let path = deleted_path.to_str().map(str::to_string).ok_or_else(|| {
        "O caminho do arquivo não pode ser representado nesta interface.".to_string()
    })?;
    let deleted_relative_path = self::relative_path(&root, &deleted_path)?;
    let entries = list_entries(&root).unwrap_or_else(|_| {
        let mut entries = pre_delete_entries;
        remove_file_from_listing(&mut entries, &deleted_relative_path);
        entries
    });
    Ok(WorkspaceDeleteResult {
        listing: WorkspaceListing {
            id: workspace_id,
            name,
            preference_key: workspace_preference_key(&root),
            entries,
        },
        file: WorkspaceFilePath {
            path,
            relative_path: deleted_relative_path,
        },
    })
}

#[tauri::command]
pub async fn workspace_export(
    app: AppHandle,
    workspace_id: String,
    relative_paths: Vec<String>,
    session: State<'_, WorkspaceSession>,
) -> Result<Option<WorkspaceExportResult>, String> {
    if relative_paths.is_empty() {
        return Err("Selecione ao menos um arquivo para exportar.".into());
    }
    let root = session.root(&workspace_id)?;
    let source = session.directory(&workspace_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Copiar arquivos do projeto para uma pasta")
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let destination = selected
            .into_path()
            .map_err(|error| format!("Não foi possível acessar a pasta selecionada: {error}"))?;
        let project_name = root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Projeto")
            .to_string();
        copy_selected_files_from_dir_with_hook(
            &source,
            &root,
            &project_name,
            &destination,
            &relative_paths,
            |_| Ok(()),
        )
        .map(Some)
    })
    .await
    .map_err(|error| format!("Não foi possível exportar o projeto: {error}"))?
}

#[tauri::command]
pub async fn export_cargo_project(
    app: AppHandle,
    package_name: String,
    rust_code: String,
) -> Result<Option<CargoScaffoldExportResult>, String> {
    if rust_code.trim().is_empty() {
        return Err("Não há código Rust gerado para exportar.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Exportar projeto Cargo para uma pasta")
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let destination = selected
            .into_path()
            .map_err(|error| format!("Não foi possível acessar a pasta selecionada: {error}"))?;
        write_cargo_project_scaffold(&destination, &package_name, &rust_code).map(Some)
    })
    .await
    .map_err(|error| format!("Não foi possível exportar o projeto Cargo: {error}"))?
}

/// O que aconteceu ao exportar um jogo para Rust.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum GameExport {
    /// Não é jogo: a exportação segue o caminho comum.
    NaoJogo,
    Cancelado,
    #[serde(rename_all = "camelCase")]
    Exportado {
        package_name: String,
        project_dir: String,
    },
}

/// O jogo da aba como projeto Rust com Macroquad: o `.programa` inteiro (jogo
/// de partida, bibliotecas e recursos) quando o arquivo é de um programa de
/// jogo, ou o próprio `.fer` quando ele usa Graficos, Teclado, Mouse ou Sons.
fn game_cargo_project(
    path: Option<&Path>,
    source: &str,
    fallback_name: &str,
) -> Result<Option<ferro_rust::ExportedCargoProject>, String> {
    let join = |diagnostics: Vec<ferro_service::DiagnosticInfo>| {
        diagnostics
            .iter()
            .map(|d| match &d.file {
                Some(file) => format!("{file}:{}: {}", d.start.line, d.message),
                None => d.message.clone(),
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    if let Some(root) = path
        .and_then(Path::parent)
        .and_then(ferro_service::programa_root_of)
        && let Some(project) = ferro_service::export_programa_game(&root).map_err(join)?
    {
        return Ok(Some(project));
    }
    if !ferro_rust::is_game_source(source) {
        return Ok(None);
    }
    ferro_rust::export_ferro_rs_cargo_project(source, fallback_name)
        .map(Some)
        .map_err(|diagnostics| {
            diagnostics
                .iter()
                .map(|d| d.message.clone())
                .collect::<Vec<_>>()
                .join("\n")
        })
}

fn write_game_project(
    destination_parent: &Path,
    project: &ferro_rust::ExportedCargoProject,
) -> Result<PathBuf, String> {
    let parent = fs::canonicalize(destination_parent)
        .map_err(|_| "A pasta de destino não está disponível.".to_string())?;
    let project_dir = parent.join(&project.package_name);
    if project_dir.exists() {
        return Err(format!(
            "Já existe uma pasta \"{}\" no destino selecionado.",
            project.package_name
        ));
    }
    ferro_rust::write_cargo_project(project, &project_dir)
        .map_err(|error| format!("Não foi possível gravar o projeto Rust: {error}"))?;
    Ok(project_dir)
}

fn write_web_game_bundle(
    destination_parent: &Path,
    exported: &ferro_service::ExportedWebGame,
) -> Result<PathBuf, String> {
    let parent = fs::canonicalize(destination_parent)
        .map_err(|_| "A pasta de destino não está disponível.".to_string())?;
    let project_dir = parent.join(&exported.package_name);
    if project_dir.exists() {
        return Err(format!(
            "Já existe uma pasta \"{}\" no destino selecionado.",
            exported.package_name
        ));
    }
    ferro_service::write_web_game(exported, &project_dir)
        .map_err(|error| format!("Não foi possível gravar o jogo Web: {error}"))?;
    Ok(project_dir)
}

#[tauri::command]
pub async fn export_game_cargo(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
    path: Option<String>,
    source: String,
    package_name: String,
    workspace_id: Option<String>,
    programa_path: Option<String>,
) -> Result<GameExport, String> {
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let project = match (workspace_id, programa_path) {
            (None, None) => {
                game_cargo_project(path.as_deref().map(Path::new), &source, &package_name)?
            }
            (Some(id), Some(path)) => {
                let (_, programa) = session.programa_for_run(&id, &path)?;
                let summary = |errors: Vec<ferro_service::DiagnosticInfo>| {
                    errors
                        .into_iter()
                        .map(|error| {
                            error.file.map_or_else(
                                || error.message.clone(),
                                |file| format!("{file}:{}: {}", error.start.line, error.message),
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                ferro_service::programa_run::prepare_loaded_programa(programa, None)
                    .map_err(summary)?
                    .map(|prepared| ferro_service::programa_run::export_prepared_game(&prepared))
                    .transpose()
                    .map_err(summary)?
                    .flatten()
            }
            _ => return Err("Informe a raiz aberta e o manifesto do programa.".into()),
        };
        let Some(project) = project else {
            return Ok(GameExport::NaoJogo);
        };
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Exportar o jogo para Rust (Macroquad)")
            .blocking_pick_folder()
        else {
            return Ok(GameExport::Cancelado);
        };
        let destination = selected
            .into_path()
            .map_err(|error| format!("Não foi possível acessar a pasta selecionada: {error}"))?;
        let project_dir = write_game_project(&destination, &project)?;
        Ok(GameExport::Exportado {
            package_name: project.package_name.clone(),
            project_dir: project_dir.to_string_lossy().into_owned(),
        })
    })
    .await
    .map_err(|error| format!("Não foi possível exportar o jogo: {error}"))?
}

#[tauri::command]
pub async fn export_game_web(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
    workspace_id: String,
    programa_path: String,
) -> Result<GameExport, String> {
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (_, programa) = session.programa_for_run(&workspace_id, &programa_path)?;
        let summary = |errors: Vec<ferro_service::DiagnosticInfo>| {
            errors
                .into_iter()
                .map(|error| {
                    error.file.map_or_else(
                        || error.message.clone(),
                        |file| format!("{file}:{}: {}", error.start.line, error.message),
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let exported = ferro_service::programa_run::prepare_loaded_programa(programa, None)
            .map_err(summary)?
            .map(|prepared| ferro_service::programa_run::export_prepared_game_web(&prepared))
            .transpose()
            .map_err(summary)?
            .flatten();
        let Some(exported) = exported else {
            return Ok(GameExport::NaoJogo);
        };
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Exportar o jogo para WebAssembly")
            .blocking_pick_folder()
        else {
            return Ok(GameExport::Cancelado);
        };
        let destination = selected
            .into_path()
            .map_err(|error| format!("Não foi possível acessar a pasta selecionada: {error}"))?;
        let project_dir = write_web_game_bundle(&destination, &exported)?;
        Ok(GameExport::Exportado {
            package_name: exported.package_name.clone(),
            project_dir: project_dir.to_string_lossy().into_owned(),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests;
