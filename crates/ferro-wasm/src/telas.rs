//! Telas no playground (ADR 0018 e 0021): a mesma execução da IDE
//! ([`ScreenRun`]), com as janelas guardadas por número de sessão. O
//! `Telas.abrir` fica pendente na sessão até o host passar o `.design` e o
//! código da outra tela; fechar a tela de cima entrega a resposta à de baixo.

use std::cell::RefCell;
use std::collections::HashMap;

use ferro_service::{ScreenEvent, ScreenOpen, ScreenRun, ScreenStep};
use serde_json::{Value as Json, json};

struct Session {
    run: ScreenRun,
    /// Quem abriu esta tela, e o pedido.
    opener: Option<(u32, ScreenOpen)>,
    /// `Telas.abrir` do último passo, à espera das fontes da outra tela.
    pending: Option<ScreenOpen>,
}

#[derive(Default)]
struct Store {
    next: u32,
    sessions: HashMap<u32, Session>,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

const MAX_SESSIONS: usize = 32;

fn error(message: impl Into<String>) -> String {
    json!({ "ok": false, "error": message.into() }).to_string()
}

fn insert(
    run: ScreenRun,
    opener: Option<(u32, ScreenOpen)>,
    step: &ScreenStep,
) -> Result<u32, String> {
    STORE.with(|store| {
        let mut store = store.borrow_mut();
        if store.sessions.len() >= MAX_SESSIONS {
            return Err("Telas demais abertas ao mesmo tempo.".to_owned());
        }
        store.next = store.next.wrapping_add(1).max(1);
        let id = store.next;
        store.sessions.insert(
            id,
            Session {
                run,
                opener,
                pending: step.open.clone(),
            },
        );
        Ok(id)
    })
}

fn opened(id: u32, design: &str, step: &ScreenStep) -> String {
    json!({
        "ok": true,
        "session": id,
        "tree": ferro_service::design_tree(design),
        "step": step,
    })
    .to_string()
}

/// Inicia uma tela: `{ ok, session, tree, step }`.
pub fn start(design: &str, code: &str) -> String {
    match ScreenRun::start(design, code) {
        Ok((run, step)) => match insert(run, None, &step) {
            Ok(id) => opened(id, design, &step),
            Err(message) => error(message),
        },
        Err(problem) => error(problem.to_string()),
    }
}

/// Um evento da tela: `{ ok, step }`. Em erro, a tela continua como estava.
pub fn dispatch(id: u32, event: &str) -> String {
    let event: ScreenEvent = match serde_json::from_str(event) {
        Ok(event) => event,
        Err(problem) => return error(format!("Evento inválido: {problem}")),
    };
    STORE.with(|store| {
        let mut store = store.borrow_mut();
        let Some(session) = store.sessions.get_mut(&id) else {
            return error("A execução desta tela já terminou.");
        };
        match session.run.dispatch(&event) {
            Ok(step) => {
                session.pending = step.open.clone();
                json!({ "ok": true, "step": step }).to_string()
            }
            Err(message) => error(message),
        }
    })
}

/// Abre a tela pedida pelo último `Telas.abrir` da sessão `parent`, com o
/// `.design` e o código dela: `{ ok, session, tree, step }`.
pub fn open(parent: u32, design: &str, code: &str) -> String {
    let started = STORE.with(|store| {
        let mut store = store.borrow_mut();
        let Some(session) = store.sessions.get_mut(&parent) else {
            return Err("A execução desta tela já terminou.".to_owned());
        };
        let Some(request) = session.pending.take() else {
            return Err("Esta tela não pediu para abrir outra.".to_owned());
        };
        session
            .run
            .open(&request, design, code)
            .map(|(run, step)| (run, step, request))
            .map_err(|problem| problem.to_string())
    });
    match started {
        Ok((run, step, request)) => match insert(run, Some((parent, request)), &step) {
            Ok(id) => opened(id, design, &step),
            Err(message) => error(message),
        },
        Err(message) => error(message),
    }
}

/// Fecha a tela (`Telas.concluir` com `accept`, `Telas.fechar` ou o botão de
/// fechar). Quem a abriu recebe a resposta: `{ ok, session, step }` da tela
/// de baixo, ou `{ ok, session: null }` quando era a janela inicial.
pub fn close(id: u32, accept: bool) -> String {
    STORE.with(|store| {
        let mut store = store.borrow_mut();
        let Some(session) = store.sessions.remove(&id) else {
            return json!({ "ok": true, "session": Json::Null }).to_string();
        };
        let Some((parent, request)) = session.opener else {
            return json!({ "ok": true, "session": Json::Null }).to_string();
        };
        let answer = if accept { session.run.data() } else { None };
        let Some(below) = store.sessions.get_mut(&parent) else {
            return json!({ "ok": true, "session": Json::Null }).to_string();
        };
        match below.run.resume(&request, answer) {
            Ok(step) => {
                below.pending = step.open.clone();
                json!({ "ok": true, "session": parent, "step": step }).to_string()
            }
            Err(message) => json!({ "ok": false, "session": parent, "error": message }).to_string(),
        }
    })
}

/// Encerra todas as telas (uma execução nova).
pub fn reset() {
    STORE.with(|store| store.borrow_mut().sessions.clear());
}

#[cfg(test)]
mod tests {
    use super::*;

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
