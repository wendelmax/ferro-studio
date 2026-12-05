#[cfg(test)]
mod tests {
    use super::{
        WorkspaceEntry, WorkspaceSession, cargo_project_for_source, copy_selected_files,
        copy_selected_files_with_hook, create_source_file, delete_relative_file, list_entries,
        read_relative_file, rename_relative_file, restore_saved_workspace, save_last_workspace,
        workspace_preference_key,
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
        let app = r#"<Projeto Nome="App" JanelaInicial="Principal"><Referencia Projeto="Lib" /></Projeto>"#;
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
        let (root, open_path) =
            super::create_multi_project_in(&parent.0, "Calc", &options).unwrap();
        assert_eq!(open_path, "Calc/principal.fer");
        let session = WorkspaceSession::default();
        let id = session.register(root.clone()).unwrap();
        let info =
            serde_json::to_value(session.set_programa_initial(&id, "Calc").unwrap()).unwrap();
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
        let folder =
            super::create_desktop_project_in(&temp.0, "Contador", Some("contador")).unwrap();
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
            super::create_desktop_project_in(&temp.0, "Diário de Estudos", Some("estudos"))
                .unwrap();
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
            super::create_desktop_project_in(&temp.0, "Coletor", Some("coletor-de-estrelas"))
                .unwrap();
        // O Coletor de estrelas é um `.programa`: Jogo, Regras e Visual.
        assert!(folder.join("coletor-de-estrelas.programa").is_file());
        assert!(folder.join("Visual/visual.fer").is_file());
        let (_, window) =
            crate::game_project_of(&folder.join("Jogo")).expect("é um projeto de jogo");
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
        let folder = super::create_game_project_in(&temp.0, "Meu Jogo").unwrap();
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
        assert!(
            cargo_project_for_source(&session, &id, "aula/src/main.rs/../../escape.rs").is_err()
        );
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
            assert!(
                copy_selected_files(&root, &symlink_destination.0, &["link.fer".into()]).is_err()
            );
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
        assert!(
            super::write_relative_file(&temp.0, Path::new("atividade.licao"), "alterado").is_err()
        );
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

        let renamed =
            rename_relative_file(&temp.0, Path::new("aulas/antigo.fer"), "novo.fer").unwrap();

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
        assert!(
            super::create_source_file_in_folder(&temp.0, "fora.fer", Some("aulas\\sub")).is_err()
        );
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

        let created =
            super::create_source_file_in_folder(&temp.0, "Fase1.cena", Some("Jogo")).unwrap();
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
}
use ferro_formatos::Kind;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

pub(crate) mod programa;
use programa::{
    ProgramaSession, ProgramaTemplateOptions, create_multi_project_in, load_workspace_programa,
};

#[derive(Default)]
struct WorkspaceState {
    next_id: u64,
    roots: HashMap<String, PathBuf>,
    directories: HashMap<String, cap_std::fs::Dir>,
    ids: HashMap<PathBuf, String>,
    programas: HashMap<String, ProgramaSession>,
}

#[derive(Default, Clone)]
pub struct WorkspaceSession(Arc<Mutex<WorkspaceState>>);

/// Pasta do projeto de uma tela e o texto do `.projeto` dela, quando houver,
/// a partir do caminho do `.design` no workspace (ADR 0018, permissões). A
/// tela pode estar solta ou na pasta dela (Emenda 6).
pub(crate) fn screen_project(
    session: &WorkspaceSession,
    workspace_id: &str,
    design_path: &str,
) -> Result<(PathBuf, Option<String>), String> {
    let root = fs::canonicalize(session.root(workspace_id)?)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let design = checked_file(&root, Path::new(design_path), false)?;
    // Numa tela em pasta (`Nome.tela/Nome.design`), o projeto é a pasta de cima.
    let folder = ferro_projeto::project::project_folder_of(&design).to_path_buf();
    if folder.as_os_str().is_empty() {
        return Err("A tela não está numa pasta.".into());
    }
    let manifest = match project_manifest(&folder)?.as_ref() {
        Some(path) => Some(
            fs::read_to_string(path)
                .map_err(|error| format!("Não foi possível ler o manifesto: {error}"))?,
        ),
        None => None,
    };
    Ok((folder, manifest))
}

/// O `.projeto` da pasta do projeto (o primeiro em ordem alfabética).
fn project_manifest(folder: &Path) -> Result<Option<PathBuf>, String> {
    let mut manifests: Vec<PathBuf> = fs::read_dir(folder)
        .map_err(|error| format!("Não foi possível ler a pasta da tela: {error}"))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && ferro_formatos::classify_path(path)
                    .is_some_and(|m| m.kind() == ferro_formatos::Kind::Manifest)
        })
        .collect();
    manifests.sort();
    Ok(manifests.into_iter().next())
}

/// Resolve o mesmo arquivo na preparação e na gravação da correção rápida.
fn permission_manifest(root: &Path, design: &Path) -> Result<PathBuf, String> {
    if !ferro_formatos::classify_path(design).is_some_and(|format| format.kind() == Kind::Design) {
        return Err("A permissão precisa pertencer ao projeto de uma tela .design.".into());
    }
    let manifest = if let Some((_, graph)) = load_workspace_programa(root)? {
        programa::project_for_path(&graph, design)
            .filter(|project| project.manifest.kind == ferro_projeto::project::ProjectKind::Desktop)
            .map(|project| project.path.clone())
            .ok_or("Não foi possível identificar o .projeto Desktop desta tela.")?
    } else {
        let folder = ferro_projeto::project::project_folder_of(design);
        project_manifest(folder)?.ok_or("A tela não está num projeto com .projeto.")?
    };
    checked_file(root, Path::new(&relative_path(root, &manifest)?), false)
}

fn add_permission_in(
    root: &Path,
    design: &Path,
    expected_manifest: &str,
    module: &str,
) -> Result<WorkspacePermissionAdded, String> {
    let manifest = permission_manifest(root, design)?;
    let manifest_path = relative_path(root, &manifest)?;
    if manifest_path != expected_manifest {
        return Err("O manifesto da tela mudou. Tente a correção rápida novamente.".into());
    }
    let source = fs::read_to_string(&manifest)
        .map_err(|error| format!("Não foi possível ler o .projeto: {error}"))?;
    let updated = ferro_projeto::project::add_permission(&source, module)?;
    if updated != source {
        write_relative_file(root, Path::new(&manifest_path), &updated)?;
    }
    Ok(WorkspacePermissionAdded {
        manifest_path,
        source: updated,
    })
}

impl WorkspaceSession {
    fn register(&self, root: PathBuf) -> Result<String, String> {
        let directory = cap_std::fs::Dir::open_ambient_dir(&root, cap_std::ambient_authority())
            .map_err(|error| format!("Não foi possível fixar a pasta do projeto: {error}"))?;
        let mut state = self.0.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(id) = state.ids.get(&root) {
            return Ok(id.clone());
        }
        state.next_id += 1;
        let next_id = state.next_id;
        let id = format!("workspace-{next_id}");
        state.ids.insert(root.clone(), id.clone());
        state.roots.insert(id.clone(), root);
        state.directories.insert(id.clone(), directory);
        Ok(id)
    }

    pub(crate) fn root(&self, id: &str) -> Result<PathBuf, String> {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .roots
            .get(id)
            .cloned()
            .ok_or_else(|| {
                "Esta pasta não está mais aberta. Abra-a novamente para continuar.".into()
            })
    }

    fn close(&self, id: &str) -> Result<(), String> {
        let mut state = self.0.lock().unwrap_or_else(|error| error.into_inner());
        let root = state.roots.remove(id).ok_or_else(|| {
            "Esta pasta não está mais aberta. Abra-a novamente para continuar.".to_string()
        })?;
        state.directories.remove(id);
        state.programas.remove(id);
        if state
            .ids
            .get(&root)
            .is_some_and(|registered_id| registered_id == id)
        {
            state.ids.remove(&root);
        }
        Ok(())
    }

    fn directory(&self, id: &str) -> Result<cap_std::fs::Dir, String> {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .directories
            .get(id)
            .ok_or_else(|| {
                "Esta pasta não está mais aberta. Abra-a novamente para continuar.".to_string()
            })?
            .try_clone()
            .map_err(|error| format!("Não foi possível acessar a pasta aberta: {error}"))
    }
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorkspaceEntry {
    Folder {
        name: String,
        path: String,
        entries: Vec<WorkspaceEntry>,
    },
    File {
        name: String,
        path: String,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceListing {
    id: String,
    name: String,
    preference_key: String,
    entries: Vec<WorkspaceEntry>,
}

/// Projeto criado por um modelo e já aberto.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopProjectCreated {
    listing: WorkspaceListing,
    /// Arquivo para abrir no editor, relativo à pasta do projeto: a tela
    /// inicial ou o programa principal.
    open_path: String,
}

/// Programa de console que o modelo *Programa* cria.
const PROGRAM_FILE: &str = "principal.fer";

/// O nome só entra no comentário: dentro do texto, aspas e chaves teriam de
/// ser escapadas.
fn program_template(name: &str) -> ferro_projeto::project::Template {
    ferro_projeto::project::Template {
        assets: Vec::new(),
        files: vec![ferro_projeto::project::TemplateFile {
            path: PROGRAM_FILE.to_owned(),
            content: format!(
                "// {name}: execute com Shift+F6 e veja a saída no Console.\n\
                 funcao inicio() {{\n    \
                 escreval(\"Olá, mundo!\");\n\
                 }}\n",
            ),
        }],
        directories: Vec::new(),
    }
}

/// Nome do projeto que também serve de nome da pasta.
fn desktop_project_folder_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    ferro_projeto::project::validate_project_name(trimmed)
        .map_err(|message| format!("{message}."))?;
    if trimmed.starts_with('.') || trimmed.ends_with('.') {
        return Err("O nome do projeto não pode começar nem terminar com ponto.".into());
    }
    if let Some(invalid) = trimmed
        .chars()
        .find(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err(format!(
            "O nome do projeto vira o nome da pasta e não pode ter `{invalid}`."
        ));
    }
    Ok(trimmed.to_owned())
}

/// Cria a pasta `parent/name` com o modelo de projeto desktop (ou com um
/// projeto de exemplo, como o contador). A pasta não pode existir; se algo
/// falhar depois de criá-la, ela é removida.
fn create_desktop_project_in(
    parent: &Path,
    name: &str,
    example: Option<&str>,
) -> Result<PathBuf, String> {
    let folder_name = desktop_project_folder_name(name)?;
    let template = match example {
        Some(id) => ferro_projeto::project::example_template(id, &folder_name)?,
        None => ferro_projeto::project::desktop_template(&folder_name)?,
    };
    create_project_in(parent, &folder_name, &template)
}

/// Cria a pasta `parent/name` com o modelo *Jogo 2D* (ADR 0022): o manifesto
/// com `<Janela>`, o `principal.fer` com o ciclo do jogo e `recursos/`.
#[cfg(test)]
fn create_game_project_in(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let folder_name = desktop_project_folder_name(name)?;
    let template = ferro_projeto::project::game_template(&folder_name)?;
    create_project_in(parent, &folder_name, &template)
}

/// Cria a pasta `parent/name` com o modelo *Programa*: um `principal.fer`
/// com a função `inicio`, sem manifesto nem telas.
fn create_program_project_in(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let folder_name = desktop_project_folder_name(name)?;
    create_project_in(parent, &folder_name, &program_template(&folder_name))
}

fn create_project_in(
    parent: &Path,
    folder_name: &str,
    template: &ferro_projeto::project::Template,
) -> Result<PathBuf, String> {
    let parent = fs::canonicalize(parent)
        .map_err(|_| "A pasta escolhida não está disponível.".to_string())?;
    if !parent.is_dir() {
        return Err("A seleção não é uma pasta.".into());
    }
    let folder = parent.join(folder_name);
    fs::create_dir(&folder).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!("Já existe uma pasta chamada \"{folder_name}\" nesse local.")
        } else {
            format!("Não foi possível criar a pasta do projeto: {error}")
        }
    })?;
    let written = (|| -> std::io::Result<()> {
        for directory in &template.directories {
            fs::create_dir(folder.join(directory))?;
        }
        for file in &template.files {
            use std::io::Write as _;
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(folder.join(&file.path))?
                .write_all(file.content.as_bytes())?;
        }
        for asset in &template.assets {
            use std::io::Write as _;
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(folder.join(&asset.path))?
                .write_all(asset.content)?;
        }
        Ok(())
    })();
    if let Err(error) = written {
        let _ = fs::remove_dir_all(&folder);
        return Err(format!(
            "Não foi possível criar os arquivos do projeto: {error}"
        ));
    }
    Ok(folder)
}

