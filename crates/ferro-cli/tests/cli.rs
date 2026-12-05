use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("ferro-cli-test-{}-{id}", std::process::id()));
        fs::create_dir_all(&dir).expect("criar pasta temporária");
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ferro"))
}

#[test]
fn help_explains_the_program_model() {
    for (topic, fragment) in [
        ("arquivo-ferro-avulso", "funcao inicio"),
        ("programa", "ProjetoInicial"),
        ("projeto", ".projeto"),
        ("referencia", "<Referencia"),
        ("bibliotecas", "Finalidade"),
        ("constante-recurso", "<Recurso"),
        ("jogos-e-cli", "Macroquad"),
    ] {
        let out = cli().args(["ajuda", topic]).output().unwrap();
        assert!(out.status.success(), "{topic}: {:?}", out.stderr);
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(text.contains(fragment), "{topic}: {text}");
    }
}

#[test]
fn validating_a_directory_with_principal_fer_still_works() {
    let dir = TempDir::new();
    fs::write(dir.0.join("principal.fer"), "funcao inicio() {}").unwrap();
    let out = cli().arg("validar").arg(&dir.0).output().unwrap();
    assert!(out.status.success(), "{:?}", out.stderr);
}

#[test]
fn validates_directory_program_graph_without_revalidating_members_as_standalone() {
    let dir = TempDir::new();
    for (path, text) in [
        (
            "app.programa",
            r#"<Programa Nome="Demo" Formato="1" ProjetoInicial="Jogo"><Projeto Nome="Jogo" Caminho="Jogo/jogo.projeto" /><Projeto Nome="Regras" Caminho="Regras/regras.projeto" /></Programa>"#,
        ),
        (
            "Jogo/jogo.projeto",
            r#"<Projeto Nome="Jogo" Tipo="Jogo" Entrada="principal.fer"><Referencia Projeto="Regras" /><Janela Titulo="Jogo" Largura="640" Altura="480" Fps="60" /></Projeto>"#,
        ),
        (
            "Jogo/principal.fer",
            "funcao inicio() { escreva(Regras.pontos()); }",
        ),
        (
            "Regras/regras.projeto",
            r#"<Projeto Nome="Regras" Tipo="Biblioteca" Finalidade="Logica" />"#,
        ),
        (
            "Regras/regras.fer",
            "funcao pontos() -> inteiro { retorne 20; }",
        ),
        ("independente.fer", "funcao inicio() { escreva(7); }"),
    ] {
        let path = dir.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let nested = dir.0.join("outro");
    assert!(
        cli()
            .args(["novo", "--programa"])
            .arg(&nested)
            .output()
            .unwrap()
            .status
            .success()
    );
    let result = cli()
        .arg("validar")
        .arg(&dir.0)
        .arg(dir.0.join("app.programa"))
        .output()
        .unwrap();
    let messages = String::from_utf8_lossy(&result.stdout);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(messages.matches("programa válido").count(), 2, "{messages}");
    assert!(
        messages.contains("independente.fer: ok") && messages.contains("3 arquivo(s)"),
        "{messages}"
    );

    fs::write(
        dir.0.join("Jogo/principal.fer"),
        "funcao inicio() { escreva(Regras.inexistente()); }",
    )
    .unwrap();
    let invalid = cli().arg("validar").arg(&dir.0).output().unwrap();
    assert!(!invalid.status.success());
    assert_eq!(
        String::from_utf8_lossy(&invalid.stderr)
            .matches("inexistente")
            .count(),
        1,
        "{invalid:?}"
    );

    fs::write(
        dir.0.join("Jogo/avulso.fer"),
        "funcao inicio() { escreva(1); }",
    )
    .unwrap();
    let manifest = dir.0.join("Jogo/jogo.projeto");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(
        manifest,
        text.replace(r#"Projeto="Regras""#, r#"Projeto="Ausente""#),
    )
    .unwrap();
    let invalid = cli().arg("validar").arg(&dir.0).output().unwrap();
    assert!(!invalid.status.success());
    let messages = String::from_utf8_lossy(&invalid.stdout);
    assert!(messages.contains("avulso.fer: ok"), "{invalid:?}");
    assert!(!messages.contains("principal.fer"), "{invalid:?}");
}

#[test]
fn validates_unpaired_desktop_sources_without_relowering_linked_code_behind() {
    let dir = TempDir::new();
    for (path, text) in [
        (
            "app.programa",
            r#"<Programa Nome="Demo" Formato="1" ProjetoInicial="App"><Projeto Nome="App" Caminho="App/app.projeto" /><Projeto Nome="Regras" Caminho="Regras/regras.projeto" /></Programa>"#,
        ),
        (
            "App/app.projeto",
            r#"<Projeto Nome="Demo" JanelaInicial="Principal"><Referencia Projeto="Regras" /></Projeto>"#,
        ),
        (
            "App/Principal.design",
            r#"<Janela Nome="Principal" Titulo="Demo" Largura="300" Altura="200" AoAbrir="abrir" />"#,
        ),
        (
            "App/Principal.fer",
            "funcao abrir(janela: Principal) -> Principal { escreva(Regras.pontos()); retorne janela; }",
        ),
        (
            "Regras/regras.projeto",
            r#"<Projeto Nome="Regras" Tipo="Biblioteca" Finalidade="Logica" />"#,
        ),
        (
            "Regras/regras.fer",
            "funcao pontos() -> inteiro { retorne 20; }",
        ),
    ] {
        let path = dir.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let valid = cli().arg("validar").arg(&dir.0).output().unwrap();
    assert!(valid.status.success(), "{valid:?}");

    fs::write(dir.0.join("App/avulso.fer"), "funcao inicio() { seja").unwrap();
    let invalid = cli().arg("validar").arg(&dir.0).output().unwrap();
    assert!(!invalid.status.success(), "{invalid:?}");
    let report = String::from_utf8_lossy(&invalid.stdout);
    assert!(
        report.contains("avulso.fer") && report.contains("1 com erro(s)"),
        "{invalid:?}"
    );
    assert!(
        !report.contains("Principal.fer") && invalid.stderr.is_empty(),
        "{invalid:?}"
    );
}

#[test]
fn creates_validates_runs_and_exports_a_programa() {
    let dir = TempDir::new();
    let app = dir.0.join("app");
    let created = cli()
        .args(["novo", "--programa"])
        .arg(&app)
        .output()
        .unwrap();
    assert!(created.status.success(), "{created:?}");
    assert!(String::from_utf8_lossy(&created.stdout).contains("App/app.projeto"));
    let manifest = app.join("app.programa");
    let valid = cli().arg("validar").arg(&manifest).output().unwrap();
    assert!(valid.status.success(), "{valid:?}");
    assert!(String::from_utf8_lossy(&valid.stdout).contains("programa válido"));
    assert!(String::from_utf8_lossy(&valid.stdout).contains("0 erro(s), 0 aviso(s)"));

    // Exercita o despacho real sem abrir uma janela.
    let invalid = cli()
        .arg("executar")
        .arg(&manifest)
        .args(["--projeto", "Ausente"])
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("Ausente"));

    let target = dir.0.join("cargo");
    let exported = cli()
        .arg("exportar-cargo")
        .arg(&manifest)
        .arg(&target)
        .output()
        .unwrap();
    assert!(exported.status.success(), "{exported:?}");
    assert!(
        fs::read_to_string(target.join("Cargo.toml"))
            .unwrap()
            .contains("[workspace]")
    );
    assert!(target.join("App/Cargo.toml").is_file());
}

#[test]
fn creates_a_library_project_and_formats_both_manifests() {
    let dir = TempDir::new();
    let library = dir.0.join("base");
    let created = cli()
        .args(["novo", "--biblioteca"])
        .arg(&library)
        .args(["--finalidade", "logica"])
        .output()
        .unwrap();
    assert!(created.status.success(), "{created:?}");
    let project = library.join("base.projeto");
    let text = fs::read_to_string(&project).unwrap();
    assert!(text.contains("Tipo=\"Biblioteca\""));
    assert!(text.contains("Finalidade=\"Logica\""));

    let game_lib = dir.0.join("graficos");
    let created_game_lib = cli()
        .args(["novo", "--biblioteca"])
        .arg(&game_lib)
        .args(["--finalidade", "jogo"])
        .output()
        .unwrap();
    assert!(created_game_lib.status.success(), "{created_game_lib:?}");
    let game_lib_text = fs::read_to_string(game_lib.join("graficos.projeto")).unwrap();
    assert!(game_lib_text.contains("Tipo=\"Biblioteca\""));
    assert!(game_lib_text.contains("Finalidade=\"Jogo\""));
    let app = dir.0.join("app");
    let created = cli()
        .args(["novo", "--programa"])
        .arg(&app)
        .output()
        .unwrap();
    assert!(created.status.success(), "{created:?}");
    for path in [
        project,
        app.join("app.programa"),
        app.join("App/app.projeto"),
    ] {
        let checked = cli()
            .args(["formatar", "--check"])
            .arg(path)
            .output()
            .unwrap();
        assert!(checked.status.success(), "{checked:?}");
    }
}

#[test]
fn creates_a_game_programa_and_exports_it_as_a_macroquad_game() {
    let dir = TempDir::new();
    let app = dir.0.join("app");
    let created = cli()
        .args(["novo", "--programa"])
        .arg(&app)
        .arg("--jogo")
        .output()
        .unwrap();
    assert!(created.status.success(), "{created:?}");
    let manifest = app.join("app.programa");
    assert!(
        fs::read_to_string(&manifest)
            .unwrap()
            .contains("ProjetoInicial=\"Jogo\"")
    );
    assert!(
        fs::read_to_string(app.join("Jogo/jogo.projeto"))
            .unwrap()
            .contains("<Janela")
    );
    let valid = cli().arg("validar").arg(&manifest).output().unwrap();
    assert!(valid.status.success(), "{valid:?}");
    let target = dir.0.join("cargo");
    let exported = cli()
        .arg("exportar-cargo")
        .arg(&manifest)
        .arg(&target)
        .output()
        .unwrap();
    assert!(exported.status.success(), "{exported:?}");
    // Um programa com jogo de partida vira o jogo Rust com Macroquad.
    let cargo = fs::read_to_string(target.join("Cargo.toml")).unwrap();
    assert!(cargo.contains("macroquad"), "{cargo}");
    assert!(
        fs::read_to_string(target.join("src/main.rs"))
            .unwrap()
            .contains("#[macroquad::main")
    );

    fs::remove_file(app.join("Jogo/principal.fer")).unwrap();
    let invalid = cli().arg("validar").arg(&manifest).output().unwrap();
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("principal.fer"));
    assert!(String::from_utf8_lossy(&invalid.stdout).contains("erro(s)"));
}

#[test]
fn exports_a_game_programa_to_web_with_local_loader_and_build_script() {
    let dir = TempDir::new();
    let app = dir.0.join("app");
    let created = cli()
        .args(["novo", "--programa"])
        .arg(&app)
        .arg("--jogo")
        .output()
        .unwrap();
    assert!(created.status.success(), "{created:?}");
    let target = dir.0.join("web");
    let exported = cli()
        .arg("exportar-web")
        .arg(&app)
        .arg(&target)
        .output()
        .unwrap();
    assert!(
        exported.status.success(),
        "{}",
        String::from_utf8_lossy(&exported.stderr)
    );
    assert!(target.join("Cargo.toml").is_file());
    assert!(target.join("Cargo.lock").is_file());
    assert!(target.join(".cargo/config.toml").is_file());
    assert!(target.join("index.html").is_file());
    assert!(target.join("gl.js").is_file());
    assert!(target.join("construir-web.sh").is_file());
    let rust = fs::read_to_string(target.join("src/main.rs")).unwrap();
    assert!(
        rust.contains("async fn pt_iniciar"),
        "generated entry cycle should use async Rust"
    );
    assert!(rust.contains("__ferro_jogo::executar"));
}

#[test]
fn help_documents_web_game_export() {
    let out = cli().args(["ajuda", "jogos-e-cli"]).output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("exportar-web"), "{text}");
    assert!(text.contains("WebAssembly"), "{text}");
}

