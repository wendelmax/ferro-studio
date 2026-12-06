//! Cadastro e importação de recursos em bibliotecas de um `.programa`.

use super::super::*;
use super::info::{ProgramaInfo, info};
use super::manifest::{diagnostic_error, edit_reference, no_programa, project_for_key};
use ferro_projeto::project::{ProjectKind, Purpose};
use ferro_service::programa::{Programa, Project, load_programa};

/// Itens da biblioteca do Ferro Studio cadastrados numa biblioteca de recursos.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryProgramaAdded {
    /// As constantes para usar no código (`Sprites.moeda`), na ordem dos itens.
    pub(in crate::workspace) constants: Vec<String>,
    /// Quantos arquivos foram copiados (os que já estavam ficam como estão).
    pub(in crate::workspace) copied: usize,
    /// O projeto que vai usar ganhou a `<Referencia>` à biblioteca.
    pub(in crate::workspace) reference_added: bool,
    pub(in crate::workspace) info: ProgramaInfo,
}

fn require_resources_library<'a>(
    programa: &'a Programa,
    library_key: &str,
) -> Result<&'a Project, String> {
    let library = project_for_key(programa, library_key)?;
    if library.manifest.kind != ProjectKind::Library
        || library.manifest.purpose != Some(Purpose::Resources)
    {
        return Err(format!(
            "`{library_key}` não é uma biblioteca de recursos (Finalidade=\"Recursos\")."
        ));
    }
    Ok(library)
}

fn ensure_library_reference(
    root: &Path,
    programa: &Programa,
    library_key: &str,
    used_by: Option<&str>,
    originals: &mut Vec<(PathBuf, String)>,
) -> Result<bool, String> {
    let Some(user) = used_by.filter(|user| *user != library_key) else {
        return Ok(false);
    };
    let project = project_for_key(programa, user)?;
    if project.references.iter().any(|key| key == library_key) {
        return Ok(false);
    }
    let manifest = project
        .path
        .strip_prefix(&programa.root)
        .map(Path::to_path_buf)
        .map_err(|_| "Projeto fora do programa.".to_string())?;
    let source = fs::read_to_string(checked_file(root, &manifest, false)?)
        .map_err(|error| error.to_string())?;
    write_relative_file(
        root,
        &manifest,
        &edit_reference(&source, library_key, true)?,
    )?;
    originals.push((manifest, source));
    Ok(true)
}

impl WorkspaceSession {
    /// Copia os itens da biblioteca do Ferro Studio para `recursos/` da
    /// biblioteca de recursos `library_key`, cadastra um `<Recurso>` para cada
    /// um e, se `used_by` ainda não referencia a biblioteca, acrescenta a
    /// `<Referencia>`. Se o programa não carregar depois, os manifestos voltam
    /// ao que eram.
    pub(crate) fn add_library_to_programa(
        &self,
        id: &str,
        library_key: &str,
        paths: &[String],
        used_by: Option<&str>,
    ) -> Result<LibraryProgramaAdded, String> {
        use ferro_projeto::project::{NewResource, RESOURCES_DIR, ResourceKind, add_resources};
        self.with_programa(id, |root, path, programa, state| {
            let library = require_resources_library(&programa, library_key)?;
            // Os arquivos, em recursos/sprites ou recursos/sons da biblioteca.
            let mut items = Vec::new();
            let mut copied = 0;
            for item in paths {
                let bytes = ferro_projeto::biblioteca::file(item)
                    .ok_or_else(|| format!("A biblioteca não tem `{item}`."))?;
                let file = format!("{RESOURCES_DIR}/{item}");
                let target = library.dir.join(&file);
                if !target.exists() {
                    if let Some(parent) = target.parent() {
                        fs::create_dir_all(parent).map_err(|error| {
                            format!("Não foi possível criar {}: {error}", parent.display())
                        })?;
                    }
                    fs::write(&target, bytes)
                        .map_err(|error| format!("Não foi possível gravar {file}: {error}"))?;
                    copied += 1;
                }
                items.push(NewResource {
                    path: file,
                    kind: if item.starts_with("sons/") {
                        ResourceKind::Sound
                    } else {
                        ResourceKind::Image
                    },
                    name_hint: item.clone(),
                });
            }
            // O inventário e a referência, guardando o que havia para voltar atrás.
            let mut originals: Vec<(PathBuf, String)> = Vec::new();
            let library_manifest = library
                .path
                .strip_prefix(&programa.root)
                .map(Path::to_path_buf)
                .map_err(|_| "Projeto fora do programa.".to_string())?;
            let source = fs::read_to_string(checked_file(root, &library_manifest, false)?)
                .map_err(|error| error.to_string())?;
            let (updated, names) =
                add_resources(&source, &items).map_err(|error| error.to_string())?;
            if updated != source {
                write_relative_file(root, &library_manifest, &updated)?;
                originals.push((library_manifest, source));
            }
            let reference_added =
                ensure_library_reference(root, &programa, library_key, used_by, &mut originals)?;
            match load_programa(root) {
                Ok(programa) => Ok(LibraryProgramaAdded {
                    constants: names
                        .iter()
                        .map(|name| format!("{library_key}.{name}"))
                        .collect(),
                    copied,
                    reference_added,
                    info: info(path, &programa, state),
                }),
                Err(_) => {
                    let error = diagnostic_error(root);
                    for (manifest, source) in originals {
                        let _ = write_relative_file(root, &manifest, &source);
                    }
                    Err(error)
                }
            }
        })?
        .ok_or_else(no_programa)
    }