fn workspace_preference_key(root: &Path) -> String {
    let canonical = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let digest = Sha256::digest(canonical.to_string_lossy().as_bytes());
    let hex = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!("sha256-{hex}")
}

const LAST_WORKSPACE_FILE: &str = "last-workspace.json";

fn save_last_workspace(config_dir: &Path, root: &Path) -> Result<(), String> {
    let root = fs::canonicalize(root)
        .map_err(|error| format!("Não foi possível salvar a pasta do projeto: {error}"))?;
    let root = root.to_str().ok_or_else(|| {
        "O caminho do projeto não pode ser representado nesta interface.".to_string()
    })?;
    let encoded = serde_json::to_vec(root)
        .map_err(|error| format!("Não foi possível salvar a pasta do projeto: {error}"))?;
    fs::create_dir_all(config_dir)
        .map_err(|error| format!("Não foi possível acessar as preferências da IDE: {error}"))?;

    let saved_path = config_dir.join(LAST_WORKSPACE_FILE);
    let temporary_path = config_dir.join(format!("{LAST_WORKSPACE_FILE}.tmp"));
    fs::write(&temporary_path, encoded)
        .map_err(|error| format!("Não foi possível salvar a pasta do projeto: {error}"))?;
    match fs::rename(&temporary_path, &saved_path) {
        Ok(()) => Ok(()),
        Err(error) if saved_path.exists() => {
            fs::remove_file(&saved_path).map_err(|remove_error| {
                format!("Não foi possível atualizar a pasta salva: {remove_error}")
            })?;
            fs::rename(&temporary_path, &saved_path).map_err(|rename_error| {
                format!("Não foi possível salvar a pasta do projeto: {rename_error}; {error}")
            })
        }
        Err(error) => Err(format!(
            "Não foi possível salvar a pasta do projeto: {error}"
        )),
    }
}

fn load_last_workspace(config_dir: &Path) -> Result<Option<PathBuf>, String> {
    let saved_path = config_dir.join(LAST_WORKSPACE_FILE);
    let encoded = match fs::read(&saved_path) {
        Ok(encoded) => encoded,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "Não foi possível ler as preferências da IDE: {error}"
            ));
        }
    };
    let Ok(path) = serde_json::from_slice::<String>(&encoded) else {
        clear_last_workspace(config_dir)?;
        return Ok(None);
    };
    if path.is_empty() {
        clear_last_workspace(config_dir)?;
        return Ok(None);
    }
    let path = PathBuf::from(path);
    if !path.is_absolute() {
        clear_last_workspace(config_dir)?;
        return Ok(None);
    }
    Ok(Some(path))
}

fn clear_last_workspace(config_dir: &Path) -> Result<(), String> {
    match fs::remove_file(config_dir.join(LAST_WORKSPACE_FILE)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Não foi possível limpar a preferência de projeto: {error}"
        )),
    }
}

fn restore_saved_workspace(
    session: &WorkspaceSession,
    config_dir: &Path,
) -> Result<Option<WorkspaceListing>, String> {
    let Some(saved_root) = load_last_workspace(config_dir)? else {
        return Ok(None);
    };
    let Ok(root) = fs::canonicalize(saved_root) else {
        clear_last_workspace(config_dir)?;
        return Ok(None);
    };
    if !root.is_dir() {
        clear_last_workspace(config_dir)?;
        return Ok(None);
    }
    let entries = list_entries(&root)?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto")
        .to_string();
    let preference_key = workspace_preference_key(&root);
    let id = session.register(root)?;
    Ok(Some(WorkspaceListing {
        id,
        name,
        preference_key,
        entries,
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFile {
    path: String,
    relative_path: String,
    source: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFilePath {
    path: String,
    relative_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRenameResult {
    listing: WorkspaceListing,
    file: WorkspaceFilePath,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceDeleteResult {
    listing: WorkspaceListing,
    file: WorkspaceFilePath,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceExportResult {
    project_name: String,
    file_count: usize,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CargoScaffoldExportResult {
    project_dir: String,
    manifest_path: String,
    main_path: String,
    package_name: String,
}

#[cfg(test)]
fn copy_selected_files(
    source_root: &Path,
    destination_parent: &Path,
    selected_paths: &[String],
) -> Result<WorkspaceExportResult, String> {
    let source_root = fs::canonicalize(source_root)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let source = cap_std::fs::Dir::open_ambient_dir(&source_root, cap_std::ambient_authority())
        .map_err(|error| format!("Não foi possível abrir o projeto: {error}"))?;
    let project_name = source_root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto");
    copy_selected_files_from_dir_with_hook(
        &source,
        &source_root,
        project_name,
        destination_parent,
        selected_paths,
        |_| Ok(()),
    )
}

#[cfg(test)]
fn copy_selected_files_with_hook(
    source_root: &Path,
    destination_parent: &Path,
    selected_paths: &[String],
    before_copy: impl FnMut(&str) -> Result<(), String>,
) -> Result<WorkspaceExportResult, String> {
    let source_root = fs::canonicalize(source_root)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let source = cap_std::fs::Dir::open_ambient_dir(&source_root, cap_std::ambient_authority())
        .map_err(|error| format!("Não foi possível abrir o projeto: {error}"))?;
    let project_name = source_root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto");
    copy_selected_files_from_dir_with_hook(
        &source,
        &source_root,
        project_name,
        destination_parent,
        selected_paths,
        before_copy,
    )
}

fn copy_selected_files_from_dir_with_hook(
    source: &cap_std::fs::Dir,
    source_root_path: &Path,
    project_name: &str,
    destination_parent: &Path,
    selected_paths: &[String],
    mut before_copy: impl FnMut(&str) -> Result<(), String>,
) -> Result<WorkspaceExportResult, String> {
    if selected_paths.is_empty() {
        return Err("Selecione ao menos um arquivo para exportar.".into());
    }

    let source_root_path = fs::canonicalize(source_root_path)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let destination_parent = fs::canonicalize(destination_parent)
        .map_err(|_| "A pasta de destino não está mais disponível.".to_string())?;
    if !path_matches_directory_handle(&source_root_path, source) {
        return Err(
            "A pasta aberta mudou desde que o projeto foi carregado. Abra-a novamente.".into(),
        );
    }
    if !destination_parent.is_dir() {
        return Err("A origem ou o destino não é uma pasta disponível.".into());
    }
    if destination_parent.starts_with(&source_root_path) {
        return Err("Escolha uma pasta de destino fora do projeto aberto.".into());
    }
    let selected_paths: BTreeSet<_> = selected_paths.iter().cloned().collect();
    let mut inputs = Vec::with_capacity(selected_paths.len());
    for relative in &selected_paths {
        inputs.push((
            relative.clone(),
            open_selected_file(source, &source_root_path, relative)?,
        ));
    }

    let destination =
        cap_std::fs::Dir::open_ambient_dir(&destination_parent, cap_std::ambient_authority())
            .map_err(|error| format!("Não foi possível abrir a pasta de destino: {error}"))?;
    destination.create_dir(project_name).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!("Já existe uma pasta chamada ‘{project_name}’ no destino escolhido.")
        } else {
            format!("Não foi possível criar a pasta exportada: {error}")
        }
    })?;
    let exported = destination
        .open_dir(project_name)
        .map_err(|error| format!("Não foi possível acessar a pasta exportada: {error}"))?;

    let mut created_files: Vec<(cap_std::fs::Dir, OsString)> = Vec::new();
    let mut created_directories: Vec<(cap_std::fs::Dir, OsString)> = Vec::new();
    let copy_result = (|| {
        for (relative, mut input) in inputs {
            before_copy(&relative)?;
            let relative_path = Path::new(&relative);
            let parent = if let Some(parent_path) = relative_path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
            {
                open_or_create_export_parent(&exported, parent_path, &mut created_directories)
                    .map_err(|error| {
                        format!("Não foi possível criar a subpasta de ‘{relative}’: {error}")
                    })?
            } else {
                exported.try_clone().map_err(|error| {
                    format!("Não foi possível acessar a pasta exportada: {error}")
                })?
            };
            let file_name = relative_path
                .file_name()
                .ok_or_else(|| "O caminho do arquivo é inválido.".to_string())?
                .to_os_string();
            let mut options = cap_std::fs::OpenOptions::new();
            options.write(true).create_new(true);
            let mut output = parent.open_with(&file_name, &options).map_err(|error| {
                format!("Não foi possível criar o arquivo exportado ‘{relative}’ sem sobrescrever: {error}")
            })?;
            created_files.push((parent, file_name));
            std::io::copy(&mut input, &mut output)
                .map_err(|error| format!("Não foi possível copiar ‘{relative}’: {error}"))?;
        }
        Ok(())
    })();

    if let Err(error) = copy_result {
        if let Err(cleanup_error) = rollback_export(
            &destination,
            project_name,
            exported,
            created_files,
            created_directories,
        ) {
            return Err(format!(
                "{error} A limpeza da cópia parcial também falhou: {cleanup_error}"
            ));
        }
        return Err(error);
    }

    Ok(WorkspaceExportResult {
        project_name: project_name.to_string(),
        file_count: selected_paths.len(),
    })
}

fn open_selected_file(
    source: &cap_std::fs::Dir,
    source_root_path: &Path,
    relative: &str,
) -> Result<cap_std::fs::File, String> {
    open_selected_file_with_hook(source, source_root_path, relative, |_| Ok(()))
}

fn open_selected_file_with_hook(
    source: &cap_std::fs::Dir,
    source_root_path: &Path,
    relative: &str,
    mut after_metadata: impl FnMut(&Path) -> Result<(), String>,
) -> Result<cap_std::fs::File, String> {
    let relative_path = Path::new(relative);
    if relative_path.as_os_str().is_empty()
        || relative_path.is_absolute()
        || relative_path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("O caminho do arquivo é inválido.".into());
    }

    let components: Vec<_> = relative_path.components().collect();
    let mut current = source
        .try_clone()
        .map_err(|error| format!("Não foi possível acessar o projeto: {error}"))?;
    let mut checked_path = source_root_path.to_path_buf();
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(name) = component else {
            return Err("O caminho do arquivo é inválido.".into());
        };
        let metadata = current
            .symlink_metadata(name)
            .map_err(|_| "O arquivo não está mais disponível.".to_string())?;
        checked_path.push(name);
        if metadata.file_type().is_symlink() {
            return Err("Links simbólicos não podem ser exportados.".into());
        }
        let is_last = index + 1 == components.len();
        let path_metadata = fs::symlink_metadata(&checked_path)
            .map_err(|_| "O arquivo selecionado mudou durante a validação.".to_string())?;
        if path_metadata.file_type().is_symlink() {
            return Err("Links simbólicos não podem ser exportados.".into());
        }
        let validated_handle = open_path_handle(&checked_path, !is_last)
            .map_err(|_| "O arquivo selecionado mudou durante a validação.".to_string())?;
        if is_last {
            if !metadata.is_file()
                || !(supported_program(relative_path)
                    || is_exercise(relative_path)
                    || supported_markup(relative_path))
            {
                return Err(format!(
                    "O explorador só exporta arquivos {}.",
                    all_extensions()
                ));
            }
            after_metadata(relative_path)?;
            let file = current
                .open(name)
                .map_err(|_| "O arquivo selecionado não pode ser lido.".to_string())?;
            let opened_handle = file
                .try_clone()
                .map(cap_std::fs::File::into_std)
                .map_err(|_| "O arquivo selecionado não pode ser lido.".to_string())?;
            if !same_file_identity(&validated_handle, &opened_handle) {
                return Err(
                    "O arquivo mudou durante a validação. Atualize o Explorador e tente novamente."
                        .into(),
                );
            }
            return Ok(file);
        }
        if !metadata.is_dir() {
            return Err("O caminho do arquivo é inválido.".into());
        }
        after_metadata(relative_path)?;
        let opened = current
            .open_dir(name)
            .map_err(|_| "A subpasta selecionada não está mais disponível.".to_string())?;
        let opened_handle = opened
            .try_clone()
            .map_err(|_| "A subpasta selecionada não está mais disponível.".to_string())?
            .into_std_file();
        if !same_file_identity(&validated_handle, &opened_handle) {
            return Err(
                "A pasta mudou durante a validação. Atualize o Explorador e tente novamente."
                    .into(),
            );
        }
        current = opened;
    }
    Err("O caminho do arquivo é inválido.".into())
}

fn open_path_handle(path: &Path, directory: bool) -> std::io::Result<fs::File> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        let mut options = fs::OpenOptions::new();
        options.read(true).custom_flags(
            FILE_FLAG_OPEN_REPARSE_POINT
                | if directory {
                    FILE_FLAG_BACKUP_SEMANTICS
                } else {
                    0
                },
        );
        options.open(path)
    }
    #[cfg(not(windows))]
    {
        let _ = directory;
        fs::File::open(path)
    }
}

fn open_or_create_export_parent(
    root: &cap_std::fs::Dir,
    relative: &Path,
    created: &mut Vec<(cap_std::fs::Dir, OsString)>,
) -> std::io::Result<cap_std::fs::Dir> {
    let mut current = root.try_clone()?;
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "caminho de subpasta inválido",
            ));
        };
        let name = name.to_os_string();
        match current.symlink_metadata(&name) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    "o caminho de destino existe e não é uma pasta segura",
                ));
            }
            Ok(_) => current = current.open_dir(&name)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let parent = current.try_clone()?;
                current.create_dir(&name)?;
                created.push((parent, name.clone()));
                current = current.open_dir(&name)?;
            }
            Err(error) => return Err(error),
        }
    }
    Ok(current)
}