#[test]
fn creates_validates_formats_exports_and_executes_ferro_files() {
    let dir = TempDir::new();
    let starter = dir.0.join("ola.fer");

    let created = cli().args(["novo"]).arg(&starter).output().unwrap();
    assert!(created.status.success(), "{created:?}");
    assert!(starter.exists());

    // Não sobrescreve arquivo existente.
    let duplicate = cli().args(["novo"]).arg(&starter).output().unwrap();
    assert!(!duplicate.status.success());

    // Valida modelo criado.
    let checked = cli().args(["valida"]).arg(&starter).output().unwrap();
    assert!(checked.status.success(), "{checked:?}");

    // Modelo já está formatado.
    let formatted_check = cli()
        .args(["formatar", "--check"])
        .arg(&starter)
        .output()
        .unwrap();
    assert!(formatted_check.status.success(), "{formatted_check:?}");

    // Executa na VM.
    let executed = cli().args(["executar"]).arg(&starter).output().unwrap();
    assert!(executed.status.success(), "{executed:?}");
    assert_eq!(String::from_utf8_lossy(&executed.stdout), "17");

    // Lista bytecode.
    let listing = cli()
        .args(["executar", "--bytecode"])
        .arg(&starter)
        .output()
        .unwrap();
    assert!(listing.status.success(), "{listing:?}");
    assert!(String::from_utf8_lossy(&listing.stdout).contains("inicio"));

    // Exporta Rust gerado.
    let exported = cli()
        .args(["exportar-rust"])
        .arg(&starter)
        .output()
        .unwrap();
    assert!(exported.status.success(), "{exported:?}");
    assert!(String::from_utf8_lossy(&exported.stdout).contains("fn main()"));
}

