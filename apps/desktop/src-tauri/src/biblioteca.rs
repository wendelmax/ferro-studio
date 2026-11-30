//! Biblioteca de recursos: sprites e sons feitos para o Ferro Studio
//! (`scripts/gerar_biblioteca.py`), que o aluno copia para `recursos/` do
//! projeto. Os arquivos e o índice vêm de `ferro_tela::biblioteca`.

use std::fs;

use serde::{Deserialize, Serialize};
use tauri::State;

use ferro_tela::biblioteca::INDEX;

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
            let Some(bytes) = ferro_tela::biblioteca::file(&path) else {
                continue;
            };
            items.push(LibraryItem {
                project_path: format!("{}/{path}", ferro_tela::project::RESOURCES_DIR),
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

pub(crate) fn add_to_project(
    root: &std::path::Path,
    paths: &[String],
) -> Result<Vec<String>, String> {
    let mut added = Vec::new();
    for path in paths {
        let bytes = ferro_tela::biblioteca::file(path)
            .ok_or_else(|| format!("A biblioteca não tem `{path}`."))?;
        let relative = format!("{}/{path}", ferro_tela::project::RESOURCES_DIR);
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
            ferro_tela::biblioteca::FILES.len(),
            "cada arquivo embutido está no índice"
        );
        let items = library_items();
        assert_eq!(items.len(), ferro_tela::biblioteca::FILES.len());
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
}