fn rollback_export(
    parent: &cap_std::fs::Dir,
    project_name: &str,
    exported: cap_std::fs::Dir,
    created_files: Vec<(cap_std::fs::Dir, OsString)>,
    created_directories: Vec<(cap_std::fs::Dir, OsString)>,
) -> Result<(), String> {
    let mut errors = Vec::new();
    for (directory, name) in created_files.iter().rev() {
        if let Err(error) = directory.remove_file(name)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            errors.push(error.to_string());
        }
    }
    for (directory, name) in created_directories.iter().rev() {
        if let Err(error) = directory.remove_dir(name)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            errors.push(error.to_string());
        }
    }
    if errors.is_empty() {
        if same_directory_identity(parent, project_name, &exported) {
            drop(exported);
            drop(created_files);
            drop(created_directories);
            if let Err(error) = parent.remove_dir(project_name) {
                errors.push(error.to_string());
            }
        } else {
            errors.push(
                "a pasta de destino não corresponde mais à criada pela exportação; o conteúdo externo foi preservado"
                    .into(),
            );
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn path_matches_directory_handle(path: &Path, directory: &cap_std::fs::Dir) -> bool {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return false;
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return false;
    }
    let Ok(path_handle) = open_path_handle(path, true) else {
        return false;
    };
    let Ok(handle) = directory
        .try_clone()
        .map(|directory| directory.into_std_file())
    else {
        return false;
    };
    same_file_identity(&path_handle, &handle)
}

fn same_directory_identity(
    parent: &cap_std::fs::Dir,
    name: &str,
    expected: &cap_std::fs::Dir,
) -> bool {
    let Ok(entry_metadata) = parent.symlink_metadata(name) else {
        return false;
    };
    if entry_metadata.file_type().is_symlink() || !entry_metadata.is_dir() {
        return false;
    }
    let Ok(actual) = parent.open_dir(name).map(cap_std::fs::Dir::into_std_file) else {
        return false;
    };
    let Ok(expected) = expected
        .try_clone()
        .map(|directory| directory.into_std_file())
    else {
        return false;
    };
    same_file_identity(&actual, &expected)
}

#[cfg(unix)]
fn same_file_identity(left: &fs::File, right: &fs::File) -> bool {
    use std::os::unix::fs::MetadataExt;
    let (Ok(left), Ok(right)) = (left.metadata(), right.metadata()) else {
        return false;
    };
    left.dev() == right.dev() && left.ino() == right.ino()
}

#[cfg(windows)]
fn same_file_identity(left: &fs::File, right: &fs::File) -> bool {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;

    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[repr(C)]
    struct FileInformation {
        attributes: u32,
        creation_time: FileTime,
        last_access_time: FileTime,
        last_write_time: FileTime,
        volume_serial_number: u32,
        file_size_high: u32,
        file_size_low: u32,
        number_of_links: u32,
        file_index_high: u32,
        file_index_low: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandle(file: *mut c_void, information: *mut FileInformation) -> i32;
    }

    fn identity(file: &fs::File) -> Option<(u32, u32, u32)> {
        let mut information = std::mem::MaybeUninit::<FileInformation>::uninit();
        // SAFETY: the handle is live for this call and the pointer refers to a correctly sized output struct.
        let succeeded = unsafe {
            GetFileInformationByHandle(file.as_raw_handle().cast(), information.as_mut_ptr())
        };
        if succeeded == 0 {
            return None;
        }
        // SAFETY: GetFileInformationByHandle initialized the output struct on success.
        let information = unsafe { information.assume_init() };
        Some((
            information.volume_serial_number,
            information.file_index_high,
            information.file_index_low,
        ))
    }

    identity(left)
        .zip(identity(right))
        .is_some_and(|(left, right)| left == right)
}

#[cfg(not(any(unix, windows)))]
fn same_file_identity(_left: &fs::File, _right: &fs::File) -> bool {
    false
}

// O que é cada arquivo vem da tabela única de formatos (ADR 0023, Emenda 2).

fn is_legacy_extension(path: &Path) -> bool {
    ferro_formatos::is_retired_path(path)
}

fn file_kind(path: &Path) -> Option<Kind> {
    ferro_formatos::classify_path(path).map(|m| m.kind())
}

/// Tudo o que o explorador lista, abre, renomeia, exporta e exclui.
fn supported_source(path: &Path) -> bool {
    file_kind(path).is_some()
}

/// Marcação de projetos desktop (ADR 0018): o desenho de uma tela e o
/// manifesto.
fn supported_markup(path: &Path) -> bool {
    file_kind(path).is_some_and(Kind::is_markup)
}

fn supported_program(path: &Path) -> bool {
    file_kind(path).is_some_and(Kind::is_program)
}

/// Extensões de tudo o que o explorador aceita, para mensagens.
fn all_extensions() -> String {
    ferro_formatos::describe(&ferro_formatos::all_kinds())
}

/// Subpasta existente do workspace (`""` é a raiz), sem links simbólicos.
fn checked_folder(root: &Path, folder: &str) -> Result<PathBuf, String> {
    let root = fs::canonicalize(root)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let mut candidate = root.clone();
    for segment in folder.split('/').filter(|segment| !segment.is_empty()) {
        let path = Path::new(segment);
        if !matches!(path.components().next(), Some(Component::Normal(_)))
            || path.components().count() != 1
        {
            return Err("A pasta é inválida.".into());
        }
        candidate.push(segment);
        let metadata = fs::symlink_metadata(&candidate)
            .map_err(|_| "A pasta não está mais disponível.".to_string())?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err("A pasta é inválida.".into());
        }
    }
    Ok(candidate)
}

/// Cria a tela `name` na pasta `project`: `name.tela/` com o `.design` e o
/// `.fer` (ADR 0018, Emenda 6). Devolve o caminho do `.design`.
fn create_screen_in(project: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    let files = ferro_projeto::project::screen_template(name, name)?;
    if ferro_projeto::project::find_screen(project, name).is_some() {
        return Err(format!("O projeto já tem a tela `{name}`."));
    }
    let folder = project.join(ferro_projeto::project::screen_folder(name));
    fs::create_dir(&folder).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!("Já existe a pasta `{name}.tela`.")
        } else {
            format!("Não foi possível criar a pasta da tela: {error}")
        }
    })?;
    let written = files.iter().try_for_each(|file| {
        use std::io::Write as _;
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(project.join(&file.path))?
            .write_all(file.content.as_bytes())
    });
    if let Err(error) = written {
        let _ = fs::remove_dir_all(&folder);
        return Err(format!(
            "Não foi possível criar os arquivos da tela: {error}"
        ));
    }
    Ok(project.join(&files[0].path))
}

/// Põe uma tela solta (`Nome.design` com o `Nome.fer` ao lado) na pasta
/// `Nome.tela`. Sem `.fer`, cria o código da tela. Devolve os arquivos
/// movidos, de onde para onde, já com o `.design` primeiro.
fn convert_screen_in(design: &Path) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let name = design
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| "O nome da tela é inválido.".to_string())?;
    ferro_projeto::project::validate_screen_name(name)?;
    let project = design
        .parent()
        .ok_or_else(|| "A tela não está numa pasta.".to_string())?;
    if ferro_projeto::project::project_folder_of(design) != project {
        return Err(format!("A tela `{name}` já está na pasta `{name}.tela`."));
    }
    let folder = project.join(ferro_projeto::project::screen_folder(name));
    fs::create_dir(&folder).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!("Já existe a pasta `{name}.tela`; mova ou apague a outra antes de converter.")
        } else {
            format!("Não foi possível criar a pasta da tela: {error}")
        }
    })?;
    let code = design.with_extension("fer");
    let mut moves = vec![(
        design.to_path_buf(),
        folder.join(format!("{name}.{}", ferro_tela::FILE_EXTENSION)),
    )];
    if code.is_file() {
        moves.push((code, folder.join(format!("{name}.fer"))));
    }
    let mut done: Vec<&(PathBuf, PathBuf)> = Vec::new();
    for pair in &moves {
        if let Err(error) = fs::rename(&pair.0, &pair.1) {
            for (from, to) in done.iter().rev() {
                let _ = fs::rename(to, from);
            }
            let _ = fs::remove_dir(&folder);
            return Err(format!(
                "Não foi possível mover {}: {error}",
                pair.0.display()
            ));
        }
        done.push(pair);
    }
    if moves.len() == 1 {
        let code = folder.join(format!("{name}.fer"));
        if let Err(error) = fs::write(&code, ferro_projeto::project::code_behind_template(name)) {
            eprintln!("Não foi possível criar {}: {error}", code.display());
        }
    }
    Ok(moves)
}

