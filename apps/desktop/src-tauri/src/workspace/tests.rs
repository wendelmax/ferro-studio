use std::path::PathBuf;

use super::{
    WorkspaceEntry, WorkspaceSession, cargo_project_for_source, list_entries, rename_relative_file,
    restore_saved_workspace, save_last_workspace, workspace_preference_key,
};
#[cfg(unix)]
use super::{copy_selected_files_from_dir_with_hook, open_selected_file_with_hook};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

#[test]
fn image_preview_data_url_uses_the_image_mime_and_rejects_other_files() {
    assert_eq!(
        super::image_data_url("PNG", b"png-bytes").unwrap(),
        "data:image/png;base64,cG5nLWJ5dGVz"
    );
    assert!(super::image_data_url("wav", b"audio").is_err());
}

struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "ferro-workspace-test-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn rejects_unsafe_project_paths() {
    let root = TempDir::new();
    let manifest = root.0.join("demo.programa");
    fs::write(
        &manifest,
        r#"<Programa Nome="Demo" Formato="1" ProjetoInicial="App">
            <Projeto Nome="App" Caminho="../App/app.projeto" />
        </Programa>"#,
    )
    .unwrap();
    assert!(super::load_workspace_programa(&root.0).is_err());
    #[cfg(unix)]
    {
        let outside = TempDir::new();
        fs::write(
            outside.0.join("app.projeto"),
            r#"<Projeto Nome="App" JanelaInicial="Principal" />"#,
        )
        .unwrap();
        std::os::unix::fs::symlink(&outside.0, root.0.join("App")).unwrap();
        let text = fs::read_to_string(&manifest)
            .unwrap()
            .replace("../App", "App");
        fs::write(&manifest, text).unwrap();
        assert!(super::load_workspace_programa(&root.0).is_err());
    }
}

#[test]
fn workspace_programa_edits_references_but_keeps_selection_and_closing_in_session() {
    let parent = TempDir::new();
    let options = super::ProgramaTemplateOptions {
        console: false,
        game: true,
        logic: true,
        resources: true,
        programa_name: None,
    };
    let (root, entry) = super::create_multi_project_in(&parent.0, "Demo", &options).unwrap();
    assert_eq!(entry, "Demo/principal.fer");
    let manifest = root.join("demo.programa");
    let sprites = root.join("Sprites/sprites.projeto");
    let inventory = fs::read_to_string(&sprites).unwrap().replace(
        "</Projeto>",
        "    <Recurso Nome=\"retrato\" Arquivo=\"recursos/retrato.png\" Tipo=\"Imagem\" />\n</Projeto>",
    );
    fs::write(&sprites, inventory).unwrap();
    fs::write(root.join("Sprites/recursos/retrato.png"), b"imagem").unwrap();
    super::create_desktop_project_in(&root, "Outra", None).unwrap();
    let with_second_project = fs::read_to_string(&manifest).unwrap().replace(
        "</Programa>",
        "<Projeto Nome=\"Outra\" Caminho=\"Outra/outra.projeto\" />\n</Programa>",
    );
    fs::write(&manifest, with_second_project).unwrap();
    let original = fs::read_to_string(&manifest).unwrap();
    let session = WorkspaceSession::default();
    let id = session.register(root.clone()).unwrap();
    let error = session
        .programa_for_cargo(&id, "demo.programa")
        .unwrap_err();
    assert!(
        error.contains("workspace Cargo") && error.contains("Macroquad"),
        "{error}"
    );
    assert!(session.set_programa_initial(&id, "Regras").is_err());
    assert_eq!(
        session.set_programa_initial(&id, "Outra").unwrap().initial,
        "Outra"
    );
    assert_eq!(
        session
            .programa_for_run(&id, "demo.programa")
            .unwrap()
            .1
            .initial,
        "Outra"
    );
    assert_eq!(
        session
            .programa_for_cargo(&id, "demo.programa")
            .unwrap()
            .initial,
        "Outra"
    );
    assert!(
        session
            .set_programa_closed(&id, "Regras", true)
            .unwrap()
            .projects
            .iter()
            .find(|p| p.key == "Regras")
            .unwrap()
            .closed
    );
    assert_eq!(fs::read_to_string(&manifest).unwrap(), original);
    assert!(root.join("Regras/regras.fer").is_file());
    let updated = session
        .edit_programa_reference(&id, "Demo", "Regras", "Demo/demo.projeto", false)
        .unwrap();
    let payload = serde_json::to_value(&updated.info).unwrap();
    let projects = payload["projects"].as_array().unwrap();
    let recursos = projects
        .iter()
        .find(|project| project["key"] == "Sprites")
        .unwrap();
    assert_eq!(recursos["namespace"]["name"], "Sprites");
    assert_eq!(
        recursos["namespace"]["constants"],
        serde_json::json!(["nave", "moeda", "som_moeda", "retrato"])
    );
    let regras = projects
        .iter()
        .find(|project| project["key"] == "Regras")
        .unwrap();
    assert_eq!(
        regras["namespace"]["functions"],
        serde_json::json!(["colide", "limitar", "mover", "pontos_da_moeda"])
    );
    let signature = regras["namespace"]["functionSignatures"]["colide"]["signature"]
        .as_str()
        .expect("namespace exposes typed signature metadata");
    assert!(signature.starts_with("colide("));
    assert!(
        !regras["namespace"]["functionSignatures"]["colide"]["description"]
            .as_str()
            .unwrap_or_default()
            .is_empty()
    );
    assert_eq!(
        updated.source,
        fs::read_to_string(root.join("Demo/demo.projeto")).unwrap()
    );
    assert!(
        !updated
            .info
            .projects
            .iter()
            .find(|p| p.key == "Demo")
            .unwrap()
            .references
            .contains(&"Regras".into())
    );
    session
        .edit_programa_reference(&id, "Demo", "Regras", "Demo/demo.projeto", true)
        .unwrap();
    let project = root.join("Demo/demo.projeto");
    let before = fs::read_to_string(&project).unwrap();
    assert!(
        session
            .edit_programa_reference(&id, "Demo", "Demo", "Demo/demo.projeto", true)
            .is_err()
    );
    assert_eq!(fs::read_to_string(project).unwrap(), before);
}

