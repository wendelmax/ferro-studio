use ferro_projeto::programa::analyze_programa_manifest;

#[test]
fn parses_programa_manifest() {
    let analysis = analyze_programa_manifest(
        "<Programa Nome=\"Aventura\" Formato=\"1\" ProjetoInicial=\"App\">\
         <Projeto Nome=\"App\" Caminho=\"App/app.projeto\" />\
         <Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" />\
         </Programa>",
    );
    assert!(analysis.diagnostics.is_empty());
    let m = analysis.manifest.unwrap();
    assert_eq!(m.initial, "App");
    assert_eq!(m.projects[1].key, "Regras");
}

#[test]
fn rejects_unsupported_manifest_children() {
    let analysis = analyze_programa_manifest(
        "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\">\
         <Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Outro /></Programa>",
    );
    assert!(
        analysis
            .diagnostics
            .iter()
            .any(|d| d.code == "programa.unknown-child")
    );
}

#[test]
fn rejects_duplicate_invalid_and_missing_program_entries() {
    let duplicate = analyze_programa_manifest(
        "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\">\
         <Projeto Nome=\"App\" Caminho=\"App/app.projeto\" />\
         <Projeto Nome=\"App\" Caminho=\"Outro/app.projeto\" /></Programa>",
    );
    assert!(
        duplicate
            .diagnostics
            .iter()
            .any(|d| d.code == "programa.duplicate-key")
    );

    let invalid = analyze_programa_manifest(
        "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\">\
         <Projeto Nome=\"1App\" Caminho=\"App/app.projeto\" /></Programa>",
    );
    assert!(
        invalid
            .diagnostics
            .iter()
            .any(|d| d.code == "programa.invalid-key")
    );

    let unsafe_path = analyze_programa_manifest(
        "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\">\
         <Projeto Nome=\"App\" Caminho=\"../fora/app.projeto\" /></Programa>",
    );
    assert!(
        unsafe_path
            .diagnostics
            .iter()
            .any(|d| d.code == "programa.invalid-path")
    );

    let missing = analyze_programa_manifest(
        "<Programa Nome=\"A\" Formato=\"1\"><Projeto Nome=\"App\" /></Programa>",
    );
    assert_eq!(
        missing
            .diagnostics
            .iter()
            .filter(|d| d.code == "programa.missing-attribute")
            .count(),
        2,
    );
}

#[test]
fn programa_keys_follow_identifier_rules() {
    let unicode = analyze_programa_manifest(
        "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\">\
         <Projeto Nome=\"Ápplication\" Caminho=\"App/app.projeto\" />\
         <Projeto Nome=\"Ω\" Caminho=\"Omega/omega.projeto\" />\
         </Programa>",
    );
    assert!(
        unicode
            .diagnostics
            .iter()
            .any(|d| d.code == "programa.invalid-key")
    );
    assert_eq!(
        unicode
            .diagnostics
            .iter()
            .filter(|d| d.code == "programa.invalid-key")
            .count(),
        2
    );

    let valid = analyze_programa_manifest(
        "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App1\">\
         <Projeto Nome=\"App1\" Caminho=\"App1/app.projeto\" />\
         <Projeto Nome=\"App_2\" Caminho=\"App2/app.projeto\" />\
         </Programa>",
    );
    assert!(valid.diagnostics.is_empty(), "{:?}", valid.diagnostics);
    let m = valid.manifest.unwrap();
    assert_eq!(m.projects.len(), 2);
}