#[test]
fn direct_file_runs_and_validation_has_an_explicit_command() {
    let dir = TempDir::new();
    let starter = dir.0.join("ola.fer");
    fs::write(&starter, "funcao inicio() { escreva(42); }\n").unwrap();

    let executed = cli().arg(&starter).output().unwrap();
    assert!(executed.status.success(), "{executed:?}");
    assert_eq!(String::from_utf8_lossy(&executed.stdout), "42");

    let checked = cli().args(["valida"]).arg(&starter).output().unwrap();
    assert!(checked.status.success(), "{checked:?}");
    assert!(String::from_utf8_lossy(&checked.stdout).contains("1 arquivo(s)"));

    let current_dir_check = cli().current_dir(&dir.0).args(["valida"]).output().unwrap();
    assert!(current_dir_check.status.success(), "{current_dir_check:?}");
    assert!(String::from_utf8_lossy(&current_dir_check.stdout).contains("1 arquivo(s)"));
}

#[test]
fn cli_has_portuguese_help_syntax_and_version_commands() {
    let help = cli().arg("ajuda").output().unwrap();
    assert!(help.status.success(), "{help:?}");
    assert!(String::from_utf8_lossy(&help.stdout).contains("ferro valida"));
    assert!(String::from_utf8_lossy(&help.stdout).contains("exportação Macroquad"));

    let command_help = cli().args(["ajuda", "executar"]).output().unwrap();
    assert!(command_help.status.success(), "{command_help:?}");
    assert!(String::from_utf8_lossy(&command_help.stdout).contains("ferro executar"));

    let syntax = cli().arg("sintaxe").output().unwrap();
    assert!(syntax.status.success(), "{syntax:?}");
    let syntax = String::from_utf8_lossy(&syntax.stdout);
    assert!(syntax.contains("funcao"));
    assert!(syntax.contains("seja"));

    let version = cli().arg("--version").output().unwrap();
    assert!(version.status.success(), "{version:?}");
    assert!(String::from_utf8_lossy(&version.stdout).starts_with("ferro "));
}

