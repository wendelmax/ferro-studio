//! A prévia Rust do modo Ponte para o código de uma tela: os tipos da janela
//! vêm do `.design`, e `Telas`, `Dialogo` e os outros serviços das telas são
//! aceitos.

fn exemplo(id: &str, arquivo: &str) -> String {
    let template = ferro_projeto::project::example_template(id, "Exemplo").unwrap();
    template
        .files
        .iter()
        .find(|file| file.path.ends_with(arquivo))
        .unwrap()
        .content
        .clone()
}

#[test]
fn sem_a_tela_o_codigo_da_tela_nao_traduz() {
    let code = exemplo("contador", "JanelaPrincipal.fer");
    assert!(ferro_service::export_ferro_rs(&code).code.is_none());
}

#[test]
fn com_a_tela_o_codigo_da_tela_vira_rust() {
    let code = exemplo("contador", "JanelaPrincipal.fer");
    let design = exemplo("contador", "JanelaPrincipal.design");
    let export = ferro_service::export_code_behind(&code, &design);
    assert!(export.diagnostic.is_none(), "{:?}", export.diagnostic);
    let rust = export.code.unwrap();
    assert!(
        rust.contains("fn pt_btnInc_clicar(pt_tela: pt_JanelaPrincipal) -> pt_JanelaPrincipal"),
        "{rust}"
    );
    assert!(!export.source_map.is_empty());
}

#[test]
fn telas_abrir_e_aceito_na_previa() {
    let code = exemplo("estudos", "JanelaPrincipal.tela/JanelaPrincipal.fer");
    let design = exemplo("estudos", "JanelaPrincipal.tela/JanelaPrincipal.design");
    let export = ferro_service::export_code_behind(&code, &design);
    assert!(export.diagnostic.is_none(), "{:?}", export.diagnostic);
    assert!(
        export
            .code
            .unwrap()
            .contains("__ferro_telas::abrir(\"NovaMateria\"")
    );
}
