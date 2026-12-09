//! Auditoria estática, não bloqueante, de acessibilidade para arquivos `.design`.

use crate::ast::{Document, Element};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule: &'static str,
    pub message: String,
    pub path: Vec<usize>,
    pub property: &'static str,
}

fn interactive(tag: &str) -> bool {
    matches!(
        tag,
        "Botao"
            | "CaixaTexto"
            | "CaixaSelecao"
            | "BotaoOpcao"
            | "Lista"
            | "Combo"
            | "Deslizante"
            | "CaixaNumero"
            | "Interruptor"
            | "Tabela"
            | "SeletorData"
            | "SeletorHora"
            | "Abas"
            | "ItemMenu"
    )
}

fn has_meaningful_text(element: &Element, attribute: &str) -> bool {
    element
        .attribute(attribute)
        .is_some_and(|value| !value.value.trim().is_empty())
}

fn has_native_name(element: &Element) -> bool {
    match element.name.text.as_str() {
        "Botao" | "CaixaSelecao" | "BotaoOpcao" | "Interruptor" | "ItemMenu" => {
            has_meaningful_text(element, "Texto")
        }
        "Abas" => {
            let tabs: Vec<_> = element
                .elements()
                .filter(|child| child.name.text == "Aba")
                .collect();
            !tabs.is_empty() && tabs.iter().all(|tab| has_meaningful_text(tab, "Titulo"))
        }
        _ => false,
    }
}

fn hidden(element: &Element) -> bool {
    element
        .attribute("Visivel")
        .is_some_and(|attribute| attribute.value.trim() == "falso")
}

fn associated_labels(document: &Document, control_name: &str) -> bool {
    document.descendants().into_iter().any(|element| {
        element.name.text == "Rotulo"
            && element
                .attribute("Para")
                .is_some_and(|target| target.value.trim() == control_name)
            && has_meaningful_text(element, "Texto")
    })
}

/// Aponta controles interativos sem nome acessível verificável no `.design`.
/// A análise é informativa e não altera os diagnósticos de compilação.
pub fn audit(document: &Document) -> Vec<Finding> {
    fn walk(
        document: &Document,
        element: &Element,
        path: &mut Vec<usize>,
        findings: &mut Vec<Finding>,
    ) {
        if interactive(&element.name.text)
            && !hidden(element)
            && !has_native_name(element)
            && !has_meaningful_text(element, "Descricao")
            && !element
                .control_name()
                .is_some_and(|name| associated_labels(document, name.value.trim()))
        {
            findings.push(Finding {
                rule: "accessibility.missing-name",
                message: format!(
                    "`<{}>` não tem nome acessível verificável. Adicione `Descricao` ou associe um `<Rotulo Para=\"...\">`.",
                    element.name.text
                ),
                path: path.clone(),
                property: "Descricao",
            });
        }

        for (index, child) in element.elements().enumerate() {
            path.push(index);
            walk(document, child, path, findings);
            path.pop();
        }
    }

    let mut findings = Vec::new();
    for (index, child) in document.root.elements().enumerate() {
        walk(document, child, &mut vec![index], &mut findings);
    }
    findings
}
