use std::fs;
use std::path::Path;

fn snippets_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/desktop/src/assets/tips/snippets")
}

#[test]
fn every_snippet_compiles_with_lower() {
    let dir = snippets_dir();
    assert!(
        dir.is_dir(),
        "diretório de snippets não existe: {}",
        dir.display()
    );

    let mut entries: Vec<_> = fs::read_dir(&dir)
        .expect("falha ao ler diretório de snippets")
        .map(|entry| entry.expect("falha ao ler entrada de snippet"))
        .collect();
    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("fer") {
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().into_owned();
        let source = fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("falha ao ler {file_name}: {error}"));
        ferro_frontend::lower(&source)
            .unwrap_or_else(|errors| panic!("snippet {file_name} não compila: {errors:?}"));
    }
}

#[test]
fn at_least_sixty_snippets() {
    let dir = snippets_dir();
    assert!(
        dir.is_dir(),
        "diretório de snippets não existe: {}",
        dir.display()
    );

    let count = fs::read_dir(&dir)
        .expect("falha ao ler diretório de snippets")
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .path()
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext == "fer")
        })
        .count();

    assert!(
        count >= 60,
        "esperava ao menos 60 snippets .fer, encontrado {count}"
    );
}
