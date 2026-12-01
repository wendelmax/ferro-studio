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
fn imagens_gif_fontes_e_posicao_do_som_vao_para_o_runtime() {
    let source = r#"funcao n(r: Resultado<inteiro, cadeia>) -> inteiro {
    escolha r {
        caso Resultado::Ok(v) => { retorne v; }
        caso Resultado::Erro(_) => { retorne -1; }
    }
}

funcao b(r: Resultado<logico, cadeia>) {
    escolha r {
        caso Resultado::Ok(_) => {}
        caso Resultado::Erro(_) => {}
    }
}

funcao inicio() {
    Graficos.iniciar_modo_grafico(verdadeiro);
    seja i = n(Graficos.carregar_imagem("recursos/sprites/nave.gif"));
    seja _t = n(Graficos.transformar_imagem(i, verdadeiro, falso, 90, 0));
    seja _p = n(Graficos.transformar_porcao_imagem(i, 0, 0, 8, 8, falso, verdadeiro, 0, 0));
    seja _r = n(Graficos.redimensionar_imagem(i, 64, 0, verdadeiro));
    seja _c = n(Graficos.obter_cor_pixel(i, 1, 1));
    seja _f = n(Graficos.renderizar_imagem(32, 32));
    b(Graficos.salvar_imagem(i, "saida/nave.png"));
    Graficos.proximo_frame_gif(i);
    seja _q = n(Graficos.obter_numero_quadros_gif(i));
    seja _a = n(Graficos.obter_numero_quadro_atual_gif(i));
    seja _v = n(Graficos.obter_intervalo_gif(i));
    seja _o = n(Graficos.obter_quadro_gif(i, 0));
    b(Graficos.definir_quadro_gif(i, 0));
    b(Graficos.carregar_fonte("fontes/minha.ttf"));
    seja s = n(Sons.carregar_som("recursos/sons/musica.wav"));
    Sons.pausar_som(s);
    seja _m = Sons.obter_tamanho_musica(s) + Sons.obter_posicao_atual_musica(s);
    b(Sons.definir_posicao_atual_musica(s, 500));
    seja _w = Sons.obter_volume_reproducao(s);
}
"#;
    let project = export_ferro_rs_cargo_project(source, "tudo").unwrap();
    let main = &project.main_rs;
    for call in [
        "__ferro_jogo::transformar_imagem(pt_i, true, false, 90_i32, 0_i32)",
        "__ferro_jogo::transformar_porcao_imagem(pt_i, 0_i32, 0_i32, 8_i32, 8_i32, false, true, 0_i32, 0_i32)",
        "__ferro_jogo::redimensionar_imagem(pt_i, 64_i32, 0_i32, true)",
        "__ferro_jogo::obter_cor_pixel(pt_i, 1_i32, 1_i32)",
        "__ferro_jogo::renderizar_imagem(32_i32, 32_i32)",
        "__ferro_jogo::salvar_imagem(pt_i, ",
        "__ferro_jogo::proximo_frame_gif(pt_i)",
        "__ferro_jogo::obter_quadro_gif(pt_i, 0_i32)",
        "__ferro_jogo::definir_quadro_gif(pt_i, 0_i32)",
        "__ferro_jogo::carregar_fonte(",
        "__ferro_jogo::pausar_som(pt_s)",
        "__ferro_jogo::obter_tamanho_musica(pt_s)",
        "__ferro_jogo::obter_posicao_atual_musica(pt_s)",
        "__ferro_jogo::definir_posicao_atual_musica(pt_s, 500_i32)",
        "__ferro_jogo::obter_volume_reproducao(pt_s)",
    ] {
        assert!(main.contains(call), "falta {call}");
    }
    // O runtime decodifica GIF e salva PNG pelo crate `image`.
    assert!(
        project.cargo_toml.contains("image = {"),
        "{}",
        project.cargo_toml
    );
    assert!(
        project.cargo_toml.contains("\"gif\""),
        "{}",
        project.cargo_toml
    );
    assert!(main.contains("fn renderizar_imagem("), "{main}");
}

#[test]
fn fontes_carregadas_com_texto_literal_vao_junto_na_exportacao() {
    let source = "Graficos.carregar_fonte(\"fontes/minha.ttf\");\nGraficos.carregar_fonte( \"fontes/outra.otf\" );\nGraficos.carregar_fonte(caminho);\nGraficos.carregar_fonte(\"fontes/minha.ttf\");";
    assert_eq!(
        ferro_rust::game_font_literals(source),
        ["fontes/minha.ttf", "fontes/outra.otf"]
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
