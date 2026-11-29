//! Programas Ferro como executáveis (`.exe` no Windows, binário no Linux e no
//! macOS) que rodam em qualquer computador, sem a IDE e sem Rust instalado.
//!
//! O executável é uma cópia do executor (a VM Ferro com as bibliotecas padrão)
//! com o programa gravado no fim do arquivo, como os pacotes de recursos dos
//! jogos: um arquivo de arquivos comprimido (deflate).
//!
//! ```text
//! [executor][pacote comprimido][tamanho do pacote: u64][versão: u32]["FERROEXE"]
//! pacote = repetido: [tamanho do caminho: u32][caminho][tamanho: u64][bytes]
//! ```
//!
//! O primeiro arquivo do pacote é o programa principal (`.fer`); os outros
//! ficam para os recursos que ele usar. Ao iniciar, o executor lê o próprio
//! arquivo, encontra o pacote pelo trailer e o executa. A fonte é compilada
//! para bytecode ao iniciar, o que mantém o formato independente da versão do
//! bytecode.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use ferro_bytecode::Module;

const MAGIC: &[u8; 8] = b"FERROEXE";
const FORMAT_VERSION: u32 = 2;
const TRAILER_LEN: usize = 8 + 4 + 8;
/// Limites de sanidade para não alocar memória absurda com um pacote corrompido.
const MAX_PACKAGE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_PATH_BYTES: usize = 4096;
const CORRUPTED: &str = "O programa gravado neste executável está corrompido.";

