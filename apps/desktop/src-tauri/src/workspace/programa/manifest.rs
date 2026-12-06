//! Leitura, seleção e criação de manifestos `.programa` e seus projetos.

use super::super::*;
use super::session::ProgramaSession;
use ferro_projeto::project::ProjectKind;
use ferro_service::programa::{Programa, Project, diagnose_programa, load_programa};

#[derive(Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramaTemplateOptions {
    pub(in crate::workspace) game: bool,
    /// Aplicativo de console (CLI elaborada).
    #[serde(default)]
    pub(in crate::workspace) console: bool,
    pub(in crate::workspace) logic: bool,
    pub(in crate::workspace) resources: bool,
    /// Nome do programa; vazio usa o nome do projeto (como no Visual Studio).
    #[serde(default)]
    pub(in crate::workspace) programa_name: Option<String>,
}

pub(super) fn relative_name(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .expect("caminhos do programa pertencem à raiz")
        .to_string_lossy()
        .replace('\\', "/")
}

pub(super) fn diagnostic_error(root: &Path) -> String {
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

pub(in crate::workspace) fn load_workspace_programa(
    root: &Path,
) -> Result<Option<(PathBuf, Programa)>, String> {
    let Some(path) = programa_manifest(root)? else {
        return Ok(None);
    };
    let programa = load_programa(root).map_err(|_| diagnostic_error(root))?;
    Ok(Some((path, programa)))
}

pub(in crate::workspace) fn manifest_selection(path: &Path) -> Result<(PathBuf, String), String> {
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

pub(super) fn effective_initial<'a>(programa: &'a Programa, session: &ProgramaSession) -> &'a str {
    session
        .initial
        .as_ref()
        .and_then(|key| programa.projects.get(key))
        .filter(|p| p.manifest.kind != ProjectKind::Library)
        .map_or(&programa.initial, |p| &p.key)
}

pub(super) fn start_path(project: &Project) -> Option<PathBuf> {
    if let Some((entry, _)) = project.manifest.entry() {
        Some(project.dir.join(entry.replace('\\', "/")))
    } else if project.manifest.kind == ProjectKind::Desktop {
        ferro_projeto::project::find_screen(&project.dir, &project.manifest.start_window)
            .map(|screen| screen.design)
    } else {
        None
    }
}

pub(in crate::workspace) fn project_for_path<'a>(
    programa: &'a Programa,
    path: &Path,
) -> Option<&'a Project> {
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

pub(super) fn project_for_key<'a>(
    programa: &'a Programa,
    key: &str,
) -> Result<&'a Project, String> {
    programa
        .projects
        .get(key)
        .ok_or_else(|| format!("O projeto `{key}` não existe no programa."))
}

pub(super) fn no_programa() -> String {
    "Esta pasta não contém um programa multi-projeto.".into()
}

pub(super) fn edit_reference(source: &str, reference: &str, add: bool) -> Result<String, String> {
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

pub(in crate::workspace) fn create_multi_project_in(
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