#[test]
fn workspace_programa_rejects_reference_edits_after_manifest_path_changes() {
    let root = TempDir::new();
    let programa = root.0.join("arcade.programa");
    let original = r#"<Programa Nome="Arcade" Formato="1" ProjetoInicial="App">
        <Projeto Nome="App" Caminho="Antigo/app.projeto" />
        <Projeto Nome="Lib" Caminho="Lib/lib.projeto" />
        <Projeto Nome="Extra" Caminho="Extra/extra.projeto" />
    </Programa>"#;
    fs::write(&programa, original).unwrap();
    let app =
        r#"<Projeto Nome="App" JanelaInicial="Principal"><Referencia Projeto="Lib" /></Projeto>"#;
    let library = r#"<Projeto Nome="Biblioteca" Tipo="Biblioteca" Finalidade="Logica" />"#;
    for (path, source) in [
        ("Antigo/app.projeto", app),
        ("Novo/app.projeto", app),
        ("Lib/lib.projeto", library),
        ("Extra/extra.projeto", library),
    ] {
        let path = root.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    let session = WorkspaceSession::default();
    let id = session.register(root.0.clone()).unwrap();
    let (_, loaded) = session.programa_for_run(&id, "arcade.programa").unwrap();
    assert_eq!(
        loaded.initial_project().path,
        loaded.root.join("Antigo/app.projeto")
    );
    fs::write(
        &programa,
        original.replace("Antigo/app.projeto", "Novo/app.projeto"),
    )
    .unwrap();
    for (reference, add) in [("Extra", true), ("Lib", false)] {
        let error = session
            .edit_programa_reference(&id, "App", reference, "Antigo/app.projeto", add)
            .err()
            .expect("o destino bloqueado não é mais o manifesto de App");
        assert!(error.contains("Atualize o Explorador"), "{error}");
        assert_eq!(
            fs::read_to_string(root.0.join("Antigo/app.projeto")).unwrap(),
            app
        );
        assert_eq!(
            fs::read_to_string(root.0.join("Novo/app.projeto")).unwrap(),
            app
        );
    }
    let edit = session
        .edit_programa_reference(&id, "App", "Extra", "Novo\\app.projeto", true)
        .unwrap();
    assert!(edit.source.contains("Projeto=\"Extra\""));
    assert_eq!(
        fs::read_to_string(root.0.join("Novo/app.projeto")).unwrap(),
        edit.source
    );
    assert_eq!(
        fs::read_to_string(root.0.join("Antigo/app.projeto")).unwrap(),
        app
    );
}

#[test]
fn workspace_programa_assigns_distinct_entries_in_a_shared_folder() {
    let root = TempDir::new();
    fs::write(
        root.0.join("arcade.programa"),
        r#"<Programa Nome="Arcade" Formato="1" ProjetoInicial="A">
        <Projeto Nome="A" Caminho="a.projeto" /><Projeto Nome="B" Caminho="b.projeto" />
    </Programa>"#,
    )
    .unwrap();
    for key in ["a", "b"] {
        fs::write(root.0.join(format!("{key}.projeto")), format!(
            r#"<Projeto Nome="{key}" Tipo="Jogo" Entrada="{key}.fer"><Janela Titulo="{key}" Largura="300" Altura="200" /></Projeto>"#
        )).unwrap();
        fs::write(root.0.join(format!("{key}.fer")), "funcao inicio() {}").unwrap();
    }
    let (_, programa) = super::load_workspace_programa(&root.0).unwrap().unwrap();
    let owner = |name: &str| {
        super::programa::project_for_path(&programa, &programa.root.join(name))
            .map(|p| p.key.as_str())
    };
    assert_eq!(owner("a.fer"), Some("A"));
    assert_eq!(owner("b.fer"), Some("B"));
    assert_eq!(owner("comum.fer"), None);
}

#[test]
fn library_items_become_resources_of_the_programa_library() {
    let parent = TempDir::new();
    let options = super::ProgramaTemplateOptions {
        console: false,
        game: false,
        logic: false,
        resources: true,
        programa_name: None,
    };
    let (root, _) = super::create_multi_project_in(&parent.0, "Painel", &options).unwrap();
    let session = WorkspaceSession::default();
    let id = session.register(root.clone()).unwrap();
    let paths = [
        "sprites/nave_azul.png".to_owned(),
        "sons/bipe.wav".to_owned(),
    ];
    let added = session
        .add_library_to_programa(&id, "Sprites", &paths, Some("Painel"))
        .unwrap();
    assert_eq!(added.constants, ["Sprites.nave_azul", "Sprites.bipe"]);
    assert_eq!(added.copied, 2);
    // O modelo já referencia Sprites a partir do projeto de partida.
    assert!(!added.reference_added);
    assert!(
        root.join("Sprites/recursos/sprites/nave_azul.png")
            .is_file()
    );
    assert!(root.join("Sprites/recursos/sons/bipe.wav").is_file());
    let manifest = fs::read_to_string(root.join("Sprites/sprites.projeto")).unwrap();
    assert!(manifest.contains("Nome=\"nave_azul\""), "{manifest}");
    assert!(manifest.contains("Tipo=\"Som\""), "{manifest}");
    // De novo: nada repetido, nada copiado.
    let again = session
        .add_library_to_programa(&id, "Sprites", &paths[..1], Some("Painel"))
        .unwrap();
    assert_eq!(again.constants, ["Sprites.nave_azul"]);
    assert_eq!(again.copied, 0);
    let manifest = fs::read_to_string(root.join("Sprites/sprites.projeto")).unwrap();
    assert_eq!(manifest.matches("nave_azul").count(), 2, "{manifest}");
    // Sem a referência, o projeto que vai usar a ganha.
    let app = root.join("Painel/painel.projeto");
    let text = fs::read_to_string(&app).unwrap();
    fs::write(&app, text.replace("<Referencia Projeto=\"Sprites\" />", "")).unwrap();
    let referenced = session
        .add_library_to_programa(
            &id,
            "Sprites",
            &["sprites/moeda.png".to_owned()],
            Some("Painel"),
        )
        .unwrap();
    assert!(referenced.reference_added);
    assert!(
        fs::read_to_string(&app)
            .unwrap()
            .contains("<Referencia Projeto=\"Sprites\"")
    );
    // Só numa biblioteca de recursos.
    match session.add_library_to_programa(&id, "Painel", &paths, None) {
        Err(error) => assert!(
            error.contains("não é uma biblioteca de recursos"),
            "{error}"
        ),
        Ok(_) => panic!("Painel não é biblioteca de recursos"),
    }
}

#[test]
fn console_programa_template_opens_the_entry_and_lists_a_console_project() {
    let parent = TempDir::new();
    let options = super::ProgramaTemplateOptions {
        game: false,
        console: true,
        logic: true,
        resources: false,
        programa_name: Some("Calculadora".into()),
    };
    let (root, open_path) = super::create_multi_project_in(&parent.0, "Calc", &options).unwrap();
    assert_eq!(open_path, "Calc/principal.fer");
    let session = WorkspaceSession::default();
    let id = session.register(root.clone()).unwrap();
    let info = serde_json::to_value(session.set_programa_initial(&id, "Calc").unwrap()).unwrap();
    let start = info["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["key"] == "Calc")
        .unwrap();
    assert_eq!(start["kind"], "console");
    assert_eq!(start["startPath"], "Calc/principal.fer");
    let main = fs::read_to_string(root.join("Calc/principal.fer")).unwrap();
    assert!(main.contains("Regras.dobro"), "{main}");
}

#[test]
fn workspace_programa_diagnostics_identify_the_library_or_the_design() {
    let parent = TempDir::new();
    let options = super::ProgramaTemplateOptions {
        console: false,
        game: false,
        logic: true,
        resources: false,
        programa_name: None,
    };
    let (root, entry) = super::create_multi_project_in(&parent.0, "Demo", &options).unwrap();
    let design = fs::read_to_string(root.join(&entry)).unwrap();
    fs::write(
        root.join("Regras/regras.fer"),
        "funcao calc() -> inteiro { retorne \"abc\"; }\n",
    )
    .unwrap();
    let inspection = super::programa::inspect_programa_file(&root, &entry, &design)
        .unwrap()
        .unwrap();
    assert!(
        inspection
            .diagnostics
            .iter()
            .any(|item| item.file.as_deref() == Some("Regras/regras.fer"))
    );
    fs::write(
        root.join("Regras/regras.fer"),
        "funcao calc() -> inteiro { retorne 1; }\n",
    )
    .unwrap();
    let edited = r#"<Janela Nome="Principal" Titulo="Demo" Largura="200" Altura="100" AoAbrir="inexistente" />"#;
    let inspection = super::programa::inspect_programa_file(&root, &entry, edited)
        .unwrap()
        .unwrap();
    assert!(
        inspection
            .diagnostics
            .iter()
            .any(|item| item.file.as_deref() == Some(entry.as_str())
                && item.message.contains("inexistente"))
    );
}

#[test]
fn workspace_preference_key_is_stable_and_unique_per_canonical_root() {
    let first = TempDir::new();
    let second = TempDir::new();

    let key = workspace_preference_key(&first.0);

    assert_eq!(key, workspace_preference_key(&first.0));
    assert_ne!(key, workspace_preference_key(&second.0));
    assert!(key.starts_with("sha256-"));
    assert_eq!(key.len(), "sha256-".len() + 64);
}

fn file_paths(entries: &[WorkspaceEntry], output: &mut Vec<String>) {
    for entry in entries {
        match entry {
            WorkspaceEntry::Folder { path, entries, .. } => {
                assert!(!Path::new(path).is_absolute());
                file_paths(entries, output);
            }
            WorkspaceEntry::File { path, .. } => output.push(path.clone()),
        }
    }
}

#[test]
fn lists_supported_files_recursively_and_ignores_other_extensions() {
    let temp = TempDir::new();
    fs::create_dir_all(temp.0.join("aula/subpasta")).unwrap();
    fs::write(temp.0.join("inicio.FER"), "funcao inicio() {}").unwrap();
    fs::write(temp.0.join("aula/exercicio.licao"), "{}").unwrap();
    fs::write(temp.0.join("aula/subpasta/rust.fer"), "funcao").unwrap();
    fs::write(temp.0.join("aula/subpasta/main.rs"), "fn main() {}").unwrap();
    fs::write(temp.0.join("legado.por"), "programa {}").unwrap();
    fs::write(temp.0.join("legado.pex"), "{}").unwrap();
    fs::write(temp.0.join("notas.txt"), "ignorar").unwrap();

    let entries = list_entries(&temp.0).unwrap();
    let mut paths = Vec::new();
    file_paths(&entries, &mut paths);
    paths.sort();

    assert_eq!(
        paths,
        [
            "aula/exercicio.licao",
            "aula/subpasta/main.rs",
            "aula/subpasta/rust.fer",
            "inicio.FER"
        ]
    );
}

#[test]
fn finds_the_project_folder_and_manifest_of_a_screen() {
    let temp = TempDir::new();
    fs::create_dir_all(temp.0.join("App")).unwrap();
    fs::write(temp.0.join("App/JanelaPrincipal.design"), "<Janela />").unwrap();
    fs::write(
        temp.0.join("App/app.projeto"),
        "<Projeto Permissoes=\"Dialogo\" />",
    )
    .unwrap();
    fs::write(temp.0.join("Solta.design"), "<Janela />").unwrap();
    let session = WorkspaceSession::default();
    let id = session.register(temp.0.clone()).unwrap();
    let (folder, manifest) =
        super::screen_project(&session, &id, "App/JanelaPrincipal.design").unwrap();
    assert!(folder.ends_with("App"));
    assert!(manifest.unwrap().contains("Permissoes"));
    fs::create_dir_all(temp.0.join("App/Sobre.tela")).unwrap();
    fs::write(temp.0.join("App/Sobre.tela/Sobre.design"), "<Janela />").unwrap();
    let (bundle, manifest) =
        super::screen_project(&session, &id, "App/Sobre.tela/Sobre.design").unwrap();
    assert_eq!(bundle, folder, "a pasta da tela fica dentro do projeto");
    assert!(manifest.is_some());
    let (_, none) = super::screen_project(&session, &id, "Solta.design").unwrap();
    assert!(none.is_none(), "tela fora de um projeto não tem manifesto");
    assert!(super::screen_project(&session, &id, "../fora.design").is_err());
}

#[test]
fn creates_the_counter_example_project() {
    let temp = TempDir::new();
    let folder = super::create_desktop_project_in(&temp.0, "Contador", Some("contador")).unwrap();
    assert!(folder.join("contador.projeto").is_file());
    assert!(
        folder
            .join("JanelaPrincipal.tela/JanelaPrincipal.design")
            .is_file()
    );
    assert!(
        fs::read_to_string(folder.join("JanelaPrincipal.tela/JanelaPrincipal.fer"))
            .unwrap()
            .contains("btnInc_clicar")
    );
    assert!(super::create_desktop_project_in(&temp.0, "Outro", Some("nada")).is_err());
    assert!(
        !temp.0.join("Outro").exists(),
        "exemplo desconhecido não deixa pasta pela metade"
    );
}

#[test]
fn creates_a_screen_folder_with_design_and_code() {
    let temp = TempDir::new();
    let design = super::create_screen_in(&temp.0, " TelaCadastro ").unwrap();
    assert!(design.ends_with("TelaCadastro.tela/TelaCadastro.design"));
    let code = fs::read_to_string(temp.0.join("TelaCadastro.tela/TelaCadastro.fer")).unwrap();
    assert!(code.contains("Código da tela TelaCadastro"), "{code}");
    let again = super::create_screen_in(&temp.0, "TelaCadastro").unwrap_err();
    assert!(again.contains("já tem a tela"), "{again}");
    fs::write(temp.0.join("Solta.design"), "<Janela />").unwrap();
    assert!(
        super::create_screen_in(&temp.0, "Solta").is_err(),
        "nem com a solta"
    );
    assert!(super::create_screen_in(&temp.0, "Tela Nova").is_err());
    assert!(!temp.0.join("Tela Nova.tela").exists());
}

#[test]
fn converts_a_loose_screen_into_its_folder() {
    let temp = TempDir::new();
    fs::write(temp.0.join("Sobre.design"), "<Janela />").unwrap();
    fs::write(temp.0.join("Sobre.fer"), "// sobre").unwrap();
    let moves = super::convert_screen_in(&temp.0.join("Sobre.design")).unwrap();
    assert_eq!(moves.len(), 2);
    assert!(!temp.0.join("Sobre.design").exists());
    assert_eq!(
        fs::read_to_string(temp.0.join("Sobre.tela/Sobre.fer")).unwrap(),
        "// sobre"
    );
    let twice = super::convert_screen_in(&temp.0.join("Sobre.tela/Sobre.design")).unwrap_err();
    assert!(twice.contains("já está na pasta"), "{twice}");

    fs::write(temp.0.join("Ajuda.design"), "<Janela />").unwrap();
    super::convert_screen_in(&temp.0.join("Ajuda.design")).unwrap();
    assert!(
        temp.0.join("Ajuda.tela/Ajuda.fer").is_file(),
        "cria o código"
    );

    fs::write(temp.0.join("Fim.design"), "<Janela />").unwrap();
    fs::create_dir(temp.0.join("Fim.tela")).unwrap();
    let taken = super::convert_screen_in(&temp.0.join("Fim.design")).unwrap_err();
    assert!(taken.contains("Já existe a pasta"), "{taken}");
    assert!(temp.0.join("Fim.design").is_file(), "não mexe na tela");
}

#[test]
fn renames_a_screen_and_everything_that_uses_its_name() {
    let temp = TempDir::new();
    let template = ferro_projeto::project::example_template("contador", "Contador").unwrap();
    let root = super::create_project_in(&temp.0, "Contador", &template).unwrap();
    super::create_screen_in(&root, "Sobre").unwrap();
    fs::write(
        root.join("Sobre.tela/Sobre.fer"),
        "funcao voltar(tela: Sobre) -> Sobre {\n    Telas.abrir(\"JanelaPrincipal\");\n    retorne tela;\n}\n",
    )
    .unwrap();
    let design = root.join("JanelaPrincipal.tela/JanelaPrincipal.design");
    let renamed = super::rename_screen_in(&design, "TelaContador").unwrap();

    let folder = root.join("TelaContador.tela");
    assert!(!root.join("JanelaPrincipal.tela").exists());
    assert_eq!(renamed.moved[0].1, folder.join("TelaContador.design"));
    let design = fs::read_to_string(folder.join("TelaContador.design")).unwrap();
    assert!(design.contains("Nome=\"TelaContador\""), "{design}");
    let code = fs::read_to_string(folder.join("TelaContador.fer")).unwrap();
    assert!(
        code.contains("(tela: TelaContador) -> TelaContador"),
        "{code}"
    );
    assert!(
        code.starts_with("// Código da tela TelaContador."),
        "{code}"
    );
    let other = fs::read_to_string(root.join("Sobre.tela/Sobre.fer")).unwrap();
    assert!(other.contains("Telas.abrir(\"TelaContador\")"), "{other}");
    let manifest = fs::read_to_string(root.join("contador.projeto")).unwrap();
    assert!(
        manifest.contains("JanelaInicial=\"TelaContador\""),
        "{manifest}"
    );
    assert_eq!(renamed.changed.len(), 2, "{:?}", renamed.changed);

    let taken = super::rename_screen_in(&folder.join("TelaContador.design"), "Sobre");
    assert!(taken.unwrap_err().contains("já tem a tela"));
    let invalid = super::rename_screen_in(&folder.join("TelaContador.design"), "Tela Nova");
    assert!(invalid.is_err());
    assert!(folder.join("TelaContador.design").is_file(), "nada mudou");
}

#[test]
fn renames_a_loose_screen_in_place() {
    let temp = TempDir::new();
    fs::write(
        temp.0.join("Velha.design"),
        "<Janela Nome=\"Velha\" Titulo=\"T\" Largura=\"10\" Altura=\"10\" />\n",
    )
    .unwrap();
    let renamed = super::rename_screen_in(&temp.0.join("Velha.design"), "Nova").unwrap();
    assert_eq!(
        renamed.moved,
        [(temp.0.join("Velha.design"), temp.0.join("Nova.design"))]
    );
    assert!(temp.0.join("Nova.design").is_file());
}

#[test]
fn adds_a_permission_to_the_project_of_a_screen() {
    let temp = TempDir::new();
    let template = ferro_projeto::project::desktop_template("App").unwrap();
    let root = super::create_project_in(&temp.0, "App", &template).unwrap();
    let design = root.join("JanelaPrincipal.tela/JanelaPrincipal.design");
    let manifest = super::permission_manifest(&root, &design).unwrap();
    assert_eq!(manifest, root.join("app.projeto"));
    assert!(super::add_permission_in(&root, &design, "outro.projeto", "Dialogo").is_err());
    assert!(
        !fs::read_to_string(&manifest)
            .unwrap()
            .contains("Permissoes=")
    );
    let added = super::add_permission_in(&root, &design, "app.projeto", "Dialogo").unwrap();
    let source = added.source;
    assert!(source.contains("Permissoes=\"Dialogo\""), "{source}");
    assert_eq!(fs::read_to_string(&manifest).unwrap(), source);
    assert!(super::add_permission_in(&root, &design, "app.projeto", "Rede").is_err());
    fs::write(temp.0.join("Solta.design"), "<Janela />").unwrap();
    let without = super::permission_manifest(&temp.0, &temp.0.join("Solta.design"));
    assert!(without.unwrap_err().contains(".projeto"));
}

#[test]
fn creates_a_program_project_that_runs() {
    let temp = TempDir::new();
    let folder = super::create_program_project_in(&temp.0, "Notas {da} turma").unwrap();
    let entries = list_entries(&folder).unwrap();
    let mut paths = Vec::new();
    file_paths(&entries, &mut paths);
    assert_eq!(paths, [super::PROGRAM_FILE]);
    let source = fs::read_to_string(folder.join(super::PROGRAM_FILE)).unwrap();
    assert!(source.starts_with("// Notas {da} turma:"), "{source}");
    let inspection = ferro_service::inspect_ferro_rs(&source);
    assert!(inspection.diagnostics.is_empty(), "{source}");
    let again = super::create_program_project_in(&temp.0, "Notas {da} turma").unwrap_err();
    assert!(again.contains("Já existe uma pasta"), "{again}");
}

#[test]
fn creates_the_study_diary_example_with_its_three_screens() {
    let temp = TempDir::new();
    let folder =
        super::create_desktop_project_in(&temp.0, "Diário de Estudos", Some("estudos")).unwrap();
    for screen in ["JanelaPrincipal", "NovaMateria", "Sobre"] {
        assert!(
            folder
                .join(format!("{screen}.tela/{screen}.design"))
                .is_file(),
            "{screen}"
        );
        assert!(
            folder.join(format!("{screen}.tela/{screen}.fer")).is_file(),
            "{screen}"
        );
    }
}

#[test]
fn game_example_creates_a_game_project() {
    let temp = TempDir::new();
    let folder =
        super::create_desktop_project_in(&temp.0, "Coletor", Some("coletor-de-estrelas")).unwrap();
    // O Coletor de estrelas é um `.programa`: Jogo, Regras e Visual.
    assert!(folder.join("coletor-de-estrelas.programa").is_file());
    assert!(folder.join("Visual/visual.fer").is_file());
    let (_, window) = crate::game_project_of(&folder.join("Jogo")).expect("é um projeto de jogo");
    assert_eq!((window.width, window.height), (640, 480));
}

#[test]
fn library_example_writes_its_sprites_and_sounds() {
    let temp = TempDir::new();
    let folder =
        super::create_desktop_project_in(&temp.0, "Tijolos", Some("quebra-tijolos")).unwrap();
    let bola = fs::read(folder.join("recursos/sprites/bola.png")).unwrap();
    assert_eq!(&bola[1..4], b"PNG");
    let bipe = fs::read(folder.join("recursos/sons/bipe.wav")).unwrap();
    assert_eq!(&bipe[..4], b"RIFF");
}

#[test]
fn create_game_project_makes_a_programa_with_game_rules_and_sprites() {
    let temp = TempDir::new();
    let folder = create_game_project_in(&temp.0, "Meu Jogo").unwrap();
    assert!(folder.join("meu-jogo.programa").is_file());
    assert!(folder.join("Jogo/principal.fer").is_file());
    assert!(folder.join("Regras/regras.fer").is_file());
    let png = fs::read(folder.join("Sprites/recursos/sprites/nave_azul.png")).unwrap();
    assert_eq!(&png[1..4], b"PNG");
    // O projeto Jogo continua sendo reconhecido como jogo, com a janela.
    let (root, window) =
        crate::game_project_of(&folder.join("Jogo")).expect("é um projeto de jogo");
    assert_eq!(root, folder.join("Jogo"));
    assert_eq!((window.width, window.height), (800, 600));
    // E o programa liga as bibliotecas.
    let prepared = ferro_service::prepare_programa(&folder, None)
        .unwrap()
        .unwrap();
    assert!(prepared.game_window().is_some());
    // Um aplicativo desktop não é jogo.
    let app = super::create_desktop_project_in(&temp.0, "App", None).unwrap();
    assert!(crate::game_project_of(&app).is_none());
}

#[test]
fn ferro_rust_context_rejects_deep_game_entry_but_stops_at_workspace_root() {
    let temp = TempDir::new();
    let root = fs::canonicalize(&temp.0).unwrap();
    let entry = "a/b/c/d/e/f/g/h/principal.fer";
    let source = root.join(entry);
    let inner = root.join("a");
    fs::create_dir_all(source.parent().unwrap()).unwrap();
    fs::write(&source, "funcao inicio() {}").unwrap();
    fs::write(
        root.join("jogo.projeto"),
        format!(r#"<Projeto Nome="Jogo" Tipo="Jogo" Entrada="{entry}"><Janela /></Projeto>"#),
    )
    .unwrap();
    let session = super::WorkspaceSession::default();
    let outer_id = session.register(root).unwrap();
    let inner_id = session.register(inner).unwrap();
    let error =
        crate::check_ferro_rust_context(&session, Some(&outer_id), Some(entry)).unwrap_err();
    assert!(error.contains("exportação Macroquad"), "{error}");
    assert!(
        crate::check_ferro_rust_context(
            &session,
            Some(&inner_id),
            Some("b/c/d/e/f/g/h/principal.fer")
        )
        .is_ok()
    );
    assert!(crate::check_ferro_rust_context(&session, None, None).is_ok());
}

#[test]
fn ferro_rust_context_rejects_invalid_workspace_or_source() {
    let temp = TempDir::new();
    let session = super::WorkspaceSession::default();
    let id = session
        .register(fs::canonicalize(&temp.0).unwrap())
        .unwrap();
    fs::write(temp.0.join("avulso.fer"), "funcao inicio() {}").unwrap();
    fs::write(temp.0.join("outro.rs"), "").unwrap();
    assert!(crate::check_ferro_rust_context(&session, Some(&id), Some("avulso.fer")).is_ok());
    for (id, source) in [
        (Some("desconhecido"), Some("avulso.fer")),
        (Some(id.as_str()), Some("../avulso.fer")),
        (Some(id.as_str()), Some("sumiu.fer")),
        (Some(id.as_str()), Some("outro.rs")),
        (Some(id.as_str()), None),
        (None, Some("avulso.fer")),
    ] {
        assert!(
            crate::check_ferro_rust_context(&session, id, source).is_err(),
            "{id:?} {source:?}"
        );
    }
}

#[test]
fn creates_a_desktop_project_folder_without_overwriting() {
    let temp = TempDir::new();
    let folder = super::create_desktop_project_in(&temp.0, "  Meu App  ", None).unwrap();
    assert!(folder.ends_with("Meu App"));
    assert!(folder.join("meu-app.projeto").is_file());
    assert!(folder.join("recursos").is_dir());
    let entries = list_entries(&folder).unwrap();
    let mut paths = Vec::new();
    file_paths(&entries, &mut paths);
    paths.sort();
    assert_eq!(
        paths,
        [
            "JanelaPrincipal.tela/JanelaPrincipal.design",
            "JanelaPrincipal.tela/JanelaPrincipal.fer",
            "meu-app.projeto"
        ]
    );

    let again = super::create_desktop_project_in(&temp.0, "Meu App", None).unwrap_err();
    assert!(again.contains("Já existe uma pasta"), "{again}");

    for name in ["", "   ", "a/b", "a\\b", "nome?", ".oculto", "fim.", "!!!"] {
        assert!(
            super::create_desktop_project_in(&temp.0, name, None).is_err(),
            "{name:?}"
        );
    }
    assert!(!temp.0.join("a").exists());
}

#[test]
fn handles_desktop_project_markup_like_other_sources() {
    let temp = TempDir::new();
    fs::create_dir_all(temp.0.join("App/recursos")).unwrap();
    fs::write(temp.0.join("App/meu-app.projeto"), "<Projeto />").unwrap();
    fs::write(temp.0.join("App/JanelaPrincipal.design"), "<Janela />").unwrap();
    fs::write(temp.0.join("App/recursos/logo.png"), "png").unwrap();

    let entries = list_entries(&temp.0).unwrap();
    let mut paths = Vec::new();
    file_paths(&entries, &mut paths);
    paths.sort();
    assert_eq!(paths, ["App/JanelaPrincipal.design", "App/meu-app.projeto"]);

    let design = Path::new("App/JanelaPrincipal.design");
    assert_eq!(read_relative_file(&temp.0, design).unwrap(), "<Janela />");
    super::write_relative_file(&temp.0, design, "<Janela Nome=\"J\" />").unwrap();
    assert_eq!(
        fs::read_to_string(temp.0.join(design)).unwrap(),
        "<Janela Nome=\"J\" />"
    );

    // Renomear mantém a extensão; trocar .design por .fer é recusado.
    assert!(rename_relative_file(&temp.0, design, "Outra.fer").is_err());
    let renamed = rename_relative_file(&temp.0, design, "Outra.design").unwrap();
    assert!(renamed.ends_with("App/Outra.design"));

    let manifest = Path::new("App/meu-app.projeto");
    delete_relative_file(&temp.0, manifest).unwrap();
    assert!(!temp.0.join(manifest).exists());

    // Criar pelo explorador continua restrito a .fer e .rs.
    assert!(create_source_file(&temp.0, "Nova.design").is_err());
}

#[test]
fn reads_a_supported_file_relative_to_the_workspace_root() {
    let temp = TempDir::new();
    fs::create_dir_all(temp.0.join("aula")).unwrap();
    fs::write(temp.0.join("aula/programa.fer"), "escreva(42);").unwrap();

    let content = read_relative_file(&temp.0, Path::new("aula/programa.fer")).unwrap();

    assert_eq!(content, "escreva(42);");
}

#[test]
fn finds_the_nearest_cargo_project_for_a_workspace_rust_file() {
    let temp = TempDir::new();
    let project = temp.0.join("aula");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(project.join("Cargo.toml"), "[package]").unwrap();
    fs::write(project.join("src/main.rs"), "fn main() {}").unwrap();
    let session = WorkspaceSession::default();
    let id = session.register(temp.0.clone()).unwrap();

    assert_eq!(
        cargo_project_for_source(&session, &id, "aula/src/main.rs").unwrap(),
        Some(project.canonicalize().unwrap())
    );
    assert!(cargo_project_for_source(&session, &id, "aula/src/main.rs/../../escape.rs").is_err());
}

#[test]
fn standalone_workspace_rust_file_has_no_cargo_project() {
    let temp = TempDir::new();
    fs::write(temp.0.join("main.rs"), "fn main() {}").unwrap();
    let session = WorkspaceSession::default();
    let id = session.register(temp.0.clone()).unwrap();

    assert_eq!(
        cargo_project_for_source(&session, &id, "main.rs").unwrap(),
        None
    );
}

#[cfg(unix)]
#[test]
fn rejects_a_cargo_manifest_symlinked_outside_the_workspace() {
    use std::os::unix::fs::symlink;

    let workspace = TempDir::new();
    let external = TempDir::new();
    fs::write(external.0.join("Cargo.toml"), "[package]").unwrap();
    fs::write(workspace.0.join("main.rs"), "fn main() {}").unwrap();
    symlink(
        external.0.join("Cargo.toml"),
        workspace.0.join("Cargo.toml"),
    )
    .unwrap();
    let session = WorkspaceSession::default();
    let id = session.register(workspace.0.clone()).unwrap();

    assert!(cargo_project_for_source(&session, &id, "main.rs").is_err());
}

#[test]
fn exports_selected_supported_files_and_preserves_relative_paths() {
    let source = TempDir::new();
    let destination = TempDir::new();
    let root = source.0.join("Minha Aula");
    fs::create_dir_all(root.join("Aulas/Nível 1")).unwrap();
    fs::write(root.join("Aulas/Nível 1/inicio.fer"), "escreva(42);").unwrap();
    fs::write(root.join("Aulas/atividade.licao"), "{\"id\":\"1\"}").unwrap();
    fs::write(root.join("ponte.fer"), "funcao inicio() {}").unwrap();
    fs::write(root.join("ignorar.rs"), "fn main() {} ").unwrap();
    fs::write(root.join("notas.txt"), "não exportar").unwrap();

    let result = copy_selected_files(
        &root,
        &destination.0,
        &[
            "Aulas/Nível 1/inicio.fer".into(),
            "Aulas/atividade.licao".into(),
            "ponte.fer".into(),
            "ponte.fer".into(),
        ],
    )
    .unwrap();

    let exported = destination.0.join("Minha Aula");
    assert_eq!(result.project_name, "Minha Aula");
    assert_eq!(result.file_count, 3);
    assert_eq!(
        fs::read_to_string(exported.join("Aulas/Nível 1/inicio.fer")).unwrap(),
        "escreva(42);"
    );
    assert_eq!(
        fs::read_to_string(exported.join("Aulas/atividade.licao")).unwrap(),
        "{\"id\":\"1\"}"
    );
    assert_eq!(
        fs::read_to_string(exported.join("ponte.fer")).unwrap(),
        "funcao inicio() {}"
    );
    assert!(!exported.join("ignorar.rs").exists());
    assert!(root.join("notas.txt").exists());
}

#[test]
fn removes_partial_export_when_copy_fails_midway() {
    let source = TempDir::new();
    let destination = TempDir::new();
    let root = source.0.join("projeto");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("a.fer"), "copiado antes da falha").unwrap();
    fs::write(root.join("b.fer"), "falha aqui").unwrap();

    let result = copy_selected_files_with_hook(
        &root,
        &destination.0,
        &["a.fer".into(), "b.fer".into()],
        |relative| {
            if relative == "b.fer" {
                Err("falha de leitura injetada".into())
            } else {
                Ok(())
            }
        },
    );

    assert!(result.is_err());
    assert!(
        !destination.0.join("projeto").exists(),
        "partial export was not removed: {result:?}"
    );
}

#[test]
fn export_does_not_truncate_a_conflicting_destination_file() {
    let source = TempDir::new();
    let destination = TempDir::new();
    let root = source.0.join("projeto");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("programa.fer"), "origem").unwrap();
    let conflict = destination.0.join("projeto/programa.fer");

    let result =
        copy_selected_files_with_hook(&root, &destination.0, &["programa.fer".into()], |_| {
            fs::create_dir_all(conflict.parent().unwrap()).unwrap();
            fs::write(&conflict, "arquivo preexistente").unwrap();
            Ok(())
        });

    let error = result.unwrap_err();
    assert!(error.contains("sem sobrescrever"));
    assert!(error.contains("limpeza da cópia parcial também falhou"));
    assert_eq!(
        fs::read_to_string(&conflict).unwrap(),
        "arquivo preexistente"
    );
}

#[cfg(unix)]
#[test]
fn export_uses_the_workspace_directory_handle_registered_at_open_time() {
    use std::os::unix::fs::symlink;

    let source = TempDir::new();
    let destination = TempDir::new();
    let root = source.0.join("projeto");
    let moved = source.0.join("projeto-original");
    let replacement = source.0.join("substituto");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&replacement).unwrap();
    fs::write(root.join("programa.fer"), "conteúdo original").unwrap();
    fs::write(replacement.join("programa.fer"), "conteúdo externo").unwrap();

    let session = WorkspaceSession::default();
    let workspace_id = session.register(root.clone()).unwrap();
    fs::rename(&root, &moved).unwrap();
    symlink(&replacement, &root).unwrap();
    let registered_dir = session.directory(&workspace_id).unwrap();

    assert!(
        copy_selected_files_from_dir_with_hook(
            &registered_dir,
            &root,
            "projeto",
            &destination.0,
            &["programa.fer".into()],
            |_| Ok(()),
        )
        .unwrap_err()
        .contains("mudou")
    );
    copy_selected_files_from_dir_with_hook(
        &registered_dir,
        &moved,
        "projeto",
        &destination.0,
        &["programa.fer".into()],
        |_| Ok(()),
    )
    .unwrap();

    assert_eq!(
        fs::read_to_string(destination.0.join("projeto/programa.fer")).unwrap(),
        "conteúdo original"
    );
    assert_eq!(
        fs::read_to_string(replacement.join("programa.fer")).unwrap(),
        "conteúdo externo"
    );
}

