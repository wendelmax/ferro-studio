//! Análise e formatação dos arquivos de marcação de projetos desktop FERRO
//! (ADR 0018): o desenho da tela (`.design`) e o manifesto (`.projeto`).

use ferro_projeto::project;
use ferro_tela::{Element, schema};

use crate::outline::{SymbolInfo, SymbolKind};
use crate::position::LineIndex;
use crate::{Inspection, TextEdit, describe};

/// Tipo de arquivo de marcação, decidido pela extensão.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkupKind {
    Design,
    Scene,
    Manifest,
}

impl MarkupKind {
    /// Tipo pelo caminho ou nome do arquivo; `None` se não for marcação.
    pub fn from_path(path: &str) -> Option<Self> {
        match ferro_formatos::classify(path)?.kind() {
            ferro_formatos::Kind::Design => Some(Self::Design),
            ferro_formatos::Kind::Scene => Some(Self::Scene),
            ferro_formatos::Kind::Manifest => Some(Self::Manifest),
            _ => None,
        }
    }
}

/// O code-behind de uma tela, quando se quer conferir as ligações de eventos
/// do `.design`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeBehind<'a> {
    /// Não conferir as ligações.
    Unknown,
    /// A tela ainda não tem `.fer`.
    Missing,
    Source(&'a str),
}

/// Diagnósticos e, no `.design`, a árvore de elementos para o painel de
/// estrutura. A existência da janela inicial do manifesto não é conferida
/// aqui, porque depende dos arquivos da pasta.
pub fn inspect_markup(source: &str, kind: MarkupKind) -> Inspection {
    inspect_markup_with_code(source, kind, CodeBehind::Unknown)
}

/// [`inspect_markup`] que, num `.design`, também aponta eventos ligados a
/// funções que não existem no code-behind.
pub fn inspect_markup_with_code(
    source: &str,
    kind: MarkupKind,
    code: CodeBehind<'_>,
) -> Inspection {
    let index = LineIndex::new(source);
    match kind {
        MarkupKind::Design => {
            let analysis = ferro_tela::analyze(source);
            let symbols = analysis
                .document
                .as_ref()
                .map(|document| vec![element_symbol(&index, &document.root)])
                .unwrap_or_default();
            let check = match code {
                CodeBehind::Unknown => None,
                CodeBehind::Missing => Some(crate::designer::check_screen(source, None)),
                CodeBehind::Source(code) => Some(crate::designer::check_screen(source, Some(code))),
            };
            let fixes = check
                .as_ref()
                .map(|check| check.design_fixes.clone())
                .unwrap_or_default();
            let replacements = check
                .as_ref()
                .map(|check| check.design_replacements.clone())
                .unwrap_or_default();
            let mut diagnostics: Vec<_> = analysis
                .diagnostics
                .iter()
                .map(|diagnostic| {
                    let mut info = crate::describe(&index, diagnostic);
                    if diagnostic.code == "design.unclosed-binding" {
                        let at = index.position(diagnostic.span.end).offset;
                        info.fix = Some(crate::QuickFix::ReplaceText {
                            from: at,
                            to: at,
                            insert: "}".into(),
                            title: "Fechar o vínculo com `}`".into(),
                        });
                    }
                    info
                })
                .collect();
            if let Some(check) = check {
                diagnostics.extend(check.design.into_iter().map(|diagnostic| {
                    let mut info = crate::describe(&index, &diagnostic);
                    info.fix = fixes
                        .iter()
                        .find(|(span, _)| *span == diagnostic.span)
                        .map(|(_, fix)| fix.clone())
                        .or_else(|| {
                            replacements
                                .iter()
                                .find(|(span, _)| *span == diagnostic.span)
                                .map(|(span, replacement)| crate::QuickFix::ReplaceText {
                                    from: index.position(span.start).offset,
                                    to: index.position(span.end).offset,
                                    insert: replacement.clone(),
                                    title: format!("Corrigir vínculo para {{{replacement}}}"),
                                })
                        });
                    info
                }));
            }
            Inspection {
                diagnostics,
                symbols,
            }
        }
        MarkupKind::Manifest => Inspection {
            diagnostics: project::analyze_manifest(source)
                .diagnostics
                .iter()
                .map(|d| describe(&index, d))
                .collect(),
            symbols: Vec::new(),
        },
        MarkupKind::Scene => {
            let analysis = ferro_tela::scene::analyze_scene(source, None);
            let symbols = analysis
                .document
                .as_ref()
                .map(|document| vec![scene_symbol(&index, &document.root)])
                .unwrap_or_default();
            Inspection {
                diagnostics: analysis
                    .diagnostics
                    .iter()
                    .map(|diagnostic| describe(&index, diagnostic))
                    .collect(),
                symbols,
            }
        }
    }
}

/// Um elemento do `.design` no painel de estrutura: o `Nome`, quando há, e o
/// tipo do elemento.
fn element_symbol(index: &LineIndex, element: &Element) -> SymbolInfo {
    let tag = element.name.text.as_str();
    let ty = schema::element(tag)
        .map(|s| s.name)
        .or_else(|| {
            [schema::ITEM, schema::SAMPLE_DATA]
                .into_iter()
                .find(|t| *t == tag)
        })
        .unwrap_or("elemento");
    let name = element
        .control_name()
        .map(|n| n.value.clone())
        .or_else(|| {
            (tag == schema::ITEM)
                .then(|| element.texts().next().map(|t| t.text.clone()))
                .flatten()
        })
        .unwrap_or_else(|| format!("<{tag}>"));
    SymbolInfo {
        name,
        kind: SymbolKind::Variable,
        ty,
        position: index.position(element.name.span.start),
        children: element
            .elements()
            .map(|child| element_symbol(index, child))
            .collect(),
    }
}

