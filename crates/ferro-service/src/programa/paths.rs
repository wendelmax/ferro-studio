use std::fs;
use std::path::{Component, Path, PathBuf};

use ferro_formatos::Kind;
use ferro_hir::{ResourceKind, ResourceRef};
use ferro_projeto::project::{ResourceDecl, ResourceKind as ManifestResourceKind};

use super::{Programa, Project};

/// Erro tipado ao validar um caminho relativo à raiz de um `.programa`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProgramaPathError {
    #[error("o caminho está vazio")]
    Empty,
    #[error("\"{value}\" não é relativo à pasta do projeto (sem `..` nem componente absoluto)")]
    NotRelative { value: String },
    #[error("\"{value}\" não existe")]
    NotFound { value: String },
    #[error("\"{value}\" contém um atalho simbólico")]
    Symlink { value: String },
    #[error("\"{value}\" não pôde ser resolvido")]
    Unresolvable { value: String },
    #[error("\"{value}\" sai da raiz do programa")]
    EscapesRoot { value: String },
}

/// Caminho relativo à raiz do programa, com `/` também no Windows.
pub(super) fn relative_name(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

pub(super) fn resource_ref(
    programa: &Programa,
    project: &Project,
    decl: &ResourceDecl,
) -> ResourceRef {
    let kind = match decl.kind {
        ManifestResourceKind::Image => ResourceKind::Image,
        ManifestResourceKind::Sound => ResourceKind::Sound,
    };
    let path = project.dir.join(decl.path.replace('\\', "/"));
    ResourceRef {
        path: relative_name(&programa.root, &path),
        kind,
    }
}

/// Valida um caminho do manifesto antes de qualquer leitura: componentes
/// normais, sem atalho em nenhum nível e dentro da raiz canonicalizada.
pub(super) fn checked_path(
    root: &Path,
    base: &Path,
    value: &str,
) -> Result<PathBuf, ProgramaPathError> {
    if value.is_empty() {
        return Err(ProgramaPathError::Empty);
    }
    let normalized = value.replace('\\', "/");
    let relative = Path::new(&normalized);
    if normalized.as_bytes().get(1) == Some(&b':')
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(ProgramaPathError::NotRelative {
            value: value.to_owned(),
        });
    }
    let mut current = base.to_path_buf();
    for component in relative.components() {
        current.push(component.as_os_str());
        let metadata = fs::symlink_metadata(&current).map_err(|_| ProgramaPathError::NotFound {
            value: value.to_owned(),
        })?;
        if metadata.file_type().is_symlink() {
            return Err(ProgramaPathError::Symlink {
                value: value.to_owned(),
            });
        }
    }
    let canonical = fs::canonicalize(&current).map_err(|_| ProgramaPathError::Unresolvable {
        value: value.to_owned(),
    })?;
    if !canonical.starts_with(root) {
        return Err(ProgramaPathError::EscapesRoot {
            value: value.to_owned(),
        });
    }
    Ok(canonical)
}

pub(super) fn has_extension(path: &Path, kind: Kind) -> bool {
    path.extension().is_some_and(|ext| {
        ext.to_string_lossy()
            .eq_ignore_ascii_case(ferro_formatos::extension(kind))
    })
}

/// Itens que não entram por descoberta implícita. Manifestos, entradas e
/// recursos referenciados explicitamente são tratados à parte.
pub fn is_implicit_tree_excluded(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy().starts_with('.') || name == "target" || name == "dist"
}

/// Um manifesto regular marca uma fronteira de descoberta de fontes, mesmo
/// se seu nome começar com ponto. Atalhos não definem uma fronteira.
pub fn is_programa_manifest_entry(entry: &fs::DirEntry) -> bool {
    has_extension(&entry.path(), Kind::Programa)
        && entry.file_type().is_ok_and(|kind| kind.is_file())
}
