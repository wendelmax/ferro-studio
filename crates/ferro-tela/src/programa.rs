//! Manifestos `.programa` (agrupamento de projetos).

use std::collections::HashSet;

use ferro_hir::{Diagnostic, Severity, Span};

use crate::ast::Document;

pub use crate::project::{
    Manifest as ProjectManifest, ManifestAnalysis as ProjectManifestAnalysis, ProjectKind, Purpose,
    ResourceDecl, ResourceKind, analyze_manifest,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramaProject {
    pub key: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramaManifest {
    pub name: String,
    pub version: String,
    pub format: u32,
    pub initial: String,
    pub projects: Vec<ProgramaProject>,
}

#[derive(Debug, Clone)]
pub struct ProgramaManifestAnalysis {
    pub manifest: Option<ProgramaManifest>,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn analyze_programa_manifest(source: &str) -> ProgramaManifestAnalysis {
    let document = match crate::parse(source) {
        Ok(document) => document,
        Err(diagnostic) => {
            return ProgramaManifestAnalysis {
                manifest: None,
                diagnostics: vec![diagnostic],
            };
        }
    };
    let mut diagnostics = Vec::new();
    let manifest = manifest(&document, &mut diagnostics);
    let has_errors = diagnostics.iter().any(|d| d.severity == Severity::Error);
    ProgramaManifestAnalysis {
        manifest: if has_errors { None } else { manifest },
        diagnostics,
    }
}

fn manifest(document: &Document, diagnostics: &mut Vec<Diagnostic>) -> Option<ProgramaManifest> {
    let root = &document.root;
    if root.name.text != "Programa" {
        diagnostics.push(Diagnostic::error(
            "programa.expected-program",
            format!(
                "O elemento raiz de um .programa é `<Programa>`, mas encontrei `<{}>`",
                root.name.text
            ),
            root.name.span,
        ));
        return None;
    }

    let mut seen_attrs = HashSet::new();
    for attribute in &root.attributes {
        let name = attribute.name.text.as_str();
        if !["Nome", "Versao", "Formato", "ProjetoInicial"].contains(&name) {
            diagnostics.push(Diagnostic::error(
                "programa.unknown-attribute",
                format!("`<Programa>` não tem o atributo `{name}`"),
                attribute.name.span,
            ));
        } else if !seen_attrs.insert(name) {
            diagnostics.push(Diagnostic::error(
                "programa.duplicate-attribute",
                format!("O atributo `{name}` aparece mais de uma vez"),
                attribute.name.span,
            ));
        }
    }

    let name = required(root.attribute("Nome"), "Nome", root.name.span, diagnostics)
        .map(|a| a.value.clone());

    let version = match root.attribute("Versao") {
        Some(attribute) => attribute.value.clone(),
        None => "0.1.0".to_owned(),
    };

    let format = match root.attribute("Formato") {
        Some(attribute) => match attribute.value.trim().parse::<u32>() {
            Ok(1) => 1,
            _ => {
                diagnostics.push(Diagnostic::error(
                    "programa.unsupported-format",
                    format!("`Formato=\"{}\"` não é suportado; a versão atual é 1", attribute.value),
                    attribute.value_span,
                ));
                0
            }
        },
        None => {
            diagnostics.push(Diagnostic::error(
                "programa.missing-attribute",
                "Falta o atributo obrigatório `Formato` em `<Programa>`",
                root.name.span,
            ));
            0
        }
    };

    let initial = required(root.attribute("ProjetoInicial"), "ProjetoInicial", root.name.span, diagnostics)
        .map(|a| a.value.clone())
        .unwrap_or_default();

    let mut projects: Vec<ProgramaProject> = Vec::new();
    let mut seen_keys: HashSet<String> = HashSet::new();

    for child in root.elements() {
        if child.name.text == "Projeto" {
            let key_attr = child.attribute("Nome");
            let path_attr = child.attribute("Caminho");
            if key_attr.is_none() || path_attr.is_none() {
                diagnostics.push(Diagnostic::error(
                    "programa.missing-attribute",
                    "Faltam atributos em `<Projeto>` (esperado `Nome`, `Caminho`)",
                    child.name.span,
                ));
                continue;
            }
            let key_attr = key_attr.unwrap();
            let path_attr = path_attr.unwrap();
            let key = key_attr.value.trim().to_owned();
            let path = path_attr.value.trim().to_owned();

            if !is_program_key(&key) {
                diagnostics.push(Diagnostic::error(
                    "programa.invalid-key",
                    format!("Chave de projeto inválida: \"{}\"", key_attr.value),
                    key_attr.value_span,
                ));
            } else if !seen_keys.insert(key.clone()) {
                diagnostics.push(Diagnostic::error(
                    "programa.duplicate-key",
                    format!("A chave `{key}` aparece mais de uma vez"),
                    key_attr.value_span,
                ));
            }

            if !is_safe_program_path(&path) {
                diagnostics.push(Diagnostic::error(
                    "programa.invalid-path",
                    format!("Caminho inválido: \"{}\"", path_attr.value),
                    path_attr.value_span,
                ));
            }

            if is_program_key(&key) && is_safe_program_path(&path) && seen_keys.contains(&key) {
                // Avoid pushing duplicates when already reported as duplicate-key
                if !projects.iter().any(|p| p.key == key) {
                    projects.push(ProgramaProject { key, path });
                }
            }
        } else {
            diagnostics.push(Diagnostic::error(
                "programa.unknown-child",
                format!("`<Programa>` não contém `<{}>`", child.name.text),
                child.name.span,
            ));
        }
    }

    if let Some(text) = root.texts().next() {
        diagnostics.push(Diagnostic::error(
            "programa.unexpected-text",
            "Texto solto não é permitido dentro de `<Programa>`",
            text.span,
        ));
    }

    let name = name?;
    if format == 0 {
        return None;
    }
    Some(ProgramaManifest {
        name,
        version,
        format,
        initial,
        projects,
    })
}

fn required<'a>(
    attribute: Option<&'a crate::ast::Attribute>,
    name: &str,
    span: Span,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<&'a crate::ast::Attribute> {
    if attribute.is_none() {
        diagnostics.push(Diagnostic::error(
            "programa.missing-attribute",
            format!("Falta o atributo obrigatório `{name}` em `<Programa>`"),
            span,
        ));
    }
    attribute
}

fn is_program_key(key: &str) -> bool {
    if key.is_empty() {
        return false;
    }
    let mut chars = key.chars();
    let first = chars.next().unwrap();
    if !(first.is_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_alphanumeric() || c == '_')
}

fn is_safe_program_path(path: &str) -> bool {
    if path.is_empty() {
        return false;
    }
    let normalized = path.replace('\\', "/");
    if normalized.starts_with('/') {
        return false;
    }
    if normalized.as_bytes().get(1) == Some(&b':') {
        return false;
    }
    !normalized.split('/').any(|part| part == "..")
}