fn scene_symbol(index: &LineIndex, element: &Element) -> SymbolInfo {
    let ty = match element.name.text.as_str() {
        "Cena" => "Cena",
        "Objeto" => "Objeto de cena",
        "Propriedade" => "Propriedade de cena",
        _ => "elemento de cena",
    };
    let name = element
        .attribute("Nome")
        .map(|attribute| attribute.value.clone())
        .unwrap_or_else(|| format!("<{}>", element.name.text));
    SymbolInfo {
        name,
        kind: SymbolKind::Variable,
        ty,
        position: index.position(element.name.span.start),
        children: element
            .elements()
            .map(|child| scene_symbol(index, child))
            .collect(),
    }
}

/// Formata um `.design` ou `.projeto`. Devolve uma única edição que troca o
/// documento inteiro (offsets em UTF-16, como os do editor), nenhuma edição
/// se já estiver formatado e `None` se houver erro de sintaxe.
pub fn format_markup(source: &str) -> Option<Vec<TextEdit>> {
    let formatted = ferro_tela::format_source(source).ok()?;
    if formatted == source {
        return Some(Vec::new());
    }
    Some(vec![TextEdit {
        from: 0,
        to: source.encode_utf16().count(),
        insert: formatted,
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Level;

    #[test]
    fn decide_o_tipo_pela_extensao() {
        assert_eq!(
            MarkupKind::from_path("App/JanelaPrincipal.design"),
            Some(MarkupKind::Design)
        );
        assert_eq!(
            MarkupKind::from_path("Jogo/Fase1.cena"),
            Some(MarkupKind::Scene)
        );
        assert_eq!(
            MarkupKind::from_path("meu-app.PROJETO"),
            Some(MarkupKind::Manifest)
        );
        assert_eq!(MarkupKind::from_path("programa.fer"), None);
        assert_eq!(MarkupKind::from_path("sem-extensao"), None);
    }

    #[test]
    fn inspeciona_e_formata_cena_com_itens_na_estrutura() {
        let source = "<Cena Nome=\"Fase1\" Largura=\"100\" Altura=\"100\"><Objeto Nome=\"jogador\" Tipo=\"Retangulo\" X=\"0\" Y=\"0\" Largura=\"10\" Altura=\"10\" /></Cena>";
        let inspection = inspect_markup(source, MarkupKind::Scene);
        assert!(
            inspection.diagnostics.is_empty(),
            "{:?}",
            inspection.diagnostics
        );
        assert_eq!(inspection.symbols[0].name, "Fase1");
        assert_eq!(inspection.symbols[0].children[0].name, "jogador");
        let edits = format_markup(source).unwrap();
        assert_eq!(edits.len(), 1);
        assert!(edits[0].insert.contains("Formato=\"1\""));
        assert!(format_markup(&edits[0].insert).unwrap().is_empty());
    }

    #[test]
    fn diagnosticos_do_design_tem_posicao_e_codigo() {
        let source = "<Janela Nome=\"J\" Titulo=\"T\" Largura=\"1\" Altura=\"1\">\n    <Botoa />\n</Janela>\n";
        let inspection = inspect_markup(source, MarkupKind::Design);
        assert_eq!(inspection.diagnostics.len(), 1);
        let diagnostic = &inspection.diagnostics[0];
        assert_eq!(diagnostic.code, "design.unknown-element");
        assert_eq!(diagnostic.severity, Level::Error);
        assert_eq!(diagnostic.start.line, 2);
    }

    #[test]
    fn estrutura_do_design_mostra_a_arvore_de_elementos() {
        let source = "<Janela Nome=\"J\" Titulo=\"T\" Largura=\"1\" Altura=\"1\">\n    <Pilha>\n        <Botao Nome=\"btnOk\" />\n        <Combo><Item>Um</Item></Combo>\n    </Pilha>\n</Janela>\n";
        let inspection = inspect_markup(source, MarkupKind::Design);
        let root = &inspection.symbols[0];
        assert_eq!((root.name.as_str(), root.ty), ("J", "Janela"));
        let pilha = &root.children[0];
        assert_eq!((pilha.name.as_str(), pilha.ty), ("<Pilha>", "Pilha"));
        assert_eq!(
            (pilha.children[0].name.as_str(), pilha.children[0].ty),
            ("btnOk", "Botao")
        );
        let item = &pilha.children[1].children[0];
        assert_eq!((item.name.as_str(), item.ty), ("Um", "Item"));
    }

    #[test]
    fn diagnosticos_do_manifesto() {
        let inspection = inspect_markup("<Projeto Nome=\"A\" />", MarkupKind::Manifest);
        assert_eq!(inspection.diagnostics[0].code, "projeto.missing-attribute");
        assert!(inspection.symbols.is_empty());
    }

    #[test]
    fn formata_trocando_o_documento_inteiro_em_utf16() {
        let source = "<Janela Nome='J' Titulo=\"Olá 😀\" Largura=\"1\" Altura=\"1\"></Janela>";
        let edits = format_markup(source).unwrap();
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].to, source.encode_utf16().count());
        assert!(format_markup(&edits[0].insert).unwrap().is_empty());
        assert!(format_markup("<Janela").is_none());
    }
}
