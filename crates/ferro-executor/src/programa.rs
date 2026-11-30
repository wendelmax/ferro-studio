//! Execução de um `.programa` na VM, com os caminhos relativos preservados.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use ferro_hir::Diagnostic;
use ferro_service::programa::{Programa, analyze_programa_sources, load_programa};
use ferro_tela::project::{GameWindow, ProjectKind};
use ferro_vm::{Io, StdIo, Vm};

use crate::Package;

pub fn check(programa: &Path) -> Result<(), String> {
    load(programa).map(|_| ())
}

pub fn run(programa: &Path, project: Option<&str>, files_dir: &Path) -> Result<(), String> {
    let Prepared { root, launch } = prepare(programa, project)?;
    launch.run(root.path(), files_dir)
}

/// Executa o manifesto que encabeça o pacote, sem depender da pasta atual.
pub fn run_package(package: &Package, files_dir: &Path) -> Result<(), String> {
    if !package.is_programa() {
        return Err("O pacote não contém um programa multi-projeto.".into());
    }
    let root = unpack(package)?;
    let programa = load(&root.path().join(&package.files[0].0))?;
    Launch::new(programa, None)?.run(root.path(), files_dir)
}

fn load(path: &Path) -> Result<Programa, String> {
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
    launch: Launch,
}

fn prepare(path: &Path, project: Option<&str>) -> Result<Prepared, String> {
    let programa = load(path)?;
    select(&programa, project)?;
    let package =
        crate::janela::programa_package(&programa.root, path.file_name().expect("manifesto"))?;
    let root = unpack(&package)?;
    let snapshot = load(&root.path().join(&package.files[0].0))?;
    let launch = Launch::new(snapshot, project)?;
    Ok(Prepared { root, launch })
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
}

impl Launch {
    fn new(mut programa: Programa, project: Option<&str>) -> Result<Self, String> {
        programa.initial = select(&programa, project)?.to_owned();
        let selected = programa.initial_project();
        if let Some(game) = &selected.manifest.game {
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
            Ok(Self::Game(Game {
                module,
                window: game.window.clone(),
                sources,
            }))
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
        }
    }
}

pub(crate) struct Game {
    pub module: ferro_bytecode::Module,
    pub window: GameWindow,
    pub sources: ferro_service::Sources,
}

impl Game {
    fn vm<'a>(&'a self, io: &'a mut dyn Io, root: &Path) -> Vm<'a> {
        Vm::new(&self.module, io)
            .with_working_dir(root)
            .with_game_window(&self.window.title, self.window.width, self.window.height)
    }

    pub(crate) fn run(self, root: PathBuf, files_dir: PathBuf) -> Result<(), String> {
        let (result, closed) = crate::grafico::run(move |host, interrupt| {
            let mut io = StdIo;
            self.vm(&mut io, &root)
                .with_ferro_workspace_dir(files_dir)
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
                seja _ = Graficos.carregar_imagem(Sprites.jogador);
                escreva("sprite carregado");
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
        game.vm(&mut io, prepared.root.path()).run().unwrap();
        assert_eq!(io.output, "sprite carregado");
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
        let (_, step, _) =
            crate::janela::start_programa_screen(&programa, &path, &design, root.path()).unwrap();
        assert_eq!(step.output, "42");
    }
}
