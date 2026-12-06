//! Comandos de exemplos, exercícios e páginas externas do projeto.

#[tauri::command]
pub fn ferro_example_catalog() -> Vec<ferro_service::FerroExample> {
    ferro_service::ferro_examples().to_vec()
}

#[tauri::command]
pub fn ferro_exercise_catalog() -> Vec<ferro_service::FerroExerciseSummary> {
    ferro_service::ferro_exercises()
}

#[tauri::command]
pub async fn check_ferro_exercise(
    id: Option<String>,
    source: String,
    exercise_json: Option<String>,
) -> Result<ferro_service::FerroExerciseEvaluation, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(raw_json) = exercise_json {
            ferro_service::check_imported_ferro_exercise(&raw_json, &source)
                .map_err(|e| e.to_string())
        } else if let Some(id) = id {
            ferro_service::check_ferro_exercise(&id, &source).map_err(|e| e.to_string())
        } else {
            Err("Informe o identificador ou o JSON do exercício .fer.".into())
        }
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn inspect_ferro_exercise(
    raw_json: String,
) -> Result<ferro_service::FerroExerciseSummary, String> {
    ferro_service::inspect_ferro_exercise(&raw_json).map_err(|e| e.to_string())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectPage {
    BugReport,
    Releases,
    Contribute,
}

#[tauri::command]
pub async fn open_project_page(page: ProjectPage) -> Result<(), String> {
    let url = match page {
        ProjectPage::BugReport => "https://github.com/wendelmax/ferro-studio/issues/new",
        ProjectPage::Releases => "https://github.com/wendelmax/ferro-studio/releases",
        ProjectPage::Contribute => {
            "https://github.com/wendelmax/ferro-studio/blob/main/CONTRIBUTING.md"
        }
    };
    let mut command;
    #[cfg(target_os = "linux")]
    {
        command = std::process::Command::new("xdg-open");
        command.arg(url);
    }
    #[cfg(target_os = "macos")]
    {
        command = std::process::Command::new("open");
        command.arg(url);
    }
    #[cfg(target_os = "windows")]
    {
        command = std::process::Command::new("rundll32.exe");
        command.args(["url.dll,FileProtocolHandler", url]);
    }
    let status = tauri::async_runtime::spawn_blocking(move || command.status())
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("Não foi possível abrir o navegador.".into())
    }
}