#[cfg(unix)]
#[test]
fn rollback_preserves_a_replacement_folder_and_cleans_the_created_folder_handle() {
    let source = TempDir::new();
    let destination = TempDir::new();
    let root = source.0.join("projeto");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("a.fer"), "primeiro").unwrap();
    fs::write(root.join("b.fer"), "segundo").unwrap();
    let moved = destination.0.join("pasta-criada-movida");

    let result = copy_selected_files_with_hook(
        &root,
        &destination.0,
        &["a.fer".into(), "b.fer".into()],
        |relative| {
            if relative == "b.fer" {
                fs::rename(destination.0.join("projeto"), &moved).unwrap();
                fs::create_dir(destination.0.join("projeto")).unwrap();
                fs::write(destination.0.join("projeto/nao-apagar.txt"), "substituta").unwrap();
                Err("falha de cópia injetada".into())
            } else {
                Ok(())
            }
        },
    );

    assert!(result.unwrap_err().contains("não corresponde mais"));
    assert_eq!(
        fs::read_to_string(destination.0.join("projeto/nao-apagar.txt")).unwrap(),
        "substituta"
    );
    assert_eq!(fs::read_dir(&moved).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn export_rejects_a_file_replaced_by_a_symlink_after_validation() {
    use std::os::unix::fs::symlink;

    let source = TempDir::new();
    let outside = TempDir::new();
    let root = source.0.join("projeto");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("programa.fer"), "original").unwrap();
    fs::write(outside.0.join("segredo.fer"), "segredo").unwrap();
    let directory =
        cap_std::fs::Dir::open_ambient_dir(&root, cap_std::ambient_authority()).unwrap();

    fs::write(root.join("outro.fer"), "outro conteúdo").unwrap();
    let result = open_selected_file_with_hook(&directory, &root, "programa.fer", |_| {
        fs::remove_file(root.join("programa.fer")).unwrap();
        symlink(root.join("outro.fer"), root.join("programa.fer")).unwrap();
        Ok(())
    });

    assert!(result.is_err());
    assert_eq!(
        fs::read_to_string(root.join("outro.fer")).unwrap(),
        "outro conteúdo"
    );
    assert_eq!(
        fs::read_to_string(outside.0.join("segredo.fer")).unwrap(),
        "segredo"
    );
}

