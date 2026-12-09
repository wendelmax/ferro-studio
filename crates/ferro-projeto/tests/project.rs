use ferro_projeto::project::{
    self, DEFAULT_WINDOW, MANIFEST_EXTENSION, ProjectKind, analyze_manifest, check_entry,
    check_start_window, desktop_template, file_stem, game_template,
};
use ferro_tela::{analyze, format_source};

fn codes(source: &str) -> Vec<&'static str> {
    analyze_manifest(source)
        .diagnostics
        .iter()
        .map(|d| d.code)
        .collect()
}

#[test]
fn le_manifesto_valido() {
    let analysis = analyze_manifest(
        "<Projeto Nome=\"Meu App\" Versao=\"1.2.3\" JanelaInicial=\"JanelaPrincipal\" Icone=\"recursos/icone.png\" Formato=\"1\" />",
    );
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let manifest = analysis.manifest.unwrap();
    assert_eq!(manifest.name, "Meu App");
    assert_eq!(manifest.version, "1.2.3");
    assert_eq!(manifest.start_window, "JanelaPrincipal");
    assert_eq!(manifest.icon.as_deref(), Some("recursos/icone.png"));
}

#[test]
fn versao_padrao() {
    let manifest = analyze_manifest("<Projeto Nome=\"A\" JanelaInicial=\"J\" />")
        .manifest
        .unwrap();
    assert_eq!(manifest.version, "0.1.0");
}

#[test]
fn erros_do_manifesto() {
    assert_eq!(codes("<Janela />"), ["projeto.expected-project"]);
    assert_eq!(
        codes("<Projeto />"),
        ["projeto.missing-attribute", "projeto.missing-attribute"]
    );
    for (source, code) in [
        (
            "<Projeto Nome=\"\" JanelaInicial=\"J\" />",
            "projeto.invalid-name",
        ),
        (
            "<Projeto Nome=\"A\" JanelaInicial=\"Janela Principal\" />",
            "projeto.invalid-window-name",
        ),
        (
            "<Projeto Nome=\"A\" JanelaInicial=\"J\" Versao=\"1.0\" />",
            "projeto.invalid-version",
        ),
        (
            "<Projeto Nome=\"A\" JanelaInicial=\"J\" Icone=\"../x.png\" />",
            "projeto.invalid-path",
        ),
        (
            "<Projeto Nome=\"A\" JanelaInicial=\"J\" Formato=\"2\" />",
            "projeto.unsupported-version",
        ),
        (
            "<Projeto Nome=\"A\" JanelaInicial=\"J\" Autor=\"x\" />",
            "projeto.unknown-attribute",
        ),
        (
            "<Projeto Nome=\"A\" JanelaInicial=\"J\"><Janela /></Projeto>",
            "projeto.window-not-allowed",
        ),
        (
            "<Projeto Nome=\"A\" JanelaInicial=\"J\"><Tela /></Projeto>",
            "projeto.unknown-child",
        ),
        (
            "<Projeto Nome=\"A\" JanelaInicial=\"J\">texto</Projeto>",
            "projeto.unexpected-text",
        ),
    ] {
        assert_eq!(codes(source), [code], "{source}");
    }
    let analysis = analyze_manifest("<Projeto nome=\"A\" JanelaInicial=\"J\" />");
    assert_eq!(
        analysis.diagnostics[0].help.as_deref(),
        Some("Os atributos começam com maiúscula: `Nome`.")
    );
    assert!(analysis.manifest.is_none());
}

#[test]
fn janela_inicial_precisa_existir() {
    let manifest = analyze_manifest("<Projeto Nome=\"A\" JanelaInicial=\"Inicio\" />")
        .manifest
        .unwrap();
    assert!(check_start_window(&manifest, &["Inicio.design", "Outra.design"]).is_none());
    let diagnostic = check_start_window(&manifest, &["Outra.design"]).unwrap();
    assert_eq!(diagnostic.code, "projeto.missing-start-window");
}

#[test]
fn nome_de_arquivo_derivado_do_nome() {
    assert_eq!(file_stem("Meu App 2"), "meu-app-2");
    assert_eq!(
        file_stem("  Calculadora de Médias!  "),
        "calculadora-de-medias"
    );
    assert_eq!(file_stem("Ação & Reação"), "acao-reacao");
    assert_eq!(file_stem("!!!"), "");
}

