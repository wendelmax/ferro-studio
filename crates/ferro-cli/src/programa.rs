//! Validação de cada grafo uma só vez numa busca por diretórios.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use ferro_hir::{Diagnostic, Severity};
use ferro_service::programa::{
    Programa, analyze_programa_screen, analyze_programa_sources, load_programa,
};
use ferro_projeto::project::{ProjectKind, find_screen, list_screens};

pub(crate) fn validation_files(files: Vec<(PathBuf, bool)>) -> Vec<PathBuf> {
    let mut roots = BTreeSet::new();
    let mut members = BTreeSet::new();
    let mut invalid_scopes = Vec::new();
    let mut programs = Vec::new();
    for (path, _) in files.iter().filter(|(path, _)| super::is_programa(path)) {
        let Ok(root) = super::programa_root(path)
            .and_then(|dir| dir.canonicalize().map_err(|e| e.to_string()))
        else {
            programs.push(path.clone());
            continue;
        };
        if !roots.insert(root.clone()) {
            continue;
        }
        programs.push(path.clone());
        match load_programa(&root) {
            Ok(programa) => {
                members.extend(programa.sources.into_iter().filter_map(|source| {
                    // Só as fontes pareadas são analisadas com a tela abaixo.
                    // Os outros .fer de Desktop mantêm a validação avulsa.
                    (programa.projects[&source.project].manifest.kind != ProjectKind::Desktop)
                        .then_some(source.path)
                }));
                for project in programa.projects.into_values() {
                    members.insert(project.path);
                    if project.manifest.kind == ProjectKind::Desktop {
                        members.extend(
                            list_screens(&project.dir)
                                .into_iter()
                                .flat_map(|screen| [screen.design, screen.code]),
                        );
                    }
                }
            }
            Err(_) => {
                // Mesmo com erro no grafo, não trate suas pastas declaradas
                // como projetos avulsos. Só aceite escopos relativos seguros.
                if let Ok(text) = super::read_source(path)
                    && let Some(manifest) =
                        ferro_projeto::programa::analyze_programa_manifest(&text).manifest
                {
                    for project in manifest.projects {
                        let normalized = project.path.replace('\\', "/");
                        let relative = Path::new(&normalized);
                        if relative
                            .components()
                            .all(|c| matches!(c, Component::Normal(_)))
                        {
                            let member = root.join(relative);
                            if let Some(dir) = member.parent() {
                                let game = member
                                    .canonicalize()
                                    .ok()
                                    .filter(|path| path == &member)
                                    .and_then(|path| super::read_source(&path).ok())
                                    .and_then(|text| {
                                        ferro_projeto::project::analyze_manifest(&text).manifest
                                    })
                                    .and_then(|manifest| manifest.game);
                                if let Some(game) = game {
                                    members.insert(dir.join(game.entry.replace('\\', "/")));
                                } else if dir != root {
                                    invalid_scopes.push((root.clone(), dir.to_path_buf()));
                                }
                            }
                            members.insert(member);
                        }
                    }
                }
            }
        }
    }
    let mut seen = BTreeSet::new();
    programs.extend(files.into_iter().filter_map(|(path, explicit)| {
        if super::is_programa(&path) {
            return None;
        }
        let key = path.canonicalize().unwrap_or_else(|_| path.clone());
        let in_bad_graph = invalid_scopes.iter().any(|(owner, dir)| {
            key.starts_with(dir)
                && !roots
                    .iter()
                    .any(|root| root != owner && root.starts_with(owner) && key.starts_with(root))
        });
        ((explicit || (!members.contains(&key) && !in_bad_graph)) && seen.insert(key))
            .then_some(path)
    }));
    programs
}

pub(crate) fn source_errors(programa: &Programa) -> BTreeSet<String> {
    let mut graph = programa.clone();
    let mut errors = BTreeSet::new();
    for (key, project) in &programa.projects {
        graph.initial.clone_from(key);
        match project.manifest.kind {
            ProjectKind::Game | ProjectKind::Library | ProjectKind::Console => {
                if let Err(diagnostics) = analyze_programa_sources(&graph) {
                    extend_errors(&mut errors, programa, &project.path, diagnostics);
                }
            }
            ProjectKind::Desktop => {
                let start = &project.manifest.start_window;
                if find_screen(&project.dir, start).is_none() {
                    errors.insert(format!(
                        "{}: a janela inicial `{start}` não existe",
                        project.path.display()
                    ));
                }
                for screen in list_screens(&project.dir) {
                    match super::read_source(&screen.design) {
                        Ok(design) => {
                            let analysis = ferro_tela::analyze(&design);
                            if analysis.has_errors() {
                                errors.extend(
                                    analysis
                                        .diagnostics
                                        .iter()
                                        .filter(|d| d.severity == Severity::Error)
                                        .map(|d| {
                                            d.render(&design, &screen.design.display().to_string())
                                        }),
                                );
                            } else if let Err(diagnostics) =
                                analyze_programa_screen(&graph, &screen.design, &design)
                            {
                                extend_errors(&mut errors, programa, &screen.design, diagnostics);
                            }
                        }
                        Err(error) => {
                            errors.insert(format!(
                                "{}: não foi possível ler: {error}",
                                screen.design.display()
                            ));
                        }
                    }
                }
            }
        }
    }
    errors
}

fn extend_errors(
    errors: &mut BTreeSet<String>,
    programa: &Programa,
    fallback: &Path,
    diagnostics: Vec<Diagnostic>,
) {
    for diagnostic in diagnostics
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
    {
        // Erros do vínculo de eventos pertencem ao desenho, não a uma fonte de
        // biblioteca com o mesmo SourceId padrão.
        let source = (!diagnostic.code.starts_with("design."))
            .then(|| {
                programa
                    .sources
                    .iter()
                    .find(|source| source.id == diagnostic.span.source)
            })
            .flatten();
        errors.insert(match source {
            Some(source) => diagnostic.render(&source.text, &source.path.display().to_string()),
            None => format!("{}: {}", fallback.display(), diagnostic.message),
        });
    }
}
