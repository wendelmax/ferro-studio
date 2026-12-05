use std::fs;

use ferro_hir::SourceId;
use ferro_projeto::project::ProjectKind;
use ferro_service::QuickFix;
use ferro_service::programa::{
    analyze_programa_sources, diagnose_programa, export_description, inspect_programa_sources,
    load_programa,
};
use ferro_vm::{BufferIo, run};
use tempfile::TempDir;

fn fixture(files: &[(&str, &str)]) -> TempDir {
    let root = TempDir::new().unwrap();
    for (path, content) in files {
        let file = root.path().join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }
    root
}

#[test]
fn cargo_description_uses_the_loaded_graph_and_program_relative_resources() {
    let root = fixture(&[
        (
            "app.programa",
            r#"<Programa Nome="A" Formato="1" ProjetoInicial="App"><Projeto Nome="App" Caminho="Aplicativos/MeuApp/app.projeto" /><Projeto Nome="Sprites" Caminho="Bibliotecas/Sprites/sprites.projeto" /></Programa>"#,
        ),
        (
            "Aplicativos/MeuApp/app.projeto",
            r#"<Projeto Nome="Meu App" JanelaInicial="J"><Referencia Projeto="Sprites" /></Projeto>"#,
        ),
        (
            "Aplicativos/MeuApp/J.tela/J.design",
            r#"<Janela Nome="J" Titulo="App" Largura="100" Altura="100"><Imagem Nome="Logo" X="0" Y="0" Arquivo="recursos/logo.png" /></Janela>"#,
        ),
        (
            "Aplicativos/MeuApp/J.tela/J.fer",
            "funcao img() { seja _ = Sprites.jogador; }",
        ),
        ("Aplicativos/MeuApp/recursos/logo.png", "logo"),
        (
            "Bibliotecas/Sprites/sprites.projeto",
            r#"<Projeto Nome="Meus Sprites" Tipo="Biblioteca" Finalidade="Recursos"><Recurso Nome="jogador" Arquivo="recursos/jogador.png" Tipo="Imagem" /></Projeto>"#,
        ),
        ("Bibliotecas/Sprites/recursos/jogador.png", "png"),
    ]);
    let programa = load_programa(root.path()).unwrap();
    fs::write(root.path().join("Aplicativos/MeuApp/J.tela/J.fer"), "outro").unwrap();
    let crates = export_description(&programa).unwrap();
    assert_eq!(crates[0].key, "Sprites");
    assert_eq!(crates[0].package_name, "meus-sprites");
    assert_eq!(
        crates[0].resources,
        [(
            "jogador".into(),
            "Bibliotecas/Sprites/recursos/jogador.png".into(),
            ferro_hir::ResourceKind::Image
        )]
    );
    assert_eq!(crates[1].key, "App");
    assert_eq!(crates[1].package_name, "meu-app");
    assert_eq!(crates[1].initial_window.as_deref(), Some("J"));
    assert_eq!(
        crates[1].screens[0].2,
        "funcao img() { seja _ = Sprites.jogador; }"
    );
    let exported = ferro_service::programa::export_cargo(&programa).unwrap();
    assert!(
        exported
            .assets
            .iter()
            .any(|(path, bytes)| path == "App/ui/recursos/logo.png" && bytes == b"logo")
    );
    assert!(
        exported
            .assets
            .iter()
            .any(|(path, _)| path == "Sprites/assets/jogador.png")
    );

    fs::remove_file(root.path().join("Bibliotecas/Sprites/recursos/jogador.png")).unwrap();
    fs::create_dir(root.path().join("Bibliotecas/Sprites/recursos/jogador.png")).unwrap();
    let error = ferro_service::programa::export_cargo(&programa).unwrap_err();
    assert!(matches!(
        error,
        ferro_service::programa::ProgramaExportError::Export(ref message)
            if message.contains("programa.invalid-resource-path") && message.contains("jogador.png")
    ));
}

