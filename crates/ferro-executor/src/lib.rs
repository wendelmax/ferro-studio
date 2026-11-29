//! Programas Ferro como executáveis (`.exe` no Windows, binário no Linux e no
//! macOS) que rodam em qualquer computador, sem a IDE e sem Rust instalado.
//!
//! O executável é uma cópia do executor (a VM Ferro com as bibliotecas padrão)
//! com o programa gravado no fim do arquivo:
//!
//! ```text
//! [executor][fonte .fer][nome][tamanho do nome: u32][tamanho da fonte: u64][versão: u32]["FERROEXE"]
//! ```
//!
//! Ao iniciar, o executor lê o próprio arquivo, encontra o programa pelo
//! trailer e o executa. A fonte é compilada para bytecode ao iniciar, o que
//! mantém o formato independente da versão do bytecode.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use ferro_bytecode::Module;

const MAGIC: &[u8; 8] = b"FERROEXE";
const FORMAT_VERSION: u32 = 1;
const TRAILER_LEN: usize = 4 + 8 + 4 + 8;
/// Limite de sanidade para não alocar memória absurda com um trailer corrompido.
const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_NAME_BYTES: u32 = 4096;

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

/// O executor com o programa gravado no fim.
pub fn embed(executor: &[u8], program: &EmbeddedProgram) -> Vec<u8> {
    let source = program.source.as_bytes();
    let name = program.name.as_bytes();
    let mut bytes = Vec::with_capacity(executor.len() + source.len() + name.len() + TRAILER_LEN);
    bytes.extend_from_slice(executor);
    bytes.extend_from_slice(source);
    bytes.extend_from_slice(name);
    bytes.extend_from_slice(&(name.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(source.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    bytes.extend_from_slice(MAGIC);
    bytes
}

struct Trailer {
    name_len: u32,
    source_len: u64,
}

fn parse_trailer(trailer: &[u8]) -> Result<Option<Trailer>, String> {
    if trailer.len() != TRAILER_LEN || &trailer[16..24] != MAGIC {
        return Ok(None);
    }
    let name_len = u32::from_le_bytes(trailer[0..4].try_into().expect("4 bytes"));
    let source_len = u64::from_le_bytes(trailer[4..12].try_into().expect("8 bytes"));
    let version = u32::from_le_bytes(trailer[12..16].try_into().expect("4 bytes"));
    if version != FORMAT_VERSION {
        return Err(format!(
            "Este executável foi gerado por outra versão do Ferro Studio (formato {version})."
        ));
    }
    if name_len > MAX_NAME_BYTES || source_len > MAX_SOURCE_BYTES {
        return Err("O programa gravado neste executável está corrompido.".into());
    }
    Ok(Some(Trailer {
        name_len,
        source_len,
    }))
}

fn decode(name: Vec<u8>, source: Vec<u8>) -> Result<EmbeddedProgram, String> {
    let corrupted = |_| "O programa gravado neste executável está corrompido.".to_string();
    Ok(EmbeddedProgram {
        name: String::from_utf8(name).map_err(corrupted)?,
        source: String::from_utf8(source).map_err(corrupted)?,
    })
}

/// O programa gravado em `bytes`, se houver.
pub fn extract(bytes: &[u8]) -> Result<Option<EmbeddedProgram>, String> {
    if bytes.len() < TRAILER_LEN {
        return Ok(None);
    }
    let Some(trailer) = parse_trailer(&bytes[bytes.len() - TRAILER_LEN..])? else {
        return Ok(None);
    };
    let payload = trailer.source_len as usize + trailer.name_len as usize;
    let end = bytes.len() - TRAILER_LEN;
    if payload > end {
        return Err("O programa gravado neste executável está corrompido.".into());
    }
    let start = end - payload;
    let source_end = start + trailer.source_len as usize;
    decode(
        bytes[source_end..end].to_vec(),
        bytes[start..source_end].to_vec(),
    )
    .map(Some)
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
    let Some(trailer) = parse_trailer(&trailer)? else {
        return Ok(None);
    };
    let payload = trailer.source_len + u64::from(trailer.name_len);
    if payload > size - TRAILER_LEN as u64 {
        return Err("O programa gravado neste executável está corrompido.".into());
    }
    file.seek(SeekFrom::End(-(TRAILER_LEN as i64) - payload as i64))
        .map_err(io_error)?;
    let mut source = vec![0u8; trailer.source_len as usize];
    file.read_exact(&mut source).map_err(io_error)?;
    let mut name = vec![0u8; trailer.name_len as usize];
    file.read_exact(&mut name).map_err(io_error)?;
    decode(name, source).map(Some)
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
