//! Execução de um `.programa` na VM, com os caminhos relativos preservados.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use ferro_hir::Diagnostic;
use ferro_projeto::project::{GameWindow, ProjectKind};
use ferro_service::programa::{Programa, analyze_programa_sources, load_programa};
use ferro_vm::{Io, StdIo, Vm};

use crate::Package;

pub fn check(programa: &Path) -> Result<(), String> {
    load(programa).map(|_| ())
}

pub fn run(programa: &Path, project: Option<&str>, files_dir: &Path) -> Result<(), String> {
    let Prepared {
        root,
        launch,
        original_root,
    } = prepare(programa, project)?;
    launch.run(root.path(), &arquivos_dir(&original_root, files_dir))
}

/// Executa o manifesto que encabeça o pacote, sem depender da pasta atual.
pub fn run_package(package: &Package, files_dir: &Path) -> Result<(), String> {
    if !package.is_programa() {
        return Err("O pacote não contém um programa multi-projeto.".into());
    }
    let root = unpack(package)?;
    let programa = load(&root.path().join(&package.files[0].0))?;
    let files_dir = arquivos_dir(&programa.root, files_dir);
    Launch::new(programa, None)?.run(root.path(), &files_dir)
}

// `files_dir` pode restringir a raiz, nunca ampliá-la. Numa execução avulsa
// do manifesto, gravar na raiz original preserva os dados entre execuções.
fn arquivos_dir(root: &Path, files_dir: &Path) -> PathBuf {
    files_dir
        .canonicalize()
        .ok()
        .filter(|dir| dir.is_dir() && dir.starts_with(root))
        .unwrap_or_else(|| root.to_path_buf())
}

pub(crate) fn load(path: &Path) -> Result<Programa, String> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("programa"))
        || !std::fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
    {
        return Err(format!(
            "{}: arquivo .programa não encontrado ou inválido",
            path.display()
        ));
    }
    let dir = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    load_programa(dir).map_err(|errors| {
        errors
            .into_iter()
            .map(|error| error.message)
            .collect::<Vec<_>>()
            .join("\n")
    })
}

struct Prepared {
    root: tempfile::TempDir,
    original_root: PathBuf,
    launch: Launch,
}

fn prepare(path: &Path, project: Option<&str>) -> Result<Prepared, String> {
    let programa = load(path)?;
    select(&programa, project)?;
    let package =
        crate::janela::package_loaded_programa(&programa, path.file_name().expect("manifesto"))?;
    let root = unpack(&package)?;
    let snapshot = load(&root.path().join(&package.files[0].0))?;
    let launch = Launch::new(snapshot, project)?;
    Ok(Prepared {
        root,
        launch,
        original_root: programa.root,
    })
}

fn unpack(package: &Package) -> Result<tempfile::TempDir, String> {
    let mut hash = DefaultHasher::new();
    package.files.hash(&mut hash);
    // O sufixo aleatório mantém cópias simultâneas isoladas e impede reutilizar
    // um diretório temporário que alguém possa ter preparado anteriormente.
    let root = tempfile::Builder::new()
        .prefix(&format!("ferro-programa-{:016x}-", hash.finish()))
        .tempdir()
        .map_err(|error| format!("Não foi possível preparar a pasta do programa: {error}"))?;
    package.write_to(root.path())?;
    Ok(root)
}

fn select<'a>(programa: &'a Programa, project: Option<&str>) -> Result<&'a str, String> {
    let key = project.unwrap_or(&programa.initial);
    let selected = programa
        .projects
        .get(key)
        .ok_or_else(|| format!("O projeto `{key}` não existe no programa."))?;
    if selected.manifest.kind == ProjectKind::Library {
        return Err(format!(
            "O projeto `{key}` é uma biblioteca e não pode ser executado."
        ));
    }
    Ok(&selected.key)
}

enum Launch {
    Desktop { programa: Programa, dir: PathBuf },
    Game(Game),
    Console(Console),
}

