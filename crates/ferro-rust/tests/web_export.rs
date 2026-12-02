//! Contrato do ciclo de jogo da exportação WebAssembly.

use ferro_hir::{Diagnostic, Type};
use ferro_rust::validate_web_game_cycle;

const CYCLE: &str = r#"
registro Jogo { x: real }
funcao iniciar() -> Jogo { Jogo { x: 0.0 } }
funcao atualizar(estado: Jogo, delta: real) -> Jogo { estado }
funcao desenhar(estado: Jogo) {}
funcao inicio() {}
"#;

fn program(source: &str) -> ferro_hir::Program {
    ferro_frontend::lower(source).expect("fonte Ferro válida")
}

fn codes(diagnostics: &[Diagnostic]) -> Vec<&'static str> {
    diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect()
}

#[test]
fn aceita_ciclo_com_estado_de_registro_compartilhado() {
    let cycle = validate_web_game_cycle(&program(CYCLE)).expect("ciclo válido");
    assert_eq!(cycle.state_type, Type::Record(cycle.state_record));
    assert_eq!(cycle.initializer_name, "iniciar");
    assert_eq!(cycle.update_name, "atualizar");
    assert_eq!(cycle.draw_name, "desenhar");
}

#[test]
fn rejeita_ciclo_ausente_com_diagnostico_em_portugues() {
    let errors = validate_web_game_cycle(&program("funcao inicio() {}"))
        .expect_err("exportação Web exige ciclo");
    assert!(codes(&errors).contains(&"ferro-rust.web-cycle-missing"));
    assert!(errors.iter().any(|error| error.message.contains("iniciar")));
}

#[test]
fn rejeita_assinaturas_incompativeis_e_tipos_de_estado_diferentes() {
    let source = r#"
registro Jogo { x: real }
registro Outro { x: real }
funcao iniciar() -> Outro { Outro { x: 0.0 } }
funcao atualizar(estado: Jogo, delta: inteiro) -> Jogo { estado }
funcao desenhar(estado: Outro) {}
funcao inicio() {}
"#;
    let errors = validate_web_game_cycle(&program(source))
        .expect_err("assinaturas incompatíveis devem ser rejeitadas");
    assert!(codes(&errors).contains(&"ferro-rust.web-cycle-signature"));
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("delta: real"))
    );
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("mesmo tipo de estado"))
    );
}

#[test]
fn estado_do_ciclo_deve_ser_um_registro_concreto() {
    let source = r#"
funcao iniciar() -> inteiro { 0 }
funcao atualizar(estado: inteiro, delta: real) -> inteiro { estado }
funcao desenhar(estado: inteiro) {}
funcao inicio() {}
"#;
    let errors =
        validate_web_game_cycle(&program(source)).expect_err("estado deve ser registro concreto");
    assert!(codes(&errors).contains(&"ferro-rust.web-cycle-state"));
}

#[test]
fn desenhar_precisa_retornar_vazio() {
    let source = CYCLE.replace(
        "funcao desenhar(estado: Jogo) {}",
        "funcao desenhar(estado: Jogo) -> inteiro { 1 }",
    );
    let errors =
        validate_web_game_cycle(&program(&source)).expect_err("desenhar deve retornar vazio");
    assert!(codes(&errors).contains(&"ferro-rust.web-cycle-signature"));
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("desenhar(estado: Jogo) -> vazio"))
    );
}

#[test]
fn exporta_pacote_com_loader_local_build_wasm_e_recursos_estaticos() {
    let exported = ferro_rust::export_web_game_cargo_project(
        &program(CYCLE),
        &ferro_rust::GameWindow {
            title: "Teste Web".into(),
            width: 320,
            height: 200,
        },
        "teste",
        vec![("Sprites/fundo.png".into(), vec![1, 2, 3])],
    )
    .expect("exportação válida");
    for path in [
        "index.html",
        "gl.js",
        ".cargo/config.toml",
        "construir-web.sh",
        "LICENSE-miniquad-MIT.txt",
        "LICENSE-miniquad-APACHE.txt",
        "LICENSE-macroquad-MIT.txt",
        "LICENSE-macroquad-APACHE.txt",
        "Sprites/fundo.png",
    ] {
        assert!(
            exported.files.iter().any(|(file, _)| file == path),
            "{path}"
        );
    }
    assert!(
        exported
            .files
            .iter()
            .any(|(path, bytes)| path == "construir-web.sh"
                && String::from_utf8_lossy(bytes).contains("wasm32-unknown-unknown"))
    );
    assert!(exported.cargo_toml.contains("miniquad = \"=0.4.11\""));
    assert!(exported.main_rs.contains("include_bytes!"));
    assert!(exported.files.iter().any(|(path, bytes)| {
        path == ".cargo/config.toml"
            && String::from_utf8_lossy(bytes).contains("link-arg=--allow-undefined")
    }));
    assert!(exported.readme_md.contains("servido por HTTP"));
}

#[test]
fn rejeita_operacoes_de_som_que_o_runtime_web_nao_implementa() {
    let source = CYCLE.replace(
        "funcao inicio() {}",
        "funcao inicio() { Sons.liberar_som(0); }",
    );
    let errors = ferro_rust::export_web_game_cargo_project(
        &program(&source),
        &ferro_rust::GameWindow {
            title: "Teste Web".into(),
            width: 320,
            height: 200,
        },
        "teste",
        vec![],
    )
    .expect_err("operação sem runtime Web deve ser rejeitada antes de gerar o pacote");
    assert!(
        errors.iter().any(
            |error| error.message.contains("Web") && error.message.contains("Sons.liberar_som")
        )
    );
}

#[test]
fn web_codegen_aguarda_chamadas_ferro_e_nao_inclui_runtime_nativo() {
    let source = CYCLE.replace(
        "funcao iniciar() -> Jogo { Jogo { x: 0.0 } }",
        "funcao iniciar() -> Jogo { Util.aguarde(1); Jogo { x: 0.0 } }",
    );
    let exported = ferro_rust::export_web_game_cargo_project(
        &program(&source),
        &ferro_rust::GameWindow {
            title: "Teste Web".into(),
            width: 320,
            height: 200,
        },
        "teste",
        vec![],
    )
    .expect("exportação válida");
    assert!(exported.main_rs.contains("async fn pt_iniciar("));
    assert!(
        exported
            .main_rs
            .contains("__ferro_web::aguarde(1_i32).await")
    );
    assert!(exported.main_rs.contains("mq::next_frame().await"));
    assert!(!exported.main_rs.contains("std::thread::spawn"));
    assert!(!exported.main_rs.contains("std::sync::mpsc"));
    assert!(!exported.main_rs.contains("std::sync::Condvar"));
    assert!(!exported.main_rs.contains("std::sync::Mutex"));
}
