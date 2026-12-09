//! Carregador seguro do grafo de projetos de um `.programa`.
//!
//! Todo caminho do manifesto é relativo à raiz do programa. Antes de abrir
//! qualquer arquivo, cada componente é verificado com `symlink_metadata` e o
//! resultado é canonicalizado dentro da raiz: um atalho simbólico, `..` ou um
//! componente absoluto nunca é seguido.

mod analysis;
mod diagnostics;
mod export;
mod loader;
mod paths;
mod validation;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ferro_frontend::Namespace;
use ferro_hir::SourceId;
use ferro_projeto::project::{Manifest, ResourceDecl};
use ferro_tela::scene::Scene;

pub use analysis::{
    AnalyzedPrograma, SCREEN_DESIGN_SOURCE_ID, analyze_programa_screen, analyze_programa_sources,
};
pub(crate) use diagnostics::help_topic;
pub use diagnostics::inspect_programa_sources;
pub use export::{ProgramaExportError, export_cargo, export_description};
pub use loader::{diagnose_programa, load_programa, load_programa_with_scene_override};
pub use paths::{ProgramaPathError, is_implicit_tree_excluded, is_programa_manifest_entry};

#[derive(Debug, Clone)]
pub struct Project {
    pub key: String,
    pub dir: PathBuf,
    pub path: PathBuf,
    pub manifest: Manifest,
    pub references: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub id: SourceId,
    pub project: String,
    pub path: PathBuf,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct SceneFile {
    pub project: String,
    pub path: PathBuf,
    pub scene: Scene,
}

#[derive(Debug, Clone)]
pub struct Programa {
    pub root: PathBuf,
    pub name: String,
    pub initial: String,
    pub order: Vec<String>,
    pub projects: BTreeMap<String, Project>,
    pub sources: Vec<SourceFile>,
    pub scenes: Vec<SceneFile>,
}

impl Programa {
    /// Recursos declarados por uma biblioteca, sem depender de `.fer` gerado.
    pub fn resources_for(&self, project_key: &str) -> &[ResourceDecl] {
        self.projects
            .get(project_key)
            .map(|project| project.manifest.resources.as_slice())
            .unwrap_or(&[])
    }

    pub fn initial_project(&self) -> &Project {
        &self.projects[&self.initial]
    }

    /// Membros da biblioteca declarados nas fontes e no inventário do programa.
    pub fn library_namespace(&self, key: &str) -> Option<Namespace> {
        // A mesma montagem da análise: em ordem de dependência, com os tipos.
        let keys: BTreeSet<String> = self.projects.keys().cloned().collect();
        let sources: Vec<&SourceFile> = self.sources.iter().collect();
        analysis::project_namespaces(self, &keys, &sources)
            .into_iter()
            .find(|namespace| namespace.name == key)
    }
}
