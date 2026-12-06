//! A tela ao vivo no canvas do designer (#558, modo Executar): a mesma
//! execução das telas ([`ferro_service::ScreenRun`], conduzida por
//! [`ferro_service::ScreenSessions`] como no playground), mas desenhada pela
//! própria IDE com os módulos de `apps/shared/designer`. A janela própria do
//! Executar continua com o `ferro-executor`.
//!
//! Numa pasta de projeto, a tela recebe as `Permissoes` do `.projeto` e a
//! pasta dele, como no executor.

use std::sync::{Arc, Mutex};

use ferro_service::{ScreenEvent, ScreenSessions};
use serde_json::Value as Json;

use crate::workspace::WorkspaceSession;

/// As telas em execução no canvas.
#[derive(Clone, Default)]
pub struct LiveScreens(Arc<Mutex<ScreenSessions>>);

impl LiveScreens {
    fn with<R: Send + 'static>(
        &self,
        action: impl FnOnce(&mut ScreenSessions) -> R + Send + 'static,
    ) -> impl std::future::Future<Output = Result<R, String>> {
        let store = Arc::clone(&self.0);
        async move {
            tauri::async_runtime::spawn_blocking(move || {
                let mut sessions = store.lock().unwrap_or_else(|poison| poison.into_inner());
                action(&mut sessions)
            })
            .await
            .map_err(|error| error.to_string())
        }
    }
}

/// Permissões e pasta do projeto da tela, quando ela está num workspace.
fn project_of(
    session: &WorkspaceSession,
    workspace_id: Option<&str>,
    design_path: Option<&str>,
) -> Option<(Vec<String>, std::path::PathBuf)> {
    let (id, path) = (workspace_id?, design_path?);
    let (folder, manifest) = crate::workspace::screen_project(session, id, path).ok()?;
    let permissions = manifest
        .and_then(|text| ferro_projeto::project::analyze_manifest(&text).manifest)
        .map(|manifest| manifest.permissions)
        .unwrap_or_default();
    Some((permissions, folder))
}

/// Inicia a tela (encerrando a execução anterior): `{ ok, session, tree, step }`.
#[tauri::command]
pub async fn screen_live_start(
    live: tauri::State<'_, LiveScreens>,
    session: tauri::State<'_, WorkspaceSession>,
    design_source: String,
    code_source: String,
    workspace_id: Option<String>,
    design_path: Option<String>,
) -> Result<Json, String> {
    let project = project_of(
        session.inner(),
        workspace_id.as_deref(),
        design_path.as_deref(),
    );
    live.with(move |sessions| {
        sessions.reset();
        sessions.start_with(&design_source, &code_source, |run| {
            if let Some((permissions, folder)) = project {
                run.set_project(permissions, Some(folder));
            }
        })
    })
    .await
}

/// Um evento (`{ control, event, value }`) da tela `id`: `{ ok, step }`.
#[tauri::command]
pub async fn screen_live_dispatch(
    live: tauri::State<'_, LiveScreens>,
    id: u32,
    event: ScreenEvent,
) -> Result<Json, String> {
    live.with(move |sessions| sessions.dispatch(id, &event))
        .await
}

/// Abre a tela pedida por `Telas.abrir` na sessão `parent`.
#[tauri::command]
pub async fn screen_live_open(
    live: tauri::State<'_, LiveScreens>,
    parent: u32,
    design_source: String,
    code_source: String,
) -> Result<Json, String> {
    live.with(move |sessions| sessions.open(parent, &design_source, &code_source))
        .await
}

/// Fecha a tela `id` e entrega a resposta à de baixo.
#[tauri::command]
pub async fn screen_live_close(
    live: tauri::State<'_, LiveScreens>,
    id: u32,
    accept: bool,
) -> Result<Json, String> {
    live.with(move |sessions| sessions.close(id, accept)).await
}

/// Encerra as telas do canvas (voltar para Editar).
#[tauri::command]
pub async fn screen_live_stop(live: tauri::State<'_, LiveScreens>) -> Result<(), String> {
    live.with(ScreenSessions::reset).await
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESIGN: &str = r#"<Janela Nome="Contador" Titulo="Contador" Largura="200" Altura="100">
    <Botao Nome="btnMais" Texto="+" X="8" Y="8" AoClicar="mais" />
</Janela>"#;
    const CODE: &str = r#"funcao mais(tela: Contador) -> Contador {
    escreva("clicou");
    retorne tela;
}"#;

    #[test]
    fn a_tela_roda_e_para_no_canvas() {
        let live = LiveScreens::default();
        let started = tauri::async_runtime::block_on(live.with(|sessions| {
            sessions.reset();
            sessions.start(DESIGN, CODE)
        }))
        .unwrap();
        assert_eq!(started["ok"], true, "{started}");
        let id = started["session"].as_u64().unwrap() as u32;
        let event: ScreenEvent =
            serde_json::from_str(r#"{"control":"btnMais","event":"AoClicar"}"#).unwrap();
        let step = tauri::async_runtime::block_on(
            live.with(move |sessions| sessions.dispatch(id, &event)),
        )
        .unwrap();
        assert_eq!(step["step"]["output"], "clicou", "{step}");
        tauri::async_runtime::block_on(live.with(ScreenSessions::reset)).unwrap();
        let gone = tauri::async_runtime::block_on(live.with(move |sessions| {
            sessions.dispatch(
                id,
                &ScreenEvent {
                    control: String::new(),
                    event: "AoAbrir".into(),
                    value: None,
                },
            )
        }))
        .unwrap();
        assert_eq!(gone["ok"], false);
    }

    #[test]
    fn erro_de_compilacao_volta_como_mensagem() {
        let mut sessions = ScreenSessions::default();
        let failed = sessions.start(DESIGN, "funcao mais(");
        assert_eq!(failed["ok"], false);
        assert!(
            failed["error"]
                .as_str()
                .is_some_and(|text| !text.is_empty())
        );
    }
}
