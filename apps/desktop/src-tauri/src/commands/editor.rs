//! Comandos de inspeção, formatação e refatoração de código e marcação.

#[tauri::command]
pub fn inspect_ferro_rs(source: String) -> ferro_service::Inspection {
    ferro_service::inspect_ferro_rs(&source)
}

/// Diagnósticos e estrutura de um `.design` ou `.projeto`; o tipo vem da
/// extensão de `path`.
/// Com `check_code`, um `.design` também tem as ligações de eventos
/// conferidas com o code-behind (`code_source`; `None` quando a tela ainda
/// não tem `.fer`).
#[tauri::command]
pub fn inspect_markup(
    source: String,
    path: String,
    check_code: Option<bool>,
    code_source: Option<String>,
) -> Result<ferro_service::Inspection, String> {
    let kind = ferro_service::MarkupKind::from_path(&path)
        .ok_or_else(|| "O arquivo não é um .design, .cena nem .projeto.".to_string())?;
    let code = match (check_code.unwrap_or(false), code_source.as_deref()) {
        (false, _) => ferro_service::CodeBehind::Unknown,
        (true, None) => ferro_service::CodeBehind::Missing,
        (true, Some(code)) => ferro_service::CodeBehind::Source(code),
    };
    Ok(ferro_service::inspect_markup_with_code(&source, kind, code))
}

/// Code-behind de uma tela, analisado com os tipos do `.design` dela.
#[tauri::command]
pub fn inspect_code_behind(
    source: String,
    design_source: String,
    manifest_source: Option<String>,
) -> ferro_service::Inspection {
    ferro_service::inspect_code_behind_in_project(
        &source,
        &design_source,
        manifest_source.as_deref(),
    )
}

#[tauri::command]
pub fn format_markup(source: String) -> Option<Vec<ferro_service::TextEdit>> {
    ferro_service::format_markup(&source)
}

#[tauri::command]
pub fn format_ferro_rs(source: String) -> Option<Vec<ferro_service::TextEdit>> {
    ferro_service::format_ferro_rs(&source)
}

#[tauri::command]
pub fn preview_refactor_ferro_rs(
    source: String,
    from: u32,
    to: u32,
) -> Result<Option<ferro_service::RefactorPreview>, String> {
    ferro_service::preview_refactor_ferro_rs(&source, from, to)
}

/// Formata o code-behind de uma tela com os tipos do `.design` dela.
#[tauri::command]
pub fn format_code_behind(
    source: String,
    design_source: String,
) -> Option<Vec<ferro_service::TextEdit>> {
    ferro_service::format_code_behind(&source, &design_source)
}

#[tauri::command]
pub fn rename_target_ferro_rs(
    source: String,
    offset: u32,
) -> Result<ferro_service::RenameTarget, String> {
    ferro_service::rename_target_ferro_rs(&source, offset).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn resolve_symbol_ferro_rs(
    source: String,
    offset: u32,
) -> Result<ferro_service::SymbolLocation, String> {
    ferro_service::resolve_symbol_ferro_rs(&source, offset).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn rename_symbol_ferro_rs(
    source: String,
    offset: u32,
    name: String,
) -> Result<Vec<ferro_service::RenameEdit>, String> {
    ferro_service::rename_symbol_ferro_rs(&source, offset, &name).map_err(|e| e.to_string())
}