#[test]
fn resource_without_reference_reports_missing_reference() {
    let root = fixture(&[
        (
            "app.programa",
            r#"<Programa Nome="A" Formato="1" ProjetoInicial="App"><Projeto Nome="App" Caminho="App/app.projeto" /><Projeto Nome="Sprites" Caminho="Sprites/sprites.projeto" /></Programa>"#,
        ),
        (
            "App/app.projeto",
            r#"<Projeto Nome="App" JanelaInicial="J" />"#,
        ),
        (
            "App/app.fer",
            "funcao inicio() { seja img = Sprites.jogador; }",
        ),
        (
            "Sprites/sprites.projeto",
            r#"<Projeto Nome="Sprites" Tipo="Biblioteca" Finalidade="Recursos"><Recurso Nome="jogador" Arquivo="recursos/jogador.png" Tipo="Imagem" /></Projeto>"#,
        ),
        ("Sprites/recursos/jogador.png", "png"),
    ]);
    let diagnostics = diagnose_programa(root.path());
    let missing = diagnostics
        .iter()
        .find(|d| d.code == "programa.missing-reference")
        .unwrap();
    assert_eq!(missing.file.as_deref(), Some("App/app.projeto"));
    assert!(
        matches!(&missing.fix, Some(QuickFix::AddReference { project }) if project == "Sprites")
    );
}

#[test]
fn game_initial_can_use_resource_constants() {
    let root = fixture(&[
        (
            "app.programa",
            r#"<Programa Nome="A" Formato="1" ProjetoInicial="Jogo"><Projeto Nome="Jogo" Caminho="Jogo/jogo.projeto" /><Projeto Nome="Sprites" Caminho="Sprites/sprites.projeto" /></Programa>"#,
        ),
        (
            "Jogo/jogo.projeto",
            r#"<Projeto Nome="Jogo" Tipo="Jogo" Entrada="principal.fer"><Referencia Projeto="Sprites" /><Janela Titulo="Jogo" Largura="800" Altura="600" Fps="60" /></Projeto>"#,
        ),
        (
            "Jogo/principal.fer",
            "funcao inicio() { seja img = Sprites.jogador; seja _ = Graficos.carregar_imagem(img); }",
        ),
        (
            "Sprites/sprites.projeto",
            r#"<Projeto Nome="Sprites" Tipo="Biblioteca" Finalidade="Recursos"><Recurso Nome="jogador" Arquivo="recursos/jogador.png" Tipo="Imagem" /></Projeto>"#,
        ),
        ("Sprites/recursos/jogador.png", "png"),
    ]);
    let programa = load_programa(root.path()).unwrap();
    let analyzed = analyze_programa_sources(&programa).unwrap();
    let module = ferro_bytecode::compile_ferro(&analyzed.program).unwrap();
    assert_eq!(module.resources[0].path, "Sprites/recursos/jogador.png");
}

#[test]
fn resolves_transitive_references_in_topological_order() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"Aventura\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /><Projeto Nome=\"TextoUtil\" Caminho=\"TextoUtil/texto.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\"><Referencia Projeto=\"Regras\" /></Projeto>",
        ),
        (
            "Regras/regras.projeto",
            "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\"><Referencia Projeto=\"TextoUtil\" /></Projeto>",
        ),
        (
            "TextoUtil/texto.projeto",
            "<Projeto Nome=\"Texto Util\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />",
        ),
        // O teste verifica uma fonte real da biblioteca, não uma fonte sintética.
        ("TextoUtil/texto.fer", "funcao ajudar() -> inteiro { 1 }"),
    ]);
    let programa = load_programa(root.path()).unwrap();
    assert_eq!(programa.order, ["TextoUtil", "Regras", "App"]);
    assert_eq!(
        programa
            .sources
            .iter()
            .filter(|s| s.project == "TextoUtil")
            .count(),
        1
    );
    assert_eq!(programa.sources[0].id, SourceId(0));
}

#[test]
fn rejects_cycles_with_the_cycle_path() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"A\"><Projeto Nome=\"A\" Caminho=\"A/a.projeto\" /><Projeto Nome=\"B\" Caminho=\"B/b.projeto\" /></Programa>",
        ),
        (
            "A/a.projeto",
            "<Projeto Nome=\"A\" JanelaInicial=\"J\"><Referencia Projeto=\"B\" /></Projeto>",
        ),
        (
            "B/b.projeto",
            "<Projeto Nome=\"B\" Tipo=\"Biblioteca\" Finalidade=\"Logica\"><Referencia Projeto=\"A\" /></Projeto>",
        ),
    ]);
    let errors = load_programa(root.path()).unwrap_err();
    assert_eq!(errors[0].code, "programa.cycle");
    assert!(errors[0].message.contains("A -> B -> A"));
}