    pub(crate) fn import_local_resources_to_programa(
        &self,
        id: &str,
        library_key: &str,
        paths: &[String],
        used_by: Option<&str>,
    ) -> Result<LibraryProgramaAdded, String> {
        use ferro_projeto::project::{NewResource, add_resources};
        let imported = crate::biblioteca::read_local_resources(paths)?;
        self.with_programa(id, |root, path, programa, state| {
            let library = require_resources_library(&programa, library_key)?;
            let mut items = Vec::new();
            let mut created: Vec<PathBuf> = Vec::new();
            let mut originals: Vec<(PathBuf, String)> = Vec::new();
            let operation = (|| {
                for resource in &imported {
                    let rel = crate::biblioteca::unique_target(
                        &library.dir,
                        resource
                            .relative
                            .strip_prefix("recursos/")
                            .unwrap_or(&resource.relative),
                    );
                    let file = Path::new("recursos").join(rel);
                    let target = library.dir.join(&file);
                    if let Some(parent) = target.parent() {
                        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
                    }
                    fs::write(&target, &resource.bytes).map_err(|error| {
                        format!("Não foi possível gravar {}: {error}", file.display())
                    })?;
                    created.push(target);
                    items.push(NewResource {
                        path: file.to_string_lossy().replace('\\', "/"),
                        kind: resource.kind,
                        name_hint: resource.name_hint.clone(),
                    });
                }
                let library_manifest = library
                    .path
                    .strip_prefix(&programa.root)
                    .map(Path::to_path_buf)
                    .map_err(|_| "Projeto fora do programa.".to_string())?;
                let source = fs::read_to_string(checked_file(root, &library_manifest, false)?)
                    .map_err(|error| error.to_string())?;
                let (updated, names) = add_resources(&source, &items).map_err(|e| e.to_string())?;
                if updated != source {
                    write_relative_file(root, &library_manifest, &updated)?;
                    originals.push((library_manifest, source));
                }
                let reference_added = ensure_library_reference(
                    root,
                    &programa,
                    library_key,
                    used_by,
                    &mut originals,
                )?;
                match load_programa(root) {
                    Ok(programa) => Ok(LibraryProgramaAdded {
                        constants: names
                            .iter()
                            .map(|name| format!("{library_key}.{name}"))
                            .collect(),
                        copied: created.len(),
                        reference_added,
                        info: info(path, &programa, state),
                    }),
                    Err(_) => Err(diagnostic_error(root)),
                }
            })();
            if operation.is_err() {
                for (manifest, source) in originals {
                    let _ = write_relative_file(root, &manifest, &source);
                }
                for file in created {
                    let _ = fs::remove_file(file);
                }
            }
            operation
        })?
        .ok_or_else(no_programa)
    }
}

#[tauri::command]
pub fn library_add_to_programa(
    session: State<'_, WorkspaceSession>,
    workspace_id: String,
    library_key: String,
    paths: Vec<String>,
    used_by: Option<String>,
) -> Result<LibraryProgramaAdded, String> {
    session.add_library_to_programa(&workspace_id, &library_key, &paths, used_by.as_deref())
}

#[tauri::command]
pub fn library_import_files_to_programa(
    session: State<'_, WorkspaceSession>,
    workspace_id: String,
    library_key: String,
    paths: Vec<String>,
    used_by: Option<String>,
) -> Result<LibraryProgramaAdded, String> {
    session.import_local_resources_to_programa(
        &workspace_id,
        &library_key,
        &paths,
        used_by.as_deref(),
    )
}
