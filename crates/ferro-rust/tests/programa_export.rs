use std::{fs, process::Command};

use ferro_hir::ResourceKind;
use ferro_projeto::project::{GameWindow, ProjectKind, Purpose};
use ferro_rust::programa::{
    ExportedPrograma, ProgramaCrate, export_library_rs, export_programa_cargo,
    rust_run_unavailable_message, write_programa_cargo,
};
use tempfile::TempDir;

fn root() -> TempDir {
    let root = TempDir::new().unwrap();
    fs::create_dir(root.path().join("recursos")).unwrap();
    fs::write(root.path().join("recursos/jogador.png"), b"png").unwrap();
    fs::write(root.path().join("recursos/tema.ogg"), b"ogg").unwrap();
    root
}

fn project(key: &str, package: &str, kind: ProjectKind) -> ProgramaCrate {
    ProgramaCrate {
        key: key.into(),
        package_name: package.into(),
        kind,
        purpose: None,
        screens: vec![],
        sources: vec![],
        references: vec![],
        resources: vec![],
        initial_window: None,
        game_window: None,
    }
}

fn crates() -> Vec<ProgramaCrate> {
    let mut app = project("App", "app", ProjectKind::Desktop);
    app.references = vec!["Regras".into(), "Sprites".into()];
    app.screens = vec![(
        "J".into(),
        r#"<Janela Nome="J" Titulo="App" Largura="100" Altura="100" />"#.into(),
        "funcao calcular() -> inteiro { Regras.pontos() }".into(),
    )];
    let mut rules = project("Regras", "regras", ProjectKind::Library);
    rules.purpose = Some(Purpose::Logic);
    rules.sources = vec![
        (
            "pontos.fer".into(),
            "funcao pontos() -> inteiro { base() }".into(),
        ),
        ("base.fer".into(), "funcao base() -> inteiro { 12 }".into()),
    ];
    let mut sprites = project("Sprites", "sprites", ProjectKind::Library);
    sprites.purpose = Some(Purpose::Resources);
    sprites.resources = vec![
        (
            "jogador".into(),
            "recursos/jogador.png".into(),
            ResourceKind::Image,
        ),
        (
            "tema".into(),
            "recursos/tema.ogg".into(),
            ResourceKind::Sound,
        ),
    ];
    vec![app, rules, sprites]
}

fn with_resource(name: &str, path: &str, kind: ResourceKind) -> Vec<ProgramaCrate> {
    let mut projects = crates();
    projects[2].resources = vec![(name.into(), path.into(), kind)];
    projects
}

fn game_crates() -> Vec<ProgramaCrate> {
    let mut game = project("Jogo", "jogo", ProjectKind::Game);
    game.sources = vec![(
        "principal.fer".into(),
        "funcao inicio() { seja img = Sprites.jogador; seja _ = Graficos.carregar_imagem(img); }"
            .into(),
    )];
    game.game_window = Some(GameWindow {
        title: "Jogo".into(),
        width: 800,
        height: 600,
        fps: 60,
    });
    game.references = vec!["Sprites".into()];
    vec![game, crates().pop().unwrap()]
}

fn file<'a>(exported: &'a ExportedPrograma, path: &str) -> &'a str {
    &exported.files.iter().find(|(p, _)| p == path).unwrap().1
}

#[test]
fn exports_three_crates_with_path_dependencies_and_assets() {
    let root = root();
    let exported = export_programa_cargo(root.path(), &crates(), "App").unwrap();
    let manifest = file(&exported, "Cargo.toml");
    assert!(manifest.contains("[workspace]"));
    assert!(manifest.contains("members = [\"App\", \"Regras\", \"Sprites\"]"));
    assert!(manifest.contains("default-members = [\"App\"]"));
    let app = file(&exported, "App/Cargo.toml");
    assert!(app.contains("Regras = { path = \"../Regras\""));
    assert!(app.contains("package = \"regras\""));
    assert!(file(&exported, "App/src/main.rs").contains("::r#Regras::pt_pontos("));
    let resources = file(&exported, "Sprites/src/lib.rs");
    assert!(resources.contains("pub const jogador"));
    assert!(resources.contains("pub static jogador_bytes"));
    assert!(resources.contains("pub const tema"));
    assert!(!resources.contains("tema_bytes"));
    assert!(
        exported
            .assets
            .iter()
            .any(|(p, bytes)| p == "Sprites/assets/jogador.png" && bytes == b"png")
    );
    assert!(exported.files.iter().all(|(p, _)| !p.ends_with(".fer")));
}

#[test]
fn desktop_initial_window_can_use_the_file_name() {
    let root = root();
    let mut projects = crates();
    projects[0].screens[0].0 = "TelaPrincipal".into();
    projects[0].initial_window = Some("TelaPrincipal".into());
    let exported = export_programa_cargo(root.path(), &projects, "App").unwrap();
    assert!(file(&exported, "App/src/main.rs").contains("tela_J::mostrar(None, None)?;"));
}