#[test]
fn loads_a_shared_library_only_once() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /><Projeto Nome=\"Comum\" Caminho=\"Comum/comum.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\"><Referencia Projeto=\"Regras\" /><Referencia Projeto=\"Comum\" /></Projeto>",
        ),
        (
            "Regras/regras.projeto",
            "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\"><Referencia Projeto=\"Comum\" /></Projeto>",
        ),
        (
            "Comum/comum.projeto",
            "<Projeto Nome=\"Comum\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />",
        ),
    ]);
    let programa = load_programa(root.path()).unwrap();
    assert_eq!(programa.order.iter().filter(|k| **k == "Comum").count(), 1);
}

#[test]
fn rejects_unsafe_manifest_paths() {
    let root = fixture(&[(
        "app.programa",
        "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"../fora/app.projeto\" /></Programa>",
    )]);
    let errors = load_programa(root.path()).unwrap_err();
    assert!(errors.iter().any(|d| d.code == "programa.invalid-path"));
}

#[test]
#[cfg(unix)]
fn rejects_symlinked_project_path_even_inside_the_root() {
    use std::os::unix::fs::symlink;

    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/atajo/app.projeto\" /></Programa>",
        ),
        (
            "Real/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
        ),
    ]);
    symlink(root.path().join("Real"), root.path().join("App/atajo")).unwrap();
    let errors = load_programa(root.path()).unwrap_err();
    assert!(errors.iter().any(|d| d.code == "programa.invalid-path"));
}

#[test]
fn rejects_builtin_namespace_keys() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Texto\" Caminho=\"Texto/texto.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
        ),
        (
            "Texto/texto.projeto",
            "<Projeto Nome=\"Texto\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />",
        ),
    ]);
    let errors = load_programa(root.path()).unwrap_err();
    assert!(errors.iter().any(|d| d.code == "programa.builtin-key"
        && d.help.as_deref().is_some_and(|h| h.contains("TextoUtil"))));
}

#[test]
fn rejects_multiple_programa_files_and_library_initial() {
    let two = fixture(&[
        (
            "a.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /></Programa>",
        ),
        (
            "b.programa",
            "<Programa Nome=\"B\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /></Programa>",
        ),
    ]);
    let errors = load_programa(two.path()).unwrap_err();
    assert_eq!(errors[0].code, "programa.multiple");
    assert!(errors[0].message.contains("a.programa") && errors[0].message.contains("b.programa"));

    let library = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"Regras\"><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /></Programa>",
        ),
        (
            "Regras/regras.projeto",
            "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />",
        ),
    ]);
    let errors = load_programa(library.path()).unwrap_err();
    assert_eq!(errors[0].code, "programa.initial-not-executable");
}

#[test]
fn reports_a_missing_programa_file() {
    let root = fixture(&[(
        "App/app.projeto",
        "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
    )]);
    let errors = load_programa(root.path()).unwrap_err();
    assert_eq!(errors[0].code, "programa.not-found");
}

#[test]
fn accepts_game_as_initial_project() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"Aventura\" Formato=\"1\" ProjetoInicial=\"Jogo\"><Projeto Nome=\"Jogo\" Caminho=\"Jogo/jogo.projeto\" /><Projeto Nome=\"Sprites\" Caminho=\"Sprites/sprites.projeto\" /></Programa>",
        ),
        (
            "Jogo/jogo.projeto",
            "<Projeto Nome=\"Jogo\" Tipo=\"Jogo\" Entrada=\"principal.fer\"><Referencia Projeto=\"Sprites\" /><Janela Titulo=\"Jogo\" Largura=\"800\" Altura=\"600\" Fps=\"60\" /></Projeto>",
        ),
        (
            "Jogo/principal.fer",
            "funcao inicio() { seja img = Sprites.jogador; }",
        ),
        ("Jogo/outro.fer", "funcao inicio() {}"),
        (
            "Sprites/sprites.projeto",
            "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\" />",
        ),
    ]);
    let programa = load_programa(root.path()).unwrap();
    assert_eq!(programa.initial_project().manifest.kind, ProjectKind::Game);
    assert_eq!(
        programa
            .initial_project()
            .manifest
            .game
            .as_ref()
            .unwrap()
            .window
            .title,
        "Jogo"
    );
    assert_eq!(
        programa
            .sources
            .iter()
            .filter(|s| s.project == "Jogo")
            .count(),
        1
    );
    assert!(
        programa
            .sources
            .iter()
            .any(|s| s.path.ends_with("principal.fer"))
    );
}

