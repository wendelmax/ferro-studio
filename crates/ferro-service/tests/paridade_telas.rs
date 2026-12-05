//! Paridade entre a execução na IDE (VM) e o programa exportado (Slint), ADR
//! 0018, seção 6. Cada pasta de `tests/paridade` tem as telas de um projeto,
//! em pastas `Nome.tela` (Emenda 6) ou soltas, como em `soma`, e um
//! `cenario.txt` com os passos:
//!
//! ```text
//! inicio Tela                  abre a janela inicial
//! clicar Tela controle         clique num botão
//! digitar Tela controle texto  texto numa caixa
//! confere Tela campo valor     `controle.campo` ou uma propriedade da janela
//! aberta Tela / fechada Tela   a tela está (ou não está) aberta
//! aba Tela abas posicao        abre a aba (o Slint só monta a aba aberta)
//! ```
//!
//! Aqui o cenário roda na VM, como na IDE. Com `FERRO_PARIDADE_SLINT=<pasta>`,
//! o teste também grava cada projeto exportado, com o mesmo cenário traduzido
//! para um teste do Slint; o workflow `paridade-slint.yml` compila e roda esses
//! projetos.

use std::path::{Path, PathBuf};

use ferro_service::{ScreenEvent, ScreenOpen, ScreenRun, ScreenStep};
use serde_json::Value as Json;

#[derive(Debug)]
enum Step {
    Start(String),
    Click(String, String),
    Type(String, String, String),
    Check(String, String, String),
    Open(String, bool),
    Tab(String, String, i64),
}

fn scenario(dir: &Path) -> Vec<(usize, Step)> {
    let text = std::fs::read_to_string(dir.join("cenario.txt")).unwrap();
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .map(|(index, line)| {
            let mut words = line.splitn(4, ' ');
            let mut next = || words.next().unwrap_or_default().to_owned();
            let (verb, screen) = (next(), next());
            let step = match verb.as_str() {
                "inicio" => Step::Start(screen),
                "clicar" => Step::Click(screen, next()),
                "digitar" => {
                    let control = next();
                    Step::Type(screen, control, next())
                }
                "confere" => {
                    let field = next();
                    Step::Check(screen, field, next())
                }
                "aba" => {
                    let control = next();
                    Step::Tab(screen, control, next().trim().parse().unwrap())
                }
                "aberta" => Step::Open(screen, true),
                "fechada" => Step::Open(screen, false),
                other => panic!(
                    "{}:{}: passo desconhecido `{other}`",
                    dir.display(),
                    index + 1
                ),
            };
            (index + 1, step)
        })
        .collect()
}

fn sources(dir: &Path, screen: &str) -> (String, String) {
    let files = ferro_projeto::project::find_screen(dir, screen)
        .unwrap_or_else(|| panic!("{}: falta a tela {screen}", dir.display()));
    let design = std::fs::read_to_string(&files.design).unwrap();
    let code = std::fs::read_to_string(&files.code).unwrap_or_default();
    (design, code)
}

/// As telas abertas, de baixo para cima, como as janelas da IDE.
struct Stack<'a> {
    dir: &'a Path,
    screens: Vec<(String, ScreenRun, Option<ScreenOpen>)>,
}

impl Stack<'_> {
    fn handle(&mut self, index: usize, step: ScreenStep) {
        if let Some(open) = step.open {
            let (design, code) = sources(self.dir, &open.screen);
            let (child, first) = self.screens[index]
                .1
                .open(&open, &design, &code)
                .unwrap_or_else(|error| panic!("{error}"));
            self.screens.push((open.screen.clone(), child, Some(open)));
            self.handle(self.screens.len() - 1, first);
        } else if let Some(accept) = step.close {
            let (_, run, open) = self.screens.remove(index);
            let answer = if accept { run.data() } else { None };
            if let (Some(open), Some(below)) = (open, index.checked_sub(1)) {
                let step = self.screens[below].1.resume(&open, answer).unwrap();
                self.handle(below, step);
            }
        }
    }

    fn top(&mut self, screen: &str, line: usize) -> usize {
        let index = self.screens.len().checked_sub(1);
        match index {
            Some(index) if self.screens[index].0 == screen => index,
            _ => panic!("linha {line}: `{screen}` não é a tela de cima"),
        }
    }

    fn dispatch(&mut self, screen: &str, event: ScreenEvent, line: usize) {
        let index = self.top(screen, line);
        let step = self.screens[index]
            .1
            .dispatch(&event)
            .unwrap_or_else(|error| panic!("linha {line}: {error}"));
        self.handle(index, step);
    }
}