#[test]
fn creates_a_game_project_that_validates() {
    let dir = TempDir::new();
    let target = dir.0.join("meu-jogo");
    let result = cli()
        .args(["novo", "--jogo"])
        .arg(&target)
        .args(["--nome", "Meu Jogo"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    // Um `.programa` com o jogo, as regras e os recursos.
    assert!(target.join("meu-jogo.programa").is_file());
    let manifest = fs::read_to_string(target.join("Jogo/jogo.projeto")).unwrap();
    assert!(manifest.contains("Tipo=\"Jogo\""), "{manifest}");
    assert!(manifest.contains("<Janela"), "{manifest}");
    assert!(target.join("Jogo/principal.fer").is_file());
    assert!(target.join("Regras/regras.fer").is_file());
    assert!(
        target
            .join("Sprites/recursos/sprites/nave_azul.png")
            .is_file()
    );

    let valid = cli().arg("valida").arg(&target).output().unwrap();
    assert!(valid.status.success(), "{valid:?}");
    assert!(String::from_utf8_lossy(&valid.stdout).contains("programa válido"));

    // Desenho numa biblioteca de lógica: a validação aponta a separação.
    let rules = target.join("Regras/regras.fer");
    let mut source = fs::read_to_string(&rules).unwrap();
    source.push_str("\nfuncao pintar() {\n    Graficos.limpar();\n}\n");
    fs::write(&rules, source).unwrap();
    let invalid = cli().arg("valida").arg(&target).output().unwrap();
    assert!(!invalid.status.success());
    assert!(
        String::from_utf8_lossy(&invalid.stderr).contains("programa.logic-multimedia"),
        "{invalid:?}"
    );

    fs::remove_file(target.join("Jogo/principal.fer")).unwrap();
    let executed = cli()
        .arg("executar")
        .arg(target.join("meu-jogo.programa"))
        .output()
        .unwrap();
    assert!(!executed.status.success());
    assert!(executed.stdout.is_empty());
    assert!(String::from_utf8_lossy(&executed.stderr).contains("principal.fer"));
}

#[test]
fn formats_unformatted_ferro_and_runs_interactive_input_and_vectors() {
    let dir = TempDir::new();
    let program = dir.0.join("app.fer");
    fs::write(
        &program,
        "funcao somar(itens:vetor<inteiro>)->inteiro{seja mutavel total:inteiro=0;para(seja mutavel i:inteiro=0;i<tamanho(itens);i+=1){total+=itens[i];}retorne total;}funcao inicio(){seja mutavel extra:inteiro=0;leia(extra);seja lista:vetor<inteiro> =[10,20];escreva(somar(lista)+extra);}",
    )
    .unwrap();

    let needs_fmt = cli()
        .args(["formatar", "--check"])
        .arg(&program)
        .output()
        .unwrap();
    assert!(!needs_fmt.status.success());

    let fmt = cli().args(["formatar"]).arg(&program).output().unwrap();
    assert!(fmt.status.success(), "{fmt:?}");

    let clean_check = cli()
        .args(["formatar", "--check"])
        .arg(&program)
        .output()
        .unwrap();
    assert!(clean_check.status.success(), "{clean_check:?}");

    let mut child = cli()
        .args(["executar"])
        .arg(&program)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"12\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "42");
}

#[test]
fn rejects_legacy_por_with_guidance_and_unknown_extensions() {
    let dir = TempDir::new();
    let classic = dir.0.join("classico.por");
    fs::write(
        &classic,
        "programa { funcao inicio() { escreva(20 + 22) } }",
    )
    .unwrap();

    let legacy_check = cli().arg(&classic).output().unwrap();
    assert!(!legacy_check.status.success());
    assert!(
        String::from_utf8_lossy(&legacy_check.stderr).contains("não são suportados"),
        "{legacy_check:?}"
    );

    let legacy_run = cli().args(["executar"]).arg(&classic).output().unwrap();
    assert!(!legacy_run.status.success());
    assert!(
        String::from_utf8_lossy(&legacy_run.stderr).contains("não são suportados"),
        "{legacy_run:?}"
    );

    let unknown = dir.0.join("notas.txt");
    fs::write(&unknown, "texto").unwrap();
    let rejected = cli().arg(&unknown).output().unwrap();
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("extensão não suportada"));
}

#[test]
fn exports_program_to_rust_and_cargo_project() {
    let dir = TempDir::new();
    let app = dir.0.join("contador.fer");
    fs::write(
        &app,
        "funcao inicio() {\n    escreva(\"Total: \", 1 + 1);\n}\n",
    )
    .unwrap();

    let rust = cli().args(["exportar-rust"]).arg(&app).output().unwrap();
    assert!(rust.status.success(), "{rust:?}");
    let rust_code = String::from_utf8_lossy(&rust.stdout);
    assert!(rust_code.contains("fn main()"));

    let cargo_dir = dir.0.join("contador-cargo");
    let exported = cli()
        .args(["exportar-cargo"])
        .arg(&app)
        .arg(&cargo_dir)
        .output()
        .unwrap();
    assert!(exported.status.success(), "{exported:?}");
    assert!(cargo_dir.join("Cargo.toml").exists());
    assert!(cargo_dir.join("src/main.rs").exists());
    assert!(cargo_dir.join("README.md").exists());

    // Recusa sobrescrever projeto Cargo existente.
    let duplicate = cli()
        .args(["exportar-cargo"])
        .arg(&app)
        .arg(&cargo_dir)
        .output()
        .unwrap();
    assert!(!duplicate.status.success());
}

#[test]
fn debugs_ferro_program_interactively_with_breakpoints_steps_and_variables() {
    let dir = TempDir::new();
    let program = dir.0.join("passo.fer");
    fs::write(
        &program,
        "funcao inicio() {\n    seja mutavel x: inteiro = 10;\n    x += 5;\n    escreva(\"x=\", x);\n}\n",
    )
    .unwrap();

    let mut child = cli()
        .args(["depurar", "--ponto", "4"])
        .arg(&program)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(b"c\nv\nc\n").unwrap();
    }
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "stdout={stdout}\nstderr={stderr}");
    assert!(stdout.contains("[pausa]"), "{stdout}");
    assert!(stdout.contains("x : inteiro = 15"), "{stdout}");
    assert!(stdout.contains("x=15"), "{stdout}");
    assert!(stdout.contains("execução finalizada"), "{stdout}");
}