#[test]
fn rejects_game_initial_without_entry_file() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"Aventura\" Formato=\"1\" ProjetoInicial=\"Jogo\"><Projeto Nome=\"Jogo\" Caminho=\"Jogo/jogo.projeto\" /></Programa>",
        ),
        (
            "Jogo/jogo.projeto",
            "<Projeto Nome=\"Jogo\" Tipo=\"Jogo\" Entrada=\"principal.fer\"><Janela Titulo=\"Jogo\" Largura=\"800\" Altura=\"600\" Fps=\"60\" /></Projeto>",
        ),
    ]);
    let errors = load_programa(root.path()).unwrap_err();
    assert!(errors.iter().any(|d| d.code == "projeto.missing-entry"));
}

#[test]
fn rejects_unknown_initial_project() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"Inexistente\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
        ),
    ]);
    let errors = load_programa(root.path()).unwrap_err();
    assert_eq!(errors[0].code, "programa.unknown-initial");
    assert!(errors[0].help.as_deref().is_some_and(|h| h.contains("App")));
}

#[test]
fn unknown_reference_suggests_a_close_key() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\"><Referencia Projeto=\"Regra\" /></Projeto>",
        ),
        (
            "Regras/regras.projeto",
            "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />",
        ),
    ]);
    let errors = load_programa(root.path()).unwrap_err();
    assert_eq!(errors[0].code, "programa.unknown-reference");
    assert!(
        errors[0]
            .help
            .as_deref()
            .is_some_and(|h| h.contains("Regras"))
    );
}

#[test]
fn rejects_library_reference_to_an_executable() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
        ),
        (
            "Regras/regras.projeto",
            "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\"><Referencia Projeto=\"App\" /></Projeto>",
        ),
    ]);
    let errors = load_programa(root.path()).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|d| d.code == "programa.library-reference")
    );
}

#[test]
fn rejects_resource_library_reference_to_resource_library() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Sprites\" Caminho=\"Sprites/sprites.projeto\" /><Projeto Nome=\"Sons\" Caminho=\"Sons/sons.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
        ),
        (
            "Sprites/sprites.projeto",
            "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\"><Referencia Projeto=\"Sons\" /></Projeto>",
        ),
        (
            "Sons/sons.projeto",
            "<Projeto Nome=\"Sons\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\" />",
        ),
    ]);
    let errors = load_programa(root.path()).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|d| d.code == "programa.library-reference")
    );
}

#[test]
fn rejects_unsafe_resource_paths() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Sprites\" Caminho=\"Sprites/sprites.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
        ),
        (
            "Sprites/sprites.projeto",
            "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\"><Recurso Nome=\"segredo\" Arquivo=\"../segredo.png\" Tipo=\"Imagem\" /></Projeto>",
        ),
        ("segredo.png", "png"),
    ]);
    let errors = load_programa(root.path()).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|d| d.code == "programa.invalid-resource-path")
    );
}

#[test]
fn exposes_resources_of_a_referenced_library() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Sprites\" Caminho=\"Sprites/sprites.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\"><Referencia Projeto=\"Sprites\" /></Projeto>",
        ),
        (
            "Sprites/sprites.projeto",
            "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\"><Recurso Nome=\"jogador\" Arquivo=\"recursos/jogador.png\" Tipo=\"Imagem\" /></Projeto>",
        ),
        ("Sprites/recursos/jogador.png", "png"),
    ]);
    let programa = load_programa(root.path()).unwrap();
    assert_eq!(programa.resources_for("Sprites")[0].name, "jogador");
    assert!(programa.resources_for("App").is_empty());
}