#[test]
fn export_rejects_empty_or_unsafe_selections_without_creating_output() {
    let source = TempDir::new();
    let destination = TempDir::new();
    let root = source.0.join("projeto");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("programa.fer"), "origem").unwrap();
    fs::write(root.join("legado.por"), "programa {}").unwrap();

    assert!(copy_selected_files(&root, &destination.0, &[]).is_err());
    for invalid in [
        "../fora.fer",
        "/tmp/fora.fer",
        "notas.txt",
        "missing.fer",
        "legado.por",
    ] {
        assert!(
            copy_selected_files(&root, &destination.0, &[invalid.into()]).is_err(),
            "{invalid}"
        );
        assert!(!destination.0.join("projeto").exists());
    }
}

#[test]
fn export_refuses_symlinks_destinations_inside_workspace_and_collisions() {
    let source = TempDir::new();
    let destination = TempDir::new();
    let root = source.0.join("projeto");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("programa.fer"), "origem").unwrap();
    fs::create_dir_all(destination.0.join("projeto")).unwrap();
    assert!(copy_selected_files(&root, &destination.0, &["programa.fer".into()]).is_err());
    assert!(copy_selected_files(&root, &root, &["programa.fer".into()]).is_err());

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let outside = TempDir::new();
        let symlink_destination = TempDir::new();
        fs::write(outside.0.join("segredo.fer"), "segredo").unwrap();
        symlink(outside.0.join("segredo.fer"), root.join("link.fer")).unwrap();
        assert!(copy_selected_files(&root, &symlink_destination.0, &["link.fer".into()]).is_err());
        assert!(!symlink_destination.0.join("projeto").exists());
        assert_eq!(
            fs::read_to_string(outside.0.join("segredo.fer")).unwrap(),
            "segredo"
        );
    }
}

