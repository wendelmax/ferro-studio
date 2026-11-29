//! Renomear uma tela troca o tipo da janela e o nome em `Telas.abrir`.

#[test]
fn troca_o_tipo_da_janela_e_o_nome_em_telas_abrir() {
    let source = r#"// Tela Antiga: o comentário fica.
funcao btn_clicar(tela: Antiga) -> Antiga {
    seja mutavel t: Antiga = tela;
    t.Antiga = "Antiga";
    Telas.abrir("Antiga", t.dados, "volta");
    Telas.abrir("Outra");
    retorne t;
}
"#;
    let renamed = ferro_frontend::rename_screen(source, "Antiga", "Nova");
    assert_eq!(
        renamed,
        r#"// Tela Antiga: o comentário fica.
funcao btn_clicar(tela: Nova) -> Nova {
    seja mutavel t: Nova = tela;
    t.Antiga = "Antiga";
    Telas.abrir("Nova", t.dados, "volta");
    Telas.abrir("Outra");
    retorne t;
}
"#
    );
    assert_eq!(
        ferro_frontend::rename_screen("AntigaX", "Antiga", "Nova"),
        "AntigaX"
    );
}
