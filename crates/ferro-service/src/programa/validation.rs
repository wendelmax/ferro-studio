use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ferro_frontend::module_uses;
use ferro_hir::{Diagnostic, Span};
use ferro_projeto::programa::ProgramaManifest;
use ferro_projeto::project::{ProjectKind, Purpose};

use crate::QuickFix;

use super::diagnostics::{DiagnosticList, closest_key, project_start_span};
use super::paths::checked_path;
use super::{Project, SourceFile};

/// Namespace embutido da linguagem: uma chave de projeto não pode redefini-lo.
const BUILTIN_KEYS: &[&str] = &[
    "Matematica",
    "Texto",
    "Util",
    "Tipos",
    "Calendario",
    "Arquivos",
    "Json",
    "Internet",
    "Graficos",
    "Teclado",
    "Mouse",
    "Sons",
    "Telas",
    "Opcao",
    "Resultado",
];

pub(super) fn check_builtin_keys(
    diagnostics: &mut DiagnosticList,
    keys: &BTreeSet<String>,
    programa_path: &Path,
    programa_text: &str,
) {
    for key in keys {
        if BUILTIN_KEYS.contains(&key.as_str()) {
            diagnostics.add_file(
                Diagnostic::error(
                    "programa.builtin-key",
                    format!("A chave `{key}` é um namespace embutido da linguagem"),
                    Span::default(),
                )
                .with_help(format!("Escolha outra chave, por exemplo `{}Util`.", key)),
                programa_path,
                programa_text,
            );
        }
    }
}

pub(super) fn check_initial(
    diagnostics: &mut DiagnosticList,
    manifest: &ProgramaManifest,
    keys: &BTreeSet<String>,
    path: &Path,
    text: &str,
) {
    if keys.contains(&manifest.initial) {
        return;
    }
    let help = match closest_key(&manifest.initial, keys.iter().map(String::as_str)) {
        Some(suggestion) => format!("Você quis dizer `{suggestion}`?"),
        None => format!(
            "Chaves declaradas: {}.",
            keys.iter().cloned().collect::<Vec<_>>().join(", ")
        ),
    };
    diagnostics.add_file(
        Diagnostic::error(
            "programa.unknown-initial",
            format!(
                "O projeto inicial `{}` não está declarado no `.programa`",
                manifest.initial
            ),
            Span::default(),
        )
        .with_help(help),
        path,
        text,
    );
}