/// Resultado de renomear uma tela: arquivos movidos (de onde para onde) e
/// arquivos que ficaram no lugar com o texto trocado.
#[derive(Debug)]
struct ScreenRename {
    moved: Vec<(PathBuf, PathBuf)>,
    changed: Vec<PathBuf>,
}

/// Renomeia uma tela (ADR 0018, Emenda 6): a pasta `Nome.tela`, os dois
/// arquivos, o `Nome` da `<Janela>`, o tipo da janela no `.fer`, os
/// `Telas.abrir("Nome")` das outras telas e a `JanelaInicial` do `.projeto`.
/// Tudo é preparado antes de mexer no disco; a tela solta continua solta.
fn rename_screen_in(design: &Path, new_name: &str) -> Result<ScreenRename, String> {
    use ferro_projeto::project;
    let new_name = new_name.trim();
    project::validate_screen_name(new_name)?;
    let old = design
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| "O nome da tela é inválido.".to_string())?
        .to_owned();
    if old == new_name {
        return Err(format!("A tela já se chama `{new_name}`."));
    }
    let project_folder = project::project_folder_of(design).to_path_buf();
    let bundle = design
        .parent()
        .filter(|parent| *parent != project_folder)
        .map(Path::to_path_buf);
    if project::find_screen(&project_folder, new_name).is_some()
        || project_folder
            .join(project::screen_folder(new_name))
            .exists()
    {
        return Err(format!("O projeto já tem a tela `{new_name}`."));
    }
    let code = design.with_extension("fer");
    let read = |path: &Path| {
        fs::read_to_string(path)
            .map_err(|error| format!("Não foi possível ler {}: {error}", path.display()))
    };
    let set_root = |source: &str, attribute: &str, value: &str| {
        ferro_tela::edit::edit_source(
            source,
            &[ferro_tela::edit::Edit::SetAttribute {
                path: Vec::new(),
                name: attribute.into(),
                value: value.into(),
            }],
        )
        .map_err(|error| error.to_string())
    };

    // 1. Os textos novos, sem tocar no disco.
    let mut writes: Vec<(PathBuf, String)> = vec![(
        design.to_path_buf(),
        set_root(&read(design)?, "Nome", new_name)?,
    )];
    if code.is_file() {
        let text = read(&code)?.replacen(
            &format!("// Código da tela {old}."),
            &format!("// Código da tela {new_name}."),
            1,
        );
        writes.push((
            code.clone(),
            ferro_service::rename_screen_in_code(&text, &old, new_name),
        ));
    }
    for other in project::list_screens(&project_folder) {
        if other.name == old || !other.code.is_file() {
            continue;
        }
        let text = read(&other.code)?;
        let renamed = ferro_service::rename_screen_in_code(&text, &old, new_name);
        if renamed != text {
            writes.push((other.code, renamed));
        }
    }
    let manifests = fs::read_dir(&project_folder)
        .map_err(|error| format!("Não foi possível ler a pasta do projeto: {error}"))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && ferro_formatos::classify_path(path)
                    .is_some_and(|m| m.kind() == ferro_formatos::Kind::Manifest)
        });
    for manifest in manifests {
        let text = read(&manifest)?;
        let starts_here = project::analyze_manifest(&text)
            .manifest
            .is_some_and(|m| m.start_window == old);
        if starts_here {
            writes.push((manifest, set_root(&text, "JanelaInicial", new_name)?));
        }
    }

    // 2. Grava os textos e só então move os arquivos.
    for (path, text) in &writes {
        fs::write(path, text)
            .map_err(|error| format!("Não foi possível gravar {}: {error}", path.display()))?;
    }
    let file = |folder: &Path, ext: &str| folder.join(format!("{new_name}.{ext}"));
    let mut moved = Vec::new();
    let parts_folder = bundle.clone().unwrap_or_else(|| project_folder.clone());
    let mut parts = vec![(
        design.to_path_buf(),
        file(&parts_folder, ferro_tela::FILE_EXTENSION),
    )];
    if code.is_file() {
        parts.push((code.clone(), file(&parts_folder, "fer")));
    }
    for (from, to) in &parts {
        fs::rename(from, to)
            .map_err(|error| format!("Não foi possível renomear {}: {error}", from.display()))?;
    }
    if let Some(bundle) = &bundle {
        let target = project_folder.join(project::screen_folder(new_name));
        fs::rename(bundle, &target).map_err(|error| {
            format!(
                "Não foi possível renomear a pasta {}: {error}",
                bundle.display()
            )
        })?;
        for (from, to) in parts {
            moved.push((from, target.join(to.file_name().unwrap_or_default())));
        }
    } else {
        moved = parts;
    }
    let changed = writes
        .into_iter()
        .map(|(path, _)| path)
        .filter(|path| path != design && *path != code)
        .collect();
    Ok(ScreenRename { moved, changed })
}

fn listing_of(workspace_id: String, root: &Path) -> Result<WorkspaceListing, String> {
    Ok(WorkspaceListing {
        id: workspace_id,
        name: root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Projeto")
            .to_string(),
        preference_key: workspace_preference_key(root),
        entries: list_entries(root)?,
    })
}

fn file_path_of(root: &Path, path: &Path) -> Result<WorkspaceFilePath, String> {
    Ok(WorkspaceFilePath {
        path: path.to_str().map(str::to_string).ok_or_else(|| {
            "O caminho do arquivo não pode ser representado nesta interface.".to_string()
        })?,
        relative_path: relative_path(root, path)?,
    })
}

fn relative_path(root: &Path, path: &Path) -> Result<String, String> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| "O caminho está fora da pasta aberta.".to_string())?;
    relative
        .to_str()
        .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))
        .ok_or_else(|| "O nome do arquivo não pode ser representado nesta interface.".to_string())
}

fn list_folder(root: &Path, folder: &Path) -> Result<Vec<WorkspaceEntry>, String> {
    let entries = fs::read_dir(folder)
        .map_err(|error| format!("Não foi possível listar a pasta: {error}"))?;
    let mut ordered = BTreeMap::new();
    for entry in entries {
        let entry =
            entry.map_err(|error| format!("Não foi possível ler uma entrada da pasta: {error}"))?;
        let file_type = entry
            .file_type()
            .map_err(|error| format!("Não foi possível inspecionar uma entrada: {error}"))?;
        if file_type.is_symlink() || entry.file_name().to_str().is_none() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            let children = list_folder(root, &path)?;
            if !children.is_empty() {
                ordered.insert(entry.file_name(), (path, Some(children)));
            }
        } else if file_type.is_file() && supported_source(&path) {
            ordered.insert(entry.file_name(), (path, None));
        }
    }

    ordered
        .into_values()
        .map(|(path, children)| {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| {
                    "O nome do arquivo não pode ser representado nesta interface.".to_string()
                })?
                .to_string();
            let path = relative_path(root, &path)?;
            Ok(match children {
                Some(entries) => WorkspaceEntry::Folder {
                    name,
                    path,
                    entries,
                },
                None => WorkspaceEntry::File { name, path },
            })
        })
        .collect()
}

fn list_entries(root: &Path) -> Result<Vec<WorkspaceEntry>, String> {
    if !root.is_dir() {
        return Err("A pasta selecionada não está disponível.".into());
    }
    list_folder(root, root)
}

fn remove_file_from_listing(entries: &mut Vec<WorkspaceEntry>, relative_path: &str) {
    entries.retain_mut(|entry| match entry {
        WorkspaceEntry::File { path, .. } => path != relative_path,
        WorkspaceEntry::Folder { entries, .. } => {
            remove_file_from_listing(entries, relative_path);
            !entries.is_empty()
        }
    });
}

pub(crate) fn checked_file(
    root: &Path,
    relative: &Path,
    allow_exercise: bool,
) -> Result<PathBuf, String> {
    let candidate = checked_existing_file(root, relative)?;
    let metadata =
        fs::metadata(&candidate).map_err(|_| "O arquivo não está mais disponível.".to_string())?;
    if !metadata.is_file()
        || !(supported_program(&candidate)
            || supported_markup(&candidate)
            || allow_exercise && is_exercise(&candidate))
    {
        if is_legacy_extension(&candidate) {
            return Err("Arquivos legados .por e .pex não são suportados no Ferro Studio.".into());
        }
        return Err(format!(
            "O explorador só abre arquivos {}.",
            all_extensions()
        ));
    }
    Ok(candidate)
}

/// Caminho relativo existente dentro do workspace, recusando symlinks. A
/// checagem de extensão fica a cargo do serviço que consome o arquivo.
fn checked_existing_file(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    if relative.as_os_str().is_empty()
        || relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("O caminho do arquivo é inválido.".into());
    }
    let root = fs::canonicalize(root)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let mut candidate = root.clone();
    let components: Vec<_> = relative.components().collect();
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(name) = component else {
            return Err("O caminho do arquivo é inválido.".into());
        };
        candidate.push(name);
        let metadata = fs::symlink_metadata(&candidate)
            .map_err(|_| "O arquivo não está mais disponível.".to_string())?;
        if metadata.file_type().is_symlink() {
            return Err("Links simbólicos não podem ser abertos pelo explorador.".into());
        }
        if index + 1 < components.len() && !metadata.is_dir() {
            return Err("O caminho do arquivo é inválido.".into());
        }
    }
    let canonical = fs::canonicalize(&candidate)
        .map_err(|_| "O arquivo não está mais disponível.".to_string())?;
    if !canonical.starts_with(&root) {
        return Err("O arquivo está fora da pasta aberta.".into());
    }
    Ok(canonical)
}

/// Descobre o Cargo.toml mais próximo do arquivo Rust sem sair do workspace aberto.
pub(super) fn cargo_project_for_source(
    session: &WorkspaceSession,
    workspace_id: &str,
    relative_source: &str,
) -> Result<Option<PathBuf>, String> {
    cargo_project_and_source(session, workspace_id, relative_source)
        .map(|result| result.map(|(project, _source)| project))
}

