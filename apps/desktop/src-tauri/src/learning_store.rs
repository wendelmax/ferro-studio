//! Progresso de aprendizado (trilha, lições concluídas e onde o aluno parou),
//! guardado em `aprendizado.json` na pasta de configuração da IDE para
//! continuar de onde parou entre execuções e reinstalações da interface.

use std::fs;
use std::path::Path;

use tauri::{AppHandle, Manager};

const LEARNING_FILE: &str = "aprendizado.json";
/// O arquivo guarda só identificadores, revisões e datas: 1 MiB sobra.
const MAX_LEARNING_FILE_BYTES: usize = 1024 * 1024;

fn config_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_config_dir()
        .map_err(|error| format!("Não foi possível localizar as preferências da IDE: {error}"))
}

fn load_learning(config_dir: &Path) -> Result<Option<String>, String> {
    let path = config_dir.join(LEARNING_FILE);
    let contents = match fs::read_to_string(&path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "Não foi possível ler o progresso de aprendizado: {error}"
            ));
        }
    };
    // Um arquivo corrompido não pode travar a IDE: é como se não houvesse progresso.
    if contents.len() > MAX_LEARNING_FILE_BYTES
        || serde_json::from_str::<serde_json::Value>(&contents).is_err()
    {
        return Ok(None);
    }
    Ok(Some(contents))
}

fn save_learning(config_dir: &Path, contents: &str) -> Result<(), String> {
    if contents.len() > MAX_LEARNING_FILE_BYTES {
        return Err("O progresso de aprendizado ficou grande demais para salvar.".to_string());
    }
    serde_json::from_str::<serde_json::Value>(contents)
        .map_err(|error| format!("Progresso de aprendizado inválido: {error}"))?;
    fs::create_dir_all(config_dir)
        .map_err(|error| format!("Não foi possível acessar as preferências da IDE: {error}"))?;
    let saved_path = config_dir.join(LEARNING_FILE);
    let temporary_path = config_dir.join(format!("{LEARNING_FILE}.tmp"));
    fs::write(&temporary_path, contents)
        .map_err(|error| format!("Não foi possível salvar o progresso de aprendizado: {error}"))?;
    if fs::rename(&temporary_path, &saved_path).is_err() {
        // Windows não substitui um arquivo existente com rename.
        let _ = fs::remove_file(&saved_path);
        fs::rename(&temporary_path, &saved_path).map_err(|error| {
            format!("Não foi possível salvar o progresso de aprendizado: {error}")
        })?;
    }
    Ok(())
}

#[tauri::command]
pub fn learning_progress_load(app: AppHandle) -> Result<Option<String>, String> {
    load_learning(&config_dir(&app)?)
}

#[tauri::command]
pub fn learning_progress_save(app: AppHandle, contents: String) -> Result<(), String> {
    save_learning(&config_dir(&app)?, &contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ferro-learning-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn sem_arquivo_nao_ha_progresso() {
        let dir = temp_dir("vazio");
        assert_eq!(load_learning(&dir).unwrap(), None);
    }

    #[test]
    fn salva_e_le_o_progresso() {
        let dir = temp_dir("ida-volta");
        save_learning(&dir, r#"{"version":1}"#).unwrap();
        save_learning(&dir, r#"{"version":1,"trail":{"current":"x"}}"#).unwrap();
        assert_eq!(
            load_learning(&dir).unwrap().as_deref(),
            Some(r#"{"version":1,"trail":{"current":"x"}}"#)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn recusa_json_invalido_e_ignora_arquivo_corrompido() {
        let dir = temp_dir("corrompido");
        assert!(save_learning(&dir, "{").is_err());
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(LEARNING_FILE), "{ corrompido").unwrap();
        assert_eq!(load_learning(&dir).unwrap(), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
