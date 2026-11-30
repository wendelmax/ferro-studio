//! Telas desktop na IDE (ADR 0018): o Executar roda a tela com o executor
//! (`ferro-executor`, Slint + VM), o mesmo motor do app gerado
//! (veja [`crate::screen_app`]), e o Exportar grava o projeto Cargo.

use serde::Serialize;
use std::path::Path;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

/// Exporta o `.programa` já salvo; escolher a pasta não executa Cargo.
#[tauri::command]
pub async fn programa_export_cargo(
    app: AppHandle,
    session: tauri::State<'_, crate::workspace::WorkspaceSession>,
    workspace_id: String,
    programa_path: String,
) -> Result<Option<ferro_rust::ExportedPrograma>, String> {
    let workspace = session.root(&workspace_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let manifest =
            crate::workspace::checked_file(&workspace, Path::new(&programa_path), false)?;
        if !ferro_formatos::classify_path(&manifest)
            .is_some_and(|file| file.kind() == ferro_formatos::Kind::Programa)
        {
            return Err("Escolha um arquivo .programa da pasta aberta.".into());
        }
        let root = manifest.parent().ok_or("O programa não está numa pasta.")?;
        let programa = ferro_service::programa::load_programa(root).map_err(|diagnostics| {
            diagnostics
                .iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join("\n")
        })?;
        let exported = ferro_service::programa::export_cargo(&programa)?;
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Exportar o programa como workspace Cargo")
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let destination = selected
            .into_path()
            .map_err(|error| format!("Não foi possível acessar a pasta selecionada: {error}"))?;
        ferro_rust::programa::write_programa_cargo(&exported, &destination)?;
        Ok(Some(exported))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Inicia a tela com o executor; devolve o rótulo da execução.
#[tauri::command]
pub async fn screen_run_start(
    app: AppHandle,
    session: tauri::State<'_, crate::workspace::WorkspaceSession>,
    design_source: String,
    code_source: String,
    workspace_id: Option<String>,
    design_path: Option<String>,
) -> Result<String, String> {
    let (Some(id), Some(path)) = (workspace_id.as_deref(), design_path.as_deref()) else {
        return Err("Abra a pasta do projeto para executar a tela.".into());
    };
    crate::screen_app::start(
        &app,
        session.inner(),
        &design_source,
        &code_source,
        id,
        path,
    )?
    .ok_or_else(|| crate::screen_app::MISSING_EXECUTOR.to_string())
}

/// Exportar uma tela (ADR 0018, seção 6): pede a pasta e grava o projeto
/// Cargo com a interface em Slint; as imagens da tela vão para `ui/`. Numa
/// pasta com várias telas, todas entram no projeto (Emenda 5), com a
/// `JanelaInicial` do `.projeto`; a tela aberta no editor usa o texto dele.
#[tauri::command]
pub async fn screen_export_cargo(
    app: AppHandle,
    session: tauri::State<'_, crate::workspace::WorkspaceSession>,
    design_source: String,
    code_source: String,
    workspace_id: String,
    design_path: String,
) -> Result<Option<ScreenExportResult>, String> {
    let (folder, manifest) =
        crate::workspace::screen_project(session.inner(), &workspace_id, &design_path)?;
    let name = folder
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("tela-ferro")
        .to_owned();
    let current = std::path::Path::new(&design_path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_owned();
    let screens = project_screens(&folder, &current, design_source, code_source)?;
    let initial = manifest
        .and_then(|manifest| ferro_tela::project::analyze_manifest(&manifest).manifest)
        .map(|manifest| manifest.start_window)
        .filter(|start| screens.iter().any(|(stem, _, _)| stem == start));
    let project = if screens.len() == 1 {
        let (_, design, code) = &screens[0];
        ferro_rust::export_screen_cargo_project(design, code, &name)?
    } else {
        let sources: Vec<(&str, &str)> = screens
            .iter()
            .map(|(_, design, code)| (design.as_str(), code.as_str()))
            .collect();
        ferro_rust::export_project_cargo_project(&sources, initial.as_deref(), &name)?
    };
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Exportar a tela como projeto Cargo")
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let destination = selected
            .into_path()
            .map_err(|error| format!("Não foi possível acessar a pasta selecionada: {error}"))?;
        write_screen_project(&project, &folder, &destination)?;
        Ok(Some(ScreenExportResult {
            package_name: project.package_name,
            project_dir: destination.display().to_string(),
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// As telas da pasta do projeto, em pasta ou soltas, cada uma com o `.fer`
/// dela. A tela `current` usa o texto do editor, que pode não estar salvo.
fn project_screens(
    folder: &std::path::Path,
    current: &str,
    design_source: String,
    code_source: String,
) -> Result<Vec<(String, String, String)>, String> {
    let mut screens = vec![(current.to_owned(), design_source, code_source)];
    for files in ferro_tela::project::list_screens(folder) {
        if files.name == current {
            continue;
        }
        let design = std::fs::read_to_string(&files.design)
            .map_err(|error| format!("Não foi possível ler {}: {error}", files.design.display()))?;
        let code = std::fs::read_to_string(&files.code).unwrap_or_default();
        screens.push((files.name, design, code));
    }
    Ok(screens)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenExportResult {
    package_name: String,
    project_dir: String,
}

/// Grava o projeto; recusa uma pasta que já tem `Cargo.toml` e imagens fora
/// da pasta da tela.
fn write_screen_project(
    project: &ferro_rust::ScreenCargoProject,
    screen_folder: &std::path::Path,
    destination: &std::path::Path,
) -> Result<(), String> {
    if destination.join("Cargo.toml").exists() {
        return Err("A pasta escolhida já tem um Cargo.toml; escolha uma pasta vazia.".into());
    }
    let write = |relative: &str, content: &[u8]| -> Result<(), String> {
        let target = destination.join(relative);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        std::fs::write(&target, content)
            .map_err(|error| format!("Não foi possível gravar {}: {error}", target.display()))
    };
    for (relative, content) in &project.files {
        write(relative, content.as_bytes())?;
    }
    let screen_folder = std::fs::canonicalize(screen_folder).map_err(|error| error.to_string())?;
    for image in &project.images {
        let source = std::fs::canonicalize(screen_folder.join(image))
            .map_err(|_| format!("A imagem `{image}` da tela não foi encontrada."))?;
        if !source.starts_with(&screen_folder) {
            return Err(format!("A imagem `{image}` está fora da pasta da tela."));
        }
        if !source.is_file() {
            return Err(format!("A imagem `{image}` não é um arquivo regular."));
        }
        let bytes = std::fs::read(&source).map_err(|error| error.to_string())?;
        write(&format!("ui/{image}"), &bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod export_tests {
    #[test]
    fn grava_o_projeto_com_as_imagens_e_nao_sobrescreve() {
        let base = std::env::temp_dir().join(format!("ferro-exportar-tela-{}", std::process::id()));
        let screen = base.join("App");
        std::fs::create_dir_all(screen.join("recursos")).unwrap();
        std::fs::write(screen.join("recursos/logo.png"), [1u8, 2, 3]).unwrap();
        let design = "<Janela Nome=\"J\" Titulo=\"T\" Largura=\"100\" Altura=\"100\">\n    <Imagem Nome=\"img\" X=\"0\" Y=\"0\" Arquivo=\"recursos/logo.png\" />\n</Janela>\n";
        let project = ferro_rust::export_screen_cargo_project(design, "", "App").unwrap();
        let destination = base.join("saida");
        super::write_screen_project(&project, &screen, &destination).unwrap();
        assert!(destination.join("ui/J.slint").is_file());
        assert_eq!(
            std::fs::read(destination.join("ui/recursos/logo.png")).unwrap(),
            [1, 2, 3]
        );
        let again = super::write_screen_project(&project, &screen, &destination).unwrap_err();
        assert!(again.contains("Cargo.toml"), "{again}");

        let outside = "<Janela Nome=\"J\" Titulo=\"T\" Largura=\"100\" Altura=\"100\">\n    <Imagem Nome=\"img\" X=\"0\" Y=\"0\" Arquivo=\"../segredo.png\" />\n</Janela>\n";
        std::fs::write(base.join("segredo.png"), [9u8]).unwrap();
        let project = ferro_rust::export_screen_cargo_project(outside, "", "App").unwrap();
        let error =
            super::write_screen_project(&project, &screen, &base.join("saida2")).unwrap_err();
        assert!(error.contains("fora da pasta"), "{error}");
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn junta_as_telas_em_pasta_e_soltas_do_projeto() {
        let base = std::env::temp_dir().join(format!("ferro-telas-projeto-{}", std::process::id()));
        std::fs::create_dir_all(base.join("Principal.tela")).unwrap();
        std::fs::create_dir_all(base.join("Editar.tela")).unwrap();
        std::fs::write(base.join("Principal.tela/Principal.design"), "salvo").unwrap();
        std::fs::write(base.join("Editar.tela/Editar.design"), "<Editar/>").unwrap();
        std::fs::write(base.join("Editar.tela/Editar.fer"), "// editar").unwrap();
        std::fs::write(base.join("Sobre.design"), "<Sobre/>").unwrap();
        let screens =
            super::project_screens(&base, "Principal", "editor".into(), "codigo".into()).unwrap();
        assert_eq!(
            screens,
            [
                ("Principal".into(), "editor".into(), "codigo".into()),
                ("Editar".into(), "<Editar/>".into(), "// editar".into()),
                ("Sobre".into(), "<Sobre/>".into(), String::new()),
            ]
        );
        std::fs::remove_dir_all(&base).unwrap();
    }
}