pub(super) fn cargo_project_and_source(
    session: &WorkspaceSession,
    workspace_id: &str,
    relative_source: &str,
) -> Result<Option<(PathBuf, PathBuf)>, String> {
    let root = fs::canonicalize(session.root(workspace_id)?)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let source = checked_file(&root, Path::new(relative_source), false)?;
    if file_kind(&source) != Some(Kind::Rust) {
        return Err(format!(
            "A execução Cargo exige um arquivo {} do workspace.",
            ferro_formatos::describe(&[Kind::Rust])
        ));
    }
    let mut directory = source.parent();
    while let Some(candidate) = directory {
        let manifest = candidate.join("Cargo.toml");
        match fs::symlink_metadata(&manifest) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err("Cargo.toml não pode ser um link simbólico.".into());
            }
            Ok(metadata) if metadata.is_file() => {
                let canonical = fs::canonicalize(candidate)
                    .map_err(|_| "A pasta do projeto Cargo não está disponível.".to_string())?;
                if !canonical.starts_with(&root) {
                    return Err("O projeto Cargo está fora da pasta aberta.".into());
                }
                return Ok(Some((canonical, source)));
            }
            Ok(_) => return Err("Cargo.toml não é um arquivo regular.".into()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Não foi possível verificar Cargo.toml: {error}")),
        }
        if candidate == root {
            break;
        }
        directory = candidate.parent();
    }
    Ok(None)
}

fn is_exercise(path: &Path) -> bool {
    file_kind(path) == Some(Kind::Lesson)
}

#[cfg(test)]
fn read_relative_file(root: &Path, relative: &Path) -> Result<String, String> {
    let path = checked_file(root, relative, true)?;
    let bytes =
        fs::read(path).map_err(|error| format!("Não foi possível ler o arquivo: {error}"))?;
    Ok(super::decode_text(bytes))
}

fn write_relative_file(root: &Path, relative: &Path, source: &str) -> Result<(), String> {
    if !supported_program(relative) && !supported_markup(relative) {
        return Err(format!(
            "Apenas arquivos {} podem ser salvos pelo explorador.",
            ferro_formatos::describe(&[
                Kind::Source,
                Kind::Rust,
                Kind::Design,
                Kind::Scene,
                Kind::Manifest
            ])
        ));
    }
    let path = checked_file(root, relative, false)?;
    fs::write(path, source).map_err(|error| format!("Não foi possível salvar o arquivo: {error}"))
}

#[cfg(test)]
fn create_source_file(root: &Path, file_name: &str) -> Result<(), String> {
    create_source_file_in_folder(root, file_name, None).map(|_| ())
}

fn create_source_file_in_folder(
    root: &Path,
    file_name: &str,
    folder: Option<&str>,
) -> Result<String, String> {
    let relative = Path::new(file_name);
    if file_name.trim().is_empty()
        || file_name == "."
        || file_name == ".."
        || file_name.contains('/')
        || file_name.contains('\\')
        || relative.components().count() != 1
        || !matches!(relative.components().next(), Some(Component::Normal(_)))
    {
        return Err("Informe um nome de arquivo sem pastas.".into());
    }
    let scene_file = file_kind(relative) == Some(Kind::Scene);
    if !supported_program(relative) && !scene_file {
        return Err(format!(
            "O arquivo deve usar {}.",
            ferro_formatos::describe(&[Kind::Source, Kind::Rust, Kind::Scene])
        ));
    }

    let root = fs::canonicalize(root)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    if !root.is_dir() {
        return Err("A pasta aberta não está mais disponível.".into());
    }

    let mut created_directories = Vec::new();
    let result = (|| {
        let mut target_dir = root.clone();
        let mut normalized_segments: Vec<&str> = Vec::new();
        if let Some(raw_folder) = folder {
            let trimmed = raw_folder.trim();
            if !trimmed.is_empty() {
                if trimmed.contains('\\') {
                    return Err("Use '/' para separar subpastas.".into());
                }
                if trimmed.starts_with('/') || Path::new(trimmed).is_absolute() {
                    return Err("Informe uma subpasta relativa dentro do projeto.".into());
                }
                for segment in trimmed.trim_end_matches('/').split('/') {
                    if segment.is_empty() || segment == "." || segment == ".." {
                        return Err(
                            "Informe uma subpasta relativa válida dentro do projeto.".into()
                        );
                    }
                    let segment_path = Path::new(segment);
                    if segment_path.components().count() != 1
                        || !matches!(segment_path.components().next(), Some(Component::Normal(_)))
                    {
                        return Err(
                            "Informe uma subpasta relativa válida dentro do projeto.".into()
                        );
                    }
                    target_dir.push(segment);
                    match fs::symlink_metadata(&target_dir) {
                        Ok(metadata) if metadata.file_type().is_symlink() => {
                            return Err(
                                "Links simbólicos não podem ser usados como subpasta.".into()
                            );
                        }
                        Ok(metadata) if metadata.is_dir() => {}
                        Ok(_) => {
                            return Err("Já existe um arquivo com o mesmo nome da subpasta.".into());
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                            fs::create_dir(&target_dir).map_err(|create_error| {
                                format!("Não foi possível criar a subpasta: {create_error}")
                            })?;
                            created_directories.push(target_dir.clone());
                        }
                        Err(error) => {
                            return Err(format!("Não foi possível acessar a subpasta: {error}"));
                        }
                    }
                    normalized_segments.push(segment);
                }
                let canonical_dir = fs::canonicalize(&target_dir)
                    .map_err(|_| "Não foi possível acessar a subpasta criada.".to_string())?;
                if !canonical_dir.starts_with(&root) {
                    return Err("A subpasta está fora da pasta aberta.".into());
                }
                target_dir = canonical_dir;
            }
        }

        let path = target_dir.join(relative);
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    "Já existe um arquivo com esse nome.".into()
                } else {
                    format!("Não foi possível criar o arquivo: {error}")
                }
            })?;
        if scene_file {
            let stem = file_name
                .rsplit_once('.')
                .map_or(file_name, |(stem, _)| stem);
            let xml_name = stem
                .replace('&', "&amp;")
                .replace('"', "&quot;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            let mut dimensions = (800, 600);
            for ancestor in target_dir
                .ancestors()
                .take_while(|path| path.starts_with(&root))
            {
                let Ok(entries) = fs::read_dir(ancestor) else {
                    continue;
                };
                if let Some(manifest_path) = entries
                    .flatten()
                    .map(|entry| entry.path())
                    .find(|path| file_kind(path) == Some(Kind::Manifest))
                {
                    if let Ok(text) = fs::read_to_string(manifest_path)
                        && let Some(game) = ferro_projeto::project::analyze_manifest(&text)
                            .manifest
                            .and_then(|manifest| manifest.game)
                    {
                        dimensions = (game.window.width as u32, game.window.height as u32);
                    }
                    break;
                }
            }
            use std::io::Write as _;
            writeln!(
                file,
                "<Cena Nome=\"{xml_name}\" Largura=\"{}\" Altura=\"{}\" Formato=\"1\" />",
                dimensions.0, dimensions.1
            )
            .map_err(|error| format!("Não foi possível criar a cena: {error}"))?;
        }

        if normalized_segments.is_empty() {
            Ok(file_name.to_string())
        } else {
            Ok(format!("{}/{file_name}", normalized_segments.join("/")))
        }
    })();
    if result.is_err() {
        for directory in created_directories.iter().rev() {
            let _ = fs::remove_dir(directory);
        }
    }
    result
}

fn sanitize_cargo_package_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_ext = trimmed
        .strip_suffix(".fer")
        .or_else(|| trimmed.strip_suffix(".fer"))
        .or_else(|| trimmed.strip_suffix(".rs"))
        .or_else(|| trimmed.strip_suffix(".RS"))
        .unwrap_or(trimmed);

    let mut sanitized = String::new();
    let mut previous_underscore = false;
    for ch in without_ext.chars() {
        if ch.is_ascii_alphanumeric() {
            sanitized.push(ch.to_ascii_lowercase());
            previous_underscore = false;
        } else if (ch == '_' || ch == '-' || ch.is_whitespace())
            && !sanitized.is_empty()
            && !previous_underscore
        {
            sanitized.push('_');
            previous_underscore = true;
        }
    }
    while sanitized.ends_with('_') {
        sanitized.pop();
    }
    if sanitized.is_empty() {
        return "programa_ferro".to_string();
    }
    if sanitized
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_digit())
    {
        sanitized.insert_str(0, "programa_");
    }
    const RUST_KEYWORDS: &[&str] = &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
        "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move",
        "mut", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true",
        "type", "unsafe", "use", "where", "while",
    ];
    if RUST_KEYWORDS.contains(&sanitized.as_str()) {
        sanitized.push_str("_app");
    }
    sanitized
}

fn write_cargo_project_scaffold(
    destination_parent: &Path,
    raw_package_name: &str,
    rust_code: &str,
) -> Result<CargoScaffoldExportResult, String> {
    if rust_code.trim().is_empty() {
        return Err("Não há código Rust gerado para exportar.".into());
    }
    let parent = fs::canonicalize(destination_parent)
        .map_err(|_| "A pasta de destino não está disponível.".to_string())?;
    if !parent.is_dir() {
        return Err("A pasta de destino não é um diretório válido.".into());
    }
    let package_name = sanitize_cargo_package_name(raw_package_name);
    let project_dir = parent.join(&package_name);
    fs::create_dir(&project_dir).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!("Já existe uma pasta \"{package_name}\" no destino selecionado.")
        } else {
            format!("Não foi possível criar a pasta do projeto Cargo: {error}")
        }
    })?;

    let write_files = || -> Result<(PathBuf, PathBuf), String> {
        let src_dir = project_dir.join("src");
        fs::create_dir(&src_dir)
            .map_err(|error| format!("Não foi possível criar a pasta src/: {error}"))?;
        let manifest_path = project_dir.join("Cargo.toml");
        let manifest = format!(
            "[package]\nname = \"{package_name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n"
        );
        fs::write(&manifest_path, manifest)
            .map_err(|error| format!("Não foi possível gravar Cargo.toml: {error}"))?;
        let main_path = src_dir.join("main.rs");
        let main_source = if rust_code.ends_with('\n') {
            rust_code.to_string()
        } else {
            format!("{rust_code}\n")
        };
        fs::write(&main_path, main_source)
            .map_err(|error| format!("Não foi possível gravar src/main.rs: {error}"))?;
        Ok((manifest_path, main_path))
    };

    let (manifest_path, main_path) = match write_files() {
        Ok(paths) => paths,
        Err(error) => {
            let _ = fs::remove_dir_all(&project_dir);
            return Err(error);
        }
    };

    Ok(CargoScaffoldExportResult {
        project_dir: project_dir.to_string_lossy().into_owned(),
        manifest_path: manifest_path.to_string_lossy().into_owned(),
        main_path: main_path.to_string_lossy().into_owned(),
        package_name,
    })
}

