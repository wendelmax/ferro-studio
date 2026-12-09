//! Comandos do designer visual de telas, cenas e modelos de projeto desktop.

/// Árvore de um `.design` para o designer visual; `None` com erro de sintaxe.
#[tauri::command]
pub fn design_tree(source: String) -> Option<ferro_service::DesignNode> {
    ferro_service::design_tree(&source)
}

/// Avisos informativos de acessibilidade para os elementos do `.design`.
#[tauri::command]
pub fn design_accessibility_audit(source: String) -> Vec<ferro_service::AccessibilityFinding> {
    ferro_service::audit_design_accessibility(&source)
}

#[tauri::command]
pub fn edit_scene(source: String, edits: Vec<ferro_service::DesignEdit>) -> Result<String, String> {
    ferro_service::edit_scene(&source, edits).map_err(|e| e.to_string())
}

/// Aplica edições do designer e devolve o novo texto do `.design`.
#[tauri::command]
pub fn edit_design(
    source: String,
    edits: Vec<ferro_service::DesignEdit>,
) -> Result<String, String> {
    ferro_service::edit_design(&source, edits).map_err(|e| e.to_string())
}

/// Campos do registro de `Dados` de uma tela, para os dados de exemplo.
#[tauri::command]
pub fn screen_data_fields(
    design_source: String,
    code_source: String,
) -> Vec<ferro_service::DataField> {
    ferro_service::screen_data_fields(&design_source, &code_source)
}

#[tauri::command]
pub fn screen_event_references(
    design_source: String,
    handler: String,
) -> Vec<ferro_service::ScreenEventReference> {
    ferro_service::screen_event_references(&design_source, &handler)
}

#[tauri::command]
pub fn screen_event_handler_at(
    code_source: String,
    design_source: String,
    offset: u32,
) -> Result<String, String> {
    ferro_service::screen_event_handler_at(&code_source, &design_source, offset)
        .map_err(|error| error.to_string())
}

/// Projeto desktop de exemplo, para a lista de exemplos da IDE.
#[derive(serde::Serialize)]
pub struct DesktopExample {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    difficulty: &'static str,
    /// `janelas` (aplicativo com telas) ou `jogo`.
    kind: &'static str,
}

/// Projetos desktop de exemplo (o contador, por exemplo).
#[tauri::command]
pub fn desktop_example_projects() -> Vec<DesktopExample> {
    ferro_projeto::project::EXAMPLE_PROJECTS
        .iter()
        .map(|example| DesktopExample {
            id: example.id,
            name: example.name,
            description: example.description,
            difficulty: example.difficulty,
            kind: match example.kind {
                ferro_projeto::project::ProjectKind::Desktop => "janelas",
                ferro_projeto::project::ProjectKind::Game => "jogo",
                ferro_projeto::project::ProjectKind::Library => "biblioteca",
                ferro_projeto::project::ProjectKind::Console => "console",
            },
        })
        .collect()
}

/// Controles e atributos do formato `.design`, para a caixa de ferramentas.
#[tauri::command]
pub fn design_schema() -> ferro_service::DesignSchema {
    ferro_service::design_schema()
}