fn shown(value: &Json) -> String {
    match value {
        Json::String(text) => text.clone(),
        Json::Bool(true) => "verdadeiro".into(),
        Json::Bool(false) => "falso".into(),
        other => other.to_string(),
    }
}

fn run_in_vm(dir: &Path) {
    let mut stack = Stack {
        dir,
        screens: Vec::new(),
    };
    for (line, step) in scenario(dir) {
        match step {
            Step::Start(screen) => {
                let (design, code) = sources(dir, &screen);
                let (run, first) = ScreenRun::start(&design, &code)
                    .unwrap_or_else(|error| panic!("linha {line}: {error}"));
                stack.screens.push((screen, run, None));
                stack.handle(0, first);
            }
            Step::Click(screen, control) => stack.dispatch(
                &screen,
                ScreenEvent {
                    control,
                    event: "AoClicar".into(),
                    value: None,
                },
                line,
            ),
            Step::Type(screen, control, text) => stack.dispatch(
                &screen,
                ScreenEvent {
                    control,
                    event: "AoAlterar".into(),
                    value: Some(Json::String(text)),
                },
                line,
            ),
            Step::Tab(screen, control, index) => stack.dispatch(
                &screen,
                ScreenEvent {
                    control,
                    event: "AoSelecionar".into(),
                    value: Some(Json::from(index)),
                },
                line,
            ),
            Step::Check(screen, field, expected) => {
                let index = stack.top(&screen, line);
                let snapshot = stack.screens[index].1.current_step().snapshot;
                let value = match field.split_once('.') {
                    Some((control, field)) => &snapshot["controles"][control][field],
                    None => &snapshot["janela"][&field],
                };
                assert_eq!(shown(value), expected, "{}: linha {line}", dir.display());
            }
            Step::Open(screen, open) => assert_eq!(
                stack.screens.iter().any(|(name, _, _)| *name == screen),
                open,
                "{}: linha {line}",
                dir.display()
            ),
        }
    }
}

/// Nome Rust do getter Slint de `controle.campo` (ou da janela).
fn getter(window: &str, field: &str) -> String {
    let (owner, field) = field.split_once('.').unwrap_or((window, field));
    format!("get_{owner}_{}", field.replace('-', "_"))
}

