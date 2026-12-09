use ferro_tela::{accessibility, parse};

fn audit(body: &str) -> Vec<accessibility::Finding> {
    let source =
        format!("<Janela Nome=\"J\" Titulo=\"T\" Largura=\"300\" Altura=\"200\">{body}</Janela>");
    accessibility::audit(&parse(&source).unwrap())
}

#[test]
fn input_without_name_has_actionable_finding_and_element_path() {
    let findings = audit("<Pilha><CaixaTexto Nome=\"txtNome\" /></Pilha>");

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].rule, "accessibility.missing-name");
    assert_eq!(findings[0].path, [0, 0]);
    assert_eq!(findings[0].property, "Descricao");
    assert!(findings[0].message.contains("Rotulo Para"));
}

#[test]
fn description_or_associated_label_satisfies_input_name() {
    let described = audit("<CaixaTexto Nome=\"txtA\" Descricao=\"Seu nome\" />");
    let labelled = audit("<Rotulo Texto=\"Nome\" Para=\"txtB\" /><CaixaTexto Nome=\"txtB\" />");

    assert!(described.is_empty());
    assert!(labelled.is_empty());
}

#[test]
fn recognizes_widget_text_and_titled_tabs_and_skips_hidden_controls() {
    let findings = audit(
        "<Botao Texto=\"Salvar\" /><CaixaSelecao Texto=\"Aceito\" />\
         <Abas><Aba Titulo=\"Dados\" /></Abas><CaixaTexto Visivel=\"falso\" />",
    );

    assert!(findings.is_empty());
}