#[test]
fn exports_game_crate_without_binary_and_reports_rust_unavailable() {
    let root = root();
    let projects = game_crates();
    let exported = export_programa_cargo(root.path(), &projects, "Jogo").unwrap();
    assert!(file(&exported, "Jogo/src/lib.rs").contains("principal"));
    assert_eq!(
        file(&exported, "Jogo/ferro/principal.fer"),
        projects[0].sources[0].1
    );
    assert!(exported.files.iter().all(|(p, _)| p != "Jogo/src/main.rs"));
    let message = rust_run_unavailable_message(ProjectKind::Game).unwrap();
    assert!(message.contains("exportação Macroquad"));
    assert!(rust_run_unavailable_message(ProjectKind::Desktop).is_none());
    assert!(rust_run_unavailable_message(ProjectKind::Library).is_none());
}

#[test]
fn rejects_resource_path_outside_program_root() {
    let root = root();
    let projects = with_resource("segredo", "../segredo.png", ResourceKind::Image);
    let error = export_programa_cargo(root.path(), &projects, "App").unwrap_err();
    assert!(error.contains("programa.invalid-resource-path"));
}

#[test]
fn rejects_resource_that_is_not_a_regular_file() {
    let root = root();
    let projects = with_resource("pasta", "recursos", ResourceKind::Image);
    let error = export_programa_cargo(root.path(), &projects, "App").unwrap_err();
    assert!(error.contains("programa.invalid-resource-path"));
}

#[cfg(unix)]
#[test]
fn rejects_resource_symlink_even_when_target_is_inside_root() {
    let root = root();
    std::os::unix::fs::symlink("jogador.png", root.path().join("recursos/link.png")).unwrap();
    let projects = with_resource("link", "recursos/link.png", ResourceKind::Image);
    let error = export_programa_cargo(root.path(), &projects, "App").unwrap_err();
    assert!(error.contains("programa.invalid-resource-path"));
}

#[test]
fn existing_assets_are_never_overwritten() {
    let source = root();
    let exported = export_programa_cargo(source.path(), &crates(), "App").unwrap();
    let destination = TempDir::new().unwrap();
    let existing = destination.path().join("Sprites/assets/jogador.png");
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    fs::write(&existing, b"original").unwrap();
    assert!(write_programa_cargo(&exported, destination.path()).is_err());
    assert_eq!(fs::read(&existing).unwrap(), b"original");
    assert!(!existing.parent().unwrap().join("tema.ogg").exists());
    assert!(!destination.path().join("Cargo.toml").exists());
    assert!(!destination.path().join("App").exists());
}

#[test]
fn a_failed_write_rolls_back_without_removing_preexisting_empty_members() {
    let source = root();
    let mut exported = export_programa_cargo(source.path(), &game_crates(), "Jogo").unwrap();
    exported
        .files
        .push(("Jogo/src/lib.rs".into(), "duplicate".into()));
    let destination = TempDir::new().unwrap();
    let member = destination.path().join("Jogo");
    fs::create_dir(&member).unwrap();
    assert!(write_programa_cargo(&exported, destination.path()).is_err());
    assert!(!destination.path().join("Cargo.toml").exists());
    assert!(!destination.path().join("Sprites").exists());
    assert!(fs::read_dir(member).unwrap().next().is_none());
}

#[test]
fn a_destination_with_a_manifest_is_never_overwritten() {
    let source = root();
    let exported = export_programa_cargo(source.path(), &crates(), "App").unwrap();
    let destination = TempDir::new().unwrap();
    let manifest = destination.path().join("Cargo.toml");
    fs::write(&manifest, "original").unwrap();
    let error = write_programa_cargo(&exported, destination.path()).unwrap_err();
    assert!(error.contains("Cargo.toml"));
    assert_eq!(fs::read_to_string(manifest).unwrap(), "original");
}

#[test]
fn a_nonempty_workspace_member_is_rejected_before_generating_cargo_targets() {
    let source = root();
    let exported = export_programa_cargo(source.path(), &game_crates(), "Jogo").unwrap();
    for existing in [
        "Jogo/src/main.rs",
        "Jogo/build.rs",
        "Sprites/examples/existing.rs",
    ] {
        let destination = TempDir::new().unwrap();
        let path = destination.path().join(existing);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "original").unwrap();
        let error = write_programa_cargo(&exported, destination.path()).unwrap_err();
        assert!(
            error.contains(existing.split('/').next().unwrap()),
            "{error}"
        );
        assert_eq!(fs::read_to_string(path).unwrap(), "original");
        assert!(!destination.path().join("Cargo.toml").exists());
        assert!(!destination.path().join("Jogo/Cargo.toml").exists());
        assert!(!destination.path().join("Sprites/Cargo.toml").exists());
    }
}

#[test]
fn accepts_empty_member_directories_and_leaves_unrelated_files_intact() {
    let source = root();
    let exported = export_programa_cargo(source.path(), &game_crates(), "Jogo").unwrap();
    let destination = TempDir::new().unwrap();
    fs::create_dir(destination.path().join("Jogo")).unwrap();
    let unrelated = destination.path().join("notas.txt");
    fs::write(&unrelated, "original").unwrap();
    write_programa_cargo(&exported, destination.path()).unwrap();
    assert_eq!(fs::read_to_string(unrelated).unwrap(), "original");
    assert!(destination.path().join("Jogo/src/lib.rs").is_file());
}