/// O cenário como um teste do programa exportado, com o backend de testes do
/// Slint (precisa de `SLINT_EMIT_DEBUG_INFO=1` na compilação).
fn slint_test(dir: &Path) -> String {
    let open = |screen: &str, line: usize| {
        format!(
            "tela_{screen}::__ABERTA.with(|aberta| aberta.borrow().as_ref().map(|(ui, _)| ui.clone_strong())).expect(\"linha {line}: a tela `{screen}` não está aberta\")"
        )
    };
    let mut body = String::new();
    for (line, step) in scenario(dir) {
        let code = match step {
            Step::Start(screen) => format!("tela_{screen}::mostrar(None, None).unwrap();"),
            Step::Click(screen, control) => format!(
                "acionar(&{}, \"{screen}::{control}\");",
                open(&screen, line)
            ),
            Step::Type(screen, control, text) => format!(
                "digitar(&{}, \"{screen}::{control}\", {text:?});",
                open(&screen, line)
            ),
            Step::Check(screen, field, expected) => {
                let expected = match expected.as_str() {
                    "verdadeiro" => "true".to_owned(),
                    "falso" => "false".to_owned(),
                    _ => expected,
                };
                format!(
                    "assert_eq!(format!(\"{{}}\", {}.{}()), {expected:?}, \"linha {line}\");",
                    open(&screen, line),
                    getter(&screen, &field)
                )
            }
            Step::Tab(screen, control, index) => {
                format!("{}.set_{control}_aba_atual({index});", open(&screen, line))
            }
            Step::Open(screen, open) => format!(
                "assert_eq!(tela_{screen}::__ABERTA.with(|aberta| aberta.borrow().is_some()), {open}, \"linha {line}\");"
            ),
        };
        body.push_str("        ");
        body.push_str(&code);
        body.push('\n');
    }
    format!(
        r#"
#[cfg(test)]
mod paridade {{
    use super::*;
    use i_slint_backend_testing::ElementHandle;
    use slint::ComponentHandle;

    fn elemento<C: ComponentHandle>(ui: &C, id: &str) -> ElementHandle {{
        ElementHandle::find_by_element_id(ui, id)
            .next()
            .unwrap_or_else(|| panic!("a tela não tem `{{id}}`"))
    }}

    fn acionar<C: ComponentHandle>(ui: &C, id: &str) {{
        elemento(ui, id).invoke_accessible_default_action();
    }}

    fn digitar<C: ComponentHandle>(ui: &C, id: &str, texto: &str) {{
        elemento(ui, id).set_accessible_value(texto);
    }}

    #[test]
    fn cenario() {{
        i_slint_backend_testing::init_no_event_loop();
{body}    }}
}}
"#
    )
}

fn export(dir: &Path, out: &Path) {
    let names: Vec<String> = ferro_projeto::project::list_screens(dir)
        .into_iter()
        .map(|screen| screen.name)
        .collect();
    let initial = scenario(dir).into_iter().find_map(|(_, step)| match step {
        Step::Start(screen) => Some(screen),
        _ => None,
    });
    let sources: Vec<(String, String)> = names.iter().map(|name| sources(dir, name)).collect();
    let borrowed: Vec<(&str, &str)> = sources
        .iter()
        .map(|(design, code)| (design.as_str(), code.as_str()))
        .collect();
    let name = dir.file_name().unwrap().to_str().unwrap();
    let project = ferro_rust::export_project_cargo_project(&borrowed, initial.as_deref(), name)
        .unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
    let base = out.join(name);
    for (path, content) in &project.files {
        let mut content = content.clone();
        if path == "src/main.rs" {
            content.push_str(&slint_test(dir));
        } else if path == "Cargo.toml" {
            content.push_str("\n[dev-dependencies]\ni-slint-backend-testing = \"1\"\n");
        }
        let target = base.join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, content).unwrap();
    }
}

/// Os cenários de `tests/paridade` e os dos projetos de exemplo da IDE
/// (`ferro-projeto/assets/exemplos/*/cenario.txt`), que assim também valem no
/// Slint exportado.
fn scenarios() -> Vec<PathBuf> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let roots = [
        manifest.join("tests/paridade"),
        manifest.join("../ferro-projeto/assets/exemplos"),
    ];
    let mut dirs: Vec<PathBuf> = roots
        .iter()
        .flat_map(|root| std::fs::read_dir(root).into_iter().flatten().flatten())
        .map(|entry| entry.path())
        .filter(|path| path.join("cenario.txt").is_file())
        .collect();
    dirs.sort();
    assert!(!dirs.is_empty());
    dirs
}

#[test]
fn cenarios_na_vm() {
    for dir in scenarios() {
        run_in_vm(&dir);
    }
}

#[test]
fn cenarios_exportados_para_slint() {
    let Ok(out) = std::env::var("FERRO_PARIDADE_SLINT") else {
        return;
    };
    for dir in scenarios() {
        export(&dir, Path::new(&out));
    }
}
