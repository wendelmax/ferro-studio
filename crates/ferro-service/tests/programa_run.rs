//! Jogos em `.programa`: o modelo, o exemplo Coletor de estrelas e as regras
//! que separam a lógica do desenho.

use std::fs;
use std::path::Path;

use ferro_projeto::project::Template;
use ferro_service::{
    export_programa_game_web, prepare_programa, prepare_programa_with_scene,
    prepare_programa_with_scene_and_sources, programa_root_of,
};
use tempfile::TempDir;

#[cfg(feature = "stdlib")]
#[test]
fn partida_preparada_usa_as_permissoes_do_executavel_na_raiz_do_programa() {
    use ferro_service::{RunObserver, RunOptions, RunOutcome, start_prepared_programa};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Output(Mutex<String>);
    impl RunObserver for Output {
        fn output(&self, text: &str) {
            self.0.lock().unwrap().push_str(text);
        }
        fn clear(&self) {}
        fn input_requested(&self, _: &'static str) {}
        fn finished(&self, _: RunOutcome) {}
    }
    struct Host;
    impl ferro_vm::Host for Host {}
    let root = fixture(&[
        (
            "a.programa",
            r#"<Programa Nome="A" Formato="1" ProjetoInicial="App"><Projeto Nome="App" Caminho="App/app.projeto" /><Projeto Nome="Dados" Caminho="Dados/dados.projeto" /></Programa>"#,
        ),
        (
            "App/app.projeto",
            r#"<Projeto Nome="App" Tipo="Jogo" Entrada="principal.fer"><Referencia Projeto="Dados" /><Janela Titulo="J" Largura="320" Altura="200" /></Projeto>"#,
        ),
        (
            "App/principal.fer",
            r#"funcao inicio() { Dados.gravar(); }"#,
        ),
        (
            "Dados/dados.projeto",
            r#"<Projeto Nome="Dados" Tipo="Biblioteca" Finalidade="Logica" Permissoes="Arquivos" />"#,
        ),
        (
            "Dados/dados.fer",
            r#"funcao gravar() {
            escolha Arquivos.escrever_texto("gravado.txt", "ok") {
                caso Resultado::Ok(_) => { escreva("gravou"); }
                caso Resultado::Erro(e) => { escreva(e); }
            }
        }"#,
        ),
    ]);
    let run = || {
        let prepared = prepare_programa(root.path(), None).unwrap().unwrap();
        let output = Arc::new(Output::default());
        start_prepared_programa(
            &prepared,
            &[],
            RunOptions::default(),
            output.clone(),
            |_| Box::new(Host),
        )
        .unwrap()
        .join();
        std::mem::take(&mut *output.0.lock().unwrap())
    };
    let first = run();
    assert!(first.contains("Permissoes"), "{first}");
    assert!(!root.path().join("gravado.txt").exists());
    let path = root.path().join("App/app.projeto");
    let manifest = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        manifest.replace("Tipo=\"Jogo\"", "Tipo=\"Jogo\" Permissoes=\"Arquivos\""),
    )
    .unwrap();
    assert_eq!(run(), "gravou");
    assert_eq!(
        fs::read_to_string(root.path().join("gravado.txt")).unwrap(),
        "ok"
    );
    assert!(!root.path().join("App/gravado.txt").exists());
}