#[cfg(unix)]
#[test]
fn writing_does_not_follow_an_intermediate_directory_symlink() {
    let destination = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    fs::create_dir(outside.path().join("nested")).unwrap();
    std::os::unix::fs::symlink(outside.path(), destination.path().join("link")).unwrap();
    let exported = ExportedPrograma {
        files: vec![
            ("Cargo.toml".into(), "[workspace]\n".into()),
            ("link/nested/file".into(), "should not be written".into()),
        ],
        assets: vec![],
    };
    assert!(write_programa_cargo(&exported, destination.path()).is_err());
    assert!(!destination.path().join("Cargo.toml").exists());
    assert!(!outside.path().join("nested/file").exists());
}

#[test]
fn library_exports_public_symbols_and_no_main() {
    let code = export_library_rs(&[
        "registro Item { valor: inteiro }\nfuncao um() -> Item { Item { valor: dois() } }",
        "funcao dois() -> inteiro { 2 }",
    ])
    .unwrap();
    assert!(code.contains("pub struct pt_Item"));
    assert!(code.contains("pub fn pt_um"));
    assert!(!code.contains("fn main("));
}

#[test]
fn generated_game_and_libraries_compile_without_external_dependencies() {
    let source = root();
    let mut projects = game_crates();
    let mut rules = crates().remove(1);
    rules.references.push("TextoUtil".into());
    rules.sources.push((
        "rótulo.fer".into(),
        r#"funcao rotulo() -> cadeia { TextoUtil.eco("rotulo") }"#.into(),
    ));
    let mut text = project("TextoUtil", "texto-util", ProjectKind::Library);
    text.purpose = Some(Purpose::Logic);
    text.sources.push((
        "texto.fer".into(),
        "funcao eco(valor: cadeia) -> cadeia { valor }".into(),
    ));
    projects.extend([text, rules]);
    let exported = export_programa_cargo(source.path(), &projects, "Jogo").unwrap();
    check_every_workspace_member(&exported);
}

#[test]
#[ignore = "requer as dependências offline do Slint"]
fn generated_desktop_workspace_compiles_with_slint() {
    let source = root();
    let mut projects = crates();
    projects[1].key = "slint".into();
    projects[0].references[0] = "slint".into();
    projects[0].screens[0].2 = "funcao calcular() -> inteiro { slint.pontos() }".into();
    projects[0].screens[0]
        .2
        .push_str("\nfuncao imagem() { seja _ = Sprites.jogador; }");
    let exported = export_programa_cargo(source.path(), &projects, "App").unwrap();
    check_every_workspace_member(&exported);
}

#[test]
fn cargo_accepts_library_keys_that_match_desktop_runtime_dependencies() {
    let source = root();
    let mut projects = crates();
    for key in [
        "slint",
        "slint_build",
        "rfd",
        "arboard",
        "notify_rust",
        "__ferro_dep_slint",
    ] {
        let mut library = project(key, &format!("regra-{key}"), ProjectKind::Library);
        library.sources.push((
            "regra.fer".into(),
            "funcao pontos() -> inteiro { 1 }".into(),
        ));
        projects.push(library);
        projects[0].references.push(key.into());
    }
    projects[0].screens[0].2.push_str(
        r#"
        funcao colisoes() -> inteiro {
            Dialogo.mensagem("oi");
            AreaTransferencia.copiar("oi");
            Notificacao.mostrar("oi", "oi");
            slint.pontos() + slint_build.pontos() + rfd.pontos() + arboard.pontos()
                + notify_rust.pontos() + __ferro_dep_slint.pontos()
        }"#,
    );
    let exported = export_programa_cargo(source.path(), &projects, "App").unwrap();
    let destination = TempDir::new().unwrap();
    write_programa_cargo(&exported, destination.path()).unwrap();
    let metadata = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--offline",
            "--no-deps",
            "--format-version",
            "1",
            "--manifest-path",
        ])
        .arg(destination.path().join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        metadata.status.success(),
        "{}",
        String::from_utf8_lossy(&metadata.stderr)
    );
    let code = file(&exported, "App/src/main.rs");
    for key in [
        "slint",
        "slint_build",
        "rfd",
        "arboard",
        "notify_rust",
        "__ferro_dep_slint",
    ] {
        let alias = format!("__ferro_dep_{key}");
        assert!(
            file(&exported, "App/Cargo.toml")
                .contains(&format!("{alias} = {{ path = \"../{key}\""))
        );
        assert!(code.contains(&format!("::r#{alias}::pt_pontos()")));
    }
}

fn check_every_workspace_member(exported: &ExportedPrograma) {
    let destination = TempDir::new().unwrap();
    write_programa_cargo(exported, destination.path()).unwrap();
    let check = Command::new(env!("CARGO"))
        .args(["check", "--offline", "--workspace", "--manifest-path"])
        .arg(destination.path().join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
}