#[test]
#[cfg(unix)]
fn rejects_symlinked_resource_path() {
    use std::os::unix::fs::symlink;

    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Sprites\" Caminho=\"Sprites/sprites.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
        ),
        (
            "Sprites/sprites.projeto",
            "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\"><Recurso Nome=\"jogador\" Arquivo=\"recursos/atajo/jogador.png\" Tipo=\"Imagem\" /></Projeto>",
        ),
        ("Sprites/recursos/jogador.png", "png"),
        ("Sprites/recursos/real", "png"),
    ]);
    symlink(
        root.path().join("Sprites/recursos"),
        root.path().join("Sprites/recursos/atajo"),
    )
    .unwrap();
    let errors = load_programa(root.path()).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|d| d.code == "programa.invalid-resource-path")
    );
}

#[test]
fn reports_missing_reference_with_quick_fix() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Sprites\" Caminho=\"Sprites/sprites.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
        ),
        (
            "Sprites/sprites.projeto",
            "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\"><Recurso Nome=\"jogador\" Arquivo=\"recursos/jogador.png\" Tipo=\"Imagem\" /></Projeto>",
        ),
        ("Sprites/recursos/jogador.png", "png"),
        (
            "App/app.fer",
            "funcao inicio() { seja img = Sprites.jogador; }",
        ),
    ]);
    let diagnostics = diagnose_programa(root.path());
    let missing = diagnostics
        .iter()
        .find(|d| d.code == "programa.missing-reference")
        .unwrap();
    assert_eq!(missing.file.as_deref(), Some("App/app.projeto"));
    assert_eq!(missing.help_topic.as_deref(), Some("ferro:referencia"));
    assert!(matches!(missing.fix, Some(QuickFix::AddReference { .. })));
}

#[test]
fn ignores_resource_use_in_string_and_comment() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Sprites\" Caminho=\"Sprites/sprites.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
        ),
        (
            "Sprites/sprites.projeto",
            "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\"><Recurso Nome=\"jogador\" Arquivo=\"recursos/jogador.png\" Tipo=\"Imagem\" /></Projeto>",
        ),
        ("Sprites/recursos/jogador.png", "png"),
        (
            "App/app.fer",
            "funcao inicio() {\n    // Sprites.jogador\n    seja descricao = \"Sprites.jogador\";\n}",
        ),
    ]);
    let diagnostics = diagnose_programa(root.path());
    assert!(
        !diagnostics
            .iter()
            .any(|d| d.code == "programa.missing-reference")
    );
    assert!(load_programa(root.path()).is_ok());
}

#[test]
#[cfg(unix)]
fn reports_symlinked_source_directory() {
    use std::os::unix::fs::symlink;

    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
        ),
        ("App/codigo/a.fer", "funcao inicio() {}"),
    ]);
    symlink(
        root.path().join("App/codigo"),
        root.path().join("App/atalho"),
    )
    .unwrap();
    let errors = load_programa(root.path()).unwrap_err();
    assert!(errors.iter().any(|d| d.code == "programa.invalid-path"));
}

#[test]
fn analyzes_transitive_library_once_and_uses_initial_permissions() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /><Projeto Nome=\"Comum\" Caminho=\"Comum/comum.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" Permissoes=\"Dialogo\"><Referencia Projeto=\"Regras\" /></Projeto>",
        ),
        (
            "App/app.fer",
            "funcao inicio() { escreva(Regras.calcular(2)); }",
        ),
        (
            "Regras/regras.projeto",
            "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\"><Referencia Projeto=\"Comum\" /></Projeto>",
        ),
        (
            "Regras/regras.fer",
            "funcao calcular(n: inteiro) -> inteiro { n * Comum.dobro(n) }",
        ),
        (
            "Comum/comum.projeto",
            "<Projeto Nome=\"Comum\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />",
        ),
        (
            "Comum/comum.fer",
            "funcao dobro(n: inteiro) -> inteiro { n * 2 }",
        ),
    ]);
    let programa = load_programa(root.path()).unwrap();
    let analyzed = analyze_programa_sources(&programa).unwrap();
    assert_eq!(analyzed.sources.len(), 3);
    assert!(format!("{:?}", analyzed.program).contains("Call"));

    let diagnostics = inspect_programa_sources(&programa, &analyzed);
    assert!(
        diagnostics
            .iter()
            .all(|d| d.code != "design.missing-permission")
    );
}

