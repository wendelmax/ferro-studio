use std::collections::BTreeMap;
use std::fs;

use ferro_projeto::project::ProjectKind;

use super::Programa;
use super::paths::{ProgramaPathError, checked_path, relative_name, resource_ref};

/// Descreve os crates usando o programa já carregado, na ordem do grafo.
pub fn export_description(
    programa: &Programa,
) -> Result<Vec<ferro_rust::programa::ProgramaCrate>, ProgramaExportError> {
    programa
        .order
        .iter()
        .map(|key| {
            let project = &programa.projects[key];
            let manifest = &project.manifest;
            let sources = programa
                .sources
                .iter()
                .filter(|source| &source.project == key);
            let mut screens = Vec::new();
            if manifest.kind == ProjectKind::Desktop {
                for screen in ferro_projeto::project::list_screens(&project.dir) {
                    let path = relative_name(&programa.root, &screen.design);
                    let design = checked_path(&programa.root, &programa.root, &path)?;
                    if !design.is_file() {
                        return Err(ProgramaExportError::InvalidDesignFile { path });
                    }
                    let design = fs::read_to_string(design).map_err(|error| {
                        ProgramaExportError::ReadDesign {
                            path: path.clone(),
                            reason: error.to_string(),
                        }
                    })?;
                    let code = sources
                        .clone()
                        .find(|source| source.path == screen.code)
                        .map(|source| source.text.clone())
                        .unwrap_or_default();
                    screens.push((screen.name, design, code));
                }
            }
            let resources = programa
                .resources_for(key)
                .iter()
                .map(|decl| {
                    let resource = resource_ref(programa, project, decl);
                    (decl.name.clone(), resource.path, resource.kind)
                })
                .collect();
            Ok(ferro_rust::programa::ProgramaCrate {
                key: key.clone(),
                package_name: ferro_rust::cargo_package_name(&manifest.name),
                kind: manifest.kind,
                purpose: manifest.purpose,
                screens,
                sources: sources
                    .map(|source| {
                        (
                            relative_name(&project.dir, &source.path),
                            source.text.clone(),
                        )
                    })
                    .collect(),
                references: project.references.clone(),
                resources,
                initial_window: (!manifest.start_window.is_empty())
                    .then(|| manifest.start_window.clone()),
                game_window: manifest.game.as_ref().map(|game| game.window.clone()),
            })
        })
        .collect()
}

/// Erro tipado na exportação de um `.programa` para workspace Cargo.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProgramaExportError {
    #[error("O projeto `{key}` está fora da raiz do programa.")]
    ProjectOutsideRoot { key: String },
    #[error(transparent)]
    InvalidPath(#[from] ProgramaPathError),
    #[error("O design `{path}` não é um arquivo regular.")]
    InvalidDesignFile { path: String },
    #[error("Não foi possível ler `{path}`: {reason}")]
    ReadDesign { path: String, reason: String },
    #[error("{0}")]
    Export(String),
}

/// Exporta os arquivos sem presumir que a chave é o nome da pasta de origem.
pub fn export_cargo(
    programa: &Programa,
) -> Result<ferro_rust::ExportedPrograma, ProgramaExportError> {
    let dirs = programa
        .projects
        .iter()
        .map(|(key, project)| {
            project
                .dir
                .strip_prefix(&programa.root)
                .map(|dir| (key.clone(), dir.to_path_buf()))
                .map_err(|_| ProgramaExportError::ProjectOutsideRoot { key: key.clone() })
        })
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    ferro_rust::programa::export_programa_cargo_with_project_dirs(
        &programa.root,
        &export_description(programa)?,
        &programa.initial,
        &dirs,
    )
    .map_err(ProgramaExportError::Export)
}