fn rename_relative_file(root: &Path, relative: &Path, new_name: &str) -> Result<PathBuf, String> {
    let source = checked_file(root, relative, true)?;
    let name = Path::new(new_name);
    if new_name.trim().is_empty()
        || new_name == "."
        || new_name == ".."
        || new_name.contains('/')
        || new_name.contains('\\')
        || name.components().count() != 1
        || !matches!(name.components().next(), Some(Component::Normal(_)))
    {
        return Err("Informe um nome de arquivo sem pastas.".into());
    }
    if new_name.ends_with('.') || !supported_source(name) {
        return Err(format!(
            "O arquivo deve manter uma extensão {}.",
            ferro_formatos::describe_alternatives(&ferro_formatos::all_kinds())
        ));
    }

    // Renomear pode trocar a extensão antiga pela canônica do mesmo tipo,
    // mas não muda o tipo do arquivo.
    let source_format = ferro_formatos::classify_path(&source)
        .ok_or_else(|| "A extensão original do arquivo não é válida.".to_string())?;
    let new_format = ferro_formatos::classify_path(name)
        .ok_or_else(|| "A extensão do arquivo não é válida.".to_string())?;
    if source_format.kind() != new_format.kind() {
        return Err(format!(
            "A extensão deve continuar sendo .{}.",
            source_format.extension
        ));
    }

    let parent = source
        .parent()
        .ok_or_else(|| "O arquivo selecionado não pode ser renomeado.".to_string())?;
    let destination = parent.join(name);
    if source == destination {
        return Ok(source);
    }
    fs::hard_link(&source, &destination).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            "Já existe um arquivo com esse nome.".into()
        } else {
            format!("Não foi possível renomear o arquivo: {error}")
        }
    })?;
    if let Err(error) = fs::remove_file(&source) {
        let _ = fs::remove_file(&destination);
        return Err(format!("Não foi possível renomear o arquivo: {error}"));
    }
    fs::canonicalize(&destination)
        .map_err(|error| format!("Não foi possível acessar o arquivo renomeado: {error}"))
}

#[cfg(test)]
fn delete_relative_file(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    let root = fs::canonicalize(root)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let directory = cap_std::fs::Dir::open_ambient_dir(&root, cap_std::ambient_authority())
        .map_err(|error| format!("Não foi possível abrir a pasta do projeto: {error}"))?;
    delete_relative_file_from_dir(&directory, &root, relative)
}

fn delete_relative_file_from_dir(
    directory: &cap_std::fs::Dir,
    root_path: &Path,
    relative: &Path,
) -> Result<PathBuf, String> {
    if relative.as_os_str().is_empty()
        || relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("O caminho do arquivo é inválido.".into());
    }

    let components: Vec<_> = relative.components().collect();
    let mut candidate = PathBuf::new();
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(name) = component else {
            return Err("O caminho do arquivo é inválido.".into());
        };
        candidate.push(name);
        let metadata = directory
            .symlink_metadata(&candidate)
            .map_err(|_| "O arquivo não está mais disponível.".to_string())?;
        if metadata.file_type().is_symlink() {
            return Err("Links simbólicos não podem ser excluídos pelo explorador.".into());
        }
        if index + 1 < components.len() && !metadata.is_dir() {
            return Err("O caminho do arquivo é inválido.".into());
        }
        if index + 1 == components.len() && (!metadata.is_file() || !supported_source(relative)) {
            return Err(format!(
                "O explorador só exclui arquivos {}.",
                all_extensions()
            ));
        }
    }

    let path = root_path.join(relative);
    path.to_str().ok_or_else(|| {
        "O caminho do arquivo não pode ser representado nesta interface.".to_string()
    })?;
    directory
        .remove_file(relative)
        .map_err(|error| format!("Não foi possível excluir o arquivo: {error}"))?;
    Ok(path)
}

#[tauri::command]
pub async fn workspace_open(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
) -> Result<Option<WorkspaceListing>, String> {
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Abrir pasta do projeto")
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let selected = selected
            .into_path()
            .map_err(|error| format!("Não foi possível abrir a pasta selecionada: {error}"))?;
        open_workspace_root(&app, &session, selected).map(Some)
    })
    .await
    .map_err(|error| format!("Não foi possível abrir a pasta do projeto: {error}"))?
}

/// Abre um projeto pelo `.projeto` (como abrir a solução no Visual Studio):
/// a pasta do manifesto vira o workspace. Devolve também o caminho relativo
/// do manifesto, para a IDE selecioná-lo no Explorador.
#[tauri::command]
pub async fn workspace_open_project(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
) -> Result<Option<OpenedProject>, String> {
    choose_workspace_manifest(app, session.inner().clone(), false).await
}

#[tauri::command]
pub async fn workspace_open_programa(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
) -> Result<Option<OpenedProject>, String> {
    choose_workspace_manifest(app, session.inner().clone(), true).await
}

async fn choose_workspace_manifest(
    app: AppHandle,
    session: WorkspaceSession,
    only_programa: bool,
) -> Result<Option<OpenedProject>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dialog = app.dialog().file().set_title(if only_programa {
            "Abrir programa"
        } else {
            "Abrir programa/projeto"
        });
        let dialog = if only_programa {
            dialog.add_filter("Programa Ferro (.programa)", &["programa"])
        } else {
            dialog.add_filter(
                "Programa/projeto Ferro (.programa, .projeto)",
                &["programa", "projeto"],
            )
        };
        let Some(selected) = dialog.blocking_pick_file() else {
            return Ok(None);
        };
        let manifest = selected
            .into_path()
            .map_err(|error| format!("Não foi possível abrir o projeto selecionado: {error}"))?;
        let (root, manifest_name) =
            if only_programa || ferro_formatos::kind_of(&manifest, &[Kind::Programa]).is_some() {
                programa::manifest_selection(&manifest)?
            } else {
                let (root, name) = project_root_for_manifest(&manifest)?;
                match load_workspace_programa(&root)? {
                    Some((path, _)) => (
                        root,
                        path.file_name()
                            .and_then(|name| name.to_str())
                            .ok_or("Nome de programa inválido.")?
                            .into(),
                    ),
                    None => (root, name),
                }
            };
        let workspace = open_workspace_root(&app, &session, root)?;
        Ok(Some(OpenedProject {
            workspace,
            manifest_path: manifest_name,
        }))
    })
    .await
    .map_err(|error| format!("Não foi possível abrir o projeto: {error}"))?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedProject {
    workspace: WorkspaceListing,
    manifest_path: String,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum RecentWorkspaceOpenResult {
    Opened {
        workspace: WorkspaceListing,
        manifest_path: Option<String>,
    },
    Unavailable {
        message: String,
    },
}

/// Reabre uma pasta ou projeto selecionado na lista de recentes.
#[tauri::command]
pub async fn workspace_open_recent(
    app: AppHandle,
    path: String,
    project: bool,
    session: State<'_, WorkspaceSession>,
) -> Result<RecentWorkspaceOpenResult, String> {
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let selected = PathBuf::from(path);
        if project {
            let root = match fs::canonicalize(&selected) {
                Ok(root) => root,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    return Ok(RecentWorkspaceOpenResult::Unavailable {
                        message: "O projeto não está mais disponível.".into(),
                    });
                }
                Err(error) => {
                    return Err(format!("Não foi possível acessar o projeto: {error}"));
                }
            };
            if !root.is_dir() {
                return Ok(RecentWorkspaceOpenResult::Unavailable {
                    message: "A pasta do projeto não está mais disponível.".into(),
                });
            }
            let manifest = match load_workspace_programa(&root)? {
                Some((path, _)) => Some(path),
                None => project_manifest(&root)?,
            };
            let Some(manifest) = manifest else {
                let renomeada = fs::read_dir(&root)
                    .map(|entries| {
                        entries.flatten().any(|entry| {
                            entry
                                .path()
                                .extension()
                                .and_then(|extension| extension.to_str())
                                .is_some_and(|extension| extension.eq_ignore_ascii_case("ferproj"))
                        })
                    })
                    .unwrap_or(false);
                if renomeada {
                    return Ok(RecentWorkspaceOpenResult::Unavailable {
                        message: "extensão renomeada: use .projeto".into(),
                    });
                }
                return Ok(RecentWorkspaceOpenResult::Unavailable {
                    message: "O arquivo .projeto deste projeto não foi encontrado.".into(),
                });
            };
            let manifest_path = manifest
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| {
                    "O nome do manifesto não pode ser representado nesta interface.".to_string()
                })?
                .to_string();
            let workspace = open_workspace_root(&app, &session, root)?;
            Ok(RecentWorkspaceOpenResult::Opened {
                workspace,
                manifest_path: Some(manifest_path),
            })
        } else {
            let root = match fs::canonicalize(&selected) {
                Ok(root) => root,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    return Ok(RecentWorkspaceOpenResult::Unavailable {
                        message: "A pasta de trabalho não está mais disponível.".into(),
                    });
                }
                Err(error) => {
                    return Err(format!("Não foi possível acessar a pasta: {error}"));
                }
            };
            if !root.is_dir() {
                return Ok(RecentWorkspaceOpenResult::Unavailable {
                    message: "A pasta de trabalho não está mais disponível.".into(),
                });
            }
            let workspace = open_workspace_root(&app, &session, root)?;
            Ok(RecentWorkspaceOpenResult::Opened {
                workspace,
                manifest_path: None,
            })
        }
    })
    .await
    .map_err(|error| format!("Não foi possível reabrir o trabalho: {error}"))?
}
#[tauri::command]
pub fn workspace_root_path(
    workspace_id: String,
    session: State<'_, WorkspaceSession>,
) -> Result<String, String> {
    session
        .root(&workspace_id)?
        .to_str()
        .map(str::to_string)
        .ok_or_else(|| "O caminho da pasta não pode ser representado nesta interface.".into())
}

/// A pasta do projeto e o nome do manifesto escolhido.
fn project_root_for_manifest(manifest: &Path) -> Result<(PathBuf, String), String> {
    let extension = manifest
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if extension == "ferproj" {
        return Err(format!(
            "{}: extensão renomeada: use .projeto",
            manifest.display()
        ));
    }
    let is_manifest = extension == "projeto";
    if !is_manifest {
        return Err("Escolha o arquivo .projeto do projeto.".into());
    }
    let manifest = fs::canonicalize(manifest)
        .map_err(|error| format!("Não foi possível acessar o projeto selecionado: {error}"))?;
    if !manifest.is_file() {
        return Err("O projeto selecionado não é um arquivo.".into());
    }
    let name = manifest
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "O nome do projeto não pode ser representado nesta interface.".to_string())?
        .to_string();
    let root = manifest
        .parent()
        .ok_or_else(|| "O projeto não está numa pasta.".to_string())?
        .to_path_buf();
    Ok((root, name))
}

fn open_workspace_root(
    app: &AppHandle,
    session: &WorkspaceSession,
    selected: PathBuf,
) -> Result<WorkspaceListing, String> {
    let root = fs::canonicalize(selected)
        .map_err(|error| format!("Não foi possível acessar a pasta selecionada: {error}"))?;
    if !root.is_dir() {
        return Err("A seleção não é uma pasta.".into());
    }
    let entries = list_entries(&root)?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto")
        .to_string();
    if let Ok(config_dir) = app.path().app_config_dir()
        && let Err(error) = save_last_workspace(&config_dir, &root)
    {
        eprintln!("{error}");
    }
    let preference_key = workspace_preference_key(&root);
    let id = session.register(root)?;
    Ok(WorkspaceListing {
        id,
        name,
        preference_key,
        entries,
    })
}