#[test]
fn library_permission_error_points_to_library_file_and_fixes_initial_project() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" Permissoes=\"Dialogo\"><Referencia Projeto=\"Regras\" /></Projeto>",
        ),
        (
            "App/app.fer",
            "funcao inicio() { escreva(Regras.avisar()); }",
        ),
        (
            "Regras/regras.projeto",
            "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />",
        ),
        (
            "Regras/regras.fer",
            "funcao avisar() { AreaTransferencia.copiar(\"x\"); }",
        ),
    ]);
    let programa = load_programa(root.path()).unwrap();
    let analyzed = analyze_programa_sources(&programa).unwrap();
    let warning = inspect_programa_sources(&programa, &analyzed)
        .into_iter()
        .find(|d| d.code == "design.missing-permission")
        .unwrap();
    assert_eq!(warning.file.as_deref(), Some("Regras/regras.fer"));
    assert!(matches!(warning.fix, Some(QuickFix::AddPermission { .. })));
}

#[test]
fn rejects_duplicate_symbols_between_files_of_the_same_project() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
        ),
        ("App/a.fer", "funcao calcular() -> inteiro { 1 }"),
        ("App/b.fer", "funcao calcular() -> inteiro { 2 }"),
    ]);
    let programa = load_programa(root.path()).unwrap();
    let errors = analyze_programa_sources(&programa).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|d| d.code == "ferro.link-duplicate-symbol")
    );
}

#[test]
fn linked_libraries_run_in_the_virtual_machine() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /><Projeto Nome=\"Comum\" Caminho=\"Comum/comum.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\"><Referencia Projeto=\"Regras\" /></Projeto>",
        ),
        (
            "App/app.fer",
            "funcao inicio() { escreva(Regras.calcular(2)); }",
        ),
        (
            "Regras/regras.projeto",
            "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\"><Referencia Projeto=\"Comum\" /></Projeto>",
        ),
        (
            "Regras/regras.fer",
            "funcao calcular(n: inteiro) -> inteiro { n * Comum.dobro(n) }",
        ),
        (
            "Comum/comum.projeto",
            "<Projeto Nome=\"Comum\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />",
        ),
        (
            "Comum/comum.fer",
            "funcao dobro(n: inteiro) -> inteiro { n * 2 }",
        ),
    ]);
    let programa = load_programa(root.path()).unwrap();
    let analyzed = analyze_programa_sources(&programa).unwrap();
    let module = ferro_bytecode::compile_ferro(&analyzed.program).unwrap();
    let mut io = BufferIo::default();
    run(&module, &mut io).unwrap();
    assert_eq!(io.output, "8");
}

#[test]
fn equal_library_function_names_keep_separate_debug_sources() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /><Projeto Nome=\"Extras\" Caminho=\"Extras/extras.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\"><Referencia Projeto=\"Regras\" /><Referencia Projeto=\"Extras\" /></Projeto>",
        ),
        (
            "App/app.fer",
            "funcao inicio() { escreva(Regras.calcular(), Extras.calcular()); }",
        ),
        (
            "Regras/regras.projeto",
            "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />",
        ),
        ("Regras/regras.fer", "funcao calcular() -> inteiro { 1 }"),
        (
            "Extras/extras.projeto",
            "<Projeto Nome=\"Extras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />",
        ),
        ("Extras/extras.fer", "funcao calcular() -> inteiro { 2 }"),
    ]);
    let programa = load_programa(root.path()).unwrap();
    let analyzed = analyze_programa_sources(&programa).unwrap();
    let module = ferro_bytecode::compile_ferro(&analyzed.program).unwrap();
    let sources_by_name: std::collections::HashMap<&str, &str> = module
        .functions
        .iter()
        .filter_map(|function| {
            let (file, _) = analyzed.sources.get(&function.span.source)?;
            Some((function.name.as_str(), file.as_str()))
        })
        .collect();
    assert_eq!(
        sources_by_name.get("Regras.calcular").copied(),
        Some("Regras/regras.fer")
    );
    assert_eq!(
        sources_by_name.get("Extras.calcular").copied(),
        Some("Extras/extras.fer")
    );
    let mut io = BufferIo::default();
    run(&module, &mut io).unwrap();
    assert_eq!(io.output, "12");
}

