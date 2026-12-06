//! Comandos de leitura e gravação de arquivos avulsos fora de um workspace.

const MAX_STANDALONE_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// O que pode ser lido fora de um workspace: programas, exercícios e JSON de
/// exercício importado com outro nome.
fn standalone_readable(path: &std::path::Path) -> bool {
    use ferro_formatos::Kind;
    ferro_formatos::classify_path(path)
        .is_some_and(|m| m.kind().is_program() || m.kind() == Kind::Lesson)
        || path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
}

/// O que pode ser gravado fora de um workspace: só programas.
fn standalone_writable(path: &std::path::Path) -> bool {
    ferro_formatos::classify_path(path).is_some_and(|m| m.kind().is_program())
}

fn validate_standalone_file_path<'a>(
    raw_path: &'a str,
    allowed: fn(&std::path::Path) -> bool,
    action: &str,
) -> Result<&'a std::path::Path, String> {
    if raw_path.trim().is_empty() || raw_path.contains('\0') {
        return Err(format!("Caminho inválido para {action}."));
    }
    let path = std::path::Path::new(raw_path);
    if ferro_formatos::is_retired_path(path) {
        return Err(format!(
            "Arquivos legados .por e .pex não são suportados no Ferro Studio. Utilize arquivos {}.",
            ferro_formatos::describe(&[
                ferro_formatos::Kind::Source,
                ferro_formatos::Kind::Rust,
                ferro_formatos::Kind::Lesson
            ])
        ));
    }
    if !allowed(path) {
        return Err(format!(
            "Tipo de arquivo não suportado para {action}: {raw_path}"
        ));
    }
    Ok(path)
}

/// Arquivos antigos podem estar em ISO-8859-1: aceitamos
/// UTF-8 (com ou sem BOM) e caímos para Latin-1 quando necessário.
#[tauri::command]
pub fn read_file(path: String) -> Result<String, String> {
    let target = validate_standalone_file_path(&path, standalone_readable, "leitura")?;
    let metadata =
        std::fs::metadata(target).map_err(|e| format!("não foi possível ler {path}: {e}"))?;
    if !metadata.is_file() {
        return Err(format!(
            "não foi possível ler {path}: o caminho não é um arquivo regular"
        ));
    }
    if metadata.len() > MAX_STANDALONE_FILE_BYTES {
        return Err(format!(
            "não foi possível ler {path}: o arquivo excede o limite de {} MiB",
            MAX_STANDALONE_FILE_BYTES / (1024 * 1024)
        ));
    }
    let bytes = std::fs::read(target).map_err(|e| format!("não foi possível ler {path}: {e}"))?;
    Ok(decode_text(bytes))
}

pub(crate) fn decode_text(bytes: Vec<u8>) -> String {
    match String::from_utf8(bytes) {
        Ok(text) => text
            .strip_prefix('\u{feff}')
            .map(str::to_string)
            .unwrap_or(text),
        Err(error) => error.into_bytes().iter().map(|&b| b as char).collect(),
    }
}

#[tauri::command]
pub fn write_file(path: String, text: String) -> Result<(), String> {
    let target = validate_standalone_file_path(&path, standalone_writable, "gravação")?;
    if (text.len() as u64) > MAX_STANDALONE_FILE_BYTES {
        return Err(format!(
            "não foi possível gravar {path}: o conteúdo excede o limite de {} MiB",
            MAX_STANDALONE_FILE_BYTES / (1024 * 1024)
        ));
    }
    if let Ok(metadata) = std::fs::metadata(target)
        && !metadata.is_file()
    {
        return Err(format!(
            "não foi possível gravar {path}: o destino não é um arquivo regular"
        ));
    }
    std::fs::write(target, text).map_err(|e| format!("não foi possível gravar {path}: {e}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn standalone_file_commands_allow_supported_extensions_and_reject_others() {
        let dir = std::env::temp_dir().join(format!(
            "ferro-standalone-file-guard-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();

        let ferro = dir.join("exemplo.fer");
        let legacy_por = dir.join("legado.por");
        let legacy_pex = dir.join("legado.pex");
        let secret = dir.join("segredo.env");
        let script = dir.join("shell.sh");
        let exercise = dir.join("ex.json");
        std::fs::write(&legacy_por, "programa {}").unwrap();
        std::fs::write(&legacy_pex, "{}").unwrap();
        std::fs::write(&secret, "SECRET=1").unwrap();
        std::fs::write(&exercise, "{}").unwrap();

        super::write_file(ferro.display().to_string(), "funcao inicio() {}".into()).unwrap();
        assert_eq!(
            super::read_file(ferro.display().to_string()).unwrap(),
            "funcao inicio() {}"
        );
        assert_eq!(
            super::read_file(exercise.display().to_string()).unwrap(),
            "{}"
        );

        assert!(
            super::read_file(legacy_por.display().to_string())
                .unwrap_err()
                .contains("não são suportados")
        );
        assert!(
            super::read_file(legacy_pex.display().to_string())
                .unwrap_err()
                .contains("não são suportados")
        );
        assert!(super::write_file(legacy_por.display().to_string(), "programa {}".into()).is_err());
        assert!(super::read_file(secret.display().to_string()).is_err());
        assert!(super::write_file(script.display().to_string(), "echo hi".into()).is_err());
        assert!(super::write_file(exercise.display().to_string(), "{}".into()).is_err());
        assert!(super::read_file(dir.display().to_string()).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
