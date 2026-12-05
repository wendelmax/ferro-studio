//! Estado da IDE sobre o grafo do ferro-service. Fechar ou escolher o
//! projeto de partida não modifica o grafo no disco.
use super::*;
use ferro_projeto::project::{ProjectKind, Purpose};
use ferro_service::programa::{Programa, Project, diagnose_programa, load_programa};

#[derive(Default)]
pub(super) struct ProgramaSession {
    initial: Option<String>,
    closed: BTreeSet<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramaInfo {
    name: String,
    pub(super) initial: String,
    manifest_path: String,
    pub(super) projects: Vec<ProgramaInfoProject>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ProgramaInfoProject {
    pub(super) key: String,
    display_name: String,
    kind: &'static str,
    purpose: Option<&'static str>,
    pub(super) references: Vec<String>,
    is_initial: bool,
    pub(super) closed: bool,
    folder: String,
    manifest_path: String,
    start_path: Option<String>,
    owned_paths: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    namespace: Option<ProgramaNamespace>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scene_namespaces: Vec<ProgramaNamespace>,
}

#[derive(Serialize)]
struct ProgramaNamespace {
    name: String,
    functions: Vec<String>,
    constants: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    members: BTreeMap<String, Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    purpose: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramaReferenceEdit {
    pub(super) info: ProgramaInfo,
    pub(super) source: String,
}

fn relative_name(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .expect("caminhos do programa pertencem à raiz")
        .to_string_lossy()
        .replace('\\', "/")
}

fn diagnostic_error(root: &Path) -> String {
    diagnose_programa(root)
        .into_iter()
        .map(|d| match d.file {
            Some(file) => format!("{file}: {}", d.message),
            None => d.message,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_programa(path: &Path) -> bool {
    ferro_formatos::kind_of(path, &[Kind::Programa]).is_some()
}

pub(super) fn programa_manifest(root: &Path) -> Result<Option<PathBuf>, String> {
    let mut paths = fs::read_dir(root)
        .map_err(|error| format!("Não foi possível ler a pasta do programa: {error}"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            is_programa(path) && !path.symlink_metadata().is_ok_and(|meta| meta.is_dir())
        })
        .collect::<Vec<_>>();
    paths.sort();
    match paths.as_slice() {
        [] => Ok(None),
        [path] => {
            checked_file(root, Path::new(path.file_name().expect("entrada")), false).map(Some)
        }
        _ => Err(format!(
            "Mantenha um único arquivo .programa na raiz. Encontrados: {}.",
            paths
                .iter()
                .filter_map(|path| path.file_name()?.to_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

pub(super) fn load_workspace_programa(root: &Path) -> Result<Option<(PathBuf, Programa)>, String> {
    let Some(path) = programa_manifest(root)? else {
        return Ok(None);
    };
    let programa = load_programa(root).map_err(|_| diagnostic_error(root))?;
    Ok(Some((path, programa)))
}

pub(super) fn manifest_selection(path: &Path) -> Result<(PathBuf, String), String> {
    let root = path
        .parent()
        .ok_or("O programa não está numa pasta.")?
        .canonicalize()
        .map_err(|error| format!("Não foi possível abrir a pasta do programa: {error}"))?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Nome de programa inválido.")?;
    let selected = checked_file(&root, Path::new(name), false)?;
    let (manifest, _) = load_workspace_programa(&root)?.ok_or("Escolha um arquivo .programa.")?;
    if selected != manifest {
        return Err("Escolha o .programa da pasta do programa.".into());
    }
    Ok((root, name.into()))
}

fn effective_initial<'a>(programa: &'a Programa, session: &ProgramaSession) -> &'a str {
    session
        .initial
        .as_ref()
        .and_then(|key| programa.projects.get(key))
        .filter(|p| p.manifest.kind != ProjectKind::Library)
        .map_or(&programa.initial, |p| &p.key)
}

fn start_path(project: &Project) -> Option<PathBuf> {
    if let Some((entry, _)) = project.manifest.entry() {
        Some(project.dir.join(entry.replace('\\', "/")))
    } else if project.manifest.kind == ProjectKind::Desktop {
        ferro_projeto::project::find_screen(&project.dir, &project.manifest.start_window)
            .map(|screen| screen.design)
    } else {
        None
    }
}

pub(super) fn project_for_path<'a>(programa: &'a Programa, path: &Path) -> Option<&'a Project> {
    if let Some(project) = programa
        .projects
        .values()
        .find(|project| project.path == path)
    {
        return Some(project);
    }
    let mut starts = programa
        .projects
        .values()
        .filter(|project| start_path(project).as_deref() == Some(path));
    if let Some(project) = starts.next() {
        return starts.next().is_none().then_some(project);
    }
    let mut sources = programa.sources.iter().filter(|source| source.path == path);
    if let Some(source) = sources.next() {
        return sources
            .next()
            .is_none()
            .then(|| &programa.projects[&source.project]);
    }
    let mut candidates: Vec<_> = programa
        .projects
        .values()
        .filter(|project| path.starts_with(&project.dir))
        .collect();
    candidates.sort_by_key(|project| std::cmp::Reverse(project.dir.components().count()));
    let first = candidates.first()?;
    candidates
        .get(1)
        .is_none_or(|second| first.dir != second.dir)
        .then_some(*first)
}

fn info(path: &Path, programa: &Programa, session: &ProgramaSession) -> ProgramaInfo {
    let initial = effective_initial(programa, session);
    ProgramaInfo {
        name: programa.name.clone(),
        initial: initial.into(),
        manifest_path: relative_name(&programa.root, path),
        projects: programa
            .projects
            .values()
            .map(|project| {
                let kind = match project.manifest.kind {
                    ProjectKind::Desktop => "desktop",
                    ProjectKind::Game => "game",
                    ProjectKind::Library => "library",
                    ProjectKind::Console => "console",
                };
                let purpose = project.manifest.purpose.map(|purpose| match purpose {
                    Purpose::Logic => "logic",
                    Purpose::Resources => "resources",
                    Purpose::Game => "game",
                });
                ProgramaInfoProject {
                    key: project.key.clone(),
                    display_name: project.manifest.name.clone(),
                    kind,
                    purpose,
                    references: project.references.clone(),
                    is_initial: project.key == initial,
                    closed: session.closed.contains(&project.key),
                    folder: relative_name(&programa.root, &project.dir),
                    manifest_path: relative_name(&programa.root, &project.path),
                    start_path: start_path(project)
                        .map(|path| relative_name(&programa.root, &path)),
                    owned_paths: programa
                        .sources
                        .iter()
                        .filter(|source| source.project == project.key)
                        .map(|source| relative_name(&programa.root, &source.path))
                        .chain(
                            programa
                                .scenes
                                .iter()
                                .filter(|scene| scene.project == project.key)
                                .map(|scene| relative_name(&programa.root, &scene.path)),
                        )
                        .collect(),
                    namespace: programa.library_namespace(&project.key).map(|namespace| {
                        let mut functions: Vec<_> = namespace
                            .functions
                            .into_iter()
                            .map(|function| function.name)
                            .collect();
                        functions.dedup();
                        ProgramaNamespace {
                            name: namespace.name,
                            functions,
                            constants: namespace
                                .constants
                                .into_iter()
                                .map(|constant| constant.name)
                                .collect(),
                            members: BTreeMap::new(),
                            purpose: project.manifest.purpose.map(|purpose| match purpose {
                                Purpose::Logic => "logic",
                                Purpose::Resources => "resources",
                                Purpose::Game => "game",
                            }),
                        }
                    }),
                    scene_namespaces: programa
                        .scenes
                        .iter()
                        .filter(|scene| project_reaches(programa, &project.key, &scene.project))
                        .map(|scene| {
                            let mut members = BTreeMap::<String, Vec<String>>::new();
                            for object in &scene.scene.objects {
                                let member = object.list.as_ref().unwrap_or(&object.name).clone();
                                let fields = members.entry(member).or_default();
                                fields.extend(
                                    [
                                        "x",
                                        "y",
                                        "largura",
                                        "altura",
                                        "rotacao",
                                        "opacidade",
                                        "camada",
                                        "visivel",
                                    ]
                                    .into_iter()
                                    .map(str::to_owned),
                                );
                                if object.list.is_none() && object.image.is_some() {
                                    fields.push("imagem".to_owned());
                                }
                                if object.text.is_some() {
                                    fields.push("texto".to_owned());
                                }
                                fields.extend(
                                    object
                                        .properties
                                        .iter()
                                        .map(|property| property.name.clone()),
                                );
                            }
                            for fields in members.values_mut() {
                                fields.sort();
                                fields.dedup();
                            }
                            let mut constants: Vec<String> = scene
                                .scene
                                .objects
                                .iter()
                                .filter(|object| object.list.is_none())
                                .map(|object| object.name.clone())
                                .collect();
                            constants.extend(
                                scene
                                    .scene
                                    .objects
                                    .iter()
                                    .filter_map(|object| object.list.clone()),
                            );
                            constants.sort();
                            constants.dedup();
                            ProgramaNamespace {
                                name: scene
                                    .path
                                    .file_stem()
                                    .and_then(|name| name.to_str())
                                    .unwrap_or(&scene.scene.name)
                                    .to_owned(),
                                functions: Vec::new(),
                                constants,
                                members,
                                purpose: None,
                            }
                        })
                        .collect(),
                }
            })
            .collect(),
    }
}

fn project_reaches(programa: &Programa, from: &str, target: &str) -> bool {
    let mut pending = vec![from];
    let mut visited = BTreeSet::new();
    while let Some(key) = pending.pop() {
        if key == target {
            return true;
        }
        if !visited.insert(key) {
            continue;
        }
        if let Some(project) = programa.projects.get(key) {
            pending.extend(project.references.iter().map(String::as_str));
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn scene_namespace_exposes_record_fields_for_completion() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("Jogo")).unwrap();
        fs::write(
            root.path().join("demo.programa"),
            r#"<Programa Nome="Demo" Formato="1" ProjetoInicial="Jogo"><Projeto Nome="Jogo" Caminho="Jogo/jogo.projeto" /></Programa>"#,
        )
        .unwrap();
        fs::write(
            root.path().join("Jogo/jogo.projeto"),
            r#"<Projeto Nome="Jogo" Tipo="Jogo" Entrada="principal.fer"><Janela Titulo="Jogo" Largura="320" Altura="200" Fps="60" /></Projeto>"#,
        )
        .unwrap();
        fs::write(root.path().join("Jogo/principal.fer"), "funcao inicio() {}").unwrap();
        fs::write(
            root.path().join("Jogo/Fase1.cena"),
            r#"<Cena Nome="Fase1" Largura="320" Altura="200"><Objeto Nome="jogador" Tipo="Retangulo" X="1" Y="2" Largura="3" Altura="4"><Propriedade Nome="vida" Tipo="inteiro" Valor="3" /></Objeto><Objeto Nome="titulo" Tipo="Texto" Texto="Fase" X="1" Y="2" Largura="10" Altura="4" /></Cena>"#,
        )
        .unwrap();

        let (manifest, programa) = load_workspace_programa(root.path()).unwrap().unwrap();
        let serialized =
            serde_json::to_value(info(&manifest, &programa, &ProgramaSession::default())).unwrap();
        let fields = serialized["projects"][0]["sceneNamespaces"][0]["members"]["jogador"]
            .as_array()
            .unwrap();
        assert!(fields.iter().any(|field| field == "x"), "{fields:?}");
        assert!(fields.iter().any(|field| field == "vida"), "{fields:?}");
        let text_fields = serialized["projects"][0]["sceneNamespaces"][0]["members"]["titulo"]
            .as_array()
            .unwrap();
        assert!(
            text_fields.iter().any(|field| field == "texto"),
            "{text_fields:?}"
        );
    }
}

fn project_for_key<'a>(programa: &'a Programa, key: &str) -> Result<&'a Project, String> {
    programa
        .projects
        .get(key)
        .ok_or_else(|| format!("O projeto `{key}` não existe no programa."))
}

impl WorkspaceSession {
    fn with_programa<T>(
        &self,
        id: &str,
        edit: impl FnOnce(&Path, &Path, Programa, &mut ProgramaSession) -> Result<T, String>,
    ) -> Result<Option<T>, String> {
        let mut state = self.0.lock().unwrap_or_else(|error| error.into_inner());
        let root = state
            .roots
            .get(id)
            .cloned()
            .ok_or("Esta pasta não está mais aberta.")?;
        let Some((path, programa)) = load_workspace_programa(&root)? else {
            return Ok(None);
        };
        edit(
            &root,
            &path,
            programa,
            state.programas.entry(id.to_owned()).or_default(),
        )
        .map(Some)
    }

    pub(super) fn set_programa_initial(&self, id: &str, key: &str) -> Result<ProgramaInfo, String> {
        self.with_programa(id, |_, path, programa, state| {
            if project_for_key(&programa, key)?.manifest.kind == ProjectKind::Library {
                return Err("Uma biblioteca não pode ser o projeto de partida.".into());
            }
            state.initial = Some(key.into());
            Ok(info(path, &programa, state))
        })?
        .ok_or_else(no_programa)
    }

    pub(super) fn set_programa_closed(
        &self,
        id: &str,
        key: &str,
        closed: bool,
    ) -> Result<ProgramaInfo, String> {
        self.with_programa(id, |_, path, programa, state| {
            project_for_key(&programa, key)?;
            if closed {
                state.closed.insert(key.into());
            } else {
                state.closed.remove(key);
            }
            Ok(info(path, &programa, state))
        })?
        .ok_or_else(no_programa)
    }

    pub(super) fn edit_programa_reference(
        &self,
        id: &str,
        key: &str,
        reference: &str,
        manifest_path: &str,
        add: bool,
    ) -> Result<ProgramaReferenceEdit, String> {
        self.with_programa(id, |root, path, programa, state| {
            let stale = || "O manifesto deste projeto mudou. Atualize o Explorador antes de alterar as referências.".to_string();
            let project = project_for_key(&programa, key).map_err(|_| stale())?;
            let relative = project
                .path
                .strip_prefix(&programa.root)
                .expect("projeto validado");
            let checked = checked_file(root, relative, false).map_err(|_| stale())?;
            let expected = manifest_path.replace('\\', "/");
            // O editor bloqueou este arquivo, não qualquer manifesto que
            // a chave possa apontar depois de uma edição do .programa.
            if checked_file(root, Path::new(&expected), false).map_err(|_| stale())? != checked {
                return Err(stale());
            }
            project_for_key(&programa, reference)?;
            let source = fs::read_to_string(checked).map_err(|error| error.to_string())?;
            let updated = edit_reference(&source, reference, add)?;
            let written = write_relative_file(root, relative, &updated)
                .and_then(|()| load_programa(root).map_err(|_| diagnostic_error(root)));
            match written {
                Ok(programa) => Ok(ProgramaReferenceEdit {
                    info: info(path, &programa, state),
                    source: updated,
                }),
                Err(error) => {
                    write_relative_file(root, relative, &source).map_err(|restore| {
                        format!("{error}\nNão foi possível restaurar o manifesto: {restore}")
                    })?;
                    Err(error)
                }
            }
        })?
        .ok_or_else(no_programa)
    }

    /// O caminho de IPC precisa ser o manifesto único da própria raiz aberta.
    pub(crate) fn programa_for_run(
        &self,
        id: &str,
        relative: &str,
    ) -> Result<(PathBuf, Programa), String> {
        self.with_programa(id, |root, path, mut programa, state| {
            if checked_file(root, Path::new(relative), false)? != path {
                return Err("Escolha o .programa da pasta aberta.".into());
            }
            programa.initial = effective_initial(&programa, state).to_owned();
            Ok((path.to_path_buf(), programa))
        })?
        .ok_or_else(no_programa)
    }
}

/// Itens da biblioteca do Ferro Studio cadastrados numa biblioteca de recursos.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryProgramaAdded {
    /// As constantes para usar no código (`Sprites.moeda`), na ordem dos itens.
    pub(super) constants: Vec<String>,
    /// Quantos arquivos foram copiados (os que já estavam ficam como estão).
    pub(super) copied: usize,
    /// O projeto que vai usar ganhou a `<Referencia>` à biblioteca.
    pub(super) reference_added: bool,
    pub(super) info: ProgramaInfo,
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
            let library = project_for_key(&programa, library_key)?;
            if library.manifest.kind != ProjectKind::Library
                || library.manifest.purpose != Some(Purpose::Resources)
            {
                return Err(format!(
                    "`{library_key}` não é uma biblioteca de recursos (Finalidade=\"Recursos\")."
                ));
            }
            let relative = |file: &Path| {
                file.strip_prefix(&programa.root)
                    .map(Path::to_path_buf)
                    .map_err(|_| "Projeto fora do programa.".to_string())
            };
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
            let library_manifest = relative(&library.path)?;
            let source = fs::read_to_string(checked_file(root, &library_manifest, false)?)
                .map_err(|error| error.to_string())?;
            let (updated, names) =
                add_resources(&source, &items).map_err(|error| error.to_string())?;
            if updated != source {
                write_relative_file(root, &library_manifest, &updated)?;
                originals.push((library_manifest, source));
            }
            let mut reference_added = false;
            if let Some(user) = used_by.filter(|user| *user != library_key) {
                let project = project_for_key(&programa, user)?;
                if !project.references.iter().any(|key| key == library_key) {
                    let manifest = relative(&project.path)?;
                    let source = fs::read_to_string(checked_file(root, &manifest, false)?)
                        .map_err(|error| error.to_string())?;
                    write_relative_file(
                        root,
                        &manifest,
                        &edit_reference(&source, library_key, true)?,
                    )?;
                    originals.push((manifest, source));
                    reference_added = true;
                }
            }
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
            let library = project_for_key(&programa, library_key)?;
            if library.manifest.kind != ProjectKind::Library
                || library.manifest.purpose != Some(Purpose::Resources)
            {
                return Err(format!(
                    "`{library_key}` não é uma biblioteca de recursos (Finalidade=\"Recursos\")."
                ));
            }
            let relative = |file: &Path| {
                file.strip_prefix(&programa.root)
                    .map(Path::to_path_buf)
                    .map_err(|_| "Projeto fora do programa.".to_string())
            };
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
                let library_manifest = relative(&library.path)?;
                let source = fs::read_to_string(checked_file(root, &library_manifest, false)?)
                    .map_err(|error| error.to_string())?;
                let (updated, names) = add_resources(&source, &items).map_err(|e| e.to_string())?;
                if updated != source {
                    write_relative_file(root, &library_manifest, &updated)?;
                    originals.push((library_manifest, source));
                }
                let mut reference_added = false;
                if let Some(user) = used_by.filter(|user| *user != library_key) {
                    let project = project_for_key(&programa, user)?;
                    if !project.references.iter().any(|key| key == library_key) {
                        let manifest = relative(&project.path)?;
                        let source = fs::read_to_string(checked_file(root, &manifest, false)?)
                            .map_err(|error| error.to_string())?;
                        write_relative_file(
                            root,
                            &manifest,
                            &edit_reference(&source, library_key, true)?,
                        )?;
                        originals.push((manifest, source));
                        reference_added = true;
                    }
                }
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
                    Err(_) => {
                        let error = diagnostic_error(root);
                        Err(error)
                    }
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

fn no_programa() -> String {
    "Esta pasta não contém um programa multi-projeto.".into()
}

impl WorkspaceSession {
    pub(crate) fn programa_for_cargo(&self, id: &str, relative: &str) -> Result<Programa, String> {
        let (_, programa) = self.programa_for_run(id, relative)?;
        if programa.initial_project().manifest.kind == ProjectKind::Game {
            return Err("Executar como Rust pelo workspace Cargo não está disponível quando a partida é Jogo. Use a VM ou exporte o jogo nativo para Macroquad.".into());
        }
        Ok(programa)
    }
}

fn edit_reference(source: &str, reference: &str, add: bool) -> Result<String, String> {
    let root = ferro_tela::parse(source)
        .map_err(|error| error.message)?
        .root;
    let existing = root.elements().find(|element| {
        element.name.text == "Referencia"
            && element
                .attribute("Projeto")
                .is_some_and(|attr| attr.value == reference)
    });
    let mut updated = source.to_owned();
    match (add, existing) {
        (false, Some(element)) => {
            updated.replace_range(element.span.start as usize..element.span.end as usize, "");
        }
        (true, None) => {
            let end = root.span.end as usize;
            let text = format!("\n    <Referencia Projeto=\"{reference}\" />\n");
            if source[..end].ends_with("/>") {
                updated.replace_range(end - 2..end, &format!(">{text}</Projeto>"));
            } else if let Some(close) = source[..end].rfind("</Projeto") {
                updated.insert_str(close, &text);
            } else {
                return Err("Não foi possível editar o manifesto do projeto.".into());
            }
        }
        (true, Some(_)) => return Err(format!("A referência a `{reference}` já existe.")),
        (false, None) => return Err(format!("Não há referência a `{reference}` para remover.")),
    }
    Ok(updated)
}

#[derive(Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramaTemplateOptions {
    pub(super) game: bool,
    /// Aplicativo de console (CLI elaborada).
    #[serde(default)]
    pub(super) console: bool,
    pub(super) logic: bool,
    pub(super) resources: bool,
    /// Nome do programa; vazio usa o nome do projeto (como no Visual Studio).
    #[serde(default)]
    pub(super) programa_name: Option<String>,
}

pub(super) fn create_multi_project_in(
    parent: &Path,
    name: &str,
    options: &ProgramaTemplateOptions,
) -> Result<(PathBuf, String), String> {
    // Como no Visual Studio: o programa (a solução) e o projeto de partida
    // têm nomes próprios; sem nome de programa, vale o do projeto.
    let programa_name = options
        .programa_name
        .as_deref()
        .map(str::trim)
        .filter(|programa| !programa.is_empty())
        .unwrap_or(name)
        .to_owned();
    let spec = ferro_projeto::project::ProgramaSpec {
        programa_name: programa_name.clone(),
        project_name: name.to_owned(),
        game: options.game,
        console: options.console,
        logic: options.logic,
        resources: options.resources,
    };
    let (template, open_path) =
        ferro_projeto::project::programa_template(&spec).map_err(|e| e.to_string())?;
    let name = desktop_project_folder_name(&programa_name)?;
    let root = create_project_in(parent, &name, &template)?;
    let validated = load_workspace_programa(&root).and_then(|loaded| {
        let (_, programa) = loaded.ok_or_else(no_programa)?;
        let entry = start_path(programa.initial_project())
            .ok_or("O modelo não tem um arquivo de partida.")?;
        Ok(relative_name(&programa.root, &entry))
    });
    match validated {
        // O arquivo a abrir: a tela principal de um aplicativo, a entrada de um jogo.
        Ok(_) => Ok((root, open_path)),
        Err(error) => {
            let _ = fs::remove_dir_all(&root);
            Err(error)
        }
    }
}

#[tauri::command]
pub fn workspace_programa_info(
    workspace_id: String,
    session: State<'_, WorkspaceSession>,
) -> Result<Option<ProgramaInfo>, String> {
    session.with_programa(&workspace_id, |_, path, programa, state| {
        Ok(info(path, &programa, state))
    })
}

#[tauri::command]
pub fn workspace_add_reference(
    workspace_id: String,
    project_key: String,
    reference: String,
    manifest_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<ProgramaReferenceEdit, String> {
    session.edit_programa_reference(
        &workspace_id,
        &project_key,
        &reference,
        &manifest_path,
        true,
    )
}

#[tauri::command]
pub fn workspace_remove_reference(
    workspace_id: String,
    project_key: String,
    reference: String,
    manifest_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<ProgramaReferenceEdit, String> {
    session.edit_programa_reference(
        &workspace_id,
        &project_key,
        &reference,
        &manifest_path,
        false,
    )
}

#[tauri::command]
pub fn workspace_set_initial(
    workspace_id: String,
    project_key: String,
    session: State<'_, WorkspaceSession>,
) -> Result<ProgramaInfo, String> {
    session.set_programa_initial(&workspace_id, &project_key)
}

#[tauri::command]
pub fn workspace_close_project(
    workspace_id: String,
    project_key: String,
    session: State<'_, WorkspaceSession>,
) -> Result<ProgramaInfo, String> {
    session.set_programa_closed(&workspace_id, &project_key, true)
}

#[tauri::command]
pub fn workspace_show_project(
    workspace_id: String,
    project_key: String,
    session: State<'_, WorkspaceSession>,
) -> Result<ProgramaInfo, String> {
    session.set_programa_closed(&workspace_id, &project_key, false)
}

#[tauri::command]
pub async fn programa_run_start(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
    workspace_id: String,
    programa_path: String,
) -> Result<String, String> {
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (path, programa) = session.programa_for_run(&workspace_id, &programa_path)?;
        crate::screen_app::start_programa(&app, &path, &programa.initial)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn workspace_inspect_programa(
    session: State<'_, WorkspaceSession>,
    workspace_id: String,
    relative_path: String,
    source: String,
) -> Result<Option<ferro_service::Inspection>, String> {
    let root = session.root(&workspace_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        inspect_programa_file(&root, &relative_path, &source)
    })
    .await
    .map_err(|error| error.to_string())?
}

pub(super) fn inspect_programa_file(
    root: &Path,
    relative: &str,
    source: &str,
) -> Result<Option<ferro_service::Inspection>, String> {
    use ferro_service::{
        Inspection, LineIndex, describe_with,
        programa::{
            SCREEN_DESIGN_SOURCE_ID, analyze_programa_screen, analyze_programa_sources,
            inspect_programa_sources,
        },
    };
    let Some(manifest_path) = programa_manifest(root)? else {
        return Ok(None);
    };
    let path = checked_file(root, Path::new(relative), false)?;
    let kind = ferro_formatos::classify_path(&path).map(|format| format.kind());
    let is_manifest = path == manifest_path || kind == Some(Kind::Manifest);
    if is_manifest && fs::read_to_string(&path).is_ok_and(|saved| saved != source) {
        let errors = if path == manifest_path {
            ferro_projeto::programa::analyze_programa_manifest(source).diagnostics
        } else {
            ferro_projeto::project::analyze_manifest(source).diagnostics
        };
        let index = LineIndex::new(source);
        return Ok(Some(Inspection {
            diagnostics: errors
                .iter()
                .map(|d| describe_with(&index, d, Some(relative)))
                .collect(),
            symbols: vec![],
        }));
    }
    let graph = load_programa(root);
    let Ok(mut programa) = graph else {
        return Ok(Some(Inspection {
            diagnostics: diagnose_programa(root),
            symbols: vec![],
        }));
    };
    let target = project_for_path(&programa, &path);
    if path == manifest_path || target.is_some_and(|p| p.path == path) {
        return Ok(Some(Inspection {
            diagnostics: diagnose_programa(root),
            symbols: vec![],
        }));
    }
    let Some(target) = target else {
        return Ok(None);
    };
    let target_kind = target.manifest.kind;
    programa.initial = target.key.clone();
    let mut symbols = vec![];
    let mut design = None;
    let analysis = match kind {
        Some(Kind::Source) => {
            let Some(file) = programa
                .sources
                .iter_mut()
                .find(|f| f.path == path && f.project == programa.initial)
            else {
                return Ok(None);
            };
            file.text = source.into();
            let design_path = path.with_extension(ferro_tela::FILE_EXTENSION);
            if target_kind == ProjectKind::Desktop
                && let Ok(safe_design) = checked_file(
                    root,
                    design_path.strip_prefix(root).expect("fonte validada"),
                    false,
                )
                && let Ok(design_source) = fs::read_to_string(&safe_design)
            {
                symbols = ferro_service::inspect_code_behind(source, &design_source).symbols;
                let result = analyze_programa_screen(&programa, &safe_design, &design_source);
                design = Some((safe_design, design_source));
                result
            } else {
                symbols = ferro_service::inspect_ferro_rs(source).symbols;
                analyze_programa_sources(&programa)
            }
        }
        Some(Kind::Design) if target_kind == ProjectKind::Desktop => {
            let result = analyze_programa_screen(&programa, &path, source);
            design = Some((path.clone(), source.to_owned()));
            result
        }
        _ => return Ok(None),
    };
    let diagnostics = match analysis {
        Ok(analyzed) => inspect_programa_sources(&programa, &analyzed),
        Err(errors) => errors
            .iter()
            .map(|error| {
                let (diagnostic_path, text) = if error.span.source == SCREEN_DESIGN_SOURCE_ID
                    && let Some((path, text)) = &design
                {
                    (path.as_path(), text.as_str())
                } else if let Some(file) =
                    programa.sources.iter().find(|f| f.id == error.span.source)
                {
                    (file.path.as_path(), file.text.as_str())
                } else {
                    (path.as_path(), source)
                };
                let relative = relative_name(root, diagnostic_path);
                describe_with(&LineIndex::new(text), error, Some(&relative))
            })
            .collect(),
    };
    Ok(Some(Inspection {
        diagnostics,
        symbols,
    }))
}
