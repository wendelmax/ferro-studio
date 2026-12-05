//! Biblioteca de recursos: sprites e sons feitos para o Ferro Studio
//! (`scripts/gerar_biblioteca.py`), que o aluno copia para `recursos/` do
//! projeto. Os arquivos e o índice vêm de `ferro_projeto::biblioteca`.

use std::fs;

use serde::{Deserialize, Serialize};
use tauri::State;

use ferro_projeto::biblioteca::INDEX;

use crate::workspace::WorkspaceSession;

#[derive(Deserialize)]
struct IndexEntry {
    arquivo: String,
    nome: String,
    descricao: String,
}

#[derive(Deserialize)]
struct Index {
    sprites: Vec<IndexEntry>,
    sons: Vec<IndexEntry>,
}

/// Um item da biblioteca, com a prévia em `data:` para a IDE mostrar ou tocar.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItem {
    /// `sprites/nave_azul.png` ou `sons/moeda.wav`.
    path: String,
    kind: &'static str,
    name: String,
    description: String,
    /// Caminho no projeto, para usar no código (`recursos/sprites/...`).
    project_path: String,
    data_url: String,
}

fn index() -> Index {
    serde_json::from_str(INDEX).expect("índice da biblioteca válido")
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = u32::from(chunk[0]) << 16
            | u32::from(*chunk.get(1).unwrap_or(&0)) << 8
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Sprites e sons da biblioteca.
#[tauri::command]
pub fn library_items() -> Vec<LibraryItem> {
    let index = index();
    let mut items = Vec::new();
    for (kind, folder, mime, entries) in [
        ("sprite", "sprites", "image/png", index.sprites),
        ("som", "sons", "audio/wav", index.sons),
    ] {
        for entry in entries {
            let path = format!("{folder}/{}", entry.arquivo);
            let Some(bytes) = ferro_projeto::biblioteca::file(&path) else {
                continue;
            };
            items.push(LibraryItem {
                project_path: format!("{}/{path}", ferro_projeto::project::RESOURCES_DIR),
                data_url: format!("data:{mime};base64,{}", base64(bytes)),
                path,
                kind,
                name: entry.nome,
                description: entry.descricao,
            });
        }
    }
    items
}

/// Copia os itens escolhidos para `recursos/` do projeto aberto. Um arquivo que
/// já existe no projeto fica como está. Devolve os caminhos copiados.
#[tauri::command]
pub fn library_add(
    session: State<'_, WorkspaceSession>,
    workspace_id: String,
    paths: Vec<String>,
) -> Result<Vec<String>, String> {
    let root = session.root(&workspace_id)?;
    add_to_project(&root, &paths)
}

#[derive(Clone, Debug)]
pub(crate) struct LocalResource {
    pub(crate) relative: String,
    pub(crate) bytes: Vec<u8>,
    pub(crate) kind: ferro_projeto::project::ResourceKind,
    pub(crate) name_hint: String,
}

/// Lê apenas imagens PNG e áudios WAV reconhecidos pelo runtime do Ferro.
pub(crate) fn read_local_resources(paths: &[String]) -> Result<Vec<LocalResource>, String> {
    use ferro_projeto::project::ResourceKind;
    if paths.len() > 256 {
        return Err("Selecione no máximo 256 arquivos por vez.".into());
    }
    let mut resources = Vec::with_capacity(paths.len());
    let mut total_bytes = 0u64;
    for path in paths {
        let source = std::path::Path::new(path);
        let name = source
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty() && *name != "." && *name != "..")
            .ok_or_else(|| format!("Nome de arquivo inválido: {}", source.display()))?;
        let extension = source
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let metadata = fs::metadata(source)
            .map_err(|error| format!("Não foi possível ler {}: {error}", source.display()))?;
        if !metadata.is_file() {
            return Err(format!("`{name}` não é um arquivo regular."));
        }
        if metadata.len() > 64 * 1024 * 1024 {
            return Err(format!("`{name}` excede o limite de 64 MiB."));
        }
        total_bytes = total_bytes.saturating_add(metadata.len());
        if total_bytes > 256 * 1024 * 1024 {
            return Err("O tamanho total dos arquivos excede 256 MiB.".into());
        }
        let bytes = fs::read(source)
            .map_err(|error| format!("Não foi possível ler {}: {error}", source.display()))?;
        let (folder, kind, valid) = match extension.as_str() {
            "png" => (
                "sprites",
                ResourceKind::Image,
                image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).is_ok(),
            ),
            "wav" => (
                "sons",
                ResourceKind::Sound,
                hound::WavReader::new(std::io::Cursor::new(&bytes)).is_ok(),
            ),
            _ => {
                return Err(format!(
                    "Formato não suportado: `{name}`. Importe arquivos PNG ou WAV."
                ));
            }
        };
        if !valid {
            return Err(format!(
                "O conteúdo de `{name}` não corresponde a um arquivo {} válido.",
                extension.to_ascii_uppercase()
            ));
        }
        resources.push(LocalResource {
            relative: format!("{}/{folder}/{name}", ferro_projeto::project::RESOURCES_DIR),
            bytes,
            kind,
            name_hint: name.to_owned(),
        });
    }
    Ok(resources)
}