#[test]
fn creates_validates_and_formats_desktop_projects() {
    let dir = TempDir::new();
    let project = dir.0.join("Meu App");

    let created = cli()
        .args(["novo", "--desktop"])
        .arg(&project)
        .output()
        .unwrap();
    assert!(created.status.success(), "{created:?}");
    let manifest = project.join("meu-app.projeto");
    let design = project.join("JanelaPrincipal.tela/JanelaPrincipal.design");
    assert!(manifest.is_file());
    assert!(design.is_file());
    assert!(project.join("recursos").is_dir());
    assert!(
        fs::read_to_string(&manifest)
            .unwrap()
            .contains("Nome=\"Meu App\"")
    );

    // Não cria por cima de uma pasta com arquivos.
    let again = cli()
        .args(["novo", "--desktop"])
        .arg(&project)
        .output()
        .unwrap();
    assert!(!again.status.success());

    // O nome pode ser diferente do nome da pasta.
    let named = dir.0.join("calc");
    let created = cli()
        .args(["novo", "--desktop"])
        .arg(&named)
        .args(["--nome", "Calculadora de Médias"])
        .output()
        .unwrap();
    assert!(created.status.success(), "{created:?}");
    assert!(named.join("calculadora-de-medias.projeto").is_file());

    // Valida a pasta inteira e cada arquivo.
    let checked = cli().arg(&project).output().unwrap();
    assert!(checked.status.success(), "{checked:?}");
    assert!(String::from_utf8_lossy(&checked.stdout).contains("3 arquivo(s), 0 com erro(s)"));

    for file in [&design, &manifest] {
        let formatted = cli()
            .args(["formatar", "--check"])
            .arg(file)
            .output()
            .unwrap();
        assert!(formatted.status.success(), "{formatted:?}");
    }

    // Erro no .design aparece com o código do diagnóstico.
    fs::write(
        &design,
        "<Janela Nome=\"JanelaPrincipal\" Titulo=\"T\" Largura=\"1\" Altura=\"1\">\n    <Botoa />\n</Janela>\n",
    )
    .unwrap();
    let broken = cli().arg(&design).output().unwrap();
    assert!(!broken.status.success());
    let stdout = String::from_utf8_lossy(&broken.stdout);
    assert!(stdout.contains("design.unknown-element"), "{stdout}");
    assert!(stdout.contains("<Botao>"), "{stdout}");

    // Formatar reescreve o .design.
    fs::write(
        &design,
        "<Janela Nome='JanelaPrincipal' Titulo=\"T\" Largura=\"1\" Altura=\"1\"></Janela>",
    )
    .unwrap();
    let formatted = cli().args(["formatar"]).arg(&design).output().unwrap();
    assert!(formatted.status.success(), "{formatted:?}");
    assert_eq!(
        fs::read_to_string(&design).unwrap(),
        "<Janela Nome=\"JanelaPrincipal\" Titulo=\"T\" Largura=\"1\" Altura=\"1\" Formato=\"1\" />\n"
    );

    // Sem a janela inicial, o manifesto acusa.
    fs::remove_file(&design).unwrap();
    let missing = cli().arg(&manifest).output().unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stdout).contains("projeto.missing-start-window"));
}