#[test]
fn function_ids_do_not_collide_with_main_helpers_across_libraries() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /><Projeto Nome=\"Comum\" Caminho=\"Comum/comum.projeto\" /><Projeto Nome=\"Regras\" Caminho=\"Regras/regras.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\"><Referencia Projeto=\"Regras\" /></Projeto>",
        ),
        (
            "App/app.fer",
            "funcao aux() -> inteiro { 100 } funcao inicio() { escreva(Regras.calcular(2)); escreva(Regras.avisar()); }",
        ),
        (
            "Comum/comum.projeto",
            "<Projeto Nome=\"Comum\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />",
        ),
        (
            "Comum/comum.fer",
            "funcao dobro(n: inteiro) -> inteiro { n * 2 }",
        ),
        (
            "Regras/regras.projeto",
            "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\"><Referencia Projeto=\"Comum\" /></Projeto>",
        ),
        (
            "Regras/regras.fer",
            "funcao calcular(n: inteiro) -> inteiro { n * Comum.dobro(n) } funcao avisar() -> inteiro { 7 }",
        ),
    ]);
    let programa = load_programa(root.path()).unwrap();
    let analyzed = analyze_programa_sources(&programa).unwrap();
    let module = ferro_bytecode::compile_ferro(&analyzed.program).unwrap();
    let mut io = BufferIo::default();
    run(&module, &mut io).unwrap();
    assert_eq!(io.output, "87");
}

#[test]
fn missing_library_statement_reports_link_error_and_native_commands_stay_valid() {
    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
        ),
        ("App/app.fer", "funcao inicio() { Regras.avisar(); }"),
    ]);
    let programa = load_programa(root.path()).unwrap();
    let errors = analyze_programa_sources(&programa).unwrap_err();
    assert!(
        errors.iter().any(|d| d.code == "ferro.link-missing-symbol"),
        "{errors:?}"
    );

    let root = fixture(&[
        (
            "app.programa",
            "<Programa Nome=\"A\" Formato=\"1\" ProjetoInicial=\"App\"><Projeto Nome=\"App\" Caminho=\"App/app.projeto\" /></Programa>",
        ),
        (
            "App/app.projeto",
            "<Projeto Nome=\"App\" JanelaInicial=\"J\" />",
        ),
        (
            "App/app.fer",
            "funcao inicio() { Util.definir_semente(1); }",
        ),
    ]);
    let programa = load_programa(root.path()).unwrap();
    assert!(analyze_programa_sources(&programa).is_ok());
}