pub(super) fn check_references(
    diagnostics: &mut DiagnosticList,
    manifest_files: &BTreeMap<String, (PathBuf, String)>,
    projects: &BTreeMap<String, Project>,
    keys: &BTreeSet<String>,
) {
    for project in projects.values() {
        let Some((path, text)) = manifest_files.get(&project.key).cloned() else {
            continue;
        };
        let owner_span = project_start_span(&text);
        for reference in &project.references {
            if !keys.contains(reference) {
                let help = match closest_key(reference, keys.iter().map(String::as_str)) {
                    Some(suggestion) => format!("Você quis dizer `{suggestion}`?"),
                    None => format!(
                        "Chaves declaradas: {}.",
                        keys.iter().cloned().collect::<Vec<_>>().join(", ")
                    ),
                };
                diagnostics.add_file(
                    Diagnostic::error(
                        "programa.unknown-reference",
                        format!(
                            "O projeto `{}` referencia `{}`, que não existe no programa",
                            project.key, reference
                        ),
                        owner_span,
                    )
                    .with_help(help),
                    &path,
                    &text,
                );
                continue;
            }
            let Some(target) = projects.get(reference) else {
                continue;
            };
            if project.manifest.kind != ProjectKind::Library {
                continue;
            }
            match project.manifest.purpose {
                Some(Purpose::Logic)
                    if target.manifest.kind == ProjectKind::Library
                        && target.manifest.purpose == Some(Purpose::Game) =>
                {
                    diagnostics.add_file(
                        Diagnostic::error(
                            "programa.library-reference",
                            format!(
                                "A biblioteca de lógica `{}` não pode referenciar a biblioteca de jogo `{}`",
                                project.key, reference
                            ),
                            owner_span,
                        )
                        .with_help(
                            "As regras não dependem do desenho: a biblioteca de jogo é que usa a de lógica.",
                        ),
                        &path,
                        &text,
                    );
                }
                Some(Purpose::Game) if target.manifest.kind != ProjectKind::Library => {
                    diagnostics.add_file(
                        Diagnostic::error(
                            "programa.library-reference",
                            format!(
                                "A biblioteca de jogo `{}` não pode referenciar o executável `{}`",
                                project.key, reference
                            ),
                            owner_span,
                        )
                        .with_help("Bibliotecas só podem referenciar bibliotecas."),
                        &path,
                        &text,
                    );
                }
                Some(Purpose::Logic) if target.manifest.kind != ProjectKind::Library => {
                    diagnostics.add_file(
                        Diagnostic::error(
                            "programa.library-reference",
                            format!(
                                "A biblioteca de lógica `{}` não pode referenciar o executável `{}`",
                                project.key, reference
                            ),
                            owner_span,
                        )
                        .with_help("Bibliotecas de lógica só podem referenciar bibliotecas."),
                        &path,
                        &text,
                    );
                }
                Some(Purpose::Resources)
                    if !(target.manifest.kind == ProjectKind::Library
                        && target.manifest.purpose == Some(Purpose::Logic)) =>
                {
                    diagnostics.add_file(
                        Diagnostic::error(
                            "programa.library-reference",
                            format!(
                                "A biblioteca de recursos `{}` só pode referenciar bibliotecas de lógica, não `{}`",
                                project.key, reference
                            ),
                            owner_span,
                        )
                        .with_help("Use `Tipo=\"Biblioteca\" Finalidade=\"Logica\"`."),
                        &path,
                        &text,
                    );
                }
                _ => {}
            }
        }
    }
}

pub(super) fn check_game_entries(
    diagnostics: &mut DiagnosticList,
    manifest_files: &BTreeMap<String, (PathBuf, String)>,
    root: &Path,
    projects: &BTreeMap<String, Project>,
) {
    for project in projects.values() {
        let Some((entry, entry_span)) = project.manifest.entry() else {
            continue;
        };
        let what = if project.manifest.kind == ProjectKind::Console {
            "aplicativo de console"
        } else {
            "jogo"
        };
        let valid = checked_path(root, &project.dir, entry).is_ok_and(|path| path.is_file());
        if valid {
            continue;
        }
        let Some((path, text)) = manifest_files.get(&project.key).cloned() else {
            continue;
        };
        diagnostics.add_file(
            Diagnostic::error(
                "projeto.missing-entry",
                format!(
                    "O arquivo de entrada `{}` do {what} `{}` não existe dentro da raiz",
                    entry, project.key
                ),
                entry_span,
            )
            .with_help("Crie o arquivo ou aponte `Entrada` para um `.fer` da pasta do projeto."),
            &path,
            &text,
        );
    }
}

pub(super) fn check_resources(
    diagnostics: &mut DiagnosticList,
    manifest_files: &BTreeMap<String, (PathBuf, String)>,
    root: &Path,
    projects: &BTreeMap<String, Project>,
) {
    for project in projects.values() {
        let Some((path, text)) = manifest_files.get(&project.key).cloned() else {
            continue;
        };
        for resource in &project.manifest.resources {
            let reason = match checked_path(root, &project.dir, &resource.path) {
                Ok(path) if path.is_file() => continue,
                Ok(_) => "o arquivo não existe".to_owned(),
                Err(reason) => reason.to_string(),
            };
            diagnostics.add_file(
                Diagnostic::error(
                    "programa.invalid-resource-path",
                    format!(
                        "O recurso `{}` de `{}` tem caminho inválido: {} (\"{}\")",
                        resource.name, project.key, reason, resource.path
                    ),
                    Span::default(),
                )
                .with_help(
                    "Use um caminho relativo dentro da pasta do projeto, sem `..` e sem atalhos.",
                ),
                &path,
                &text,
            );
        }
    }
}

