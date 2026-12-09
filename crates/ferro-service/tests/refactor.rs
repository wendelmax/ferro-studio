use ferro_service::preview_refactor_ferro_rs;

fn utf16_offset(source: &str, needle: &str) -> u32 {
    let byte = source.find(needle).unwrap();
    source[..byte].encode_utf16().count() as u32
}

#[test]
fn expression_root_of_declaration_offers_typed_local_extraction() {
    let source = "funcao inicio() {\n    seja total: inteiro = 2 + 3;\n}";
    let start = utf16_offset(source, "2 + 3");
    let preview = preview_refactor_ferro_rs(source, start, start + 5)
        .unwrap()
        .unwrap();

    assert_eq!(preview.title, "Extrair para variável local");
    assert!(preview.after.contains("seja extraido: inteiro = 2 + 3;"));
    assert!(preview.after.contains("seja total: inteiro = extraido;"));
}

#[test]
fn cursor_inside_supported_initializer_finds_the_root_expression() {
    let source = "funcao inicio() {\n    seja total: inteiro = 2 + 3;\n}";
    let cursor = utf16_offset(source, "3");
    let preview = preview_refactor_ferro_rs(source, cursor, cursor)
        .unwrap()
        .unwrap();

    assert!(preview.after.contains("seja extraido: inteiro = 2 + 3;"));
}

#[test]
fn extraction_preserves_nominal_record_types_in_generated_annotations() {
    let source = "registro Pessoa { nome: cadeia }\nfuncao inicio() {\n    seja origem: Pessoa = Pessoa { nome: \"Ana\" };\n    seja copia: Pessoa = origem;\n}";
    let start = utf16_offset(source, "origem;");
    let preview = preview_refactor_ferro_rs(source, start, start + 6)
        .unwrap()
        .unwrap();

    assert!(preview.after.contains("seja extraido: Pessoa = origem;"));
}

#[test]
fn nested_or_invalid_contexts_do_not_offer_variable_extraction() {
    let source = "funcao inicio() { seja total: inteiro = 2 + 3 * 4; }";
    let start = utf16_offset(source, "3 * 4");
    assert!(
        preview_refactor_ferro_rs(source, start, start + 5)
            .unwrap()
            .is_none()
    );
    assert!(preview_refactor_ferro_rs(source, 0, 0).unwrap().is_none());
}

#[test]
fn extraction_chooses_a_name_that_does_not_shadow_existing_locals() {
    let source = "funcao auxiliar() {}\nfuncao inicio() {\n    seja extraido: inteiro = 1;\n    seja total: inteiro = 2 + 3;\n}";
    let start = utf16_offset(source, "2 + 3");
    let preview = preview_refactor_ferro_rs(source, start, start + 5)
        .unwrap()
        .unwrap();

    assert!(preview.after.contains("seja extraido_1: inteiro = 2 + 3;"));
}

#[test]
fn invalid_source_or_non_utf16_boundary_is_rejected() {
    assert!(preview_refactor_ferro_rs("funcao inicio() {", 0, 0).is_err());
    let source = "funcao inicio() {\n    seja texto: cadeia = \"😀\";\n}";
    let inside_surrogate = utf16_offset(source, "😀") + 1;
    assert!(preview_refactor_ferro_rs(source, inside_surrogate, inside_surrogate).is_err());
}

#[test]
fn simple_write_statement_can_be_extracted_to_a_helper_with_explicit_input() {
    let source = "funcao inicio() {\n    seja valor: inteiro = 42;\n    escreva(valor);\n}\n";
    let start = utf16_offset(source, "escreva(valor);");
    let preview = preview_refactor_ferro_rs(source, start, start + 15)
        .unwrap()
        .unwrap();

    assert_eq!(preview.title, "Extrair para função auxiliar");
    assert!(preview.after.contains("extraida(valor);"));
    assert!(preview.after.contains("funcao extraida(valor: inteiro)"));
    let serialized = serde_json::to_value(&preview).unwrap();
    assert_eq!(serialized["edits"].as_array().unwrap().len(), 2);
    assert_eq!(serialized["title"], "Extrair para função auxiliar");
}

#[test]
fn helper_extraction_rejects_control_flow_and_writes_that_could_capture_state() {
    let source = "funcao inicio() {\n    enquanto (verdadeiro) {\n        pare;\n    }\n}";
    let start = utf16_offset(source, "pare;");
    assert!(
        preview_refactor_ferro_rs(source, start, start + 5)
            .unwrap()
            .is_none()
    );
}

#[test]
fn helper_extraction_uses_nominal_record_parameter_types() {
    let source = "registro Pessoa { nome: cadeia }\nfuncao inicio() {\n    seja pessoa: Pessoa = Pessoa { nome: \"Ana\" };\n    escreva(pessoa.nome);\n}";
    let start = utf16_offset(source, "escreva(pessoa.nome);");
    let preview = preview_refactor_ferro_rs(source, start, start + 21)
        .unwrap()
        .unwrap();

    assert!(preview.after.contains("funcao extraida(pessoa: Pessoa)"));
}