#[test]
fn novo_sem_extensao_cria_arquivo_ferro_e_executa_normalmente() {
    let dir = TempDir::new();
    let base = dir.0.join("saudacao");
    let expected = dir.0.join("saudacao.fer");

    let created = cli().args(["novo"]).arg(&base).output().unwrap();
    assert!(created.status.success(), "{created:?}");
    assert!(expected.is_file());

    let executed = cli().args(["executar"]).arg(&expected).output().unwrap();
    assert!(executed.status.success(), "{executed:?}");
    assert_eq!(String::from_utf8_lossy(&executed.stdout), "17");
}

#[test]
fn renames_ferproj_extension_without_legacy_alias() {
    let out = cli().args(["validar", "antigo.ferproj"]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("extensão renomeada: use .projeto"));
}

#[test]
fn rejects_unknown_extension() {
    let dir = TempDir::new();
    let old = dir.0.join("antigo.zzz");
    fs::write(&old, "funcao inicio() { escreva(1); }").unwrap();

    let rejected = cli().arg(&old).output().unwrap();
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("extensão não suportada"));
}

#[test]
fn validates_screen_code_behind_with_the_types_from_the_design() {
    let dir = TempDir::new();
    let design = dir.0.join("JanelaPrincipal.design");
    let code = dir.0.join("JanelaPrincipal.fer");
    fs::write(
        &design,
        "<Janela Nome=\"JanelaPrincipal\" Titulo=\"T\" Largura=\"200\" Altura=\"100\">\n    <Botao Nome=\"btnOk\" Texto=\"OK\" X=\"8\" Y=\"8\" AoClicar=\"btnOk_clicar\" />\n</Janela>\n",
    )
    .unwrap();
    fs::write(
        &code,
        "funcao btnOk_clicar(tela: JanelaPrincipal) -> JanelaPrincipal {\n    seja mutavel t: JanelaPrincipal = tela;\n    t.btnOk.texto = \"Clicado\";\n    t.titulo = \"Pronto\";\n    retorne t;\n}\n",
    )
    .unwrap();
    let checked = cli().args(["valida"]).arg(&code).output().unwrap();
    assert!(checked.status.success(), "{checked:?}");

    // Sem o .design ao lado, o mesmo código não conhece JanelaPrincipal.
    fs::remove_file(&design).unwrap();
    let alone = cli().args(["valida"]).arg(&code).output().unwrap();
    assert!(!alone.status.success());
}