pub(super) fn check_initial_executable(
    diagnostics: &mut DiagnosticList,
    manifest_files: &BTreeMap<String, (PathBuf, String)>,
    initial_key: &str,
    projects: &BTreeMap<String, Project>,
) {
    let Some(project) = projects.get(initial_key) else {
        return;
    };
    if project.manifest.kind != ProjectKind::Library {
        return;
    }
    let Some((path, text)) = manifest_files.get(initial_key).cloned() else {
        return;
    };
    diagnostics.add_file(
        Diagnostic::error(
            "programa.initial-not-executable",
            format!(
                "O projeto inicial `{}` é uma biblioteca e não pode ser executado",
                initial_key
            ),
            Span::default(),
        )
        .with_help("Escolha um projeto `Desktop`, `Jogo` ou `Console` em `ProjetoInicial`."),
        &path,
        &text,
    );
}

/// Biblioteca de lógica não desenha nem lê a entrada: é o que separa as
/// regras do visual. Quem desenha é o jogo ou uma biblioteca de jogo.
pub(super) fn check_pure_logic(
    diagnostics: &mut DiagnosticList,
    projects: &BTreeMap<String, Project>,
    sources: &[SourceFile],
) {
    const MULTIMEDIA: &[&str] = &["Graficos", "Teclado", "Mouse", "Sons"];
    for source in sources {
        let Some(project) = projects.get(&source.project) else {
            continue;
        };
        let console = project.manifest.kind == ProjectKind::Console;
        let pure = console
            || (project.manifest.kind == ProjectKind::Library
                && project.manifest.purpose == Some(Purpose::Logic));
        if !pure {
            continue;
        }
        if let Some((module, span)) = module_uses(&source.text, MULTIMEDIA).into_iter().next() {
            let text = source.text.clone();
            if console {
                diagnostics.add_file(
                    Diagnostic::error(
                        "programa.console-multimedia",
                        format!(
                            "O aplicativo de console `{}` não usa `{module}`: ele roda no terminal, sem janela",
                            source.project
                        ),
                        span,
                    )
                    .with_help("Para desenhar e ler o teclado em tempo real, crie um projeto `Tipo=\"Jogo\"`."),
                    &source.path,
                    &text,
                );
                continue;
            }
            diagnostics.add_file(
                Diagnostic::error(
                    "programa.logic-multimedia",
                    format!(
                        "A biblioteca de lógica `{}` não usa `{module}`: só regras, sem desenho nem entrada",
                        source.project
                    ),
                    span,
                )
                .with_help(
                    "Passe o desenho para o jogo, ou use `Finalidade=\"Jogo\"` numa biblioteca de componentes de jogo.",
                ),
                &source.path,
                &text,
            );
        }
    }
}

pub(super) fn check_missing_references(
    diagnostics: &mut DiagnosticList,
    manifest_files: &BTreeMap<String, (PathBuf, String)>,
    projects: &BTreeMap<String, Project>,
    sources: &[SourceFile],
) {
    // O lexer é a autoridade do compilador: comentários e cadeias não
    // contam como uso, então um `Sprites.jogador` escrito só neles não
    // deve exigir `<Referencia>`.
    let resource_keys: Vec<&str> = projects
        .values()
        .filter(|project| !project.manifest.resources.is_empty())
        .map(|project| project.key.as_str())
        .collect();
    for source in sources {
        let Some(consumer) = projects.get(&source.project) else {
            continue;
        };
        let mut reported = BTreeSet::new();
        for (used, _span) in module_uses(&source.text, &resource_keys) {
            if consumer.references.contains(&used) || !reported.insert(used.clone()) {
                continue;
            }
            let Some((path, text)) = manifest_files.get(&source.project).cloned() else {
                continue;
            };
            diagnostics.add_fix_file(
                Diagnostic::error(
                    "programa.missing-reference",
                    format!(
                        "O projeto `{}` precisa de `<Referencia Projeto=\"{}\" />` em `{}`",
                        used, used, source.project
                    ),
                    project_start_span(&text),
                )
                .with_help(format!(
                    "Acrescente `<Referencia Projeto=\"{}\" />` ao manifesto de `{}`.",
                    used, source.project
                )),
                &path,
                &text,
                QuickFix::AddReference { project: used },
            );
        }
    }
}
