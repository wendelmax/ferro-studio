//! Inspeção de arquivos e diagnósticos no contexto de um `.programa`.

use super::super::*;
use super::manifest::{programa_manifest, project_for_path, relative_name};
use ferro_projeto::project::ProjectKind;
use ferro_service::programa::{diagnose_programa, load_programa};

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

pub(in crate::workspace) fn inspect_programa_file(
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