/// Cria um projeto numa pasta escolhida pelo usuário e abre o projeto como
/// workspace. `kind` pode ser `"programa"`, `"console"`, `"janelas"` ou `"jogo"`.
/// Devolve `None` se o usuário cancelar a escolha.
#[tauri::command]
pub async fn workspace_create_desktop_project(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
    name: String,
    example: Option<String>,
    kind: Option<String>,
    programa: Option<ProgramaTemplateOptions>,
) -> Result<Option<DesktopProjectCreated>, String> {
    let (program, game) = desktop_project_kind(kind.as_deref())?;
    // Um exemplo de jogo é criado pelo próprio exemplo (manifesto de jogo).
    let example_is_game = example.as_deref().is_some_and(|id| {
        ferro_projeto::project::EXAMPLE_PROJECTS
            .iter()
            .any(|e| e.id == id && e.kind == ferro_projeto::project::ProjectKind::Game)
    });
    let game = game && !example_is_game;
    let requested_name = desktop_project_folder_name(&name)?;
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Salvar projeto")
            .set_file_name(&requested_name)
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let destination = selected
            .into_path()
            .map_err(|error| format!("Não foi possível usar o local selecionado: {error}"))?;
        let parent = destination
            .parent()
            .ok_or_else(|| "Escolha uma pasta para salvar o projeto.".to_string())?;
        let selected_name = destination
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| {
                "O nome do projeto não pode ser representado nesta interface.".to_string()
            })?;
        let name = desktop_project_folder_name(selected_name)?;
        // Aplicativo com janelas e jogo nascem num `.programa`, como projeto e
        // solução no Visual Studio. Os exemplos seguem o próprio modelo.
        let in_programa = example.is_none()
            && matches!(
                kind.as_deref(),
                None | Some("janelas")
                    | Some("jogo")
                    | Some("console")
                    | Some("programa-com-projetos")
            );
        if in_programa {
            let mut options = programa.unwrap_or(ProgramaTemplateOptions {
                // O jogo já vem com as regras e os sprites do modelo.
                logic: game,
                resources: game,
                ..ProgramaTemplateOptions::default()
            });
            // Se o nome do programa acompanhava o nome digitado do projeto,
            // mantém esse vínculo quando a pessoa altera o nome no seletor.
            if options.programa_name.as_deref() == Some(requested_name.as_str()) {
                options.programa_name = Some(name.clone());
            }
            if kind.as_deref() != Some("programa-com-projetos") {
                options.game = game;
            }
            // Console: o aplicativo de terminal, com as regras numa biblioteca.
            if kind.as_deref() == Some("console") {
                options.console = true;
                options.game = false;
                options.resources = false;
            }
            let (root, open_path) = create_multi_project_in(parent, &name, &options)?;
            let listing = open_workspace_root(&app, &session, root)?;
            return Ok(Some(DesktopProjectCreated { listing, open_path }));
        }
        let root = if program {
            create_program_project_in(parent, &name)?
        } else {
            create_desktop_project_in(parent, &name, example.as_deref())?
        };
        let root = fs::canonicalize(root)
            .map_err(|error| format!("Não foi possível acessar o projeto criado: {error}"))?;
        let entries = list_entries(&root)?;
        let folder_name = root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Projeto")
            .to_string();
        if let Ok(config_dir) = app.path().app_config_dir()
            && let Err(error) = save_last_workspace(&config_dir, &root)
        {
            eprintln!("{error}");
        }
        let preference_key = workspace_preference_key(&root);
        let id = session.register(root)?;
        Ok(Some(DesktopProjectCreated {
            listing: WorkspaceListing {
                id,
                name: folder_name,
                preference_key,
                entries,
            },
            open_path: if program {
                PROGRAM_FILE.to_owned()
            } else if game {
                // O modelo de jogo é um `.programa`: o ciclo fica no projeto Jogo.
                format!("Jogo/{}", ferro_projeto::project::DEFAULT_GAME_ENTRY)
            } else if let Some(path) = example.as_deref().and_then(|id| {
                ferro_projeto::project::EXAMPLE_PROJECTS
                    .iter()
                    .find(|e| e.id == id)
                    .and_then(ferro_projeto::project::example_open_path)
            }) {
                path.to_owned()
            } else {
                let window = ferro_projeto::project::DEFAULT_WINDOW;
                format!(
                    "{}/{window}.{}",
                    ferro_projeto::project::screen_folder(window),
                    ferro_tela::FILE_EXTENSION
                )
            },
        }))
    })
    .await
    .map_err(|error| format!("Não foi possível criar o projeto: {error}"))?
}

fn desktop_project_kind(kind: Option<&str>) -> Result<(bool, bool), String> {
    match kind {
        None | Some("janelas") => Ok((false, false)),
        Some("programa") => Ok((true, false)),
        Some("console") => Ok((false, false)),
        Some("jogo") => Ok((false, true)),
        Some("programa-com-projetos") => Ok((false, false)),
        Some(other) => Err(format!("Tipo de projeto desconhecido: `{other}`.")),
    }
}

#[tauri::command]
pub fn workspace_cargo_project_available(
    workspace_id: String,
    relative_source: String,
    session: State<'_, WorkspaceSession>,
) -> Result<bool, String> {
    cargo_project_for_source(&session, &workspace_id, &relative_source).map(|root| root.is_some())
}

#[tauri::command]
pub async fn workspace_restore(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
) -> Result<Option<WorkspaceListing>, String> {
    let session = session.inner().clone();
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("Não foi possível localizar as preferências da IDE: {error}"))?;
    tauri::async_runtime::spawn_blocking(move || restore_saved_workspace(&session, &config_dir))
        .await
        .map_err(|error| format!("Não foi possível restaurar o último projeto: {error}"))?
}

#[tauri::command]
pub fn workspace_close(
    app: AppHandle,
    workspace_id: String,
    session: State<'_, WorkspaceSession>,
) -> Result<(), String> {
    let root = session.root(&workspace_id)?;
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("Não foi possível localizar as preferências da IDE: {error}"))?;
    if let Some(saved_root) = load_last_workspace(&config_dir)? {
        let matches_root = fs::canonicalize(&root)
            .map(|canonical_root| canonical_root == saved_root)
            .unwrap_or(saved_root == root);
        if matches_root {
            clear_last_workspace(&config_dir)?;
        }
    }
    session.close(&workspace_id)
}

#[tauri::command]
pub fn workspace_read_file(
    workspace_id: String,
    relative_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceFile, String> {
    let root = session.root(&workspace_id)?;
    let relative = Path::new(&relative_path);
    let absolute = checked_file(&root, relative, true)?;
    let bytes =
        fs::read(&absolute).map_err(|error| format!("Não foi possível ler o arquivo: {error}"))?;
    let source = super::decode_text(bytes);
    let path = absolute.to_str().map(str::to_string).ok_or_else(|| {
        "O caminho do arquivo não pode ser representado nesta interface.".to_string()
    })?;
    let relative_path = relative
        .to_str()
        .ok_or_else(|| "O caminho do arquivo é inválido.".to_string())?
        .replace('\\', "/");
    Ok(WorkspaceFile {
        path,
        relative_path,
        source,
    })
}

fn image_mime(extension: &str) -> Result<&'static str, String> {
    Ok(match extension.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        _ => return Err("O arquivo escolhido não é uma imagem compatível.".into()),
    })
}