#[test]
fn modelo_desktop_e_valido_e_canonico() {
    let template = desktop_template("Calculadora de Médias").unwrap();
    let paths: Vec<_> = template.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            format!("calculadora-de-medias.{MANIFEST_EXTENSION}").as_str(),
            format!("{DEFAULT_WINDOW}.tela/{DEFAULT_WINDOW}.design").as_str(),
            format!("{DEFAULT_WINDOW}.tela/{DEFAULT_WINDOW}.fer").as_str(),
        ]
    );
    assert_eq!(
        template.directories,
        [project::RESOURCES_DIR, "JanelaPrincipal.tela"]
    );
    let code = &template.files[2].content;
    assert!(
        code.starts_with("// Código da tela JanelaPrincipal."),
        "{code}"
    );

    let manifest = &template.files[0].content;
    let analysis = analyze_manifest(manifest);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let manifest_data = analysis.manifest.unwrap();
    assert_eq!(manifest_data.name, "Calculadora de Médias");
    assert!(check_start_window(&manifest_data, &[&template.files[1].path]).is_none());
    assert_eq!(&format_source(manifest).unwrap(), manifest);

    let design = &template.files[1].content;
    let analysis = analyze(design);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    assert_eq!(&format_source(design).unwrap(), design);
    let root = analysis.document.unwrap().root;
    assert_eq!(
        root.attribute("Titulo").unwrap().value,
        "Calculadora de Médias"
    );
}

#[test]
fn nome_com_caracteres_especiais_nao_quebra_o_modelo() {
    let template = desktop_template("Notas & \"Médias\" <2026> {beta}").unwrap();
    let name = "Notas & \"Médias\" <2026> {beta}";
    let design = analyze(&template.files[1].content);
    assert!(design.diagnostics.is_empty(), "{:?}", design.diagnostics);
    // No .design as chaves ficam escapadas para não virar vínculo.
    let titulo = design
        .document
        .unwrap()
        .root
        .attribute("Titulo")
        .unwrap()
        .clone();
    let parts = ferro_tela::value::text_parts(&titulo.raw, 0).unwrap();
    assert_eq!(parts, [ferro_tela::value::TextPart::Literal(name.into())]);
    // No manifesto, o nome é guardado exatamente como digitado.
    let manifest = analyze_manifest(&template.files[0].content);
    assert_eq!(manifest.manifest.unwrap().name, name);
}

#[test]
fn nomes_de_projeto_invalidos() {
    assert!(desktop_template("   ").is_err());
    assert!(desktop_template("!!!").is_err());
    assert!(desktop_template("linha\nquebrada").is_err());
    assert!(desktop_template(&"a".repeat(project::MAX_NAME_CHARS + 1)).is_err());
}

#[test]
fn exemplo_do_contador_e_um_projeto_valido() {
    let template = project::example_template("contador", "Meu Contador").unwrap();
    let paths: Vec<_> = template.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            format!("meu-contador.{MANIFEST_EXTENSION}").as_str(),
            "JanelaPrincipal.tela/JanelaPrincipal.design",
            "JanelaPrincipal.tela/JanelaPrincipal.fer"
        ]
    );
    let manifest = analyze_manifest(&template.files[0].content);
    assert!(
        manifest.diagnostics.is_empty(),
        "{:?}",
        manifest.diagnostics
    );
    assert_eq!(manifest.manifest.unwrap().name, "Meu Contador");
    let design = analyze(&template.files[1].content);
    assert!(design.diagnostics.is_empty(), "{:?}", design.diagnostics);
    assert_eq!(
        &format_source(&template.files[1].content).unwrap(),
        &template.files[1].content
    );
    assert!(matches!(
        project::example_template("nada", "X"),
        Err(project::ProjectError::UnknownExample { ref id, ref available })
            if id == "nada" && available.contains("contador")
    ));
    assert_eq!(
        project::example_template("contador", "   "),
        Err(project::ProjectError::EmptyProjectName)
    );
}