#[test]
fn ui_removido_e_erro_com_a_explicacao() {
    let dir = TempDir::new();
    let file = dir.0.join("contador.fer");
    fs::write(
        &file,
        "funcao inicio() {\n    seja no: inteiro = UI.texto(\"oi\");\n}\n",
    )
    .unwrap();
    let checked = cli().args(["valida"]).arg(&file).output().unwrap();
    assert!(!checked.status.success(), "{checked:?}");
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&checked.stdout),
        String::from_utf8_lossy(&checked.stderr)
    );
    assert!(output.contains("ferro.ui-removido"), "{output}");
}

#[test]
fn creates_the_counter_example_and_it_validates() {
    let dir = TempDir::new();
    let project = dir.0.join("Contador");
    let created = cli()
        .args(["novo", "--desktop"])
        .arg(&project)
        .args(["--exemplo", "contador"])
        .output()
        .unwrap();
    assert!(created.status.success(), "{created:?}");
    assert!(
        project
            .join("JanelaPrincipal.tela/JanelaPrincipal.fer")
            .is_file()
    );
    let checked = cli().arg(&project).output().unwrap();
    assert!(checked.status.success(), "{checked:?}");
    assert!(String::from_utf8_lossy(&checked.stdout).contains("3 arquivo(s), 0 com erro(s)"));
}

#[test]
fn exports_a_screen_as_a_slint_cargo_project() {
    let dir = TempDir::new();
    let project = dir.0.join("Contador");
    let created = cli()
        .args(["novo", "--desktop"])
        .arg(&project)
        .args(["--exemplo", "contador"])
        .output()
        .unwrap();
    assert!(created.status.success(), "{created:?}");
    let target = dir.0.join("contador-slint");
    let exported = cli()
        .args(["exportar-cargo"])
        .arg(project.join("JanelaPrincipal.tela/JanelaPrincipal.design"))
        .arg(&target)
        .output()
        .unwrap();
    assert!(exported.status.success(), "{exported:?}");
    assert!(
        String::from_utf8_lossy(&exported.stdout)
            .contains("\"contador\" gerado com a tela em Slint")
    );
    for file in [
        "Cargo.toml",
        "build.rs",
        "ui/JanelaPrincipal.slint",
        "src/main.rs",
        "README.md",
    ] {
        assert!(target.join(file).is_file(), "{file}");
    }
    let main = fs::read_to_string(target.join("src/main.rs")).unwrap();
    assert!(main.contains("ui.on_btnInc_clicar(move || {"));

    fs::remove_file(project.join("JanelaPrincipal.tela/JanelaPrincipal.fer")).unwrap();
    let missing = cli()
        .args(["exportar-cargo"])
        .arg(project.join("JanelaPrincipal.tela/JanelaPrincipal.design"))
        .arg(dir.0.join("outro"))
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("código da tela"));
}

#[test]
fn formats_screen_code_behind_using_the_design() {
    let dir = TempDir::new();
    fs::write(
        dir.0.join("JanelaPrincipal.design"),
        "<Janela Nome=\"JanelaPrincipal\" Titulo=\"T\" Largura=\"200\" Altura=\"100\">\n    <Botao Nome=\"btnOk\" Texto=\"OK\" X=\"8\" Y=\"8\" AoClicar=\"btnOk_clicar\" />\n</Janela>\n",
    )
    .unwrap();
    let code = dir.0.join("JanelaPrincipal.fer");
    fs::write(
        &code,
        "funcao btnOk_clicar(tela: JanelaPrincipal) -> JanelaPrincipal {\nseja mutavel t: JanelaPrincipal = tela;\n    retorne t;\n}\n",
    )
    .unwrap();
    let formatted = cli().arg("formatar").arg(&code).output().unwrap();
    assert!(formatted.status.success(), "{formatted:?}");
    assert!(
        fs::read_to_string(&code)
            .unwrap()
            .contains("\n    seja mutavel t")
    );
    let checked = cli()
        .args(["formatar", "--check"])
        .arg(&code)
        .output()
        .unwrap();
    assert!(checked.status.success(), "{checked:?}");
}

#[test]
fn exports_a_game_programa_as_a_macroquad_project() {
    let dir = TempDir::new();
    let game = dir.0.join("jogo");
    let created = cli()
        .args(["novo", "--jogo"])
        .arg(&game)
        .args(["--nome", "Pega Moedas"])
        .output()
        .unwrap();
    assert!(created.status.success(), "{created:?}");
    let target = dir.0.join("rust");
    let exported = cli()
        .arg("exportar-cargo")
        .arg(&game)
        .arg(&target)
        .output()
        .unwrap();
    assert!(exported.status.success(), "{exported:?}");
    let manifest = fs::read_to_string(target.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("macroquad"), "{manifest}");
    let main = fs::read_to_string(target.join("src/main.rs")).unwrap();
    assert!(
        main.contains("#[macroquad::main"),
        "pega o laço do Macroquad"
    );
    // As regras da biblioteca entram no mesmo programa, e os recursos vão junto.
    assert!(
        main.contains("fn pt_colide("),
        "funções da biblioteca Regras"
    );
    assert!(
        target
            .join("Sprites/recursos/sprites/nave_azul.png")
            .is_file()
    );
    assert!(target.join("fontes/LiberationSans-Regular.ttf").is_file());
}