#[test]
fn rejects_path_traversal_and_unsupported_files() {
    let temp = TempDir::new();
    let root = temp.0.join("projeto");
    fs::create_dir_all(&root).unwrap();
    fs::write(temp.0.join("fora.fer"), "segredo").unwrap();
    fs::write(temp.0.join("notas.txt"), "não suportado").unwrap();
    fs::write(temp.0.join("legado.por"), "programa {}").unwrap();
    fs::write(temp.0.join("legado.pex"), "{}").unwrap();

    assert!(read_relative_file(&root, Path::new("../fora.fer")).is_err());
    assert!(read_relative_file(&temp.0, Path::new("notas.txt")).is_err());
    assert!(
        read_relative_file(&temp.0, Path::new("legado.por"))
            .unwrap_err()
            .contains("Arquivos legados")
    );
    assert!(
        read_relative_file(&temp.0, Path::new("legado.pex"))
            .unwrap_err()
            .contains("Arquivos legados")
    );
}

#[test]
fn saves_existing_supported_program_sources() {
    let temp = TempDir::new();
    fs::write(temp.0.join("programa.fer"), "antes").unwrap();
    fs::write(temp.0.join("main.rs"), "fn main() {} ").unwrap();
    fs::write(temp.0.join("atividade.licao"), "exercício").unwrap();

    super::write_relative_file(&temp.0, Path::new("programa.fer"), "depois").unwrap();

    assert_eq!(
        fs::read_to_string(temp.0.join("programa.fer")).unwrap(),
        "depois"
    );
    super::write_relative_file(
        &temp.0,
        Path::new("main.rs"),
        "fn main() { println!(\"ok\"); }",
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(temp.0.join("main.rs")).unwrap(),
        "fn main() { println!(\"ok\"); }"
    );
    assert!(super::write_relative_file(&temp.0, Path::new("atividade.licao"), "alterado").is_err());
    assert_eq!(
        fs::read_to_string(temp.0.join("atividade.licao")).unwrap(),
        "exercício"
    );
}

