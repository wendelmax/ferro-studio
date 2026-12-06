//! Telas conduzidas por quem desenha as janelas (o playground e o canvas da
//! IDE): a mesma execução de [`ScreenRun`], com as janelas guardadas por
//! número de sessão. O `Telas.abrir` fica pendente na sessão até o host
//! passar o `.design` e o código da outra tela; fechar a tela de cima entrega
//! a resposta à de baixo.
//!
//! As respostas são JSON no formato que os dois hosts usam:
//! `{ ok, session, tree, step }`, `{ ok, step }` ou `{ ok: false, error }`.

use std::collections::HashMap;

use serde_json::{Value as Json, json};

use crate::{ScreenEvent, ScreenOpen, ScreenRun, ScreenStep};

struct Session {
    run: ScreenRun,
    /// Quem abriu esta tela, e o pedido.
    opener: Option<(u32, ScreenOpen)>,
    /// `Telas.abrir` do último passo, à espera das fontes da outra tela.
    pending: Option<ScreenOpen>,
}

#[derive(Debug, thiserror::Error)]
enum SessionInsertError {
    #[error("Telas demais abertas ao mesmo tempo.")]
    TooManySessions,
}

/// As telas abertas de uma execução, por número de sessão.
#[derive(Default)]
pub struct ScreenSessions {
    next: u32,
    sessions: HashMap<u32, Session>,
}

const MAX_SESSIONS: usize = 32;

fn error(message: impl Into<String>) -> Json {
    json!({ "ok": false, "error": message.into() })
}

fn opened(id: u32, design: &str, step: &ScreenStep) -> Json {
    json!({
        "ok": true,
        "session": id,
        "tree": crate::design_tree(design),
        "step": step,
    })
}

impl ScreenSessions {
    fn insert(
        &mut self,
        run: ScreenRun,
        opener: Option<(u32, ScreenOpen)>,
        step: &ScreenStep,
    ) -> Result<u32, SessionInsertError> {
        if self.sessions.len() >= MAX_SESSIONS {
            return Err(SessionInsertError::TooManySessions);
        }
        self.next = self.next.wrapping_add(1).max(1);
        let id = self.next;
        self.sessions.insert(
            id,
            Session {
                run,
                opener,
                pending: step.open.clone(),
            },
        );
        Ok(id)
    }

    /// Inicia uma tela: `{ ok, session, tree, step }`.
    pub fn start(&mut self, design: &str, code: &str) -> Json {
        self.start_with(design, code, |_| {})
    }

    /// Como [`Self::start`], ajustando a execução (permissões e pasta do
    /// projeto) antes de guardá-la. As telas abertas por ela herdam o ajuste.
    pub fn start_with(
        &mut self,
        design: &str,
        code: &str,
        configure: impl FnOnce(&mut ScreenRun),
    ) -> Json {
        match ScreenRun::start(design, code) {
            Ok((mut run, step)) => {
                configure(&mut run);
                match self.insert(run, None, &step) {
                    Ok(id) => opened(id, design, &step),
                    Err(problem) => error(problem.to_string()),
                }
            }
            Err(problem) => error(problem.to_string()),
        }
    }

    /// Um evento da tela: `{ ok, step }`. Em erro, a tela continua como estava.
    pub fn dispatch(&mut self, id: u32, event: &ScreenEvent) -> Json {
        let Some(session) = self.sessions.get_mut(&id) else {
            return error("A execução desta tela já terminou.");
        };
        match session.run.dispatch(event) {
            Ok(step) => {
                session.pending = step.open.clone();
                json!({ "ok": true, "step": step })
            }
            Err(problem) => error(problem.to_string()),
        }
    }

    /// Abre a tela pedida pelo último `Telas.abrir` da sessão `parent`, com o
    /// `.design` e o código dela: `{ ok, session, tree, step }`.
    pub fn open(&mut self, parent: u32, design: &str, code: &str) -> Json {
        let Some(session) = self.sessions.get_mut(&parent) else {
            return error("A execução desta tela já terminou.");
        };
        let Some(request) = session.pending.take() else {
            return error("Esta tela não pediu para abrir outra.");
        };
        match session.run.open(&request, design, code) {
            Ok((run, step)) => match self.insert(run, Some((parent, request)), &step) {
                Ok(id) => opened(id, design, &step),
                Err(problem) => error(problem.to_string()),
            },
            Err(problem) => error(problem.to_string()),
        }
    }

    /// Fecha a tela (`Telas.concluir` com `accept`, `Telas.fechar` ou o botão
    /// de fechar). Quem a abriu recebe a resposta: `{ ok, session, step }` da
    /// tela de baixo, ou `{ ok, session: null }` quando era a janela inicial.
    pub fn close(&mut self, id: u32, accept: bool) -> Json {
        let Some(session) = self.sessions.remove(&id) else {
            return json!({ "ok": true, "session": Json::Null });
        };
        let Some((parent, request)) = session.opener else {
            return json!({ "ok": true, "session": Json::Null });
        };
        let answer = if accept { session.run.data() } else { None };
        let Some(below) = self.sessions.get_mut(&parent) else {
            return json!({ "ok": true, "session": Json::Null });
        };
        match below.run.resume(&request, answer) {
            Ok(step) => {
                below.pending = step.open.clone();
                json!({ "ok": true, "session": parent, "step": step })
            }
            Err(problem) => json!({ "ok": false, "session": parent, "error": problem.to_string() }),
        }
    }

    /// Encerra todas as telas (uma execução nova).
    pub fn reset(&mut self) {
        self.sessions.clear();
    }

    /// Quantas telas estão abertas.
    pub fn len(&self) -> usize {
        self.sessions.len()
    }

    /// Se não há tela aberta.
    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }
}