fn write_template(root: &Path, template: &Template) {
    for folder in &template.directories {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    for file in &template.files {
        fs::write(root.join(&file.path), &file.content).unwrap();
    }
    for asset in &template.assets {
        fs::write(root.join(&asset.path), asset.content).unwrap();
    }
}

fn fixture(files: &[(&str, &str)]) -> TempDir {
    let root = TempDir::new().unwrap();
    for (path, content) in files {
        let file = root.path().join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }
    root
}

#[cfg(feature = "stdlib")]
#[test]
fn cena_nao_salva_substitui_a_cena_carregada_sem_escrever_no_disco() {
    use ferro_service::{RunObserver, RunOptions, RunOutcome, start_prepared_programa};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Output(Mutex<String>);
    impl RunObserver for Output {
        fn output(&self, text: &str) {
            self.0.lock().unwrap().push_str(text);
        }
        fn clear(&self) {}
        fn input_requested(&self, _: &'static str) {}
        fn finished(&self, _: RunOutcome) {}
    }
    struct Host;
    impl ferro_vm::Host for Host {}

    let root = fixture(&[
        (
            "a.programa",
            r#"<Programa Nome="J" Formato="1" ProjetoInicial="Jogo"><Projeto Nome="Jogo" Caminho="Jogo/jogo.projeto" /></Programa>"#,
        ),
        (
            "Jogo/jogo.projeto",
            r#"<Projeto Nome="Jogo" Tipo="Jogo" Entrada="principal.fer"><Janela Titulo="J" Largura="320" Altura="200" /></Projeto>"#,
        ),
        (
            "Jogo/principal.fer",
            "funcao inicio() { escreva(Fase1.jogador.vidas); }",
        ),
        ("Jogo/Fase1.cena", "cena salva incompleta"),
    ]);
    let disk_scene = fs::read_to_string(root.path().join("Jogo/Fase1.cena")).unwrap();
    let edited_scene = r#"<Cena Nome="Fase1" Largura="320" Altura="200" Formato="1"><Objeto Nome="jogador" Tipo="Retangulo" X="0" Y="0" Largura="1" Altura="1"><Propriedade Nome="vidas" Tipo="inteiro" Valor="9" /></Objeto></Cena>"#;
    let edited_entry = "funcao inicio() { escreva(Fase1.jogador.vidas + 2); }";
    let prepared = prepare_programa_with_scene_and_sources(
        root.path(),
        Path::new("Jogo/Fase1.cena"),
        edited_scene,
        &[(
            Path::new("Jogo/principal.fer").to_path_buf(),
            edited_entry.to_owned(),
        )],
    )
    .unwrap()
    .unwrap();
    assert!(prepared.scene_is_referenced(Path::new("Jogo/Fase1.cena")));
    let output = Arc::new(Output::default());
    start_prepared_programa(
        &prepared,
        &[],
        RunOptions::default(),
        output.clone(),
        |_| Box::new(Host),
    )
    .unwrap()
    .join();

    assert_eq!(&*output.0.lock().unwrap(), "11");
    assert_eq!(
        fs::read_to_string(root.path().join("Jogo/Fase1.cena")).unwrap(),
        disk_scene
    );
    assert_eq!(
        fs::read_to_string(root.path().join("Jogo/principal.fer")).unwrap(),
        "funcao inicio() { escreva(Fase1.jogador.vidas); }"
    );
}

#[cfg(feature = "stdlib")]
#[test]
fn depurador_inspeciona_registro_copiado_de_objeto_da_cena() {
    use ferro_service::{DebugInfo, RunObserver, RunOptions, RunOutcome, start_prepared_programa};
    use std::sync::{Arc, mpsc};
    use std::time::Duration;

    enum Event {
        Paused(DebugInfo),
        Finished(RunOutcome),
    }
    struct Observer(mpsc::Sender<Event>);
    impl RunObserver for Observer {
        fn output(&self, _: &str) {}
        fn clear(&self) {}
        fn input_requested(&self, _: &'static str) {}
        fn paused(&self, info: DebugInfo) {
            let _ = self.0.send(Event::Paused(info));
        }
        fn finished(&self, outcome: RunOutcome) {
            let _ = self.0.send(Event::Finished(outcome));
        }
    }
    struct Host;
    impl ferro_vm::Host for Host {}

    let root = fixture(&[
        (
            "a.programa",
            r#"<Programa Nome="J" Formato="1" ProjetoInicial="Jogo"><Projeto Nome="Jogo" Caminho="Jogo/jogo.projeto" /></Programa>"#,
        ),
        (
            "Jogo/jogo.projeto",
            r#"<Projeto Nome="Jogo" Tipo="Jogo" Entrada="principal.fer"><Janela Titulo="J" Largura="320" Altura="200" /></Projeto>"#,
        ),
        (
            "Jogo/Fase1.cena",
            r#"<Cena Nome="Fase1" Largura="320" Altura="200" Formato="1"><Objeto Nome="jogador" Tipo="Retangulo" X="20" Y="30" Largura="40" Altura="50"><Propriedade Nome="vidas" Tipo="inteiro" Valor="3" /></Objeto></Cena>"#,
        ),
        (
            "Jogo/principal.fer",
            "funcao inicio() {\n    seja mutavel jogador = Fase1.jogador;\n    jogador.x = jogador.x + 10.0;\n    escreva(jogador.x);\n}",
        ),
    ]);
    let source_path = root.path().join("Jogo/principal.fer");
    let source = fs::read_to_string(&source_path).unwrap();
    let prepared = prepare_programa(root.path(), Some((&source_path, &source)))
        .unwrap()
        .unwrap();
    let (sender, events) = mpsc::channel();
    let run = start_prepared_programa(
        &prepared,
        &[4],
        RunOptions::default(),
        Arc::new(Observer(sender)),
        |_| Box::new(Host),
    )
    .unwrap();

    let Event::Paused(info) = events.recv_timeout(Duration::from_secs(5)).expect("pausa") else {
        panic!("esperava pausa antes de escreva");
    };
    assert_eq!(info.position.line, 4);
    for (name, value) in [
        ("jogador.x", "30.0"),
        ("jogador.y", "30.0"),
        ("jogador.largura", "40.0"),
        ("jogador.altura", "50.0"),
        ("jogador.vidas", "3"),
    ] {
        assert_eq!(
            info.variables
                .iter()
                .find(|variable| variable.name == name)
                .map(|variable| variable.value.as_str()),
            Some(value),
            "variável {name} no snapshot: {:?}",
            info.variables,
        );
    }
    run.continue_run();
    assert!(matches!(
        events
            .recv_timeout(Duration::from_secs(5))
            .expect("conclusão"),
        Event::Finished(RunOutcome::Finished)
    ));
    run.join();
}

#[test]
fn cena_nao_referenciada_pela_entrada_nao_finge_ser_aplicada() {
    let root = fixture(&[
        (
            "a.programa",
            r#"<Programa Nome="J" Formato="1" ProjetoInicial="Jogo"><Projeto Nome="Jogo" Caminho="Jogo/jogo.projeto" /></Programa>"#,
        ),
        (
            "Jogo/jogo.projeto",
            r#"<Projeto Nome="Jogo" Tipo="Jogo" Entrada="principal.fer"><Janela Titulo="J" Largura="320" Altura="200" /></Projeto>"#,
        ),
        ("Jogo/principal.fer", "funcao inicio() {}"),
        (
            "Jogo/Fase1.cena",
            r#"<Cena Nome="Fase1" Largura="320" Altura="200" Formato="1"></Cena>"#,
        ),
    ]);
    let prepared = prepare_programa_with_scene(
        root.path(),
        Path::new("Jogo/Fase1.cena"),
        r#"<Cena Nome="Fase1" Largura="320" Altura="200" Formato="1"></Cena>"#,
    )
    .unwrap()
    .unwrap();

    assert!(!prepared.scene_is_referenced(Path::new("Jogo/Fase1.cena")));
}

#[test]
fn cena_aberta_invalida_retorna_diagnostico_no_buffer_do_editor() {
    let root = fixture(&[
        (
            "a.programa",
            r#"<Programa Nome="J" Formato="1" ProjetoInicial="Jogo"><Projeto Nome="Jogo" Caminho="Jogo/jogo.projeto" /></Programa>"#,
        ),
        (
            "Jogo/jogo.projeto",
            r#"<Projeto Nome="Jogo" Tipo="Jogo" Entrada="principal.fer"><Janela Titulo="J" Largura="320" Altura="200" /></Projeto>"#,
        ),
        ("Jogo/principal.fer", "funcao inicio() {}"),
        (
            "Jogo/Fase1.cena",
            r#"<Cena Nome="Fase1" Largura="320" Altura="200" Formato="1"></Cena>"#,
        ),
    ]);
    let edited_scene = "<Cena Formato=\"1\">";
    let errors = match prepare_programa_with_scene(
        root.path(),
        Path::new("Jogo/Fase1.cena"),
        edited_scene,
    ) {
        Err(errors) => errors,
        Ok(_) => panic!("uma cena inválida não deve iniciar o jogo"),
    };

    assert!(!errors.is_empty());
    assert_ne!(errors[0].code, "programa.scene-override-not-in-game");
    assert_eq!(errors[0].file.as_deref(), Some("Jogo/Fase1.cena"));
    assert_eq!(errors[0].start.line, 1);
    assert_eq!(
        fs::read_to_string(root.path().join("Jogo/Fase1.cena")).unwrap(),
        r#"<Cena Nome="Fase1" Largura="320" Altura="200" Formato="1"></Cena>"#
    );
}

fn codes(root: &Path) -> Vec<String> {
    match prepare_programa(root, None) {
        Ok(_) => Vec::new(),
        Err(diagnostics) => diagnostics.into_iter().map(|d| d.code).collect(),
    }
}

#[test]
fn diagnosticos_de_ligacao_abrem_a_ajuda_de_bibliotecas() {
    let root = fixture(&[
        (
            "a.programa",
            r#"<Programa Nome="A" Formato="1" ProjetoInicial="App"><Projeto Nome="App" Caminho="App/app.projeto" /><Projeto Nome="Dados" Caminho="Dados/dados.projeto" /></Programa>"#,
        ),
        (
            "App/app.projeto",
            r#"<Projeto Nome="App" Tipo="Jogo" Entrada="principal.fer"><Referencia Projeto="Dados" /><Janela Titulo="J" Largura="320" Altura="200" /></Projeto>"#,
        ),
        ("App/principal.fer", "funcao inicio() {}"),
        (
            "Dados/dados.projeto",
            r#"<Projeto Nome="Dados" Tipo="Biblioteca" Finalidade="Logica" />"#,
        ),
        ("Dados/um.fer", "funcao duplicada() {}"),
        ("Dados/dois.fer", "funcao duplicada() {}"),
    ]);
    let Err(errors) = prepare_programa(root.path(), None) else {
        panic!("esperava diagnóstico de ligação");
    };
    let diagnostic = errors
        .iter()
        .find(|diagnostic| diagnostic.code == "ferro.link-duplicate-symbol")
        .expect("símbolo duplicado");
    assert_eq!(diagnostic.help_topic.as_deref(), Some("ferro:bibliotecas"));
}

#[test]
fn modelo_de_jogo_liga_regras_e_sprites_e_compila() {
    let root = TempDir::new().unwrap();
    write_template(
        root.path(),
        &ferro_projeto::project::game_template("Meu Jogo").unwrap(),
    );
    let prepared = prepare_programa(root.path(), None).unwrap().unwrap();
    assert_eq!(
        prepared.game_window(),
        Some(("Meu Jogo".to_owned(), 800, 600))
    );
    let module = ferro_bytecode::compile_ferro(&prepared.analyzed.program).unwrap();
    // As constantes de recurso apontam para os arquivos da biblioteca Sprites,
    // a partir da raiz do programa.
    let paths: Vec<&str> = module.resources.iter().map(|r| r.path.as_str()).collect();
    assert!(
        paths.contains(&"Sprites/recursos/sprites/nave_azul.png"),
        "{paths:?}"
    );
    let entry = root.path().join("Jogo/principal.fer");
    assert!(prepared.runs_initial(&entry));
    // Um arquivo de biblioteca também roda o jogo de partida.
    assert!(prepared.runs_initial(&root.path().join("Regras/regras.fer")));
}

#[test]
fn modelo_jogo_2d_exporta_web_com_assets_e_runtime_sem_rust() {
    let root = TempDir::new().unwrap();
    write_template(
        root.path(),
        &ferro_projeto::project::game_template("Meu Jogo").unwrap(),
    );
    let exported = export_programa_game_web(root.path())
        .unwrap()
        .expect("modelo Jogo 2D deve ser exportável para Web");
    assert!(exported.files.iter().any(|(path, _)| path == "README.md"));
    assert!(
        exported
            .files
            .iter()
            .any(|(path, _)| path == "dist/index.html")
    );
    assert!(
        exported
            .files
            .iter()
            .any(|(path, _)| path == "dist/game-runner.js")
    );
    assert!(
        exported
            .files
            .iter()
            .any(|(path, _)| path == "dist/ferro_wasm.wasm")
    );
    assert!(
        exported
            .files
            .iter()
            .any(|(path, _)| path == "dist/game.json")
    );
    assert!(
        exported
            .files
            .iter()
            .any(|(path, _)| path == "dist/Sprites/recursos/sprites/nave_azul.png")
    );
    assert!(!exported.files.iter().any(|(path, _)| path == "Cargo.toml"));
    assert!(
        !exported
            .files
            .iter()
            .any(|(path, _)| path == "construir-web.sh")
    );
}

#[test]
fn cena_expoe_objetos_tipados_e_recursos_ao_codigo_do_jogo() {
    let root = TempDir::new().unwrap();
    write_template(
        root.path(),
        &ferro_projeto::project::game_template("Meu Jogo").unwrap(),
    );
    fs::write(
        root.path().join("Jogo/Fase1.cena"),
        r#"<Cena Nome="Fase1" Largura="800" Altura="600" Formato="1">
  <Objeto Nome="jogador" Tipo="Imagem" Recurso="nave" X="12" Y="34" Largura="32" Altura="32">
    <Propriedade Nome="vidas" Tipo="inteiro" Valor="3" />
  </Objeto>
  <Objeto Nome="moeda_1" Tipo="Elipse" Lista="moedas" X="20" Y="30" Largura="12" Altura="12">
    <Propriedade Nome="valor" Tipo="inteiro" Valor="1" />
  </Objeto>
  <Objeto Nome="moeda_2" Tipo="Elipse" Lista="moedas" X="40" Y="50" Largura="12" Altura="12">
    <Propriedade Nome="valor" Tipo="inteiro" Valor="1" />
  </Objeto>
  <Objeto Nome="titulo" Tipo="Texto" Texto="Fase 1" X="12" Y="4" Largura="100" Altura="20" />
</Cena>"#,
    )
    .unwrap();
    let entry = root.path().join("Jogo/principal.fer");
    fs::write(
        &entry,
        "funcao inicio() {\n  escreva(Fase1.jogador.x);\n  escreva(Fase1.jogador.vidas);\n  escreva(Fase1.jogador.imagem);\n  seja xs = Fase1.moedas.x;\n  escreva(xs[1]);\n  seja valores = Fase1.moedas.valor;\n  escreva(valores[0]);\n  escreva(Fase1.titulo.texto);\n}\n",
    ).unwrap();
    let prepared = prepare_programa(root.path(), None).unwrap().unwrap();
    let module = ferro_bytecode::compile_ferro(&prepared.analyzed.program).unwrap();
    assert!(
        module
            .resources
            .iter()
            .any(|resource| resource.path == "Sprites/recursos/sprites/nave_azul.png")
    );
}

#[test]
fn o_texto_do_editor_entra_no_lugar_do_arquivo_salvo() {
    let root = TempDir::new().unwrap();
    write_template(
        root.path(),
        &ferro_projeto::project::game_template("Meu Jogo").unwrap(),
    );
    let rules = root.path().join("Regras/regras.fer");
    // Ainda não salvo: um erro de digitação aparece no arquivo certo.
    let broken = "funcao mover(posicao: real) -> real {\n    retorne posicao +;\n}\n";
    let diagnostics = match prepare_programa(root.path(), Some((&rules, broken))) {
        Err(diagnostics) => diagnostics,
        Ok(_) => panic!("o texto do editor deveria falhar"),
    };
    assert!(
        diagnostics
            .iter()
            .any(|d| d.file.as_deref() == Some("Regras/regras.fer")),
        "{diagnostics:?}"
    );
    // Um `.fer` solto na pasta, fora dos projetos, roda sozinho.
    let loose = root.path().join("rascunho.fer");
    fs::write(&loose, "funcao inicio() {}\n").unwrap();
    assert!(
        prepare_programa(root.path(), Some((&loose, "funcao inicio() {}\n")))
            .unwrap()
            .is_none()
    );
}

#[test]
fn acha_o_programa_nas_pastas_de_cima() {
    let root = TempDir::new().unwrap();
    write_template(
        root.path(),
        &ferro_projeto::project::game_template("Meu Jogo").unwrap(),
    );
    let found = programa_root_of(&root.path().join("Sprites/recursos/sprites")).unwrap();
    assert_eq!(found, root.path());
    let alone = TempDir::new().unwrap();
    assert!(programa_root_of(alone.path()).is_none());
}

#[test]
fn coletor_de_estrelas_e_um_programa_com_jogo_regras_e_visual() {
    let root = TempDir::new().unwrap();
    write_template(
        root.path(),
        &ferro_projeto::project::example_template("coletor-de-estrelas", "Coletor").unwrap(),
    );
    let prepared = prepare_programa(root.path(), None).unwrap().unwrap();
    assert_eq!(
        prepared.game_window(),
        Some(("Coletor de estrelas".to_owned(), 640, 480))
    );
    let keys: Vec<&str> = prepared.programa.order.iter().map(String::as_str).collect();
    for key in ["Jogo", "Regras", "Visual"] {
        assert!(keys.contains(&key), "{keys:?}");
    }
    ferro_bytecode::compile_ferro(&prepared.analyzed.program).unwrap();
}

#[test]
fn coletor_de_estrelas_exporta_ciclo_web_estatico() {
    let root = TempDir::new().unwrap();
    write_template(
        root.path(),
        &ferro_projeto::project::example_template("coletor-de-estrelas", "Coletor").unwrap(),
    );
    let exported = export_programa_game_web(root.path())
        .unwrap()
        .expect("Coletor deve implementar o ciclo Web");
    let (_, game_json_bytes) = exported
        .files
        .iter()
        .find(|(path, _)| path == "dist/game.json")
        .expect("dist/game.json gerado");
    let game_json: serde_json::Value = serde_json::from_slice(game_json_bytes).unwrap();
    let fn_names: Vec<&str> = game_json["module"]["functions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["name"].as_str())
        .collect();
    assert!(fn_names.contains(&"iniciar"), "{fn_names:?}");
    assert!(fn_names.contains(&"atualizar"), "{fn_names:?}");
    assert!(fn_names.contains(&"desenhar"), "{fn_names:?}");
}

const PROGRAMA: &str = r#"<Programa Nome="A" Formato="1" ProjetoInicial="Jogo"><Projeto Nome="Jogo" Caminho="Jogo/jogo.projeto" /><Projeto Nome="Regras" Caminho="Regras/regras.projeto" /><Projeto Nome="Visual" Caminho="Visual/visual.projeto" /></Programa>"#;
const JOGO: &str = r#"<Projeto Nome="Jogo" Tipo="Jogo" Entrada="principal.fer"><Referencia Projeto="Regras" /><Referencia Projeto="Visual" /><Janela Titulo="J" Largura="320" Altura="200" Fps="60" /></Projeto>"#;

#[test]
fn biblioteca_de_logica_nao_desenha() {
    let root = fixture(&[
        ("a.programa", PROGRAMA),
        ("Jogo/jogo.projeto", JOGO),
        (
            "Jogo/principal.fer",
            "funcao inicio() { Visual.tela(Regras.dobro(2)); }",
        ),
        (
            "Regras/regras.projeto",
            r#"<Projeto Nome="Regras" Tipo="Biblioteca" Finalidade="Logica" />"#,
        ),
        (
            "Regras/regras.fer",
            "// Graficos só no comentário não conta.\nfuncao dobro(n: inteiro) -> inteiro { retorne n * 2; }",
        ),
        (
            "Visual/visual.projeto",
            r#"<Projeto Nome="Visual" Tipo="Biblioteca" Finalidade="Jogo"><Referencia Projeto="Regras" /></Projeto>"#,
        ),
        (
            "Visual/visual.fer",
            "funcao tela(n: inteiro) { Graficos.limpar(); Graficos.renderizar(); }",
        ),
    ]);
    // A biblioteca de jogo desenha à vontade; a de lógica fica pura.
    assert!(codes(root.path()).is_empty(), "{:?}", codes(root.path()));

    fs::write(
        root.path().join("Regras/regras.fer"),
        "funcao dobro(n: inteiro) -> inteiro { Graficos.limpar(); retorne n * 2; }",
    )
    .unwrap();
    assert!(
        codes(root.path()).contains(&"programa.logic-multimedia".to_owned()),
        "{:?}",
        codes(root.path())
    );
}

#[test]
fn logica_nao_depende_da_biblioteca_de_jogo() {
    let root = fixture(&[
        ("a.programa", PROGRAMA),
        ("Jogo/jogo.projeto", JOGO),
        ("Jogo/principal.fer", "funcao inicio() {}"),
        (
            "Regras/regras.projeto",
            r#"<Projeto Nome="Regras" Tipo="Biblioteca" Finalidade="Logica"><Referencia Projeto="Visual" /></Projeto>"#,
        ),
        ("Regras/regras.fer", "funcao um() -> inteiro { retorne 1; }"),
        (
            "Visual/visual.projeto",
            r#"<Projeto Nome="Visual" Tipo="Biblioteca" Finalidade="Jogo" />"#,
        ),
        ("Visual/visual.fer", "funcao nada() {}"),
    ]);
    assert!(
        codes(root.path()).contains(&"programa.library-reference".to_owned()),
        "{:?}",
        codes(root.path())
    );
}

#[test]
fn resultado_em_varias_funcoes_da_mesma_biblioteca_nao_e_duplicado() {
    let root = fixture(&[
        ("a.programa", PROGRAMA),
        ("Jogo/jogo.projeto", JOGO),
        (
            "Jogo/principal.fer",
            "funcao inicio() { escreva(Visual.cor(1) + Visual.outra(2)); }",
        ),
        (
            "Regras/regras.projeto",
            r#"<Projeto Nome="Regras" Tipo="Biblioteca" Finalidade="Logica" />"#,
        ),
        ("Regras/regras.fer", "funcao um() -> inteiro { retorne 1; }"),
        (
            "Visual/visual.projeto",
            r#"<Projeto Nome="Visual" Tipo="Biblioteca" Finalidade="Jogo" />"#,
        ),
        (
            "Visual/visual.fer",
            "funcao cor(n: inteiro) -> inteiro {\n    escolha Util.sorteia(n, n) {\n        caso Resultado::Ok(v) => {\n            retorne v;\n        }\n        caso Resultado::Erro(_) => {\n            retorne 0;\n        }\n    }\n}\n\
             funcao outra(n: inteiro) -> inteiro {\n    escolha Util.sorteia(n, n) {\n        caso Resultado::Ok(v) => {\n            retorne v;\n        }\n        caso Resultado::Erro(_) => {\n            retorne 0;\n        }\n    }\n}\n",
        ),
    ]);
    assert!(codes(root.path()).is_empty(), "{:?}", codes(root.path()));
}

#[test]
fn novo_programa_com_nome_do_programa_e_do_projeto_liga_e_compila() {
    use ferro_projeto::project::{ProgramaSpec, programa_template, project_key};
    assert_eq!(project_key("Pega Moedas"), "PegaMoedas");
    assert_eq!(project_key("Calculadora Básica"), "CalculadoraBasica");
    assert_eq!(project_key("2048"), "P2048");
    assert_eq!(project_key("Regras"), "RegrasApp");
    for (game, console) in [(false, false), (true, false), (false, true)] {
        for (logic, resources) in [(false, false), (true, false), (false, true), (true, true)] {
            let spec = ProgramaSpec {
                programa_name: "Minha Solução".into(),
                project_name: "Pega Moedas".into(),
                game,
                console,
                logic,
                resources,
            };
            let (template, open_path) = programa_template(&spec).unwrap();
            let root = TempDir::new().unwrap();
            write_template(root.path(), &template);
            assert!(
                root.path().join("minha-solucao.programa").is_file()
                    || root.path().join("Minha Solução.programa").is_file()
                    || template.files[0].path.ends_with(".programa"),
                "{:?}",
                template.files[0].path
            );
            assert!(root.path().join(&open_path).is_file(), "{open_path}");
            assert!(open_path.starts_with("PegaMoedas/"), "{open_path}");
            let prepared = prepare_programa(root.path(), None)
                .unwrap_or_else(|e| {
                    panic!("jogo={game} logica={logic} recursos={resources}: {e:?}")
                })
                .unwrap();
            assert_eq!(prepared.programa.initial, "PegaMoedas");
            assert_eq!(prepared.programa.name, "Minha Solução");
            assert_eq!(prepared.game_window().is_some(), game);
            assert_eq!(prepared.programa.projects.contains_key("Regras"), logic);
            assert_eq!(
                prepared.programa.projects.contains_key("Sprites"),
                resources
            );
            ferro_bytecode::compile_ferro(&prepared.analyzed.program).unwrap();
        }
    }
}

#[test]
fn aplicativo_de_console_liga_com_a_biblioteca_e_nao_usa_multimidia() {
    let root = fixture(&[
        (
            "a.programa",
            r#"<Programa Nome="A" Formato="1" ProjetoInicial="App"><Projeto Nome="App" Caminho="App/app.projeto" /><Projeto Nome="Regras" Caminho="Regras/regras.projeto" /></Programa>"#,
        ),
        (
            "App/app.projeto",
            r#"<Projeto Nome="App" Tipo="Console" Entrada="principal.fer"><Referencia Projeto="Regras" /></Projeto>"#,
        ),
        (
            "App/principal.fer",
            "funcao inicio() { escreva(Regras.dobro(21)); }",
        ),
        // Outro .fer do projeto não entra: só a Entrada, como num jogo.
        ("App/rascunho.fer", "isto não compila"),
        (
            "Regras/regras.projeto",
            r#"<Projeto Nome="Regras" Tipo="Biblioteca" Finalidade="Logica" />"#,
        ),
        (
            "Regras/regras.fer",
            "funcao dobro(n: inteiro) -> inteiro { retorne n * 2; }",
        ),
    ]);
    assert!(codes(root.path()).is_empty(), "{:?}", codes(root.path()));
    let prepared = prepare_programa(root.path(), None).unwrap().unwrap();
    assert!(prepared.game_window().is_none());
    assert!(prepared.runs_initial(&root.path().join("Regras/regras.fer")));

    // Sem `inicio`, a partida não roda.
    fs::write(root.path().join("App/principal.fer"), "funcao outra() {}").unwrap();
    assert!(!codes(root.path()).is_empty());

    // O terminal não tem janela: Graficos fica para os jogos.
    fs::write(
        root.path().join("App/principal.fer"),
        "funcao inicio() { Graficos.limpar(); }",
    )
    .unwrap();
    assert!(
        codes(root.path()).contains(&"programa.console-multimedia".to_owned()),
        "{:?}",
        codes(root.path())
    );

    // A Entrada precisa existir.
    fs::remove_file(root.path().join("App/principal.fer")).unwrap();
    assert!(
        codes(root.path()).contains(&"projeto.missing-entry".to_owned()),
        "{:?}",
        codes(root.path())
    );
}