#[test]
fn library_records_and_enums_are_visible_to_referencing_projects() {
    let root = fixture(&[
        (
            "app.programa",
            r#"<Programa Nome="A" Formato="1" ProjetoInicial="App"><Projeto Nome="App" Caminho="App/app.projeto" /><Projeto Nome="Regras" Caminho="Regras/regras.projeto" /><Projeto Nome="Visual" Caminho="Visual/visual.projeto" /></Programa>"#,
        ),
        (
            "App/app.projeto",
            r#"<Projeto Nome="App" JanelaInicial="J"><Referencia Projeto="Regras" /><Referencia Projeto="Visual" /></Projeto>"#,
        ),
        (
            "App/app.fer",
            "funcao inicio() {\n    seja sol: Regras.Famosa = Regras.famosa(0);\n    seja minha: Regras.Famosa = Regras.Famosa { nome: \"Vega\", pontos: 6 };\n    seja lista: vetor<Regras.Famosa> = [sol, minha];\n    escreva(Visual.rotulo(lista[1]), \" \", Regras.dobro(sol));\n    seja d: Regras.Direcao = Regras.Direcao::Cima;\n    escolha d {\n        caso Regras.Direcao::Cima => {\n            escreva(\" cima\");\n        }\n        caso Regras.Direcao::Baixo => {\n            escreva(\" baixo\");\n        }\n    }\n}\n",
        ),
        (
            "Regras/regras.projeto",
            r#"<Projeto Nome="Regras" Tipo="Biblioteca" Finalidade="Logica" />"#,
        ),
        (
            "Regras/regras.fer",
            "registro Famosa {\n    nome: cadeia,\n    pontos: inteiro\n}\n\nenum Direcao {\n    Cima,\n    Baixo\n}\n\nfuncao famosa(i: inteiro) -> Famosa {\n    retorne Famosa { nome: \"Sol\", pontos: 5 + i };\n}\n\nfuncao dobro(f: Famosa) -> inteiro {\n    retorne f.pontos * 2;\n}\n",
        ),
        (
            "Visual/visual.projeto",
            r#"<Projeto Nome="Visual" Tipo="Biblioteca" Finalidade="Jogo"><Referencia Projeto="Regras" /></Projeto>"#,
        ),
        (
            "Visual/visual.fer",
            "funcao rotulo(f: Regras.Famosa) -> cadeia {\n    retorne f.nome + \" (\" + Tipos.inteiro_para_cadeia(f.pontos) + \")\";\n}\n",
        ),
    ]);
    let programa = load_programa(root.path()).unwrap();
    let analyzed = analyze_programa_sources(&programa).unwrap_or_else(|e| panic!("{e:?}"));
    let module = ferro_bytecode::compile_ferro(&analyzed.program).unwrap();
    let mut io = BufferIo::default();
    run(&module, &mut io).unwrap();
    assert_eq!(io.output, "Vega (6) 10 cima");
    // Uma só definição de cada tipo depois da ligação.
    let famosas = analyzed
        .program
        .record_types
        .iter()
        .filter(|d| d.name.ends_with("Famosa"))
        .count();
    assert_eq!(famosas, 1);
}

#[test]
fn records_with_the_same_name_in_two_libraries_stay_separate() {
    let root = fixture(&[
        (
            "app.programa",
            r#"<Programa Nome="A" Formato="1" ProjetoInicial="App"><Projeto Nome="App" Caminho="App/app.projeto" /><Projeto Nome="Mapa" Caminho="Mapa/mapa.projeto" /><Projeto Nome="Tela" Caminho="Tela/tela.projeto" /></Programa>"#,
        ),
        (
            "App/app.projeto",
            r#"<Projeto Nome="App" JanelaInicial="J"><Referencia Projeto="Mapa" /><Referencia Projeto="Tela" /></Projeto>"#,
        ),
        (
            "App/app.fer",
            "funcao inicio() {\n    seja a: Mapa.Ponto = Mapa.Ponto { linha: 2, coluna: 3 };\n    seja b: Tela.Ponto = Tela.Ponto { x: 1.5, y: 2.5 };\n    escreva(Mapa.soma(a), \" \", Tela.soma(b));\n}\n",
        ),
        (
            "Mapa/mapa.projeto",
            r#"<Projeto Nome="Mapa" Tipo="Biblioteca" Finalidade="Logica" />"#,
        ),
        (
            "Mapa/mapa.fer",
            "registro Ponto {\n    linha: inteiro,\n    coluna: inteiro\n}\n\nfuncao soma(p: Ponto) -> inteiro {\n    retorne p.linha + p.coluna;\n}\n",
        ),
        (
            "Tela/tela.projeto",
            r#"<Projeto Nome="Tela" Tipo="Biblioteca" Finalidade="Logica" />"#,
        ),
        (
            "Tela/tela.fer",
            "registro Ponto {\n    x: real,\n    y: real\n}\n\nfuncao soma(p: Ponto) -> real {\n    retorne p.x + p.y;\n}\n",
        ),
    ]);
    let programa = load_programa(root.path()).unwrap();
    let analyzed = analyze_programa_sources(&programa).unwrap_or_else(|e| panic!("{e:?}"));
    let names: Vec<&str> = analyzed
        .program
        .record_types
        .iter()
        .map(|d| d.name.as_str())
        .collect();
    assert!(
        names.contains(&"Mapa.Ponto") && names.contains(&"Tela.Ponto"),
        "{names:?}"
    );
    let module = ferro_bytecode::compile_ferro(&analyzed.program).unwrap();
    let mut io = BufferIo::default();
    run(&module, &mut io).unwrap();
    assert_eq!(io.output, "5 4.0");
}
