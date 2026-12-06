//! Estado da IDE sobre o grafo do ferro-service. Fechar ou escolher o
//! projeto de partida não modifica o grafo no disco.

mod commands;
mod info;
mod inspect;
mod library;
mod manifest;
mod session;

pub use commands::*;
pub use inspect::*;
pub use library::*;
pub(in crate::workspace) use manifest::{
    ProgramaTemplateOptions, create_multi_project_in, load_workspace_programa, manifest_selection,
    project_for_path,
};
pub(in crate::workspace) use session::ProgramaSession;

#[cfg(test)]
pub(in crate::workspace) use inspect::inspect_programa_file;