#[test]
fn creates_runs_and_exports_a_console_programa() {
    let dir = TempDir::new();
    let app = dir.0.join("calc");
    let created = cli()
        .args(["novo", "--programa"])
        .arg(&app)
        .arg("--console")
        .output()
        .unwrap();
    assert!(created.status.success(), "{created:?}");
    let manifest = fs::read_to_string(app.join("App/app.projeto")).unwrap();
    assert!(manifest.contains("Tipo=\"Console\""), "{manifest}");
    assert!(
        manifest.contains("<Referencia Projeto=\"Regras\""),
        "{manifest}"
    );
    let valid = cli().arg("validar").arg(&app).output().unwrap();
    assert!(valid.status.success(), "{valid:?}");

    // Roda no terminal: lê da entrada e usa a biblioteca de regras.
    let mut child = cli()
        .arg("executar")
        .arg(&app)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write as _;
        child.stdin.take().unwrap().write_all(b"21\n").unwrap();
    }
    let run = child.wait_with_output().unwrap();
    assert!(run.status.success(), "{run:?}");
    assert!(
        String::from_utf8_lossy(&run.stdout).contains("O dobro é 42"),
        "{run:?}"
    );

    let target = dir.0.join("cargo");
    let exported = cli()
        .arg("exportar-cargo")
        .arg(&app)
        .arg(&target)
        .output()
        .unwrap();
    assert!(exported.status.success(), "{exported:?}");
    let main = fs::read_to_string(target.join("App/src/main.rs")).unwrap();
    assert!(main.contains("fn main()"), "{main}");
    assert!(
        fs::read_to_string(target.join("App/Cargo.toml"))
            .unwrap()
            .contains("path = \"../Regras\"")
    );
}

#[test]
fn testar_evaluates_licao_files_and_documents_usage() {
    let help = cli().arg("--help").output().unwrap();
    assert!(help.status.success());
    let help_stdout = String::from_utf8(help.stdout).unwrap();
    assert!(help_stdout.contains("ferro testar"), "{help_stdout}");

    let ajuda = cli().args(["ajuda", "testar"]).output().unwrap();
    assert!(ajuda.status.success());
    let ajuda_stdout = String::from_utf8(ajuda.stdout).unwrap();
    assert!(ajuda_stdout.contains("ferro testar"), "{ajuda_stdout}");

    let dir = TempDir::new();
    let passing_lesson = dir.0.join("dobro.licao");
    fs::write(
        &passing_lesson,
        r#"{
  "schema_version": 1,
  "id": "teste-dobro",
  "title": "Dobro",
  "statement": "Leia n e imprima 2*n.",
  "starter_code": "funcao inicio() { seja n: inteiro = leia(); escreva(n * 2); }",
  "cases": [
    { "name": "positivo", "input": "5\n", "expected_output": "10" },
    { "name": "zero", "input": "0\n", "expected_output": "0" }
  ]
}"#,
    )
    .unwrap();

    let ok = cli().arg("testar").arg(&passing_lesson).output().unwrap();
    assert!(ok.status.success(), "{ok:?}");
    let ok_stdout = String::from_utf8(ok.stdout).unwrap();
    assert!(ok_stdout.contains("[OK] positivo"), "{ok_stdout}");
    assert!(ok_stdout.contains("[OK] zero"), "{ok_stdout}");
    assert!(ok_stdout.contains("2/2 casos passaram"), "{ok_stdout}");

    let wrong_fer = dir.0.join("errado.fer");
    fs::write(
        &wrong_fer,
        "funcao inicio() { seja n: inteiro = leia(); escreva(n); }",
    )
    .unwrap();
    let fail = cli()
        .arg("testar")
        .arg(&passing_lesson)
        .arg(&wrong_fer)
        .output()
        .unwrap();
    assert!(!fail.status.success(), "{fail:?}");
    let fail_stdout = String::from_utf8(fail.stdout).unwrap();
    assert!(fail_stdout.contains("[FALHOU] positivo"), "{fail_stdout}");
    assert!(fail_stdout.contains("1/2 casos passaram"), "{fail_stdout}");
}