fn image_data_url(extension: &str, bytes: &[u8]) -> Result<String, String> {
    let mime = image_mime(extension)?;
    use base64::Engine as _;
    Ok(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

#[tauri::command]
pub fn workspace_image_data_url(
    workspace_id: String,
    relative_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<String, String> {
    let root = session.root(&workspace_id)?;
    let relative = Path::new(&relative_path);
    let absolute = checked_existing_file(&root, relative)?;
    let metadata = fs::metadata(&absolute)
        .map_err(|error| format!("Não foi possível ler a imagem: {error}"))?;
    if !metadata.is_file() {
        return Err("O caminho escolhido não aponta para um arquivo.".into());
    }
    if metadata.len() > 32 * 1024 * 1024 {
        return Err("A imagem é grande demais para a prévia do designer (limite: 32 MB).".into());
    }
    let extension = relative
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    image_mime(extension)?;
    let bytes =
        fs::read(&absolute).map_err(|error| format!("Não foi possível ler a imagem: {error}"))?;
    image_data_url(extension, &bytes)
}

#[tauri::command]
pub fn workspace_write_file(
    workspace_id: String,
    relative_path: String,
    source: String,
    session: State<'_, WorkspaceSession>,
) -> Result<(), String> {
    let root = session.root(&workspace_id)?;
    write_relative_file(&root, Path::new(&relative_path), &source)
}

#[tauri::command]
pub fn workspace_refresh(
    workspace_id: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceListing, String> {
    let root = session.root(&workspace_id)?;
    let entries = list_entries(&root)?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto")
        .to_string();
    Ok(WorkspaceListing {
        id: workspace_id,
        name,
        preference_key: workspace_preference_key(&root),
        entries,
    })
}

#[tauri::command]
pub fn workspace_create_file(
    workspace_id: String,
    file_name: String,
    folder: Option<String>,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceListing, String> {
    let root = session.root(&workspace_id)?;
    create_source_file_in_folder(&root, &file_name, folder.as_deref())?;
    let entries = list_entries(&root)?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto")
        .to_string();
    Ok(WorkspaceListing {
        id: workspace_id,
        name,
        preference_key: workspace_preference_key(&root),
        entries,
    })
}

/// Tela criada ou convertida: a listagem nova e os arquivos que mudaram de
/// lugar (para as abas abertas acompanharem).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceScreenResult {
    listing: WorkspaceListing,
    /// O `.design` da tela, relativo ao workspace.
    design_path: String,
    moved: Vec<WorkspaceMovedFile>,
}

/// Tela renomeada: além dos arquivos movidos, os que só mudaram de texto
/// (código de outras telas, `.projeto`), para as abas abertas recarregarem.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceScreenRenamed {
    #[serde(flatten)]
    screen: WorkspaceScreenResult,
    changed: Vec<String>,
}

/// Renomeia uma tela e tudo o que usa o nome dela no projeto.
#[tauri::command]
pub fn workspace_rename_screen(
    workspace_id: String,
    design_path: String,
    new_name: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceScreenRenamed, String> {
    let root = fs::canonicalize(session.root(&workspace_id)?)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let design = checked_file(&root, Path::new(&design_path), false)?;
    let renamed = rename_screen_in(&design, &new_name)?;
    let moved = renamed
        .moved
        .iter()
        .map(|(from, to)| {
            Ok(WorkspaceMovedFile {
                from: relative_path(&root, from)?,
                to: file_path_of(&root, to)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let changed = renamed
        .changed
        .iter()
        .map(|path| relative_path(&root, path))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(WorkspaceScreenRenamed {
        screen: WorkspaceScreenResult {
            design_path: moved[0].to.relative_path.clone(),
            listing: listing_of(workspace_id, &root)?,
            moved,
        },
        changed,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceMovedFile {
    from: String,
    to: WorkspaceFilePath,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspacePermissionAdded {
    /// O `.projeto`, relativo ao workspace.
    manifest_path: String,
    source: String,
}

/// Correção rápida *Adicionar a permissão ao projeto* (Ctrl+.).
#[tauri::command]
pub fn workspace_permission_target(
    workspace_id: String,
    design_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceFilePath, String> {
    let root = session.root(&workspace_id)?;
    let design = checked_file(&root, Path::new(&design_path), false)?;
    file_path_of(&root, &permission_manifest(&root, &design)?)
}

#[tauri::command]
pub fn workspace_add_permission(
    workspace_id: String,
    design_path: String,
    module: String,
    manifest_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspacePermissionAdded, String> {
    let root = fs::canonicalize(session.root(&workspace_id)?)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let design = checked_file(&root, Path::new(&design_path), false)?;
    add_permission_in(&root, &design, &manifest_path, &module)
}

/// *Nova tela*: cria `Nome.tela/` na pasta `folder` do workspace.
#[tauri::command]
pub fn workspace_create_screen(
    workspace_id: String,
    folder: Option<String>,
    name: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceScreenResult, String> {
    let root = fs::canonicalize(session.root(&workspace_id)?)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let project = checked_folder(&root, folder.as_deref().unwrap_or(""))?;
    let design = create_screen_in(&project, &name)?;
    Ok(WorkspaceScreenResult {
        design_path: relative_path(&root, &design)?,
        listing: listing_of(workspace_id, &root)?,
        moved: Vec::new(),
    })
}

/// Converte uma tela solta para a pasta `Nome.tela` (Emenda 6).
#[tauri::command]
pub fn workspace_convert_screen(
    workspace_id: String,
    design_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceScreenResult, String> {
    let root = fs::canonicalize(session.root(&workspace_id)?)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let design = checked_file(&root, Path::new(&design_path), false)?;
    let moves = convert_screen_in(&design)?;
    let moved = moves
        .iter()
        .map(|(from, to)| {
            Ok(WorkspaceMovedFile {
                from: relative_path(&root, from)?,
                to: file_path_of(&root, to)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(WorkspaceScreenResult {
        design_path: moved[0].to.relative_path.clone(),
        listing: listing_of(workspace_id, &root)?,
        moved,
    })
}

#[tauri::command]
pub fn workspace_rename_file(
    workspace_id: String,
    relative_path: String,
    new_name: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceRenameResult, String> {
    let root = session.root(&workspace_id)?;
    let new_path = rename_relative_file(&root, Path::new(&relative_path), &new_name)?;
    let root = fs::canonicalize(&root)
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let entries = list_entries(&root)?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto")
        .to_string();
    let path = new_path.to_str().map(str::to_string).ok_or_else(|| {
        "O caminho do arquivo não pode ser representado nesta interface.".to_string()
    })?;
    let new_relative_path = self::relative_path(&root, &new_path)?;
    Ok(WorkspaceRenameResult {
        listing: WorkspaceListing {
            id: workspace_id,
            name,
            preference_key: workspace_preference_key(&root),
            entries,
        },
        file: WorkspaceFilePath {
            path,
            relative_path: new_relative_path,
        },
    })
}

#[tauri::command]
pub fn workspace_delete_file(
    workspace_id: String,
    relative_path: String,
    session: State<'_, WorkspaceSession>,
) -> Result<WorkspaceDeleteResult, String> {
    let root = session.root(&workspace_id)?;
    let root_directory = cap_std::fs::Dir::open_ambient_dir(&root, cap_std::ambient_authority())
        .map_err(|_| "A pasta aberta não está mais disponível.".to_string())?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Projeto")
        .to_string();
    let pre_delete_entries = list_entries(&root)?;
    let deleted_path =
        delete_relative_file_from_dir(&root_directory, &root, Path::new(&relative_path))?;
    let path = deleted_path.to_str().map(str::to_string).ok_or_else(|| {
        "O caminho do arquivo não pode ser representado nesta interface.".to_string()
    })?;
    let deleted_relative_path = self::relative_path(&root, &deleted_path)?;
    let entries = list_entries(&root).unwrap_or_else(|_| {
        let mut entries = pre_delete_entries;
        remove_file_from_listing(&mut entries, &deleted_relative_path);
        entries
    });
    Ok(WorkspaceDeleteResult {
        listing: WorkspaceListing {
            id: workspace_id,
            name,
            preference_key: workspace_preference_key(&root),
            entries,
        },
        file: WorkspaceFilePath {
            path,
            relative_path: deleted_relative_path,
        },
    })
}

#[tauri::command]
pub async fn workspace_export(
    app: AppHandle,
    workspace_id: String,
    relative_paths: Vec<String>,
    session: State<'_, WorkspaceSession>,
) -> Result<Option<WorkspaceExportResult>, String> {
    if relative_paths.is_empty() {
        return Err("Selecione ao menos um arquivo para exportar.".into());
    }
    let root = session.root(&workspace_id)?;
    let source = session.directory(&workspace_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Copiar arquivos do projeto para uma pasta")
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let destination = selected
            .into_path()
            .map_err(|error| format!("Não foi possível acessar a pasta selecionada: {error}"))?;
        let project_name = root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Projeto")
            .to_string();
        copy_selected_files_from_dir_with_hook(
            &source,
            &root,
            &project_name,
            &destination,
            &relative_paths,
            |_| Ok(()),
        )
        .map(Some)
    })
    .await
    .map_err(|error| format!("Não foi possível exportar o projeto: {error}"))?
}

#[tauri::command]
pub async fn export_cargo_project(
    app: AppHandle,
    package_name: String,
    rust_code: String,
) -> Result<Option<CargoScaffoldExportResult>, String> {
    if rust_code.trim().is_empty() {
        return Err("Não há código Rust gerado para exportar.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Exportar projeto Cargo para uma pasta")
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let destination = selected
            .into_path()
            .map_err(|error| format!("Não foi possível acessar a pasta selecionada: {error}"))?;
        write_cargo_project_scaffold(&destination, &package_name, &rust_code).map(Some)
    })
    .await
    .map_err(|error| format!("Não foi possível exportar o projeto Cargo: {error}"))?
}

/// O que aconteceu ao exportar um jogo para Rust.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum GameExport {
    /// Não é jogo: a exportação segue o caminho comum.
    NaoJogo,
    Cancelado,
    #[serde(rename_all = "camelCase")]
    Exportado {
        package_name: String,
        project_dir: String,
    },
}

/// O jogo da aba como projeto Rust com Macroquad: o `.programa` inteiro (jogo
/// de partida, bibliotecas e recursos) quando o arquivo é de um programa de
/// jogo, ou o próprio `.fer` quando ele usa Graficos, Teclado, Mouse ou Sons.
fn game_cargo_project(
    path: Option<&Path>,
    source: &str,
    fallback_name: &str,
) -> Result<Option<ferro_rust::ExportedCargoProject>, String> {
    let join = |diagnostics: Vec<ferro_service::DiagnosticInfo>| {
        diagnostics
            .iter()
            .map(|d| match &d.file {
                Some(file) => format!("{file}:{}: {}", d.start.line, d.message),
                None => d.message.clone(),
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    if let Some(root) = path
        .and_then(Path::parent)
        .and_then(ferro_service::programa_root_of)
        && let Some(project) = ferro_service::export_programa_game(&root).map_err(join)?
    {
        return Ok(Some(project));
    }
    if !ferro_rust::is_game_source(source) {
        return Ok(None);
    }
    ferro_rust::export_ferro_rs_cargo_project(source, fallback_name)
        .map(Some)
        .map_err(|diagnostics| {
            diagnostics
                .iter()
                .map(|d| d.message.clone())
                .collect::<Vec<_>>()
                .join("\n")
        })
}

fn write_game_project(
    destination_parent: &Path,
    project: &ferro_rust::ExportedCargoProject,
) -> Result<PathBuf, String> {
    let parent = fs::canonicalize(destination_parent)
        .map_err(|_| "A pasta de destino não está disponível.".to_string())?;
    let project_dir = parent.join(&project.package_name);
    if project_dir.exists() {
        return Err(format!(
            "Já existe uma pasta \"{}\" no destino selecionado.",
            project.package_name
        ));
    }
    ferro_rust::write_cargo_project(project, &project_dir)
        .map_err(|error| format!("Não foi possível gravar o projeto Rust: {error}"))?;
    Ok(project_dir)
}

fn write_web_game_bundle(
    destination_parent: &Path,
    exported: &ferro_service::ExportedWebGame,
) -> Result<PathBuf, String> {
    let parent = fs::canonicalize(destination_parent)
        .map_err(|_| "A pasta de destino não está disponível.".to_string())?;
    let project_dir = parent.join(&exported.package_name);
    if project_dir.exists() {
        return Err(format!(
            "Já existe uma pasta \"{}\" no destino selecionado.",
            exported.package_name
        ));
    }
    ferro_service::write_web_game(exported, &project_dir)
        .map_err(|error| format!("Não foi possível gravar o jogo Web: {error}"))?;
    Ok(project_dir)
}

#[tauri::command]
pub async fn export_game_cargo(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
    path: Option<String>,
    source: String,
    package_name: String,
    workspace_id: Option<String>,
    programa_path: Option<String>,
) -> Result<GameExport, String> {
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let project = match (workspace_id, programa_path) {
            (None, None) => {
                game_cargo_project(path.as_deref().map(Path::new), &source, &package_name)?
            }
            (Some(id), Some(path)) => {
                let (_, programa) = session.programa_for_run(&id, &path)?;
                let summary = |errors: Vec<ferro_service::DiagnosticInfo>| {
                    errors
                        .into_iter()
                        .map(|error| {
                            error.file.map_or_else(
                                || error.message.clone(),
                                |file| format!("{file}:{}: {}", error.start.line, error.message),
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                ferro_service::programa_run::prepare_loaded_programa(programa, None)
                    .map_err(summary)?
                    .map(|prepared| ferro_service::programa_run::export_prepared_game(&prepared))
                    .transpose()
                    .map_err(summary)?
                    .flatten()
            }
            _ => return Err("Informe a raiz aberta e o manifesto do programa.".into()),
        };
        let Some(project) = project else {
            return Ok(GameExport::NaoJogo);
        };
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Exportar o jogo para Rust (Macroquad)")
            .blocking_pick_folder()
        else {
            return Ok(GameExport::Cancelado);
        };
        let destination = selected
            .into_path()
            .map_err(|error| format!("Não foi possível acessar a pasta selecionada: {error}"))?;
        let project_dir = write_game_project(&destination, &project)?;
        Ok(GameExport::Exportado {
            package_name: project.package_name.clone(),
            project_dir: project_dir.to_string_lossy().into_owned(),
        })
    })
    .await
    .map_err(|error| format!("Não foi possível exportar o jogo: {error}"))?
}

#[tauri::command]
pub async fn export_game_web(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
    workspace_id: String,
    programa_path: String,
) -> Result<GameExport, String> {
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (_, programa) = session.programa_for_run(&workspace_id, &programa_path)?;
        let summary = |errors: Vec<ferro_service::DiagnosticInfo>| {
            errors
                .into_iter()
                .map(|error| {
                    error.file.map_or_else(
                        || error.message.clone(),
                        |file| format!("{file}:{}: {}", error.start.line, error.message),
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let exported = ferro_service::programa_run::prepare_loaded_programa(programa, None)
            .map_err(summary)?
            .map(|prepared| ferro_service::programa_run::export_prepared_game_web(&prepared))
            .transpose()
            .map_err(summary)?
            .flatten();
        let Some(exported) = exported else {
            return Ok(GameExport::NaoJogo);
        };
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Exportar o jogo para WebAssembly")
            .blocking_pick_folder()
        else {
            return Ok(GameExport::Cancelado);
        };
        let destination = selected
            .into_path()
            .map_err(|error| format!("Não foi possível acessar a pasta selecionada: {error}"))?;
        let project_dir = write_web_game_bundle(&destination, &exported)?;
        Ok(GameExport::Exportado {
            package_name: exported.package_name.clone(),
            project_dir: project_dir.to_string_lossy().into_owned(),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod game_export_tests {
    use super::{game_cargo_project, write_game_project};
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

#[cfg(test)]
mod open_project_tests {
    use super::project_root_for_manifest;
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