#[test]
fn exemplo_editar_perfil_transfer_data_and_result_between_screens() {
    let template = project::example_template("editar-perfil", "Meu Perfil").unwrap();
    let expected = [
        "JanelaPrincipal.tela/JanelaPrincipal.design",
        "JanelaPrincipal.tela/JanelaPrincipal.fer",
        "EditarPerfil.tela/EditarPerfil.design",
        "EditarPerfil.tela/EditarPerfil.fer",
    ];
    for path in expected {
        assert!(
            template.files.iter().any(|file| file.path == path),
            "{path}"
        );
    }

    let main = template
        .files
        .iter()
        .find(|file| file.path == expected[1])
        .unwrap();
    let editor = template
        .files
        .iter()
        .find(|file| file.path == expected[3])
        .unwrap();
    for design in template
        .files
        .iter()
        .filter(|file| file.path.ends_with(".design"))
    {
        let analysis = analyze(&design.content);
        assert!(
            analysis.diagnostics.is_empty(),
            "{}: {:?}",
            design.path,
            analysis.diagnostics
        );
    }

    let record = "registro Perfil {\n    nome: cadeia,\n    cidade: cadeia,\n}";
    assert!(main.content.contains(record));
    assert!(editor.content.contains(record));
    assert!(
        main.content
            .contains("Telas.abrir(\"EditarPerfil\", tela.dados, \"perfil_editado\")")
    );
    assert!(main.content.contains("Opcao<Perfil>"));
    assert!(main.content.contains("caso Opcao::Nenhum"));
    assert!(editor.content.contains("Telas.concluir()"));
    assert!(editor.content.contains("Telas.fechar()"));
}

#[test]
fn permissoes_do_projeto() {
    let manifest = analyze_manifest(
        "<Projeto Nome=\"A\" JanelaInicial=\"J\" Permissoes=\"Dialogo, AreaTransferencia\" />",
    )
    .manifest
    .unwrap();
    assert_eq!(manifest.permissions, ["Dialogo", "AreaTransferencia"]);
    let none = analyze_manifest("<Projeto Nome=\"A\" JanelaInicial=\"J\" />")
        .manifest
        .unwrap();
    assert!(none.permissions.is_empty());

    let wrong = analyze_manifest(
        "<Projeto Nome=\"A\" JanelaInicial=\"J\" Permissoes=\"dialogo,Camera\" />",
    );
    let codes: Vec<_> = wrong.diagnostics.iter().map(|d| d.code).collect();
    assert_eq!(
        codes,
        ["projeto.unknown-permission", "projeto.unknown-permission"]
    );
    assert!(
        wrong.diagnostics[0]
            .help
            .as_deref()
            .unwrap()
            .starts_with("Quis dizer `Dialogo`?")
    );
    let repeated = analyze_manifest(
        "<Projeto Nome=\"A\" JanelaInicial=\"J\" Permissoes=\"Dialogo,Dialogo\" />",
    );
    assert_eq!(repeated.diagnostics[0].code, "projeto.duplicate-permission");
    assert_eq!(repeated.manifest.unwrap().permissions, ["Dialogo"]);
}

#[test]
fn pasta_da_tela() {
    assert_eq!(
        project::screen_folder("TelaPrincipal"),
        "TelaPrincipal.tela"
    );
    assert_eq!(
        project::screen_of_folder("TelaPrincipal.tela"),
        Some("TelaPrincipal")
    );
    assert_eq!(project::screen_of_folder(".tela"), None);
    assert_eq!(project::screen_of_folder("recursos"), None);
    assert_eq!(project::screen_of_folder("Xtela"), None);

    use std::path::Path;
    let project_of = |path: &str| project::project_folder_of(Path::new(path)).to_owned();
    assert_eq!(project_of("App/Tela.tela/Tela.design"), Path::new("App"));
    assert_eq!(project_of("Tela.tela/Tela.design"), Path::new(""));
    assert_eq!(project_of("App/Tela.design"), Path::new("App"));
    // Um .design com outro nome dentro de uma pasta .tela não é a tela dela.
    assert_eq!(
        project_of("App/Tela.tela/Outra.design"),
        Path::new("App/Tela.tela")
    );
}

