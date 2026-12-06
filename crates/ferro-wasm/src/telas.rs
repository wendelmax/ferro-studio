//! Telas no playground (ADR 0018 e 0021): a mesma execução da IDE
//! ([`ScreenSessions`], de `ferro-service`), com as janelas guardadas por
//! número de sessão. O `Telas.abrir` fica pendente na sessão até o host
//! passar o `.design` e o código da outra tela; fechar a tela de cima entrega
//! a resposta à de baixo.

use std::cell::RefCell;

use ferro_service::{ScreenEvent, ScreenSessions};
use serde_json::json;

thread_local! {
    static STORE: RefCell<ScreenSessions> = RefCell::new(ScreenSessions::default());
}

fn with<R>(action: impl FnOnce(&mut ScreenSessions) -> R) -> R {
    STORE.with(|store| action(&mut store.borrow_mut()))
}

/// Inicia uma tela: `{ ok, session, tree, step }`.
pub fn start(design: &str, code: &str) -> String {
    with(|store| store.start(design, code)).to_string()
}

/// Um evento da tela: `{ ok, step }`. Em erro, a tela continua como estava.
pub fn dispatch(id: u32, event: &str) -> String {
    let event: ScreenEvent = match serde_json::from_str(event) {
        Ok(event) => event,
        Err(problem) => {
            return json!({ "ok": false, "error": format!("Evento inválido: {problem}") })
                .to_string();
        }
    };
    with(|store| store.dispatch(id, &event)).to_string()
}

/// Abre a tela pedida pelo último `Telas.abrir` da sessão `parent`, com o
/// `.design` e o código dela: `{ ok, session, tree, step }`.
pub fn open(parent: u32, design: &str, code: &str) -> String {
    with(|store| store.open(parent, design, code)).to_string()
}

/// Fecha a tela (`Telas.concluir` com `accept`, `Telas.fechar` ou o botão de
/// fechar). Quem a abriu recebe a resposta: `{ ok, session, step }` da tela
/// de baixo, ou `{ ok, session: null }` quando era a janela inicial.
pub fn close(id: u32, accept: bool) -> String {
    with(|store| store.close(id, accept)).to_string()
}

/// Encerra todas as telas (uma execução nova).
pub fn reset() {
    with(ScreenSessions::reset);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value as Json;

    const PRINCIPAL: &str = r#"<Janela Nome="Principal" Titulo="Contas" Largura="300" Altura="200" Dados="Conta">
    <Rotulo Nome="lblNome" Texto="{dados.nome}" X="8" Y="8" />
    <Botao Nome="btnEditar" Texto="Editar" X="8" Y="40" AoClicar="editar" />
</Janela>"#;
    const PRINCIPAL_CODE: &str = r#"registro Conta { nome: cadeia }
funcao editar(tela: Principal) -> Principal {
    Telas.abrir("Editar", tela.dados, "voltou");
    retorne tela;
}
funcao voltou(tela: Principal, resposta: Opcao<Conta>) -> Principal {
    seja mutavel t: Principal = tela;
    escolha resposta {
        caso Opcao::Algum(conta) => { t.dados = conta; }
        caso Opcao::Nenhum => { }
    }
    retorne t;
}"#;
    const EDITAR: &str = r#"<Janela Nome="Editar" Titulo="Editar" Largura="200" Altura="100" Dados="Conta">
    <CaixaTexto Nome="txt" Texto="{dados.nome}" X="8" Y="8" />
    <Botao Nome="btnOk" Texto="OK" X="8" Y="40" AoClicar="ok" />
</Janela>"#;
    const EDITAR_CODE: &str = r#"registro Conta { nome: cadeia }
funcao ok(tela: Editar) -> Editar {
    Telas.concluir();
    retorne tela;
}"#;

    fn parse(text: String) -> Json {
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn abre_outra_tela_e_recebe_a_resposta() {
        reset();
        let started = parse(start(PRINCIPAL, PRINCIPAL_CODE));
        assert_eq!(started["ok"], true, "{started}");
        assert_eq!(started["tree"]["tag"], "Janela");
        let main = started["session"].as_u64().unwrap() as u32;
        let step = parse(dispatch(
            main,
            r#"{"control":"btnEditar","event":"AoClicar"}"#,
        ));
        assert_eq!(step["step"]["open"]["screen"], "Editar", "{step}");
        let child = parse(open(main, EDITAR, EDITAR_CODE));
        let child_id = child["session"].as_u64().unwrap() as u32;
        parse(dispatch(
            child_id,
            r#"{"control":"txt","event":"AoAlterar","value":"Ana"}"#,
        ));
        let done = parse(dispatch(
            child_id,
            r#"{"control":"btnOk","event":"AoClicar"}"#,
        ));
        assert_eq!(done["step"]["close"], true);
        let back = parse(close(child_id, true));
        assert_eq!(back["session"], main);
        assert_eq!(
            back["step"]["snapshot"]["controles"]["lblNome"]["texto"],
            "Ana"
        );
        assert_eq!(parse(close(main, false))["session"], Json::Null);
        assert_eq!(parse(dispatch(main, "{}"))["ok"], false);
    }

    #[test]
    fn erros_explicam() {
        reset();
        assert!(parse(start("<Janela", ""))["error"].as_str().is_some());
        let started = parse(start(PRINCIPAL, PRINCIPAL_CODE));
        let main = started["session"].as_u64().unwrap() as u32;
        let error = parse(open(main, EDITAR, EDITAR_CODE));
        assert!(
            error["error"].as_str().unwrap().contains("não pediu"),
            "{error}"
        );
    }
}
