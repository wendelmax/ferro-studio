use std::path::{Path, PathBuf};

use ferro_hir::{Diagnostic, Severity, Span};

use crate::{DiagnosticInfo, LineIndex, QuickFix, describe_with};

use super::Programa;
use super::analysis::AnalyzedPrograma;
use super::paths::relative_name;

#[derive(Clone)]
struct Item {
    diagnostic: Diagnostic,
    file: Option<String>,
    text: String,
    fix: Option<QuickFix>,
}

pub(super) struct DiagnosticList {
    root: PathBuf,
    items: Vec<Item>,
}

impl DiagnosticList {
    pub(super) fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            items: Vec::new(),
        }
    }

    pub(super) fn set_root(&mut self, root: PathBuf) {
        self.root = root;
    }

    pub(super) fn push_diagnostics(&mut self, diagnostics: &[Diagnostic], path: &Path, text: &str) {
        for diagnostic in diagnostics {
            // O manifesto rejeita `..`/absoluto antes de montar a struct; o
            // carregador fala a língua do grafo também nesse caso.
            let diagnostic = if diagnostic.code == "projeto.invalid-resource-path" {
                Diagnostic::error(
                    "programa.invalid-resource-path",
                    diagnostic.message.clone(),
                    diagnostic.span,
                )
                .with_help(
                    "Use um caminho relativo dentro da pasta do projeto, sem `..` e sem atalhos.",
                )
            } else {
                diagnostic.clone()
            };
            self.add_file(diagnostic, path, text);
        }
    }

    pub(super) fn add_file(&mut self, diagnostic: Diagnostic, path: &Path, text: &str) {
        let file = relative_name(&self.root, path);
        self.add(diagnostic, Some((file, text.to_owned())));
    }

    pub(super) fn add_fix_file(
        &mut self,
        diagnostic: Diagnostic,
        path: &Path,
        text: &str,
        fix: QuickFix,
    ) {
        let file = relative_name(&self.root, path);
        self.add_with_fix(diagnostic, Some((file, text.to_owned())), Some(fix));
    }

    pub(super) fn add_read_error(&mut self, path: &Path, error: impl std::fmt::Display) {
        self.add_file(
            Diagnostic::error(
                "programa.read-error",
                format!(
                    "Não foi possível ler `{}`: {error}",
                    relative_name(&self.root, path)
                ),
                Span::default(),
            ),
            path,
            "",
        );
    }

    pub(super) fn add(&mut self, diagnostic: Diagnostic, file: Option<(String, String)>) {
        self.add_with_fix(diagnostic, file, None);
    }

    fn add_with_fix(
        &mut self,
        diagnostic: Diagnostic,
        file: Option<(String, String)>,
        fix: Option<QuickFix>,
    ) {
        let (file, text) = match file {
            Some((file, text)) => (Some(file), text),
            None => (None, String::new()),
        };
        self.items.push(Item {
            diagnostic,
            file,
            text,
            fix,
        });
    }

    pub(super) fn has_errors(&self) -> bool {
        self.items
            .iter()
            .any(|item| item.diagnostic.severity == Severity::Error)
    }

    pub(super) fn errors(&self) -> Vec<Diagnostic> {
        self.items
            .iter()
            .filter(|item| item.diagnostic.severity == Severity::Error)
            .map(|item| item.diagnostic.clone())
            .collect()
    }

    pub(super) fn infos(&self) -> Vec<DiagnosticInfo> {
        self.items
            .iter()
            .map(|item| {
                let mut info = describe_with(
                    &LineIndex::new(&item.text),
                    &item.diagnostic,
                    item.file.as_deref(),
                );
                info.help_topic
                    .get_or_insert_with(|| "ferro:programa".to_owned());
                info.fix = item.fix.clone();
                info
            })
            .collect()
    }
}

pub(super) fn project_start_span(text: &str) -> Span {
    match text.find("<Projeto") {
        Some(at) => Span::new(at as u32, (at + "<Projeto".len()).min(text.len()) as u32),
        None => Span::default(),
    }
}

/// Sugestão por distância de edição, com o mesmo limite de `ferro-tela`.
pub(super) fn closest_key<'a>(word: &str, keys: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let limit = (word.chars().count() / 3).max(1);
    keys.map(|key| {
        (
            edit_distance(&word.to_lowercase(), &key.to_lowercase()),
            key,
        )
    })
    .filter(|(distance, _)| *distance <= limit)
    .min_by_key(|(distance, _)| *distance)
    .map(|(_, key)| key)
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut table = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in table.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in table[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            table[i][j] = (table[i - 1][j] + 1)
                .min(table[i][j - 1] + 1)
                .min(table[i - 1][j - 1] + cost);
        }
    }
    table[a.len()][b.len()]
}

pub(crate) fn help_topic(code: &str) -> Option<&'static str> {
    Some(match code {
        "programa.unknown-reference" | "programa.missing-reference" => "ferro:referencia",
        "programa.invalid-resource-path"
        | "programa.resource-read"
        | "projeto.invalid-resource-path"
        | "projeto.invalid-resource-type"
        | "projeto.duplicate-resource" => "ferro:constante-recurso",
        "programa.library-reference" | "programa.logic-multimedia" => "ferro:bibliotecas",
        code if code.starts_with("ferro.link-") => "ferro:bibliotecas",
        "design.missing-permission" => "ferro:projeto",
        code if code.starts_with("projeto.") => "ferro:projeto",
        "programa.builtin-key" => "ferro:projeto",
        code if code.starts_with("programa.") => "ferro:programa",
        _ => return None,
    })
}

/// Avisos de permissão do projeto inicial em qualquer fonte do programa.
/// A correção rápida sempre mira o `.projeto` inicial; o `file` aponta para a
/// fonte onde o serviço foi usado.
pub fn inspect_programa_sources(
    programa: &Programa,
    analyzed: &AnalyzedPrograma,
) -> Vec<DiagnosticInfo> {
    let permissions = &programa.initial_project().manifest.permissions;
    let mut diagnostics = Vec::new();
    for (file, text) in analyzed.sources.values() {
        let index = LineIndex::new(text);
        for (module, diagnostic) in crate::missing_permissions(text, permissions) {
            let mut info = describe_with(&index, &diagnostic, Some(file.as_str()));
            info.fix = Some(QuickFix::AddPermission { module });
            diagnostics.push(info);
        }
    }
    diagnostics
}