#[test]
fn creates_empty_ferro_rs_and_rust_files_exclusively() {
    let temp = TempDir::new();

    create_source_file(&temp.0, "ponte.fer").unwrap();
    create_source_file(&temp.0, "main.rs").unwrap();
    assert!(create_source_file(&temp.0, "ola.por").is_err());

    assert_eq!(fs::read_to_string(temp.0.join("ponte.fer")).unwrap(), "");
    assert_eq!(fs::read_to_string(temp.0.join("main.rs")).unwrap(), "");
}

#[test]
fn rejects_invalid_names_and_never_overwrites_an_existing_file() {
    let temp = TempDir::new();
    fs::write(temp.0.join("aula.fer"), "conteúdo existente").unwrap();

    for invalid in [
        "",
        ".",
        "..",
        "../fora.fer",
        "subpasta\\programa.fer",
        "dados.pex",
        "legado.por",
    ] {
        assert!(create_source_file(&temp.0, invalid).is_err(), "{invalid}");
    }
    assert!(create_source_file(&temp.0, "aula.fer").is_err());
    assert_eq!(
        fs::read_to_string(temp.0.join("aula.fer")).unwrap(),
        "conteúdo existente"
    );
}

#[cfg(unix)]
#[test]
fn refuses_to_replace_a_symlink_when_creating_a_source_file() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new();
    let outside = TempDir::new();
    fs::write(outside.0.join("segredo"), "não alterar").unwrap();
    symlink(outside.0.join("segredo"), temp.0.join("novo.fer")).unwrap();

    assert!(create_source_file(&temp.0, "novo.fer").is_err());
    assert_eq!(
        fs::read_to_string(outside.0.join("segredo")).unwrap(),
        "não alterar"
    );
}

#[test]
fn renames_a_source_file_without_changing_its_contents() {
    let temp = TempDir::new();
    fs::create_dir_all(temp.0.join("aulas")).unwrap();
    fs::write(temp.0.join("aulas/antigo.fer"), "escreva(42);").unwrap();

    let renamed = rename_relative_file(&temp.0, Path::new("aulas/antigo.fer"), "novo.fer").unwrap();

    let expected = fs::canonicalize(temp.0.join("aulas/novo.fer")).unwrap();
    assert_eq!(renamed, expected);
    assert_eq!(fs::read_to_string(&renamed).unwrap(), "escreva(42);");
    assert!(!temp.0.join("aulas/antigo.fer").exists());

    fs::write(temp.0.join("aulas/main.rs"), "fn main() {}").unwrap();
    let renamed_rust =
        rename_relative_file(&temp.0, Path::new("aulas/main.rs"), "renomeado.rs").unwrap();
    assert_eq!(fs::read_to_string(renamed_rust).unwrap(), "fn main() {}");

    fs::write(temp.0.join("aulas/ex1.licao"), "{}").unwrap();
    let renamed_ex =
        rename_relative_file(&temp.0, Path::new("aulas/ex1.licao"), "ex2.licao").unwrap();
    assert_eq!(fs::read_to_string(renamed_ex).unwrap(), "{}");

    assert!(create_source_file(&temp.0, "novo.fer").is_ok());
    assert!(temp.0.join("novo.fer").is_file());
    fs::write(temp.0.join("aulas/legado.fer"), "escreva(7);").unwrap();
    let migrated_ok =
        rename_relative_file(&temp.0, Path::new("aulas/legado.fer"), "legado.fer").unwrap();
    assert_eq!(fs::read_to_string(migrated_ok).unwrap(), "escreva(7);");
}

#[test]
fn preserves_original_extension_and_rejects_path_changes() {
    let temp = TempDir::new();
    fs::write(temp.0.join("programa.fer"), "funcao inicio() {}").unwrap();

    for invalid in [
        "novo.rs",
        "novo.por",
        "../fora.fer",
        "pasta\\novo.fer",
        "anotacao.txt",
    ] {
        assert!(
            rename_relative_file(&temp.0, Path::new("programa.fer"), invalid).is_err(),
            "{invalid}"
        );
    }
    assert_eq!(
        fs::read_to_string(temp.0.join("programa.fer")).unwrap(),
        "funcao inicio() {}"
    );
}

#[test]
fn rename_collision_never_overwrites_either_file() {
    let temp = TempDir::new();
    fs::write(temp.0.join("antes.fer"), "origem").unwrap();
    fs::write(temp.0.join("depois.fer"), "destino").unwrap();

    assert!(rename_relative_file(&temp.0, Path::new("antes.fer"), "depois.fer").is_err());
    assert_eq!(
        fs::read_to_string(temp.0.join("antes.fer")).unwrap(),
        "origem"
    );
    assert_eq!(
        fs::read_to_string(temp.0.join("depois.fer")).unwrap(),
        "destino"
    );
}

