//! Jogos exportados para Rust com Macroquad.

use ferro_rust::{
    GameWindow, export_ferro_rs_cargo_project, export_game_cargo_project, is_game_source,
};

const JOGO: &str = r#"funcao inicio() {
    Graficos.iniciar_modo_grafico(verdadeiro);
    Graficos.definir_dimensoes_janela(320, 200);
    Graficos.definir_titulo_janela("Meu jogo");
    seja xs: vetor<inteiro> = [0, 10, 5];
    seja ys: vetor<inteiro> = [0, 0, 8];
    enquanto (!Teclado.tecla_pressionada(Teclado.TECLA_ESC)) {
        Graficos.definir_cor(Graficos.COR_PRETO);
        Graficos.limpar();
        escolha Graficos.desenhar_poligono(xs, ys, verdadeiro) {
            caso Resultado::Ok(_) => {}
            caso Resultado::Erro(_) => {}
        }
        Graficos.desenhar_texto(10, 10, "Pontos");
        Graficos.renderizar();
        Util.aguarde(16);
    }
}
"#;

#[test]
fn um_programa_com_graficos_vira_jogo_macroquad() {
    assert!(is_game_source(JOGO));
    let project = export_ferro_rs_cargo_project(JOGO, "meu-jogo").unwrap();
    assert!(
        project.cargo_toml.contains("macroquad"),
        "{}",
        project.cargo_toml
    );
    assert!(
        project.cargo_toml.contains("fontdue"),
        "{}",
        project.cargo_toml
    );
    let main = &project.main_rs;
    // `inicio` roda numa thread; o `main` é o laço do Macroquad, com a janela
    // pedida pelo programa.
    assert!(main.contains("fn __ferro_inicio()"), "{main}");
    assert!(
        main.contains("#[macroquad::main(__ferro_janela)]"),
        "{main}"
    );
    assert!(main.contains("window_title: \"Meu jogo\""), "{main}");
    assert!(main.contains("window_width: 320"), "{main}");
    assert!(main.contains("sample_count: 4"), "{main}");
    // As chamadas vão para o runtime, com os vetores copiados.
    assert!(
        main.contains("__ferro_jogo::desenhar_poligono((pt_xs).clone(), (pt_ys).clone(), true)"),
        "{main}"
    );
    assert!(main.contains("__ferro_jogo::renderizar()"), "{main}");
    // As fontes da VM vão junto, para o texto sair igual.
    let paths: Vec<&str> = project.files.iter().map(|(p, _)| p.as_str()).collect();
    assert!(
        paths.contains(&"fontes/LiberationSans-Regular.ttf"),
        "{paths:?}"
    );
    assert!(
        paths.contains(&"fontes/LiberationSans-BoldItalic.ttf"),
        "{paths:?}"
    );
}

#[test]
fn um_programa_de_console_continua_sem_dependencias() {
    let source = "funcao inicio() {\n    escreva(\"oi\");\n}\n";
    assert!(!is_game_source(source));
    let project = export_ferro_rs_cargo_project(source, "ola").unwrap();
    assert!(
        !project.cargo_toml.contains("[dependencies]"),
        "{}",
        project.cargo_toml
    );
    assert!(project.main_rs.contains("fn main()"));
    assert!(project.files.is_empty());
}

#[test]
fn funcao_de_jogo_que_falta_tem_mensagem_clara() {
    let source = "funcao inicio() {\n    Graficos.iniciar_modo_grafico(verdadeiro);\n    seja _ = Graficos.renderizar_imagem(4, 4);\n}\n";
    let errors = export_ferro_rs_cargo_project(source, "x").unwrap_err();
    assert!(
        errors[0]
            .message
            .contains("jogos ainda não traz `Graficos.renderizar_imagem`"),
        "{}",
        errors[0].message
    );
}

#[test]
fn programa_ligado_leva_recursos_e_nomes_das_bibliotecas() {
    // Uma função de biblioteca chega do ligador com o nome do projeto.
    let regras = ferro_frontend::lower_with(
        "funcao nome(i: inteiro) -> cadeia {\n    seja nomes: vetor<cadeia> = [\"Sol\", \"Vega\"];\n    retorne nomes[i];\n}\n",
        &ferro_frontend::LowerOptions {
            require_entry: false,
            ..Default::default()
        },
    )
    .unwrap();
    let main = ferro_frontend::lower_with(
        "funcao inicio() {\n    Graficos.iniciar_modo_grafico(verdadeiro);\n    Graficos.desenhar_texto(0, 0, Regras.nome(1));\n    Graficos.renderizar();\n}\n",
        &ferro_frontend::LowerOptions {
            namespaces: vec![ferro_frontend::Namespace {
                name: "Regras".into(),
                functions: ferro_frontend::declared_functions(
                    "funcao nome(i: inteiro) -> cadeia {\n    retorne \"\";\n}\n",
                ),
                constants: Vec::new(),
                types: Vec::new(),
            }],
            ..Default::default()
        },
    )
    .unwrap();
    let program = ferro_hir::link(&[("Regras".to_owned(), regras)], main).unwrap();
    let window = GameWindow {
        title: "Estrelas".into(),
        width: 640,
        height: 480,
    };
    let project = export_game_cargo_project(
        &program,
        &window,
        "Estrelas",
        vec![("Sprites/recursos/nave.png".into(), vec![1, 2, 3])],
    )
    .unwrap();
    assert!(
        project.main_rs.contains("fn pt_nome("),
        "{}",
        project.main_rs
    );
    // No programa ligado pelo ferro-service, a função vem qualificada pelo
    // projeto: o ponto não pode ir para o nome Rust.
    assert_eq!(ferro_rust::rust_name("Regras.nome"), "pt_Regras__nome");
    // `retorne nomes[i]` copia o texto em vez de movê-lo para fora do vetor.
    assert!(
        project.main_rs.contains("return __ferro_string((pt_nomes["),
        "{}",
        project.main_rs
    );
    assert!(project.main_rs.contains("window_title: \"Estrelas\""));
    assert!(
        project
            .files
            .iter()
            .any(|(path, bytes)| path == "Sprites/recursos/nave.png" && bytes == &[1, 2, 3])
    );
}
