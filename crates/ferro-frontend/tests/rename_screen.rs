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

#[test]
fn telas_abrir_com_registro_no_argumento_acha_a_funcao_de_retorno() {
    let source = r#"funcao f(tela: T) -> T {
    Telas.abrir("NovaMateria", Materia { nome: "", meta: 60 }, "materia_criada");
    Telas.abrir("Lista", [1, 2], "volta");
    Telas.abrir("Sobre");
    retorne tela;
}"#;
    assert_eq!(
        ferro_frontend::screen_opens(source),
        [
            ("NovaMateria".to_owned(), Some("materia_criada".to_owned())),
            ("Lista".to_owned(), Some("volta".to_owned())),
            ("Sobre".to_owned(), None),
        ]
    );
}