#[test]
fn deletes_supported_files_and_preserves_neighbors() {
    let temp = TempDir::new();
    fs::create_dir_all(temp.0.join("aulas")).unwrap();
    fs::write(temp.0.join("aulas/ponte.fer"), "funcao inicio() {}").unwrap();
    fs::write(temp.0.join("aulas/main.rs"), "fn main() {}").unwrap();
    fs::write(temp.0.join("aulas/exercicio.licao"), "{}").unwrap();
    fs::write(temp.0.join("aulas/manter.fer"), "manter").unwrap();

    for name in ["ponte.fer", "main.rs", "exercicio.licao"] {
        let relative = Path::new("aulas").join(name);
        let expected = fs::canonicalize(temp.0.join("aulas").join(name)).unwrap();
        let deleted = delete_relative_file(&temp.0, &relative).unwrap();
        assert_eq!(deleted, expected);
        assert!(!temp.0.join("aulas").join(name).exists());
    }
    assert_eq!(
        fs::read_to_string(temp.0.join("aulas/manter.fer")).unwrap(),
        "manter"
    );
}

#[test]
fn delete_rejects_traversal_directories_missing_and_unsupported_files() {
    let temp = TempDir::new();
    fs::create_dir_all(temp.0.join("pasta.fer")).unwrap();
    fs::write(temp.0.join("notas.txt"), "manter").unwrap();
    fs::write(temp.0.join("legado.por"), "manter").unwrap();
    fs::write(temp.0.join("programa.fer"), "manter").unwrap();

    for relative in [
        Path::new("../fora.fer"),
        Path::new("pasta.fer"),
        Path::new("ausente.fer"),
        Path::new("notas.txt"),
        Path::new("legado.por"),
    ] {
        assert!(
            delete_relative_file(&temp.0, relative).is_err(),
            "{relative:?}"
        );
    }
    assert_eq!(
        fs::read_to_string(temp.0.join("programa.fer")).unwrap(),
        "manter"
    );
    assert_eq!(
        fs::read_to_string(temp.0.join("notas.txt")).unwrap(),
        "manter"
    );
    assert!(temp.0.join("pasta.fer").is_dir());
}

#[test]
fn removes_deleted_path_from_a_previous_workspace_listing() {
    let mut entries = vec![
        WorkspaceEntry::Folder {
            name: "aulas".into(),
            path: "aulas".into(),
            entries: vec![
                WorkspaceEntry::File {
                    name: "manter.fer".into(),
                    path: "aulas/manter.fer".into(),
                },
                WorkspaceEntry::File {
                    name: "apagar.fer".into(),
                    path: "aulas/apagar.fer".into(),
                },
            ],
        },
        WorkspaceEntry::File {
            name: "fora.fer".into(),
            path: "fora.fer".into(),
        },
    ];

    super::remove_file_from_listing(&mut entries, "aulas/apagar.fer");

    assert!(matches!(
        &entries[0],
        WorkspaceEntry::Folder { entries, .. } if entries.len() == 1
            && matches!(&entries[0], WorkspaceEntry::File { path, .. } if path == "aulas/manter.fer")
    ));
    assert!(matches!(
        &entries[1],
        WorkspaceEntry::File { path, .. } if path == "fora.fer"
    ));
}

#[cfg(unix)]
#[test]
fn refuses_to_delete_a_symlink_outside_the_workspace() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new();
    let outside = TempDir::new();
    fs::write(outside.0.join("programa.fer"), "fora").unwrap();
    symlink(outside.0.join("programa.fer"), temp.0.join("ligacao.fer")).unwrap();

    assert!(delete_relative_file(&temp.0, Path::new("ligacao.fer")).is_err());
    assert_eq!(
        fs::read_to_string(outside.0.join("programa.fer")).unwrap(),
        "fora"
    );
    assert!(temp.0.join("ligacao.fer").exists());
}

#[cfg(unix)]
#[test]
fn refuses_to_rename_a_symlink_outside_the_workspace() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new();
    let outside = TempDir::new();
    fs::write(outside.0.join("programa.fer"), "fora").unwrap();
    symlink(outside.0.join("programa.fer"), temp.0.join("ligacao.fer")).unwrap();

    assert!(rename_relative_file(&temp.0, Path::new("ligacao.fer"), "novo.fer").is_err());
    assert_eq!(
        fs::read_to_string(outside.0.join("programa.fer")).unwrap(),
        "fora"
    );
    assert!(temp.0.join("ligacao.fer").exists());
}

#[test]
fn saves_the_canonical_workspace_path_for_the_next_session() {
    let config = TempDir::new();
    let root = TempDir::new();
    fs::create_dir_all(root.0.join("Aulas com acento")).unwrap();
    let workspace = root.0.join("Aulas com acento");

    save_last_workspace(&config.0, &workspace).unwrap();

    assert_eq!(
        super::load_last_workspace(&config.0).unwrap(),
        Some(fs::canonicalize(workspace).unwrap())
    );
}

#[test]
fn restores_a_saved_workspace_with_a_fresh_session_id() {
    let config = TempDir::new();
    let root = TempDir::new();
    fs::write(root.0.join("programa.fer"), "funcao inicio() {}").unwrap();
    save_last_workspace(&config.0, &root.0).unwrap();

    let session = super::WorkspaceSession::default();
    let restored = restore_saved_workspace(&session, &config.0)
        .unwrap()
        .unwrap();

    assert_eq!(
        restored.name,
        root.0.file_name().unwrap().to_string_lossy().into_owned()
    );
    assert_eq!(restored.id, "workspace-1");
    assert!(
        matches!(&restored.entries[0], WorkspaceEntry::File { name, .. } if name == "programa.fer")
    );
}