pub(crate) fn unique_target(root: &std::path::Path, relative: &str) -> String {
    let target = root.join(relative);
    if !target.exists() {
        return relative.to_owned();
    }
    let path = std::path::Path::new(relative);
    let parent = path.parent().unwrap_or(std::path::Path::new(""));
    let stem = path
        .file_stem()
        .and_then(|part| part.to_str())
        .unwrap_or("recurso");
    let extension = path
        .extension()
        .and_then(|part| part.to_str())
        .unwrap_or("");
    for index in 2.. {
        let name = if extension.is_empty() {
            format!("{stem}_{index}")
        } else {
            format!("{stem}_{index}.{extension}")
        };
        let candidate = parent.join(name).to_string_lossy().replace('\\', "/");
        if !root.join(&candidate).exists() {
            return candidate;
        }
    }
    unreachable!()
}

#[tauri::command]
pub fn library_import_files(
    session: State<'_, WorkspaceSession>,
    workspace_id: String,
    paths: Vec<String>,
) -> Result<Vec<String>, String> {
    let root = session.root(&workspace_id)?;
    import_local_to_project(&root, &paths)
}

pub(crate) fn import_local_to_project(
    root: &std::path::Path,
    paths: &[String],
) -> Result<Vec<String>, String> {
    let resources = read_local_resources(paths)?;
    let mut added = Vec::new();
    for resource in resources {
        let relative = unique_target(root, &resource.relative);
        let target = root.join(&relative);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        fs::write(&target, resource.bytes)
            .map_err(|error| format!("Não foi possível gravar {relative}: {error}"))?;
        added.push(relative);
    }
    Ok(added)
}

pub(crate) fn add_to_project(
    root: &std::path::Path,
    paths: &[String],
) -> Result<Vec<String>, String> {
    let mut added = Vec::new();
    for path in paths {
        let bytes = ferro_projeto::biblioteca::file(path)
            .ok_or_else(|| format!("A biblioteca não tem `{path}`."))?;
        let relative = format!("{}/{path}", ferro_projeto::project::RESOURCES_DIR);
        let target = root.join(&relative);
        if target.exists() {
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Não foi possível criar {}: {error}", parent.display()))?;
        }
        fs::write(&target, bytes)
            .map_err(|error| format!("Não foi possível gravar {relative}: {error}"))?;
        added.push(relative);
    }
    Ok(added)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indice_e_arquivos_batem() {
        let index = index();
        let no_indice = index.sprites.len() + index.sons.len();
        assert_eq!(
            no_indice,
            ferro_projeto::biblioteca::FILES.len(),
            "cada arquivo embutido está no índice"
        );
        let items = library_items();
        assert_eq!(items.len(), ferro_projeto::biblioteca::FILES.len());
        assert!(
            items.iter().any(
                |i| i.kind == "sprite" && i.data_url.starts_with("data:image/png;base64,iVBOR")
            )
        );
        assert!(
            items
                .iter()
                .any(|i| i.kind == "som" && i.data_url.starts_with("data:audio/wav;base64,UklGR"))
        );
        assert!(
            items
                .iter()
                .all(|i| i.project_path.starts_with("recursos/"))
        );
    }

    #[test]
    fn base64_confere() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn copia_para_recursos_sem_sobrescrever() {
        let dir = std::env::temp_dir().join(format!("ferro-biblioteca-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let paths = vec![
            "sprites/nave_azul.png".to_owned(),
            "sons/moeda.wav".to_owned(),
        ];
        let added = add_to_project(&dir, &paths).unwrap();
        assert_eq!(
            added,
            ["recursos/sprites/nave_azul.png", "recursos/sons/moeda.wav"]
        );
        assert!(dir.join("recursos/sons/moeda.wav").is_file());
        fs::write(dir.join("recursos/sprites/nave_azul.png"), b"meu").unwrap();
        let again = add_to_project(&dir, &paths).unwrap();
        assert!(again.is_empty(), "não sobrescreve");
        assert_eq!(
            fs::read(dir.join("recursos/sprites/nave_azul.png")).unwrap(),
            b"meu"
        );
        assert!(add_to_project(&dir, &["sprites/nao_existe.png".to_owned()]).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn importa_recursos_locais_validando_formato_e_colisoes() {
        let dir = std::env::temp_dir().join(format!("ferro-import-local-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let png = dir.join("nave.png");
        fs::write(
            &png,
            ferro_projeto::biblioteca::file("sprites/nave_azul.png").unwrap(),
        )
        .unwrap();
        let wav = dir.join("som.wav");
        fs::write(
            &wav,
            ferro_projeto::biblioteca::file("sons/moeda.wav").unwrap(),
        )
        .unwrap();
        let local = read_local_resources(&[
            png.to_string_lossy().into_owned(),
            wav.to_string_lossy().into_owned(),
        ])
        .unwrap();
        assert_eq!(local.len(), 2);
        assert!(
            local
                .iter()
                .any(|resource| resource.relative.ends_with("/sons/som.wav"))
        );
        let target = dir.join("projeto");
        fs::create_dir_all(target.join("recursos/sprites")).unwrap();
        fs::write(target.join("recursos/sprites/nave.png"), b"anterior").unwrap();
        let added =
            import_local_to_project(&target, &[png.to_string_lossy().into_owned()]).unwrap();
        assert_eq!(added, ["recursos/sprites/nave_2.png"]);
        assert_eq!(
            fs::read(target.join(&added[0])).unwrap(),
            fs::read(&png).unwrap()
        );

        let invalid = dir.join("invalido.png");
        fs::write(&invalid, b"nao e PNG").unwrap();
        assert!(read_local_resources(&[invalid.to_string_lossy().into_owned()]).is_err());
        let unsupported = dir.join("script.rs");
        fs::write(&unsupported, "fn main() {}").unwrap();
        assert!(read_local_resources(&[unsupported.to_string_lossy().into_owned()]).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
