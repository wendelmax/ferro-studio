//! Exportação de um projeto com várias telas (ADR 0018, Emenda 5).

use ferro_rust::{ScreenCargoProject, export_project_cargo_project, export_screen_cargo_project};

const PRINCIPAL: &str = r#"<Janela Nome="Principal" Titulo="Contas" Largura="300" Altura="200" Dados="Conta">
    <Rotulo Nome="lblNome" Texto="{dados.nome}" X="8" Y="8" />
    <Botao Nome="btnEditar" Texto="Editar" X="8" Y="40" AoClicar="btnEditar_clicar" />
    <Botao Nome="btnSobre" Texto="Sobre" X="8" Y="80" AoClicar="btnSobre_clicar" />
</Janela>
"#;

const PRINCIPAL_CODE: &str = r#"registro Conta {
    nome: cadeia,
    saldo: real
}

funcao btnEditar_clicar(tela: Principal) -> Principal {
    Telas.abrir("EditarConta", tela.dados, "edicao_terminou");
    retorne tela;
}

funcao btnSobre_clicar(tela: Principal) -> Principal {
    Telas.abrir("Sobre");
    retorne tela;
}

funcao edicao_terminou(tela: Principal, resposta: Opcao<Conta>) -> Principal {
    seja mutavel t: Principal = tela;
    escolha resposta {
        caso Opcao::Algum(conta) => { t.dados = conta; }
        caso Opcao::Nenhum => { t.dados.nome = "(cancelado)"; }
    }
    retorne t;
}
"#;

const EDITAR: &str = r#"<Janela Nome="EditarConta" Titulo="Editar" Largura="240" Altura="120" Dados="Conta">
    <CaixaTexto Nome="txtNome" Texto="{dados.nome}" X="8" Y="8" />
    <Botao Nome="btnSalvar" Texto="Salvar" X="8" Y="40" AoClicar="btnSalvar_clicar" />
    <Botao Nome="btnCancelar" Texto="Cancelar" X="96" Y="40" AoClicar="btnCancelar_clicar" />
</Janela>
"#;

const EDITAR_CODE: &str = r#"registro Conta {
    nome: cadeia,
    saldo: real
}

funcao btnSalvar_clicar(tela: EditarConta) -> EditarConta {
    Telas.concluir();
    retorne tela;
}

funcao btnCancelar_clicar(tela: EditarConta) -> EditarConta {
    Telas.fechar();
    retorne tela;
}
"#;

const SOBRE: &str = r#"<Janela Nome="Sobre" Titulo="Sobre" Largura="200" Altura="100">
    <Rotulo Nome="lbl" Texto="Feito com Ferro" X="8" Y="8" />
</Janela>
"#;

fn file<'a>(project: &'a ScreenCargoProject, path: &str) -> &'a str {
    &project
        .files
        .iter()
        .find(|(name, _)| name == path)
        .unwrap_or_else(|| panic!("falta {path}"))
        .1
}

fn project() -> ScreenCargoProject {
    export_project_cargo_project(
        &[
            (EDITAR, EDITAR_CODE),
            (PRINCIPAL, PRINCIPAL_CODE),
            (SOBRE, ""),
        ],
        Some("Principal"),
        "Contas",
    )
    .unwrap()
}

#[test]
fn cada_tela_vira_um_modulo_e_um_componente() {
    let project = project();
    let app = file(&project, "ui/app.slint");
    assert!(
        app.contains("export { Conta } from \"dados.slint\";"),
        "{app}"
    );
    assert!(
        app.contains("export { Principal } from \"Principal.slint\";"),
        "{app}"
    );
    assert!(file(&project, "build.rs").contains("ui/app.slint"));
    let dados = file(&project, "ui/dados.slint");
    assert_eq!(dados.matches("export struct Conta").count(), 1, "{dados}");
    let principal = file(&project, "ui/Principal.slint");
    assert!(
        principal.contains("import { Conta } from \"dados.slint\";"),
        "{principal}"
    );
    assert!(!principal.contains("export struct"), "{principal}");

    let main = file(&project, "src/main.rs");
    for module in [
        "mod tela_Principal {",
        "mod tela_EditarConta {",
        "mod tela_Sobre {",
    ] {
        assert!(main.contains(module), "{module}\n{main}");
    }
    assert!(
        main.contains("tela_Principal::mostrar(None, None)?;"),
        "{main}"
    );
    assert!(
        main.contains("__ferro_telas::abrir(\"EditarConta\", Some(Box::new(("),
        "{main}"
    );
    assert!(
        main.contains("\"EditarConta\" => crate::tela_EditarConta::mostrar("),
        "{main}"
    );
    assert!(
        main.contains("\"Sobre\" => crate::tela_Sobre::mostrar(None, ao_fechar)"),
        "{main}"
    );
    assert!(main.contains("\"edicao_terminou\" => {"), "{main}");
    assert!(main.contains("__ferro_telas::concluir()"), "{main}");
    assert_eq!(main.matches("fn main()").count(), 1, "{main}");
    if let Ok(dir) = std::env::var("FERRO_EXPORTAR_EM") {
        let base = std::path::Path::new(&dir).join("telas");
        for (path, content) in &project.files {
            let target = base.join(path);
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(target, content).unwrap();
        }
    }
}

#[test]
fn ligacoes_entre_telas_conferidas_na_exportacao() {
    let missing =
        export_project_cargo_project(&[(PRINCIPAL, PRINCIPAL_CODE)], None, "x").unwrap_err();
    assert!(missing.contains("não tem essa tela"), "{missing}");

    let other = EDITAR_CODE.replace("saldo: real", "saldo: inteiro");
    let error = export_project_cargo_project(
        &[(PRINCIPAL, PRINCIPAL_CODE), (EDITAR, &other), (SOBRE, "")],
        None,
        "x",
    )
    .unwrap_err();
    assert!(
        error.contains("Conta{nome:cadeia,saldo:inteiro}"),
        "{error}"
    );

    let error = export_project_cargo_project(&[(SOBRE, ""), (SOBRE, "")], None, "x").unwrap_err();
    assert!(error.contains("Duas telas"), "{error}");
    let error = export_project_cargo_project(&[(SOBRE, "")], Some("Outra"), "x").unwrap_err();
    assert!(error.contains("janela inicial"), "{error}");
}

#[test]
fn tela_sozinha_com_telas_usa_o_projeto() {
    let code = "funcao sair(tela: Sobre) -> Sobre {\n    Telas.fechar();\n    retorne tela;\n}\n";
    let design = SOBRE.replace(
        "<Janela Nome=\"Sobre\"",
        "<Janela Nome=\"Sobre\" AoAbrir=\"sair\"",
    );
    let project = export_screen_cargo_project(&design, code, "sobre").unwrap();
    assert!(file(&project, "src/main.rs").contains("mod tela_Sobre {"));
}