/// Bibliotecas que precisam da janela da IDE (gráficos, som, diálogos, telas).
/// O executor é de console e ainda não as atende.
pub const WINDOW_LIBRARIES: &[(&str, &str)] = &[
    ("FerroGraficos", "Graficos"),
    ("FerroTeclado", "Teclado"),
    ("FerroMouse", "Mouse"),
    ("FerroSons", "Sons"),
    ("FerroDialogo", "Dialogo"),
    ("FerroTelas", "Telas"),
    ("FerroAreaTransferencia", "AreaTransferencia"),
    ("FerroNotificacao", "Notificacao"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedProgram {
    /// Nome do programa (`calculadora.fer`), usado nas mensagens de erro.
    pub name: String,
    pub source: String,
}

fn pack(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut raw = Vec::new();
    for (path, bytes) in files {
        raw.extend_from_slice(&(path.len() as u32).to_le_bytes());
        raw.extend_from_slice(path.as_bytes());
        raw.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        raw.extend_from_slice(bytes);
    }
    miniz_oxide::deflate::compress_to_vec(&raw, 9)
}

fn unpack(compressed: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let raw =
        miniz_oxide::inflate::decompress_to_vec_with_limit(compressed, MAX_PACKAGE_BYTES as usize)
            .map_err(|_| CORRUPTED.to_string())?;
    let mut files = Vec::new();
    let mut rest = raw.as_slice();
    let take = |count: usize, rest: &mut &[u8]| -> Result<Vec<u8>, String> {
        if rest.len() < count {
            return Err(CORRUPTED.into());
        }
        let (head, tail) = rest.split_at(count);
        *rest = tail;
        Ok(head.to_vec())
    };
    while !rest.is_empty() {
        let path_len =
            u32::from_le_bytes(take(4, &mut rest)?.try_into().expect("4 bytes")) as usize;
        if path_len > MAX_PATH_BYTES {
            return Err(CORRUPTED.into());
        }
        let path =
            String::from_utf8(take(path_len, &mut rest)?).map_err(|_| CORRUPTED.to_string())?;
        let len = u64::from_le_bytes(take(8, &mut rest)?.try_into().expect("8 bytes"));
        if len > MAX_PACKAGE_BYTES {
            return Err(CORRUPTED.into());
        }
        files.push((path, take(len as usize, &mut rest)?));
    }
    Ok(files)
}

fn program_from(files: Vec<(String, Vec<u8>)>) -> Result<EmbeddedProgram, String> {
    let (name, source) = files
        .into_iter()
        .next()
        .ok_or_else(|| CORRUPTED.to_string())?;
    Ok(EmbeddedProgram {
        name,
        source: String::from_utf8(source).map_err(|_| CORRUPTED.to_string())?,
    })
}

/// O executor com o programa gravado no fim, comprimido.
pub fn embed(executor: &[u8], program: &EmbeddedProgram) -> Vec<u8> {
    let package = pack(&[(program.name.as_str(), program.source.as_bytes())]);
    let mut bytes = Vec::with_capacity(executor.len() + package.len() + TRAILER_LEN);
    bytes.extend_from_slice(executor);
    bytes.extend_from_slice(&package);
    bytes.extend_from_slice(&(package.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    bytes.extend_from_slice(MAGIC);
    bytes
}

/// Tamanho do pacote, pelo trailer; `None` se não houver programa gravado.
fn parse_trailer(trailer: &[u8]) -> Result<Option<u64>, String> {
    if trailer.len() != TRAILER_LEN || &trailer[12..20] != MAGIC {
        return Ok(None);
    }
    let package_len = u64::from_le_bytes(trailer[0..8].try_into().expect("8 bytes"));
    let version = u32::from_le_bytes(trailer[8..12].try_into().expect("4 bytes"));
    if version != FORMAT_VERSION {
        return Err(format!(
            "Este executável foi gerado por outra versão do Ferro Studio (formato {version})."
        ));
    }
    if package_len > MAX_PACKAGE_BYTES {
        return Err(CORRUPTED.into());
    }
    Ok(Some(package_len))
}

/// O programa gravado em `bytes`, se houver.
pub fn extract(bytes: &[u8]) -> Result<Option<EmbeddedProgram>, String> {
    if bytes.len() < TRAILER_LEN {
        return Ok(None);
    }
    let end = bytes.len() - TRAILER_LEN;
    let Some(package_len) = parse_trailer(&bytes[end..])? else {
        return Ok(None);
    };
    let package_len = usize::try_from(package_len).map_err(|_| CORRUPTED.to_string())?;
    if package_len > end {
        return Err(CORRUPTED.into());
    }
    program_from(unpack(&bytes[end - package_len..end])?).map(Some)
}

/// Lê só o fim do arquivo: o executor não carrega a si mesmo inteiro na memória.
pub fn read_embedded(path: &Path) -> Result<Option<EmbeddedProgram>, String> {
    let io_error = |error: io::Error| format!("Não foi possível ler o executável: {error}");
    let mut file = File::open(path).map_err(io_error)?;
    let size = file.metadata().map_err(io_error)?.len();
    if size < TRAILER_LEN as u64 {
        return Ok(None);
    }
    let mut trailer = [0u8; TRAILER_LEN];
    file.seek(SeekFrom::End(-(TRAILER_LEN as i64)))
        .map_err(io_error)?;
    file.read_exact(&mut trailer).map_err(io_error)?;
    let Some(package_len) = parse_trailer(&trailer)? else {
        return Ok(None);
    };
    if package_len > size - TRAILER_LEN as u64 {
        return Err(CORRUPTED.into());
    }
    file.seek(SeekFrom::End(-(TRAILER_LEN as i64) - package_len as i64))
        .map_err(io_error)?;
    let mut package = vec![0u8; package_len as usize];
    file.read_exact(&mut package).map_err(io_error)?;
    program_from(unpack(&package)?).map(Some)
}

/// Compila a fonte para bytecode, com os diagnósticos já formatados.
pub fn compile(name: &str, source: &str) -> Result<Module, String> {
    let program = ferro_frontend::lower(source).map_err(|diagnostics| {
        diagnostics
            .iter()
            .map(|diagnostic| diagnostic.render(source, name))
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    ferro_bytecode::compile_ferro(&program).map_err(|error| {
        let span = ferro_hir::Span::new(error.span.start, error.span.end);
        ferro_hir::Diagnostic::error("ferro.compile-error", error.message, span)
            .render(source, name)
    })
}

/// Bibliotecas de janela que o programa usa (nomes como no código: `Graficos`).
pub fn window_libraries(module: &Module) -> Vec<&'static str> {
    let mut used: Vec<&'static str> = WINDOW_LIBRARIES
        .iter()
        .filter(|(library, _)| {
            module
                .natives
                .iter()
                .chain(module.native_consts.iter())
                .any(|native| native.library == *library)
        })
        .map(|(_, name)| *name)
        .collect();
    used.dedup();
    used
}

/// Confere se o programa pode virar executável: compila e não usa bibliotecas de janela.
pub fn check_packageable(name: &str, source: &str) -> Result<(), String> {
    let module = compile(name, source)?;
    let libraries = window_libraries(&module);
    if libraries.is_empty() {
        return Ok(());
    }
    Err(format!(
        "O executável ainda roda só programas de console, e este usa {}. Programas com janela, gráficos ou som continuam rodando na IDE.",
        libraries.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program() -> EmbeddedProgram {
        EmbeddedProgram {
            name: "ola.fer".into(),
            source: "funcao inicio() {\n    escreva(\"Olá, ção!\");\n}\n".into(),
        }
    }

    #[test]
    fn grava_e_le_o_programa_no_fim_do_executor() {
        let executor = b"\x7fELF executor de mentira".to_vec();
        let bytes = embed(&executor, &program());
        assert!(bytes.starts_with(&executor));
        assert_eq!(extract(&bytes).unwrap(), Some(program()));
        assert_eq!(
            extract(&executor).unwrap(),
            None,
            "o executor puro não tem programa"
        );
    }

    #[test]
    fn le_do_arquivo_sem_carregar_tudo() {
        let path = std::env::temp_dir().join(format!("ferro-executor-{}", std::process::id()));
        std::fs::write(&path, embed(&vec![0u8; 100_000], &program())).unwrap();
        assert_eq!(read_embedded(&path).unwrap(), Some(program()));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn trailer_corrompido_e_versao_desconhecida_sao_erros() {
        let mut bytes = embed(b"executor", &program());
        let len = bytes.len();
        bytes[len - 12..len - 8].copy_from_slice(&9u32.to_le_bytes());
        assert!(extract(&bytes).unwrap_err().contains("outra versão"));
        let mut bytes = embed(b"x", &program());
        let len = bytes.len();
        bytes[len - 20..len - 12].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(extract(&bytes).is_err());
        let mut bytes = embed(b"x", &program());
        let len = bytes.len();
        bytes[len - 25] ^= 0xff;
        assert!(
            extract(&bytes).is_err(),
            "pacote adulterado não descomprime"
        );
    }

    #[test]
    fn o_programa_vai_comprimido() {
        let source = "funcao inicio() {\n    escreva(\"repete \");\n}\n".repeat(200);
        let program = EmbeddedProgram {
            name: "grande.fer".into(),
            source,
        };
        let bytes = embed(b"", &program);
        assert!(
            bytes.len() < program.source.len() / 10,
            "{} bytes",
            bytes.len()
        );
        assert_eq!(extract(&bytes).unwrap(), Some(program));
    }

    #[test]
    fn programas_de_console_podem_virar_executavel() {
        assert!(check_packageable("ola.fer", &program().source).is_ok());
        let erro =
            check_packageable("ruim.fer", "funcao inicio() {\n    escreva(x);\n}\n").unwrap_err();
        assert!(erro.contains("ruim.fer"), "{erro}");
    }

    #[test]
    fn programas_com_janela_ainda_nao() {
        let source = "funcao inicio() {\n    Graficos.iniciar_modo_grafico(verdadeiro);\n}\n";
        match check_packageable("jogo.fer", source) {
            Err(message) => assert!(message.contains("Graficos"), "{message}"),
            Ok(()) => panic!("um programa com Graficos não deveria virar executável de console"),
        }
    }
}