impl Launch {
    fn new(mut programa: Programa, project: Option<&str>) -> Result<Self, String> {
        programa.initial = select(&programa, project)?.to_owned();
        let selected = programa.initial_project();
        if selected.manifest.game.is_some() || selected.manifest.console.is_some() {
            let analyzed = analyze_programa_sources(&programa).map_err(|errors| {
                let sources = programa
                    .sources
                    .iter()
                    .map(|source| {
                        let path = source
                            .path
                            .strip_prefix(&programa.root)
                            .unwrap_or(&source.path);
                        (source.id, (path.display().to_string(), source.text.clone()))
                    })
                    .collect();
                render_diagnostics(&sources, errors)
            })?;
            let sources = analyzed.sources;
            let module = ferro_bytecode::compile_ferro(&analyzed.program).map_err(|error| {
                render_diagnostics(
                    &sources,
                    [Diagnostic::error(
                        "ferro.compile-error",
                        error.message,
                        error.span,
                    )],
                )
            })?;
            let arquivos = selected
                .manifest
                .permissions
                .iter()
                .any(|p| p == "Arquivos");
            Ok(match &selected.manifest.game {
                Some(game) => Self::Game(Game {
                    module,
                    window: game.window.clone(),
                    sources,
                    programa_arquivos: Some(arquivos),
                }),
                None => Self::Console(Console {
                    module,
                    sources,
                    arquivos,
                }),
            })
        } else {
            Ok(Self::Desktop {
                dir: selected.dir.clone(),
                programa,
            })
        }
    }

    fn run(self, root: &Path, files_dir: &Path) -> Result<(), String> {
        match self {
            Self::Desktop { programa, dir } => {
                crate::janela::run_programa_screen(programa, &dir, files_dir)
            }
            Self::Game(game) => game.run(root.to_path_buf(), files_dir.to_path_buf()),
            Self::Console(console) => console.run(root, files_dir),
        }
    }
}

/// Um aplicativo de console: a VM no terminal, sem janela.
pub(crate) struct Console {
    pub module: ferro_bytecode::Module,
    pub sources: ferro_service::Sources,
    pub arquivos: bool,
}

impl Console {
    fn run(self, root: &Path, files_dir: &Path) -> Result<(), String> {
        let mut io = StdIo;
        let vm = Vm::new(&self.module, &mut io).with_working_dir(root);
        let mut vm = if self.arquivos {
            vm.with_confined_ferro_workspace_dir(files_dir)
        } else {
            vm.with_ferro_workspace_denied(
                "Serviço não permitido: acrescente `Arquivos` em `Permissoes` no .projeto.",
            )
        };
        vm.run().map_err(|error| {
            render_diagnostics(
                &self.sources,
                [Diagnostic::error("exec.error", error.message, error.span)],
            )
        })
    }
}

pub(crate) struct Game {
    pub module: ferro_bytecode::Module,
    pub window: GameWindow,
    pub sources: ferro_service::Sources,
    /// `None` mantém a política de jogos `.projeto` avulsos.
    pub programa_arquivos: Option<bool>,
}

impl Game {
    fn vm<'a>(&'a self, io: &'a mut dyn Io, root: &Path, files_dir: &Path) -> Vm<'a> {
        let vm = Vm::new(&self.module, io)
            .with_working_dir(root)
            .with_game_window(&self.window.title, self.window.width, self.window.height);
        match self.programa_arquivos {
            Some(true) => vm
                .with_confined_media_root(root)
                .with_confined_ferro_workspace_dir(files_dir),
            Some(false) => vm
                .with_confined_media_root(root)
                .with_ferro_workspace_denied(
                    "Serviço não permitido: acrescente `Arquivos` em `Permissoes` no .projeto.",
                ),
            None => vm.with_ferro_workspace_dir(files_dir),
        }
    }

    pub(crate) fn run(self, root: PathBuf, files_dir: PathBuf) -> Result<(), String> {
        let (result, closed) = crate::grafico::run(move |host, interrupt| {
            let mut io = StdIo;
            self.vm(&mut io, &root, &files_dir)
                .with_host(host)
                .with_interrupt(interrupt)
                .run()
                .map_err(|error| {
                    render_diagnostics(
                        &self.sources,
                        [Diagnostic::error("exec.error", error.message, error.span)],
                    )
                })
        })?;
        if closed { Ok(()) } else { result }
    }
}