#[test]
fn no_saved_workspace_returns_none_without_an_error() {
    let config = TempDir::new();
    let session = super::WorkspaceSession::default();

    assert!(
        restore_saved_workspace(&session, &config.0)
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_removed_workspace_is_forgotten_after_restore() {
    let config = TempDir::new();
    let root = TempDir::new();
    save_last_workspace(&config.0, &root.0).unwrap();
    fs::remove_dir_all(&root.0).unwrap();
    let session = super::WorkspaceSession::default();

    assert!(
        restore_saved_workspace(&session, &config.0)
            .unwrap()
            .is_none()
    );
    assert!(super::load_last_workspace(&config.0).unwrap().is_none());
}

#[test]
fn malformed_saved_state_is_discarded_without_blocking_startup() {
    let config = TempDir::new();
    let saved_path = config.0.join(super::LAST_WORKSPACE_FILE);
    fs::write(&saved_path, "not valid JSON").unwrap();
    let session = super::WorkspaceSession::default();

    assert!(
        restore_saved_workspace(&session, &config.0)
            .unwrap()
            .is_none()
    );
    assert!(!saved_path.exists());
}

#[test]
fn relative_saved_paths_are_discarded() {
    let config = TempDir::new();
    let saved_path = config.0.join(super::LAST_WORKSPACE_FILE);
    fs::write(&saved_path, serde_json::to_vec("relative/project").unwrap()).unwrap();
    let session = super::WorkspaceSession::default();

    assert!(
        restore_saved_workspace(&session, &config.0)
            .unwrap()
            .is_none()
    );
    assert!(!saved_path.exists());
}

#[cfg(unix)]
#[test]
fn skips_symlinks_and_rejects_symlink_reads() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new();
    let outside = TempDir::new();
    fs::write(outside.0.join("segredo.fer"), "segredo").unwrap();
    symlink(outside.0.join("segredo.fer"), temp.0.join("link.fer")).unwrap();
    symlink(&outside.0, temp.0.join("pasta-link")).unwrap();

    assert!(list_entries(&temp.0).unwrap().is_empty());
    assert!(read_relative_file(&temp.0, Path::new("link.fer")).is_err());
    assert!(super::write_relative_file(&temp.0, Path::new("link.fer"), "alterado").is_err());
    assert_eq!(
        fs::read_to_string(outside.0.join("segredo.fer")).unwrap(),
        "segredo"
    );
}

#[test]
fn creates_source_file_inside_nested_subfolder_and_rejects_traversal() {
    let temp = TempDir::new();

    let created =
        super::create_source_file_in_folder(&temp.0, "ola.fer", Some("aulas/modulo1")).unwrap();
    assert_eq!(created, "aulas/modulo1/ola.fer");
    assert!(temp.0.join("aulas/modulo1/ola.fer").is_file());

    assert!(
        super::create_source_file_in_folder(&temp.0, "ola.fer", Some("aulas/modulo1")).is_err()
    );
    assert!(super::create_source_file_in_folder(&temp.0, "fora.fer", Some("../fora")).is_err());
    assert!(super::create_source_file_in_folder(&temp.0, "fora.fer", Some("aulas\\sub")).is_err());
    assert!(super::create_source_file_in_folder(&temp.0, "fora.fer", Some("/abs")).is_err());
}

#[test]
fn creates_scene_with_dimensions_from_the_nearest_game_project() {
    let temp = TempDir::new();
    fs::create_dir_all(temp.0.join("Jogo")).unwrap();
    fs::write(
        temp.0.join("Jogo/jogo.projeto"),
        r#"<Projeto Nome="Jogo" Tipo="Jogo" Entrada="principal.fer"><Janela Titulo="Jogo" Largura="640" Altura="480" Fps="60" /></Projeto>"#,
    )
    .unwrap();

    let created = super::create_source_file_in_folder(&temp.0, "Fase1.cena", Some("Jogo")).unwrap();
    assert_eq!(created, "Jogo/Fase1.cena");
    let source = fs::read_to_string(temp.0.join(&created)).unwrap();
    let analysis = ferro_tela::scene::analyze_scene(&source, None);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let scene = analysis.scene.unwrap();
    assert_eq!(scene.name, "Fase1");
    assert_eq!((scene.width, scene.height), (640, 480));
}

#[test]
fn removes_new_subfolders_when_file_creation_fails() {
    let temp = TempDir::new();
    let too_long_name = format!("{}.fer", "a".repeat(260));

    assert!(
        super::create_source_file_in_folder(&temp.0, &too_long_name, Some("aulas/modulo1"))
            .is_err()
    );
    assert!(!temp.0.join("aulas").exists());
}

#[test]
fn accepts_console_as_a_new_project_kind() {
    assert_eq!(
        super::desktop_project_kind(Some("console")).unwrap(),
        (false, false)
    );
    assert_eq!(
        super::desktop_project_kind(Some("jogo")).unwrap(),
        (false, true)
    );
    assert_eq!(
        super::desktop_project_kind(Some("programa")).unwrap(),
        (true, false)
    );
    assert!(super::desktop_project_kind(Some("desconhecido")).is_err());
}

#[test]
fn validates_project_names_before_using_them_as_folder_names() {
    assert_eq!(
        super::desktop_project_folder_name(" Ação ").unwrap(),
        "Ação"
    );
    let long_name = "a".repeat(65);
    for invalid in ["", "🙂", "../fora", "nome.", ".nome", long_name.as_str()] {
        assert!(
            super::desktop_project_folder_name(invalid).is_err(),
            "{invalid:?}"
        );
    }
}

#[test]
fn sanitizes_cargo_package_names_for_export() {
    assert_eq!(
        super::sanitize_cargo_package_name("Olá Mundo!.fer"),
        "ol_mundo"
    );
    assert_eq!(
        super::sanitize_cargo_package_name("123_teste.rs"),
        "programa_123_teste"
    );
    assert_eq!(super::sanitize_cargo_package_name("match"), "match_app");
    assert_eq!(super::sanitize_cargo_package_name("   "), "programa_ferro");
}

#[test]
fn exports_complete_cargo_project_scaffold_without_overwriting_existing_folder() {
    let destination = TempDir::new();
    let code = "fn main() {\n    println!(\"Olá, Rust!\");\n}";

    let exported =
        super::write_cargo_project_scaffold(&destination.0, "meu-programa.fer", code).unwrap();

    assert_eq!(exported.package_name, "meu_programa");
    let project_dir = destination.0.join("meu_programa");
    assert_eq!(
        fs::read_to_string(project_dir.join("Cargo.toml")).unwrap(),
        "[package]\nname = \"meu_programa\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n"
    );
    assert_eq!(
        fs::read_to_string(project_dir.join("src/main.rs")).unwrap(),
        "fn main() {\n    println!(\"Olá, Rust!\");\n}\n"
    );
    assert!(
        super::write_cargo_project_scaffold(&destination.0, "meu-programa.fer", code)
            .unwrap_err()
            .contains("Já existe")
    );
}

/// Cria a pasta `parent/name` com o modelo *Jogo 2D* (ADR 0022): o manifesto
/// com `<Janela>`, o `principal.fer` com o ciclo do jogo e `recursos/`.
fn create_game_project_in(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let folder_name = super::desktop_project_folder_name(name)?;
    let template =
        ferro_projeto::project::game_template(&folder_name).map_err(|e| e.to_string())?;
    super::create_project_in(parent, &folder_name, &template)
}

fn copy_selected_files(
    source_root: &Path,
    destination_parent: &Path,
    selected_paths: &[String],
) -> Result<super::WorkspaceExportResult, String> {
    let source_root = fs::canonicalize(source_root)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let source = cap_std::fs::Dir::open_ambient_dir(&source_root, cap_std::ambient_authority())
        .map_err(|error| format!("Não foi possível abrir o projeto: {error}"))?;
    let project_name = source_root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto");
    super::copy_selected_files_from_dir_with_hook(
        &source,
        &source_root,
        project_name,
        destination_parent,
        selected_paths,
        |_| Ok(()),
    )
}

fn copy_selected_files_with_hook(
    source_root: &Path,
    destination_parent: &Path,
    selected_paths: &[String],
    before_copy: impl FnMut(&str) -> Result<(), String>,
) -> Result<super::WorkspaceExportResult, String> {
    let source_root = fs::canonicalize(source_root)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let source = cap_std::fs::Dir::open_ambient_dir(&source_root, cap_std::ambient_authority())
        .map_err(|error| format!("Não foi possível abrir o projeto: {error}"))?;
    let project_name = source_root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto");
    super::copy_selected_files_from_dir_with_hook(
        &source,
        &source_root,
        project_name,
        destination_parent,
        selected_paths,
        before_copy,
    )
}

fn read_relative_file(root: &Path, relative: &Path) -> Result<String, String> {
    let path = super::checked_file(root, relative, true)?;
    let bytes =
        fs::read(path).map_err(|error| format!("Não foi possível ler o arquivo: {error}"))?;
    Ok(crate::decode_text(bytes))
}

fn create_source_file(root: &Path, file_name: &str) -> Result<(), String> {
    super::create_source_file_in_folder(root, file_name, None).map(|_| ())
}

fn delete_relative_file(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    let root = fs::canonicalize(root)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let directory = cap_std::fs::Dir::open_ambient_dir(&root, cap_std::ambient_authority())
        .map_err(|error| format!("Não foi possível abrir a pasta do projeto: {error}"))?;
    super::delete_relative_file_from_dir(&directory, &root, relative)
}

mod game_export_tests {
    use super::super::{game_cargo_project, write_game_project};
    use std::fs;

    #[test]
    fn exports_a_programa_game_with_its_resources() {
        let base = std::env::temp_dir().join(format!("ferro-exporta-jogo-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("jogo");
        let template = ferro_projeto::project::game_template("Pega Moedas").unwrap();
        for folder in &template.directories {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        for file in &template.files {
            fs::write(root.join(&file.path), &file.content).unwrap();
        }
        for asset in &template.assets {
            fs::write(root.join(&asset.path), asset.content).unwrap();
        }
        let entry = root.join("Jogo/principal.fer");
        let project = game_cargo_project(Some(&entry), "", "x").unwrap().unwrap();
        assert!(
            project.cargo_toml.contains("macroquad"),
            "{}",
            project.cargo_toml
        );
        assert!(project.main_rs.contains("#[macroquad::main"));
        let out = base.join("saida");
        fs::create_dir_all(&out).unwrap();
        let dir = write_game_project(&out, &project).unwrap();
        assert!(dir.join("Sprites/recursos/sprites/nave_azul.png").is_file());
        assert!(dir.join("fontes/LiberationSans-Regular.ttf").is_file());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_console_program_is_not_a_game() {
        let source = "funcao inicio() {\n    escreva(1);\n}\n";
        assert!(game_cargo_project(None, source, "ola").unwrap().is_none());
        let game = "funcao inicio() {\n    Graficos.iniciar_modo_grafico(verdadeiro);\n    Graficos.renderizar();\n}\n";
        assert!(game_cargo_project(None, game, "jogo").unwrap().is_some());
    }
}

mod open_project_tests {
    use super::super::project_root_for_manifest;
    use std::fs;

    #[test]
    fn a_pasta_do_projeto_vira_o_workspace() {
        let dir = std::env::temp_dir().join(format!("ferro-abrir-projeto-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let manifest = dir.join("Diario.projeto");
        fs::write(&manifest, "<Projeto />").unwrap();
        fs::write(dir.join("principal.fer"), "").unwrap();

        let (root, name) = project_root_for_manifest(&manifest).unwrap();
        assert_eq!(root, fs::canonicalize(&dir).unwrap());
        assert_eq!(name, "Diario.projeto");
        assert!(project_root_for_manifest(&dir.join("principal.fer")).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
