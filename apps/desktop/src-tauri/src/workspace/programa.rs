//! Estado da IDE sobre o grafo do ferro-service. Fechar ou escolher o
//! projeto de partida não modifica o grafo no disco.
use super::*;
use ferro_service::programa::{Programa, Project, diagnose_programa, load_programa};
use ferro_tela::project::{ProjectKind, Purpose, Template, TemplateFile};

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
}

#[derive(Serialize)]
struct ProgramaNamespace {
    name: String,
    functions: Vec<String>,
    constants: Vec<String>,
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
    if let Some(game) = &project.manifest.game {
        Some(project.dir.join(game.entry.replace('\\', "/")))
    } else if project.manifest.kind == ProjectKind::Desktop {
        ferro_tela::project::find_screen(&project.dir, &project.manifest.start_window)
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
                        }
                    }),
                }
            })
            .collect(),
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
pub struct ProgramaTemplateOptions {
    pub(super) game: bool,
    pub(super) logic: bool,
    pub(super) resources: bool,
}

pub(super) fn create_multi_project_in(
    parent: &Path,
    name: &str,
    options: &ProgramaTemplateOptions,
) -> Result<(PathBuf, String), String> {
    use ferro_tela::project::{TemplateAsset, desktop_template};
    let name = desktop_project_folder_name(name)?;
    let app = if options.game {
        // Este modelo não depende das bibliotecas opcionais do diálogo.
        Template {
            directories: vec!["recursos".into()],
            assets: vec![],
            files: vec![
                TemplateFile {
                    path: "app.projeto".into(),
                    content: "<Projeto Nome=\"App\" Tipo=\"Jogo\" Entrada=\"principal.fer\" Formato=\"1\">\n    <Janela Titulo=\"App\" Largura=\"800\" Altura=\"600\" Fps=\"60\" />\n</Projeto>\n".into(),
                },
                TemplateFile {
                    path: "principal.fer".into(),
                    content: r#"funcao inicio() {
    Graficos.iniciar_modo_grafico(verdadeiro);
    enquanto (!Teclado.tecla_pressionada(Teclado.TECLA_ESC)) {
        Graficos.definir_cor(Graficos.COR_PRETO);
        Graficos.limpar();
        Graficos.definir_cor(Graficos.COR_BRANCO);
        Graficos.desenhar_texto(16, 24, "Meu jogo");
        Graficos.renderizar();
    }
    Graficos.encerrar_modo_grafico();
}
"#.into(),
                },
            ],
        }
    } else {
        desktop_template("App")?
    };
    let mut template = Template {
        directories: std::iter::once("App".into())
            .chain(app.directories.into_iter().map(|dir| format!("App/{dir}")))
            .collect(),
        files: app
            .files
            .into_iter()
            .map(|f| TemplateFile {
                path: format!("App/{}", f.path),
                content: f.content,
            })
            .collect(),
        assets: app
            .assets
            .into_iter()
            .map(|f| TemplateAsset {
                path: format!("App/{}", f.path),
                content: f.content,
            })
            .collect(),
    };
    let app_manifest = template
        .files
        .iter()
        .position(|f| ferro_formatos::kind_of(Path::new(&f.path), &[Kind::Manifest]).is_some())
        .ok_or("O modelo não contém um manifesto de projeto.")?;
    let mut projects = format!(
        "    <Projeto Nome=\"App\" Caminho=\"{}\" />\n",
        template.files[app_manifest].path
    );
    for (enabled, key, purpose) in [
        (options.logic, "Regras", "Logica"),
        (options.resources, "Recursos", "Recursos"),
    ] {
        if !enabled {
            continue;
        }
        template.directories.push(key.into());
        let path = format!("{key}/{key}.projeto");
        projects.push_str(&format!(
            "    <Projeto Nome=\"{key}\" Caminho=\"{path}\" />\n"
        ));
        template.files[app_manifest].content =
            edit_reference(&template.files[app_manifest].content, key, true)?;
        template.files.push(TemplateFile {
            path,
            content: format!(
                "<Projeto Nome=\"{key}\" Tipo=\"Biblioteca\" Finalidade=\"{purpose}\" />\n"
            ),
        });
        if purpose == "Logica" {
            template.files.push(TemplateFile {
                path: format!("{key}/Regras.fer"),
                content: "funcao exemplo() -> inteiro {\n    retorne 42;\n}\n".into(),
            });
        } else {
            template.directories.push(format!("{key}/recursos"));
        }
    }
    let display = name.replace('&', "&amp;");
    template.files.push(TemplateFile {
        path: format!("{name}.programa"),
        content: format!("<Programa Nome=\"{display}\" Formato=\"1\" ProjetoInicial=\"App\">\n{projects}</Programa>\n"),
    });
    let root = create_project_in(parent, &name, &template)?;
    let validated = load_workspace_programa(&root).and_then(|loaded| {
        let (_, programa) = loaded.ok_or_else(no_programa)?;
        let entry = start_path(programa.initial_project())
            .ok_or("O modelo não tem um arquivo de partida.")?;
        Ok(relative_name(&programa.root, &entry))
    });
    match validated {
        Ok(entry) => Ok((root, entry)),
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
            ferro_tela::programa::analyze_programa_manifest(source).diagnostics
        } else {
            ferro_tela::project::analyze_manifest(source).diagnostics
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
