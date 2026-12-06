//! Comandos Tauri de manipulação e execução do grafo de um `.programa`.

use super::super::*;
use super::info::{ProgramaInfo, ProgramaReferenceEdit, info};

#[tauri::command]
pub fn workspace_programa_info(
    workspace_id: String,
    session: State<'_, WorkspaceSession>,
) -> Result<Option<ProgramaInfo>, String> {
    session.with_programa(&workspace_id, |_, path, programa, state| {
        Ok(info(path, &programa, state))
    })
}

#[tauri::command]
pub fn workspace_add_reference(
    workspace_id: String,
    project_key: String,
    reference: String,
    manifest_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<ProgramaReferenceEdit, String> {
    session.edit_programa_reference(
        &workspace_id,
        &project_key,
        &reference,
        &manifest_path,
        true,
    )
}

#[tauri::command]
pub fn workspace_remove_reference(
    workspace_id: String,
    project_key: String,
    reference: String,
    manifest_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<ProgramaReferenceEdit, String> {
    session.edit_programa_reference(
        &workspace_id,
        &project_key,
        &reference,
        &manifest_path,
        false,
    )
}

#[tauri::command]
pub fn workspace_set_initial(
    workspace_id: String,
    project_key: String,
    session: State<'_, WorkspaceSession>,
) -> Result<ProgramaInfo, String> {
    session.set_programa_initial(&workspace_id, &project_key)
}

#[tauri::command]
pub fn workspace_close_project(
    workspace_id: String,
    project_key: String,
    session: State<'_, WorkspaceSession>,
) -> Result<ProgramaInfo, String> {
    session.set_programa_closed(&workspace_id, &project_key, true)
}

#[tauri::command]
pub fn workspace_show_project(
    workspace_id: String,
    project_key: String,
    session: State<'_, WorkspaceSession>,
) -> Result<ProgramaInfo, String> {
    session.set_programa_closed(&workspace_id, &project_key, false)
}

#[tauri::command]
pub async fn programa_run_start(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
    workspace_id: String,
    programa_path: String,
) -> Result<String, String> {
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (path, programa) = session.programa_for_run(&workspace_id, &programa_path)?;
        crate::screen_app::start_programa(&app, &path, &programa.initial)
    })
    .await
    .map_err(|error| error.to_string())?
}