#[test]
fn nova_tela_vem_com_desenho_e_codigo() {
    let files = project::screen_template("TelaCadastro", "Cadastro {novo}").unwrap();
    assert_eq!(files[0].path, "TelaCadastro.tela/TelaCadastro.design");
    assert_eq!(files[1].path, "TelaCadastro.tela/TelaCadastro.fer");
    let design = analyze(&files[0].content);
    assert!(design.diagnostics.is_empty(), "{:?}", design.diagnostics);
    assert_eq!(
        design
            .document
            .unwrap()
            .root
            .attribute("Nome")
            .unwrap()
            .value,
        "TelaCadastro"
    );
    for name in ["", "1Tela", "Tela Nova", "Tela-Nova", "a/b"] {
        assert!(project::screen_template(name, "x").is_err(), "{name:?}");
    }
}

#[test]
fn acha_telas_em_pasta_e_soltas() {
    let root = std::env::temp_dir().join(format!("ferro-telas-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("Principal.tela")).unwrap();
    std::fs::create_dir_all(root.join("Vazia.tela")).unwrap();
    std::fs::create_dir_all(root.join("recursos")).unwrap();
    std::fs::write(root.join("Principal.tela/Principal.design"), "<Janela />").unwrap();
    std::fs::write(root.join("Principal.design"), "<Janela />").unwrap();
    std::fs::write(root.join("Sobre.design"), "<Janela />").unwrap();
    std::fs::write(root.join("Sobre.fer"), "").unwrap();

    let screens = project::list_screens(&root);
    let names: Vec<_> = screens.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        ["Principal", "Sobre"],
        "a pasta sem .design não é tela"
    );
    assert_eq!(
        screens[0].design,
        root.join("Principal.tela/Principal.design")
    );
    assert_eq!(screens[0].code, root.join("Principal.tela/Principal.fer"));
    assert_eq!(screens[1].code, root.join("Sobre.fer"));
    assert!(project::find_screen(&root, "Nada").is_none());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn janela_inicial_em_pasta_ou_solta() {
    let manifest =
        analyze_manifest("<Projeto Nome=\"A\" Versao=\"0.1.0\" JanelaInicial=\"Principal\" />")
            .manifest
            .unwrap();
    assert!(check_start_window(&manifest, &["Principal.tela/Principal.design"]).is_none());
    assert!(check_start_window(&manifest, &["Principal.design"]).is_none());
    let missing = check_start_window(&manifest, &["Outra.design"]).unwrap();
    assert!(
        missing.message.contains("`Principal.tela`"),
        "{}",
        missing.message
    );
}

#[test]
fn acrescenta_permissao_no_manifesto() {
    let base = "<Projeto Nome=\"A\" Versao=\"0.1.0\" JanelaInicial=\"Principal\" />\n";
    let one = project::add_permission(base, "Dialogo").unwrap();
    assert_eq!(
        analyze_manifest(&one).manifest.unwrap().permissions,
        ["Dialogo"]
    );
    let two = project::add_permission(&one, "Arquivos").unwrap();
    assert_eq!(
        analyze_manifest(&two).manifest.unwrap().permissions,
        ["Dialogo", "Arquivos"]
    );
    assert_eq!(project::add_permission(&two, "Dialogo").unwrap(), two);
    assert!(project::add_permission(base, "Rede").is_err());
    assert!(project::add_permission("<Projeto", "Dialogo").is_err());
}

#[test]
fn exemplo_diario_de_estudos_tem_tres_telas_validas() {
    let template = project::example_template("estudos", "Diário de Estudos").unwrap();
    let designs: Vec<_> = template
        .files
        .iter()
        .filter(|f| f.path.ends_with(".design"))
        .collect();
    assert_eq!(designs.len(), 3);
    for design in designs {
        let analysis = analyze(&design.content);
        assert!(
            analysis.diagnostics.is_empty(),
            "{}: {:?}",
            design.path,
            analysis.diagnostics
        );
    }
    for folder in ["JanelaPrincipal.tela", "NovaMateria.tela", "Sobre.tela"] {
        assert!(template.directories.iter().any(|d| d == folder), "{folder}");
    }
    let manifest = analyze_manifest(&template.files[0].content)
        .manifest
        .unwrap();
    assert_eq!(manifest.start_window, "JanelaPrincipal");
}

#[test]
fn projeto_de_jogo_tem_entrada_e_janela() {
    let source = "<Projeto Tipo=\"Jogo\" Nome=\"Meu Jogo\" Versao=\"0.2.0\" Entrada=\"principal.fer\" Formato=\"1\">\n    <Janela Titulo=\"Aventura\" Largura=\"1024\" Altura=\"768\" Fps=\"30\" />\n</Projeto>\n";
    let analysis = analyze_manifest(source);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let manifest = analysis.manifest.unwrap();
    assert_eq!(manifest.kind, ProjectKind::Game);
    let game = manifest.game.as_ref().unwrap();
    assert_eq!(game.entry, "principal.fer");
    assert_eq!(
        (
            game.window.title.as_str(),
            game.window.width,
            game.window.height,
            game.window.fps
        ),
        ("Aventura", 1024, 768, 30)
    );
    assert!(
        check_start_window(&manifest, &[]).is_none(),
        "jogo não tem janela inicial"
    );
    assert!(check_entry(&manifest, &["principal.fer"]).is_none());
    assert_eq!(
        check_entry(&manifest, &["outro.fer"]).unwrap().code,
        "projeto.missing-entry"
    );
}

#[test]
fn jogo_sem_janela_usa_os_padroes() {
    let manifest = analyze_manifest("<Projeto Tipo=\"Jogo\" Nome=\"Pong\" Entrada=\"jogo.fer\" />")
        .manifest
        .unwrap();
    let window = &manifest.game.unwrap().window;
    assert_eq!(
        (
            window.title.as_str(),
            window.width,
            window.height,
            window.fps
        ),
        ("Pong", 800, 600, 60)
    );
}

#[test]
fn erros_de_projeto_de_jogo() {
    assert!(codes("<Projeto Tipo=\"Jogo\" Nome=\"A\" />").contains(&"projeto.missing-attribute"));
    assert!(
        codes("<Projeto Tipo=\"Jogo\" Nome=\"A\" Entrada=\"../fora.fer\" />")
            .contains(&"projeto.invalid-entry")
    );
    assert!(
        codes("<Projeto Tipo=\"Jogo\" Nome=\"A\" Entrada=\"leia.txt\" />")
            .contains(&"projeto.invalid-entry")
    );
    assert!(
        codes("<Projeto Tipo=\"Jogo\" Nome=\"A\" Entrada=\"a.fer\" JanelaInicial=\"J\" />")
            .contains(&"projeto.attribute-for-other-kind")
    );
    assert!(
        codes("<Projeto Nome=\"A\" JanelaInicial=\"J\" Entrada=\"a.fer\" />")
            .contains(&"projeto.attribute-for-other-kind")
    );
    assert!(
        codes("<Projeto Tipo=\"Corrida\" Nome=\"A\" JanelaInicial=\"J\" />")
            .contains(&"projeto.invalid-kind")
    );
    assert!(
        codes("<Projeto Nome=\"A\" JanelaInicial=\"J\">\n<Janela Largura=\"800\" />\n</Projeto>")
            .contains(&"projeto.window-not-allowed")
    );
    assert!(codes("<Projeto Tipo=\"Jogo\" Nome=\"A\" Entrada=\"a.fer\">\n<Janela Largura=\"50\" />\n</Projeto>").contains(&"projeto.invalid-window-value"));
    assert!(codes("<Projeto Tipo=\"Jogo\" Nome=\"A\" Entrada=\"a.fer\">\n<Janela Cor=\"azul\" />\n</Projeto>").contains(&"projeto.unknown-window-attribute"));
    assert!(
        codes(
            "<Projeto Tipo=\"Jogo\" Nome=\"A\" Entrada=\"a.fer\">\n<Janela /><Janela />\n</Projeto>"
        )
        .contains(&"projeto.duplicate-window")
    );
}

#[test]
fn accepts_new_children_and_keeps_the_game_window() {
    let ok = analyze_manifest(
        "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\">\
         <Referencia Projeto=\"Regras\" />\
         <Recurso Nome=\"jogador\" Arquivo=\"recursos/jogador.png\" Tipo=\"Imagem\" />\
         </Projeto>",
    );
    assert!(ok.diagnostics.is_empty(), "{:?}", ok.diagnostics);
    let m = ok.manifest.unwrap();
    assert_eq!(m.references, ["Regras"]);
    assert_eq!(m.resources[0].path, "recursos/jogador.png");

    let bad = analyze_manifest(
        "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\"><Outro /></Projeto>",
    );
    assert!(
        bad.diagnostics
            .iter()
            .any(|d| d.code == "projeto.unknown-child")
    );

    let no_purpose = analyze_manifest("<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" />");
    assert!(
        no_purpose
            .diagnostics
            .iter()
            .any(|d| d.code == "projeto.missing-purpose")
    );

    let duplicate = analyze_manifest(
        "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\">\
         <Referencia Projeto=\"Regras\" /><Referencia Projeto=\"Regras\" /></Projeto>",
    );
    assert!(
        duplicate
            .diagnostics
            .iter()
            .any(|d| d.code == "projeto.duplicate-reference")
    );

    let game = analyze_manifest(
        "<Projeto Tipo=\"Jogo\" Nome=\"Meu Jogo\" Entrada=\"principal.fer\">\
         <Janela Titulo=\"Jogo\" Largura=\"800\" Altura=\"600\" Fps=\"60\" /></Projeto>",
    );
    assert!(game.diagnostics.is_empty(), "{:?}", game.diagnostics);
    let game = game.manifest.unwrap();
    assert_eq!(game.game.unwrap().window.title, "Jogo");
}

#[test]
fn desktop_explicito_continua_valido() {
    let manifest = analyze_manifest("<Projeto Tipo=\"Desktop\" Nome=\"A\" JanelaInicial=\"J\" />")
        .manifest
        .unwrap();
    assert_eq!(manifest.kind, ProjectKind::Desktop);
    assert!(manifest.game.is_none());
}

#[test]
fn modelo_de_jogo_cria_um_programa_com_jogo_regras_e_sprites() {
    let template = game_template("Meu Jogo").unwrap();
    let file = |path: &str| {
        template
            .files
            .iter()
            .find(|file| file.path == path)
            .unwrap_or_else(|| panic!("{path} no modelo"))
            .content
            .clone()
    };
    // O `.programa` vem primeiro e começa pelo projeto Jogo.
    assert_eq!(template.files[0].path, "meu-jogo.programa");
    let programa = ferro_projeto::programa::analyze_programa_manifest(&template.files[0].content);
    assert!(
        programa.diagnostics.is_empty(),
        "{:?}",
        programa.diagnostics
    );
    let programa = programa.manifest.unwrap();
    assert_eq!(programa.initial, "Jogo");
    assert_eq!(programa.projects.len(), 3);

    let jogo = analyze_manifest(&file(&format!("Jogo/jogo.{MANIFEST_EXTENSION}")));
    assert!(jogo.diagnostics.is_empty(), "{:?}", jogo.diagnostics);
    let jogo = jogo.manifest.unwrap();
    assert_eq!(jogo.kind, ProjectKind::Game);
    assert_eq!(jogo.game.as_ref().unwrap().window.title, "Meu Jogo");
    assert!(check_entry(&jogo, &["principal.fer"]).is_none());

    let regras = analyze_manifest(&file(&format!("Regras/regras.{MANIFEST_EXTENSION}")));
    assert!(regras.diagnostics.is_empty(), "{:?}", regras.diagnostics);
    assert_eq!(
        regras.manifest.unwrap().purpose,
        Some(ferro_projeto::project::Purpose::Logic)
    );
    // As regras não desenham: nada de Graficos fora dos comentários.
    let rules = file("Regras/regras.fer");
    assert!(
        rules
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .all(|line| !line.contains("Graficos.")),
        "{rules}"
    );

    let sprites = analyze_manifest(&file(&format!("Sprites/sprites.{MANIFEST_EXTENSION}")));
    assert!(sprites.diagnostics.is_empty(), "{:?}", sprites.diagnostics);
    let sprites = sprites.manifest.unwrap();
    assert_eq!(
        sprites.purpose,
        Some(ferro_projeto::project::Purpose::Resources)
    );
    // Cada recurso do inventário vem como arquivo da biblioteca do Ferro Studio.
    for resource in &sprites.resources {
        let path = format!("Sprites/{}", resource.path);
        assert!(
            template.assets.iter().any(|asset| asset.path == path),
            "{path}"
        );
    }
    assert_eq!(template.assets.len(), sprites.resources.len());
    // As pastas de cima vêm antes das de dentro.
    for asset in &template.assets {
        let (folder, _) = asset.path.rsplit_once('/').unwrap();
        assert!(template.directories.iter().any(|d| d == folder), "{folder}");
    }
}

#[test]
fn jogos_de_exemplo_viram_projetos_de_jogo_validos() {
    let jogos: Vec<_> = project::EXAMPLE_PROJECTS
        .iter()
        .filter(|example| example.kind == ProjectKind::Game && !example.programa)
        .collect();
    // O Coletor de estrelas é um `.programa`: conferido no ferro-service.
    assert_eq!(jogos.len(), 4);
    for example in jogos {
        let template = project::example_template(example.id, example.name).unwrap();
        let analysis = analyze_manifest(&template.files[0].content);
        assert!(
            analysis.diagnostics.is_empty(),
            "{}: {:?}",
            example.id,
            analysis.diagnostics
        );
        let manifest = analysis.manifest.unwrap();
        let game = manifest.game.as_ref().expect("é um jogo");
        assert_eq!((game.window.width, game.window.height), example.window);
        assert_eq!(game.window.title, example.name);
        let entry = template
            .files
            .iter()
            .find(|file| file.path == game.entry)
            .expect("o exemplo traz a entrada");
        assert!(check_entry(&manifest, &[entry.path.as_str()]).is_none());
        assert!(
            !entry.content.contains("definir_dimensoes_janela"),
            "{}: a janela vem do projeto",
            example.id
        );
        let program = ferro_frontend::lower(&entry.content)
            .unwrap_or_else(|e| panic!("{}: {e:?}", example.id));
        ferro_bytecode::compile_ferro(&program).unwrap();
        assert!(template.directories.iter().any(|d| d == "recursos/sons"));
        // Cada item da biblioteca vai para recursos/, numa pasta que o modelo cria.
        assert_eq!(
            template.assets.len(),
            example.library.len(),
            "{}",
            example.id
        );
        for asset in &template.assets {
            let (folder, _) = asset.path.rsplit_once('/').unwrap();
            assert!(
                template.directories.iter().any(|d| d == folder),
                "{}",
                asset.path
            );
            assert!(!asset.content.is_empty(), "{}", asset.path);
        }
    }
}

#[test]
fn quebra_tijolos_leva_sprites_e_sons_da_biblioteca_que_usa() {
    let template = project::example_template("quebra-tijolos", "Quebra-tijolos").unwrap();
    let entry = template
        .files
        .iter()
        .find(|file| file.path == "principal.fer")
        .unwrap();
    for asset in &template.assets {
        let (folder, file) = asset.path.rsplit_once('/').unwrap();
        let used = format!("\"{file}\"");
        assert!(entry.content.contains(&used), "{} não é usado", asset.path);
        assert!(
            folder == "recursos/sprites" || folder == "recursos/sons",
            "{folder}"
        );
    }
    assert!(
        template
            .assets
            .iter()
            .any(|a| a.path == "recursos/sprites/bola.png")
    );
    assert!(
        template
            .assets
            .iter()
            .any(|a| a.path == "recursos/sons/bipe.wav")
    );
}

#[test]
fn animacao_por_quadros_copia_os_quatro_frames_e_demonstra_controle_no_jogo() {
    let template = project::example_template("animacao-por-quadros", "Minha Animação").unwrap();
    let entry = template
        .files
        .iter()
        .find(|file| file.path == "principal.fer")
        .unwrap();
    assert!(entry.content.contains("acumulado_ms >= 120"));
    assert!(entry.content.contains("pausado = !pausado"));
    assert!(entry.content.contains("TECLA_ENTER"));
    assert_eq!(template.assets.len(), 4);
    for frame in 1..=4 {
        let path = format!("recursos/sprites/quadro_{frame:02}.png");
        let asset = template
            .assets
            .iter()
            .find(|asset| asset.path == path)
            .unwrap();
        assert!(asset.content.starts_with(b"\x89PNG\r\n\x1a\n"), "{path}");
        assert!(entry.content.contains(&path), "{path} não é usado");
    }
}

#[test]
fn biblioteca_tem_um_arquivo_para_cada_item_do_indice() {
    let index: serde_json::Value = serde_json::from_str(ferro_projeto::biblioteca::INDEX).unwrap();
    let mut total = 0;
    for (kind, folder) in [("sprites", "sprites"), ("sons", "sons")] {
        for item in index[kind].as_array().unwrap() {
            let path = format!("{folder}/{}", item["arquivo"].as_str().unwrap());
            assert!(ferro_projeto::biblioteca::file(&path).is_some(), "{path}");
            total += 1;
        }
    }
    assert_eq!(total, ferro_projeto::biblioteca::FILES.len());
}

#[test]
fn biblioteca_de_recursos_ganha_um_recurso_por_arquivo_novo() {
    use ferro_projeto::project::{
        NewResource, ResourceKind, add_resources, resource_constant_name,
    };
    assert_eq!(resource_constant_name("sprites/nave_azul.png"), "nave_azul");
    assert_eq!(resource_constant_name("Nave Azul.png"), "nave_azul");
    assert_eq!(resource_constant_name("fim_de_jogo.wav"), "fim_de_jogo");
    assert_eq!(resource_constant_name("2048.png"), "p2048");

    let manifest = "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\">\n    <Recurso Nome=\"moeda\" Arquivo=\"recursos/sprites/moeda.png\" Tipo=\"Imagem\" />\n</Projeto>\n";
    let item = |path: &str, kind| NewResource {
        path: path.into(),
        kind,
        name_hint: path.into(),
    };
    let (updated, names) = add_resources(
        manifest,
        &[
            item("recursos/sprites/moeda.png", ResourceKind::Image),
            item("recursos/sons/moeda.wav", ResourceKind::Sound),
            item("recursos/sprites/nave_azul.png", ResourceKind::Image),
        ],
    )
    .unwrap();
    // O que já estava cadastrado reaproveita a constante; o nome repetido ganha sufixo.
    assert_eq!(names, ["moeda", "moeda_2", "nave_azul"]);
    let analysis = analyze_manifest(&updated);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let resources = analysis.manifest.unwrap().resources;
    assert_eq!(resources.len(), 3);
    assert_eq!(resources[1].path, "recursos/sons/moeda.wav");
    assert_eq!(resources[1].kind, ResourceKind::Sound);

    // Manifesto sem recursos (autofechado) também recebe os novos.
    let empty = "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\" />\n";
    let (updated, names) = add_resources(
        empty,
        &[item("recursos/sons/bipe.wav", ResourceKind::Sound)],
    )
    .unwrap();
    assert_eq!(names, ["bipe"]);
    assert_eq!(
        analyze_manifest(&updated).manifest.unwrap().resources.len(),
        1
    );

    // Só bibliotecas de recursos.
    let logic = "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" />\n";
    assert!(
        add_resources(
            logic,
            &[item("recursos/sons/bipe.wav", ResourceKind::Sound)]
        )
        .is_err()
    );
}

#[test]
fn aplicativo_de_console_tem_entrada_e_nao_tem_janela() {
    use ferro_projeto::project::ProjectKind;
    let analysis =
        analyze_manifest("<Projeto Nome=\"Calc\" Tipo=\"Console\" Entrada=\"principal.fer\" />");
    let manifest = analysis.manifest.expect("manifesto válido");
    assert_eq!(manifest.kind, ProjectKind::Console);
    assert_eq!(
        manifest.entry().map(|(entry, _)| entry),
        Some("principal.fer")
    );
    assert!(manifest.game.is_none());

    let missing = analyze_manifest("<Projeto Nome=\"Calc\" Tipo=\"Console\" />");
    assert!(missing.manifest.is_none());
    let window = analyze_manifest(
        "<Projeto Nome=\"Calc\" Tipo=\"Console\" Entrada=\"principal.fer\" JanelaInicial=\"Janela\" />",
    );
    assert!(
        window
            .diagnostics
            .iter()
            .any(|d| d.code == "projeto.attribute-for-other-kind"),
        "{:?}",
        window.diagnostics
    );
}