fn render_diagnostics(
    sources: &ferro_service::Sources,
    diagnostics: impl IntoIterator<Item = Diagnostic>,
) -> String {
    diagnostics
        .into_iter()
        .map(|diagnostic| {
            sources.get(&diagnostic.span.source).map_or_else(
                || diagnostic.message.clone(),
                |(path, text)| diagnostic.render(text, path),
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    struct ConfirmHost;

    impl ferro_service::Host for ConfirmHost {
        fn confirm(&mut self, message: &str) -> Result<bool, String> {
            Ok(matches!(message, "Principal?" | "Filha?"))
        }
    }

    fn confirm_host() -> ferro_service::ScreenHostFactory {
        Box::new(|| Box::new(ConfirmHost))
    }

    pub(crate) fn fixture() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in [
            (
                "app.programa",
                r#"<Programa Nome="Teste" Formato="1" ProjetoInicial="Jogo">
                <Projeto Nome="Jogo" Caminho="Jogos/Demo/jogo.projeto" />
                <Projeto Nome="App" Caminho="Telas/App/telas.projeto" />
                <Projeto Nome="Sprites" Caminho="Bibliotecas/Arte/sprites.projeto" />
                <Projeto Nome="Regras" Caminho="Regras/regras.projeto" />
            </Programa>"#,
            ),
            (
                "Jogos/Demo/jogo.projeto",
                r#"<Projeto Nome="Jogo" Tipo="Jogo" Entrada="principal.fer">
                <Referencia Projeto="Sprites" />
                <Janela Titulo="Demo" Largura="640" Altura="480" Fps="60" />
            </Projeto>"#,
            ),
            (
                "Jogos/Demo/principal.fer",
                r#"funcao inicio() {
                escolha Graficos.carregar_imagem(Sprites.jogador) {
                    caso Resultado::Ok(_) => { escreva("sprite carregado"); }
                    caso Resultado::Erro(e) => { escreva(e); }
                }
            }"#,
            ),
            (
                "Telas/App/telas.projeto",
                r#"<Projeto Nome="App" JanelaInicial="Principal">
                <Referencia Projeto="Sprites" />
                <Referencia Projeto="Regras" />
            </Projeto>"#,
            ),
            (
                "Telas/App/Principal.design",
                r#"<Janela Nome="Principal" Titulo="Teste" Largura="640" Altura="480" AoAbrir="abrir" />"#,
            ),
            (
                "Telas/App/Principal.fer",
                r#"funcao abrir(janela: Principal) -> Principal {
                escreva(Regras.resposta());
                retorne janela;
            }"#,
            ),
            (
                "Regras/regras.projeto",
                r#"<Projeto Nome="Regras" Tipo="Biblioteca" Finalidade="Logica" />"#,
            ),
            (
                "Regras/regras.fer",
                "funcao resposta() -> inteiro { retorne 42; }",
            ),
            (
                "Bibliotecas/Arte/sprites.projeto",
                r#"<Projeto Nome="Sprites" Tipo="Biblioteca" Finalidade="Recursos">
                <Recurso Nome="jogador" Arquivo="recursos/jogador.gif" Tipo="Imagem" />
            </Projeto>"#,
            ),
        ] {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        // GIF 1×1; a VM precisa decodificá-lo, não só encontrar o caminho.
        std::fs::create_dir_all(root.path().join("Bibliotecas/Arte/recursos")).unwrap();
        std::fs::write(
            root.path().join("Bibliotecas/Arte/recursos/jogador.gif"),
            b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00\x3b",
        ).unwrap();
        root
    }

    #[test]
    fn programa_game_loads_typed_resource_from_copied_root() {
        let root = fixture();
        let path = root.path().join("app.programa");
        check(&path).unwrap();
        let prepared = prepare(&path, None).unwrap();
        drop(root);
        let Launch::Game(game) = prepared.launch else {
            panic!("esperava um jogo")
        };
        assert_eq!(
            (&*game.window.title, game.window.width, game.window.height),
            ("Demo", 640, 480)
        );
        let mut io = ferro_vm::BufferIo::default();
        game.vm(&mut io, prepared.root.path(), prepared.root.path())
            .run()
            .unwrap();
        assert_eq!(io.output, "sprite carregado");
    }

    #[test]
    fn interpolation_is_consistent_in_cli_game_and_window_code() {
        let cli_source =
            include_str!("../../ferro-service/tests/fixtures/interpolacao-escalares.fer");
        let cli_program = ferro_frontend::lower(cli_source).expect("CLI deve analisar a cadeia");
        let cli_module = ferro_bytecode::compile_ferro(&cli_program).expect("bytecode CLI");
        let mut cli_io = ferro_vm::BufferIo::default();
        ferro_vm::run(&cli_module, &mut cli_io).expect("CLI deve executar a interpolação");
        assert_eq!(cli_io.output, "Oi, Ada!|42|3.5|true|F|Ferro");

        let rust_source = ferro_rust::export_ferro_rs(cli_source)
            .expect("Rust gerado deve aceitar a mesma interpolação");
        let rust_output = ferro_service::run_rust_source(&rust_source)
            .expect("o executor de Rust gerado deve estar disponível nos testes");
        let ferro_service::RustSourceRunResult::Executed { stdout, .. } = rust_output else {
            panic!("Rust gerado precisa executar: {rust_output:?}");
        };
        assert_eq!(stdout, cli_io.output);

        let root = fixture();
        std::fs::write(root.path().join("Jogos/Demo/principal.fer"), cli_source).unwrap();

        let game_prepared = prepare(&root.path().join("app.programa"), None).unwrap();
        let Launch::Game(game) = game_prepared.launch else {
            panic!("esperava um jogo")
        };
        let mut game_io = ferro_vm::BufferIo::default();
        game.vm(
            &mut game_io,
            game_prepared.root.path(),
            game_prepared.root.path(),
        )
        .run()
        .unwrap();
        assert_eq!(game_io.output, cli_io.output);

        let library_source = r#"
            funcao saudar(nome: cadeia) -> cadeia { "Oi, {nome}!" }
            funcao valores() -> cadeia {
                seja inteiro_v: inteiro = 42;
                seja real_v: real = 3.5;
                seja logico_v: logico = verdadeiro;
                seja caracter_v: caracter = 'F';
                seja cadeia_v: cadeia = "Ferro";
                retorne "{inteiro_v}|{real_v}|{logico_v}|{caracter_v}|{cadeia_v}";
            }
        "#;
        std::fs::write(root.path().join("Regras/regras.fer"), library_source).unwrap();
        std::fs::write(
            root.path().join("Telas/App/Principal.fer"),
            "funcao abrir(janela: Principal) -> Principal { seja nome: cadeia = \"Ada\"; escreva(\"{Regras.saudar(nome)}|{Regras.valores()}\"); retorne janela; }",
        )
        .unwrap();
        let window_prepared = prepare(&root.path().join("app.programa"), Some("App")).unwrap();
        let Launch::Desktop { programa, dir } = window_prepared.launch else {
            panic!("esperava projeto de janela")
        };
        let path = dir.join("Principal.design");
        let design = std::fs::read_to_string(&path).unwrap();
        let (_, step, _) = crate::janela::start_programa_screen(
            &programa,
            &path,
            &design,
            root.path(),
            confirm_host(),
        )
        .unwrap();
        assert_eq!(step.output, cli_io.output);
    }

    #[test]
    fn programa_rejects_library_selection_and_checks_missing_resources() {
        let root = fixture();
        let path = root.path().join("app.programa");
        let error = run(&path, Some("Sprites"), root.path()).unwrap_err();
        assert!(
            error.contains("biblioteca") && error.contains("Sprites"),
            "{error}"
        );
        std::fs::remove_file(root.path().join("Bibliotecas/Arte/recursos/jogador.gif")).unwrap();
        assert!(check(&path).unwrap_err().contains("jogador.gif"));
    }

    #[test]
    fn programa_game_confines_string_media_separately_from_arquivos() {
        let root = fixture();
        let image = root.path().join("Bibliotecas/Arte/recursos/jogador.gif");
        std::fs::write(
            root.path().join("Jogos/Demo/principal.fer"),
            format!(
                r#"funcao inicio() {{
                escolha Graficos.carregar_imagem({:?}) {{
                    caso Resultado::Ok(_) => {{ escreval("absoluto aceito"); }}
                    caso Resultado::Erro(e) => {{ escreval(e); }}
                }}
                escolha Graficos.carregar_imagem("../jogador.gif") {{
                    caso Resultado::Ok(_) => {{ escreval("travessia aceita"); }}
                    caso Resultado::Erro(e) => {{ escreval(e); }}
                }}
                escolha Graficos.carregar_imagem("Bibliotecas/Arte/recursos/jogador.gif") {{
                    caso Resultado::Ok(imagem) => {{
                        escolha Graficos.salvar_imagem(imagem, "capturas/sprite.png") {{
                            caso Resultado::Ok(_) => {{ escreval("sprite gravado"); }}
                            caso Resultado::Erro(e) => {{ escreval(e); }}
                        }}
                    }}
                    caso Resultado::Erro(e) => {{ escreval(e); }}
                }}
            }}"#,
                image.to_str().unwrap()
            ),
        )
        .unwrap();
        let prepared = prepare(&root.path().join("app.programa"), None).unwrap();
        let Launch::Game(game) = prepared.launch else {
            panic!("esperava um jogo")
        };
        let mut io = ferro_vm::BufferIo::default();
        game.vm(&mut io, prepared.root.path(), prepared.root.path())
            .run()
            .unwrap();
        assert!(io.output.contains("sprite gravado"), "{}", io.output);
        assert_eq!(
            io.output.matches("raiz do programa").count(),
            2,
            "{}",
            io.output
        );
        assert!(prepared.root.path().join("capturas/sprite.png").is_file());
    }

    #[test]
    fn programa_game_does_not_inherit_arquivos_permission_from_library() {
        let root = fixture();
        let library = root.path().join("Bibliotecas/Arte/sprites.projeto");
        let src = std::fs::read_to_string(&library).unwrap().replace(
            r#"Finalidade="Recursos""#,
            r#"Finalidade="Recursos" Permissoes="Arquivos""#,
        );
        std::fs::write(library, src).unwrap();
        std::fs::write(
            root.path().join("Jogos/Demo/principal.fer"),
            r#"funcao inicio() {
                escolha Arquivos.escrever_texto("gravado.txt", "ok") {
                    caso Resultado::Ok(_) => { escreva("gravou"); }
                    caso Resultado::Erro(e) => { escreva(e); }
                }
            }"#,
        )
        .unwrap();
        let prepared = prepare(&root.path().join("app.programa"), None).unwrap();
        let Launch::Game(game) = prepared.launch else {
            panic!("esperava um jogo")
        };
        let mut io = ferro_vm::BufferIo::default();
        game.vm(&mut io, prepared.root.path(), prepared.root.path())
            .run()
            .unwrap();
        assert!(io.output.contains("Permissoes"), "{}", io.output);
        assert!(!prepared.root.path().join("gravado.txt").exists());

        let manifest = root.path().join("Jogos/Demo/jogo.projeto");
        let source = std::fs::read_to_string(&manifest)
            .unwrap()
            .replace("Tipo=\"Jogo\"", "Tipo=\"Jogo\" Permissoes=\"Arquivos\"");
        std::fs::write(manifest, source).unwrap();
        let subdir = root.path().join("dados");
        std::fs::create_dir(&subdir).unwrap();
        let outside = tempfile::tempdir().unwrap();
        let prepared = prepare(&root.path().join("app.programa"), None).unwrap();
        let Launch::Game(game) = prepared.launch else {
            panic!("esperava um jogo")
        };
        for (requested, expected) in [(outside.path(), root.path()), (&subdir, subdir.as_path())] {
            let files_dir = arquivos_dir(&prepared.original_root, requested);
            assert_eq!(files_dir, expected.canonicalize().unwrap());
            game.vm(&mut io, prepared.root.path(), &files_dir)
                .run()
                .unwrap();
            assert_eq!(
                std::fs::read_to_string(expected.join("gravado.txt")).unwrap(),
                "ok"
            );
        }
        assert!(!outside.path().join("gravado.txt").exists());
        assert!(!prepared.root.path().join("gravado.txt").exists());
    }

    #[test]
    #[cfg(unix)]
    fn programa_game_arquivos_rejects_dangling_link_to_outside() {
        let root = fixture();
        let outside = tempfile::tempdir().unwrap();
        let target = outside.path().join("inexistente.txt");
        std::os::unix::fs::symlink(&target, root.path().join("atalho.txt")).unwrap();
        let manifest = root.path().join("Jogos/Demo/jogo.projeto");
        let source = std::fs::read_to_string(&manifest)
            .unwrap()
            .replace("Tipo=\"Jogo\"", "Tipo=\"Jogo\" Permissoes=\"Arquivos\"");
        std::fs::write(manifest, source).unwrap();
        std::fs::write(
            root.path().join("Jogos/Demo/principal.fer"),
            r#"funcao inicio() {
                escolha Arquivos.escrever_texto("atalho.txt", "ok") {
                    caso Resultado::Ok(_) => { escreva("gravou"); }
                    caso Resultado::Erro(e) => { escreva(e); }
                }
            }"#,
        )
        .unwrap();
        let prepared = prepare(&root.path().join("app.programa"), None).unwrap();
        let Launch::Game(game) = prepared.launch else {
            panic!("esperava um jogo")
        };
        let mut io = ferro_vm::BufferIo::default();
        let files_dir = arquivos_dir(&prepared.original_root, root.path());
        game.vm(&mut io, prepared.root.path(), &files_dir)
            .run()
            .unwrap();
        assert!(
            io.output.to_lowercase().contains("link simbólico") && !target.exists(),
            "{}",
            io.output
        );
    }

    #[test]
    fn programa_desktop_ao_abrir_has_a_dialog_host() {
        let root = fixture();
        let manifest = root.path().join("Telas/App/telas.projeto");
        let source = std::fs::read_to_string(&manifest).unwrap().replace(
            r#"JanelaInicial="Principal""#,
            r#"JanelaInicial="Principal" Permissoes="Dialogo""#,
        );
        std::fs::write(manifest, source).unwrap();
        std::fs::write(
            root.path().join("Telas/App/Principal.fer"),
            r#"
            funcao abrir(janela: Principal) -> Principal {
                se (Dialogo.confirmar("Principal?")) { escreva("confirmado"); }
                escolha Graficos.carregar_imagem("Bibliotecas/Arte/recursos/jogador.gif") {
                    caso Resultado::Ok(_) => { escreva(":sprite"); }
                    caso Resultado::Erro(e) => { escreva(e); }
                }
                Telas.abrir("Filha");
                retorne janela;
            }
        "#,
        )
        .unwrap();
        let child =
            r#"<Janela Nome="Filha" Titulo="Filha" Largura="300" Altura="200" AoAbrir="abrir" />"#;
        std::fs::write(root.path().join("Telas/App/Filha.design"), child).unwrap();
        std::fs::write(
            root.path().join("Telas/App/Filha.fer"),
            r#"
            funcao abrir(janela: Filha) -> Filha {
                se (Dialogo.confirmar("Filha?")) { escreva("filha confirmada"); }
                retorne janela;
            }
        "#,
        )
        .unwrap();
        let prepared = prepare(&root.path().join("app.programa"), Some("App")).unwrap();
        let Launch::Desktop { programa, dir } = prepared.launch else {
            panic!("esperava desktop")
        };
        let path = dir.join("Principal.design");
        let design = std::fs::read_to_string(&path).unwrap();
        let (run, step, _) = crate::janela::start_programa_screen(
            &programa,
            &path,
            &design,
            root.path(),
            confirm_host(),
        )
        .unwrap();
        assert_eq!(step.output, "confirmado:sprite");
        let linked = ferro_service::programa::analyze_programa_screen(
            &programa,
            &dir.join("Filha.design"),
            child,
        )
        .unwrap();
        let (_, step) = run
            .open_analyzed(&step.open.unwrap(), child, &linked.program, confirm_host())
            .unwrap();
        assert_eq!(step.output, "filha confirmada");
    }

    #[test]
    fn programa_game_requires_an_entry_function_before_opening_a_window() {
        let root = fixture();
        std::fs::write(
            root.path().join("Jogos/Demo/principal.fer"),
            "funcao auxiliar() {}",
        )
        .unwrap();
        let error = prepare(&root.path().join("app.programa"), None)
            .err()
            .unwrap();
        assert!(
            error.contains("inicio") && error.contains("principal.fer"),
            "{error}"
        );
    }

    #[test]
    fn programa_desktop_opening_links_library_in_the_vm() {
        let root = fixture();
        let prepared = prepare(&root.path().join("app.programa"), Some("App")).unwrap();
        let Launch::Desktop { programa, dir } = prepared.launch else {
            panic!("esperava desktop")
        };
        let path = dir.join("Principal.design");
        let design = std::fs::read_to_string(&path).unwrap();
        let (_, step, _) = crate::janela::start_programa_screen(
            &programa,
            &path,
            &design,
            root.path(),
            confirm_host(),
        )
        .unwrap();
        assert_eq!(step.output, "42");
    }
}
