//! Apps com janelas: as telas do projeto desenhadas pelo interpretador do
//! Slint, com o código delas rodando na VM (o mesmo `ScreenRun` da IDE).
//!
//! O `.slint` de cada tela é o mesmo da exportação para Rust
//! (`ferro_rust::screen_slint`), que o workflow *Paridade Slint* compara com a
//! execução na VM. A ponte é genérica:
//!
//! - o retrato da tela (`janela`, `controles`, `dados`) vira as propriedades
//!   `Janela-campo`, `controle-campo` e `dados` do componente;
//! - cada callback do Slint é o nome de um handler; antes de chamá-lo, o que o
//!   usuário digitou, marcou ou escolheu volta para a VM, como na IDE.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ferro_service::programa::{
    Programa, analyze_programa_screen, is_implicit_tree_excluded, is_programa_manifest_entry,
};
use ferro_service::{Host, ScreenEvent, ScreenOpen, ScreenRun, ScreenStep};
use i_slint_core::model::{Model, ModelRc, VecModel};
use serde_json::{Map, Value as Json, json};
use slint_interpreter::{
    CloseRequestResponse, Compiler, ComponentDefinition, ComponentHandle, ComponentInstance,
    Struct, Value,
};

/// O projeto: a pasta com o `.projeto`, as telas e os recursos.
pub struct Project {
    pub dir: PathBuf,
    pub name: String,
    pub version: String,
    /// O `Icone` do `.projeto`, relativo à pasta do projeto.
    pub icon: Option<String>,
    start: String,
    permissions: Vec<String>,
    /// Entrada e janela, num projeto de jogo (`Tipo="Jogo"`).
    pub game: Option<ferro_projeto::project::GameProject>,
}

/// Lê o `.projeto` da pasta.
pub fn load_project(dir: &Path) -> Result<Project, String> {
    let manifest_path = std::fs::read_dir(dir)
        .map_err(|error| format!("Não foi possível abrir o projeto: {error}"))?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("projeto"))
        })
        .ok_or_else(|| "O projeto não tem o arquivo .projeto.".to_string())?;
    load_manifest(&manifest_path)
}

fn load_manifest(manifest_path: &Path) -> Result<Project, String> {
    let source = std::fs::read_to_string(manifest_path)
        .map_err(|error| format!("Não foi possível ler o .projeto: {error}"))?;
    let analysis = ferro_projeto::project::analyze_manifest(&source);
    let manifest = analysis.manifest.ok_or_else(|| {
        analysis.diagnostics.first().map_or_else(
            || "O .projeto tem erros.".to_string(),
            |diagnostic| format!("O .projeto tem erros: {}", diagnostic.message),
        )
    })?;
    Ok(Project {
        dir: manifest_path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .to_path_buf(),
        name: manifest.name,
        version: manifest.version,
        icon: manifest.icon,
        start: manifest.start_window,
        permissions: manifest.permissions,
        game: manifest.game,
    })
}

fn read_screen(dir: &Path, name: &str) -> Result<(PathBuf, String, String), String> {
    let files = ferro_projeto::project::find_screen(dir, name)
        .ok_or_else(|| format!("O projeto não tem a tela `{name}` ({name}.tela)."))?;
    let design = std::fs::read_to_string(&files.design)
        .map_err(|error| format!("Não foi possível ler a tela `{name}`: {error}"))?;
    let code = std::fs::read_to_string(&files.code).unwrap_or_default();
    Ok((files.design, design, code))
}

/// Espera um futuro que não depende de E/S (a compilação do Slint).
fn block_on<F: std::future::Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
    }
}

/// O componente Slint da tela, compilado a partir do `.design` e do código.
fn compile_screen(
    design_path: &Path,
    design: &str,
    code: &str,
) -> Result<ComponentDefinition, String> {
    let exported = ferro_rust::screen_slint(design, code)?;
    compile_slint(design_path, exported.slint)
}

fn compile_slint(design_path: &Path, slint: String) -> Result<ComponentDefinition, String> {
    let compiler = Compiler::default();
    // O `.slint` "mora" ao lado do `.design`: as imagens da tela são relativas a ele.
    let result = block_on(compiler.build_from_source(slint, design_path.with_extension("slint")));
    let errors: Vec<String> = result
        .diagnostics()
        .filter(|diagnostic| diagnostic.level() == slint_interpreter::DiagnosticLevel::Error)
        .map(|diagnostic| diagnostic.to_string())
        .collect();
    if !errors.is_empty() {
        return Err(format!(
            "A interface da tela não compilou:\n{}",
            errors.join("\n")
        ));
    }
    result
        .components()
        .last()
        .ok_or_else(|| "A interface da tela não tem uma janela.".to_string())
}

/// Confere o app antes de gerar o executável: o `.projeto`, a tela inicial
/// (que roda o `AoAbrir`) e a interface de todas as telas do projeto.
pub fn check_project(dir: &Path) -> Result<(), String> {
    if let Some(manifest) = programa_manifest_in(dir)? {
        return crate::programa::check(&manifest);
    }
    let project = load_project(dir)?;
    // Num jogo, basta a entrada compilar e não usar bibliotecas de tela.
    if let Some(game) = &project.game {
        let source = std::fs::read_to_string(dir.join(&game.entry)).map_err(|_| {
            format!(
                "O arquivo de entrada `{}` não existe na pasta do projeto.",
                game.entry
            )
        })?;
        crate::check_packageable(&game.entry, &source)?;
        return Ok(());
    }
    let (_, design, code) = read_screen(dir, &project.start)?;
    ScreenRun::start(&design, &code).map_err(|error| error.to_string())?;
    for design_path in designs_in(dir) {
        let design = std::fs::read_to_string(&design_path)
            .map_err(|error| format!("Não foi possível ler {}: {error}", design_path.display()))?;
        let code = std::fs::read_to_string(design_path.with_extension("fer")).unwrap_or_default();
        compile_screen(&design_path, &design, &code).map_err(|error| {
            let name = design_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            format!("{name}: {error}")
        })?;
    }
    Ok(())
}

/// Limites do pacote de um app: arquivos do projeto, sem as pastas geradas.
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PROJECT_BYTES: u64 = 200 * 1024 * 1024;

/// Os arquivos que vão dentro do app, com o manifesto raiz primeiro:
/// telas, código e recursos. No `.programa`, arquivos de pastas ocultas ou
/// geradas só entram se fizerem parte do grafo.
pub fn project_package(dir: &Path) -> Result<crate::Package, String> {
    if let Some(manifest) = programa_manifest_in(dir)? {
        let programa = crate::programa::load(&manifest)?;
        return package_loaded_programa(&programa, manifest.file_name().expect("manifesto"));
    }
    load_project(dir)?;
    collect_package(dir, None)
}

fn programa_manifest_in(dir: &Path) -> Result<Option<PathBuf>, String> {
    Ok(std::fs::read_dir(dir)
        .map_err(|error| format!("Não foi possível abrir o projeto: {error}"))?
        .flatten()
        .find(is_programa_manifest_entry)
        .map(|entry| entry.path()))
}

pub(crate) fn package_loaded_programa(
    programa: &Programa,
    manifest: &std::ffi::OsStr,
) -> Result<crate::Package, String> {
    let mut files = BTreeSet::from([programa.root.join(manifest)]);
    files.extend(programa.sources.iter().map(|source| source.path.clone()));
    for project in programa.projects.values() {
        files.insert(project.path.clone());
        for asset in project
            .manifest
            .resources
            .iter()
            .map(|r| r.path.as_str())
            .chain(project.manifest.icon.as_deref())
        {
            include_asset(&mut files, &programa.root, &project.dir, asset);
        }
        if project.manifest.kind != ferro_projeto::project::ProjectKind::Desktop {
            continue;
        }
        for screen in ferro_projeto::project::list_screens(&project.dir) {
            if !screen
                .design
                .strip_prefix(&programa.root)
                .is_ok_and(|relative| {
                    let mut path = programa.root.clone();
                    relative.components().all(|component| {
                        path.push(component.as_os_str());
                        path.symlink_metadata().is_ok_and(|m| !m.is_symlink())
                    })
                })
            {
                continue;
            }
            files.insert(screen.design.clone());
            if let Ok(design) = std::fs::read_to_string(&screen.design)
                && let Ok(document) = ferro_tela::parse(&design)
            {
                for asset in ferro_tela::slint::screen_images(&document.root) {
                    let base = screen.design.parent().unwrap_or(&project.dir);
                    include_asset(&mut files, &programa.root, base, &asset);
                }
            }
        }
    }
    let needed = files
        .iter()
        .flat_map(|path| path.ancestors())
        .filter(|path| path.starts_with(&programa.root))
        .map(Path::to_path_buf)
        .collect();
    collect_package(&programa.root, Some((manifest, &needed)))
}

fn include_asset(files: &mut BTreeSet<PathBuf>, root: &Path, base: &Path, asset: &str) {
    use std::path::Component;
    let mut path = base.to_path_buf();
    for component in Path::new(&asset.replace('\\', "/")).components() {
        match component {
            Component::Normal(name) => path.push(name),
            Component::CurDir => {}
            Component::ParentDir if path != root => {
                path.pop();
            }
            _ => return,
        }
    }
    if path != root && path.starts_with(root) {
        files.insert(path);
    }
}

/// O app de um `.programa`: a pasta do programa inteira (todos os projetos),
/// com o `.programa` primeiro.
pub fn programa_package(dir: &Path) -> Result<crate::Package, String> {
    check_programa(dir)?;
    project_package(dir)
}

/// Um `.programa` cujo projeto de partida é jogo: o nome do programa e o
/// ícone do projeto de partida.
#[derive(Debug)]
pub struct GamePrograma {
    pub name: String,
    pub icon: Option<PathBuf>,
}

/// Confere o programa para virar app: carrega, liga as bibliotecas e exige
/// um jogo de partida que não use bibliotecas de tela.
pub fn check_programa(dir: &Path) -> Result<GamePrograma, String> {
    let prepared = ferro_service::prepare_programa(dir, None)
        .map_err(|diagnostics| {
            diagnostics
                .iter()
                .map(|d| match &d.file {
                    Some(file) => format!("{file}:{}: {}", d.start.line, d.message),
                    None => d.message.clone(),
                })
                .collect::<Vec<_>>()
                .join("\n")
        })?
        .ok_or("O programa não tem fontes.")?;
    if prepared.game_window().is_none() {
        return Err(
            "Por enquanto, um programa vira app quando o projeto de partida é um jogo.".into(),
        );
    }
    let module =
        ferro_bytecode::compile_ferro(&prepared.analyzed.program).map_err(|error| error.message)?;
    let screen_only: Vec<&str> = crate::window_libraries(&module)
        .into_iter()
        .filter(|library| !crate::GRAPHICS_LIBRARIES.contains(library))
        .collect();
    if !screen_only.is_empty() {
        return Err(format!(
            "Um jogo não usa as bibliotecas de tela: {}.",
            screen_only.join(", ")
        ));
    }
    let initial = prepared.programa.initial_project();
    Ok(GamePrograma {
        name: prepared.programa.name.clone(),
        icon: initial
            .manifest
            .icon
            .as_ref()
            .map(|icon| initial.dir.join(icon)),
    })
}

fn collect_package(
    dir: &Path,
    programa: Option<(&std::ffi::OsStr, &BTreeSet<PathBuf>)>,
) -> Result<crate::Package, String> {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut total = 0u64;
    let mut pending = vec![(dir.to_path_buf(), false)];
    while let Some((folder, parent_excluded)) = pending.pop() {
        let entries = std::fs::read_dir(&folder)
            .map_err(|error| format!("Não foi possível ler {}: {error}", folder.display()))?;
        for entry in entries {
            let entry = entry
                .map_err(|error| format!("Não foi possível ler {}: {error}", folder.display()))?;
            let path = entry.path();
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let excluded = parent_excluded || is_implicit_tree_excluded(&entry.file_name());
            if let Some((_, needed)) = programa {
                // Se uma pasta entrou na cópia, sua fronteira deve entrar
                // também: sem o manifesto, o loader adotaria suas fontes.
                if excluded
                    && !needed.contains(&path)
                    && !(folder != dir && is_programa_manifest_entry(&entry))
                {
                    continue;
                }
            } else if name.starts_with('.') {
                continue;
            }
            let kind = entry
                .file_type()
                .map_err(|error| format!("Não foi possível ler {}: {error}", path.display()))?;
            if kind.is_symlink() && programa.is_some() {
                continue;
            }
            if kind.is_dir() || (kind.is_symlink() && path.is_dir()) {
                if programa.is_some() || folder != dir || (name != "dist" && name != "target") {
                    pending.push((path, programa.is_some() && excluded));
                }
                continue;
            }
            if !kind.is_file() && !kind.is_symlink() {
                continue;
            }
            let size = path
                .metadata()
                .map_err(|error| format!("Não foi possível ler {}: {error}", path.display()))?
                .len();
            if size > MAX_FILE_BYTES {
                return Err(format!(
                    "{name} é grande demais para ir dentro do app (mais de 64 MB)."
                ));
            }
            total += size;
            if total > MAX_PROJECT_BYTES {
                return Err("O projeto passa de 200 MB: grande demais para virar um app.".into());
            }
            let relative = path
                .strip_prefix(dir)
                .map_err(|_| "Arquivo fora do projeto.".to_string())?
                .components()
                .map(|component| component.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("Não foi possível ler {relative}: {error}"))?;
            files.push((relative, bytes));
        }
    }
    // O manifesto da raiz primeiro: é por ele que o executor reconhece o app.
    files.sort_by(|(a, _), (b, _)| {
        let manifest = |path: &str| match programa {
            Some((name, _)) => std::ffi::OsStr::new(path) != name,
            None => !path.to_ascii_lowercase().ends_with(".projeto") || path.contains('/'),
        };
        manifest(a).cmp(&manifest(b)).then_with(|| a.cmp(b))
    });
    Ok(crate::Package { files })
}

fn designs_in(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(folder) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            if path.is_dir() {
                let hidden = path
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with('.'));
                if !hidden
                    && path
                        .file_name()
                        .is_none_or(|n| n != "dist" && n != "target")
                {
                    pending.push(path);
                }
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("design"))
            {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

// ---------------------------------------------------------------------------
// Valores: JSON do retrato da tela ↔ valores do Slint
// ---------------------------------------------------------------------------

/// O Slint trata `-` e `_` como iguais; os nomes gerados usam `-`.
fn slint_name(name: &str) -> String {
    name.replace('_', "-")
}

fn to_slint(json: &Json) -> Value {
    match json {
        Json::Bool(value) => Value::Bool(*value),
        Json::Number(number) => Value::Number(number.as_f64().unwrap_or(0.0)),
        Json::String(text) => Value::String(text.as_str().into()),
        Json::Array(items) => Value::Model(ModelRc::new(VecModel::from(
            items.iter().map(to_slint).collect::<Vec<_>>(),
        ))),
        Json::Object(fields) => Value::Struct(Struct::from_iter(
            fields
                .iter()
                .map(|(name, value)| (slint_name(name), to_slint(value))),
        )),
        Json::Null => Value::Void,
    }
}

fn to_json(value: &Value) -> Json {
    match value {
        Value::Bool(value) => json!(value),
        Value::Number(number) => {
            if number.fract() == 0.0 && number.abs() < 9e15 {
                json!(*number as i64)
            } else {
                json!(number)
            }
        }
        Value::String(text) => json!(text.as_str()),
        Value::Model(model) => Json::Array(model.iter().map(|item| to_json(&item)).collect()),
        Value::Struct(fields) => Json::Object(
            fields
                .iter()
                .map(|(name, value)| (name.replace('-', "_"), to_json(value)))
                .collect::<Map<_, _>>(),
        ),
        _ => Json::Null,
    }
}

/// Mesmo valor, sem diferenciar `3` de `3.0`.
fn same(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Number(a), Json::Number(b)) => a.as_f64() == b.as_f64(),
        (Json::Array(a), Json::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Json::Object(a), Json::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, value)| b.get(key).is_some_and(|other| same(value, other)))
        }
        _ => a == b,
    }
}

/// Controles em que o usuário digita: o texto deles é dado, não rótulo.
const TEXT_INPUTS: &[&str] = &["CaixaTexto", "AreaTexto", "CaixaNumero", "Combo"];

fn list_item(text: &str) -> Value {
    Value::Struct(Struct::from_iter([(
        "text".to_owned(),
        Value::String(text.into()),
    )]))
}

fn render(ui: &ComponentInstance, window: &str, tags: &HashMap<String, String>, snapshot: &Json) {
    // Propriedades ligadas a `{dados...}` são só de leitura: o Slint recusa, e tudo bem.
    if let Some(fields) = snapshot["janela"].as_object() {
        for (field, value) in fields {
            let _ = ui.set_property(&slint_name(&format!("{window}-{field}")), to_slint(value));
        }
    }
    if let Some(controls) = snapshot["controles"].as_object() {
        for (control, fields) in controls {
            let tag = tags.get(control).map(String::as_str).unwrap_or_default();
            for (field, value) in fields.as_object().into_iter().flatten() {
                // Como na exportação: `_Salvar` mostra `Salvar` (o `_` marca a tecla de acesso).
                let value = match value {
                    Json::String(text) if field == "texto" && !TEXT_INPUTS.contains(&tag) => {
                        json!(ferro_tela::slint::without_access_key(text))
                    }
                    other => other.clone(),
                };
                let _ =
                    ui.set_property(&slint_name(&format!("{control}-{field}")), to_slint(&value));
            }
            // Linhas da `Tabela` e itens da `Lista`: o modelo que o Slint desenha.
            let items: Vec<&str> = fields["itens"]
                .as_array()
                .map(|items| items.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            if tag == "Tabela" && fields.get("itens").is_some() {
                let rows: Vec<Value> = items
                    .iter()
                    .map(|row| {
                        Value::Model(ModelRc::new(VecModel::from(
                            row.split(';')
                                .map(|cell| list_item(cell.trim()))
                                .collect::<Vec<_>>(),
                        )))
                    })
                    .collect();
                let _ = ui.set_property(
                    &slint_name(&format!("{control}-itens-tabela")),
                    Value::Model(ModelRc::new(VecModel::from(rows))),
                );
            } else if tag == "Lista" && fields.get("itens").is_some() {
                let _ = ui.set_property(
                    &slint_name(&format!("{control}-itens-lista")),
                    Value::Model(ModelRc::new(VecModel::from(
                        items.iter().map(|item| list_item(item)).collect::<Vec<_>>(),
                    ))),
                );
            }
        }
    }
    if !snapshot["dados"].is_null() {
        let _ = ui.set_property("dados", to_slint(&snapshot["dados"]));
    }
}

fn print_output(output: &str) {
    if !output.is_empty() {
        use std::io::Write as _;
        let mut stdout = std::io::stdout().lock();
        let _ = stdout.write_all(output.as_bytes());
        let _ = stdout.flush();
    }
}

// ---------------------------------------------------------------------------
// Diálogos (`Dialogo`)
// ---------------------------------------------------------------------------

const MESSAGE_WINDOW: &str = r#"
import { Button } from "std-widgets.slint";
export component Mensagem inherits Window {
    in property <string> texto;
    callback ok();
    min-width: 280px;
    VerticalLayout {
        padding: 16px;
        spacing: 12px;
        Text { text: root.texto; wrap: word-wrap; }
        HorizontalLayout {
            alignment: end;
            Button { text: "OK"; clicked => { root.ok(); } }
        }
    }
}
"#;

thread_local! {
    static MESSAGES: RefCell<Vec<ComponentInstance>> = const { RefCell::new(Vec::new()) };
}

/// `Dialogo` no app gerado: a mensagem abre numa janela própria.
struct AppHost {
    title: String,
    audio: crate::som::AudioOutput,
}

impl Host for AppHost {
    fn load_sound(&mut self, path: &Path) -> Result<Box<dyn ferro_service::Sound>, String> {
        self.audio.load(path)
    }

    fn play_tone(
        &mut self,
        frequency: f32,
        duration: std::time::Duration,
        gain: f32,
    ) -> Result<(), String> {
        self.audio.tone(frequency, duration, gain)
    }

    fn play_noise(
        &mut self,
        duration: std::time::Duration,
        brightness: f32,
        gain: f32,
    ) -> Result<(), String> {
        self.audio.noise(duration, brightness, gain)
    }

    fn show_message(&mut self, text: &str) -> Result<(), String> {
        let result = block_on(
            Compiler::default()
                .build_from_source(MESSAGE_WINDOW.into(), PathBuf::from("mensagem.slint")),
        );
        let definition = result
            .component("Mensagem")
            .ok_or("A janela de mensagem não compilou.")?;
        let window = definition.create().map_err(|error| error.to_string())?;
        let _ = window.set_property("texto", Value::String(text.into()));
        let _ = window.set_property("title", Value::String(self.title.as_str().into()));
        let weak = window.as_weak();
        let _ = window.set_callback("ok", move |_| {
            if let Some(window) = weak.upgrade() {
                let _ = window.hide();
            }
            Value::Void
        });
        window.show().map_err(|error| error.to_string())?;
        MESSAGES.with(|messages| messages.borrow_mut().push(window));
        Ok(())
    }
}

fn host_factory(title: String) -> ferro_service::ScreenHostFactory {
    Box::new(move || {
        Box::new(AppHost {
            title: title.clone(),
            audio: crate::som::AudioOutput::default(),
        }) as Box<dyn Host>
    })
}

// ---------------------------------------------------------------------------
// As janelas em execução
// ---------------------------------------------------------------------------

struct Screen {
    window: String,
    ui: ComponentInstance,
    run: ScreenRun,
    /// O último retrato desenhado, para saber o que o usuário mudou.
    last: Json,
    /// Tipo de cada controle (`CaixaTexto`...), pelo nome.
    tags: HashMap<String, String>,
    /// Handler → controle e evento que o chamam (o primeiro, se forem vários).
    handlers: HashMap<String, (String, String)>,
    /// Todas as ligações: controle, evento e handler.
    #[cfg_attr(not(test), allow(dead_code))]
    bindings: Vec<(String, String, String)>,
    /// Campos de `dados` editados direto por um controle (`Texto="{dados.nome}"`).
    two_way: Vec<(Vec<String>, String)>,
    /// Quem abriu esta tela com `Telas.abrir`.
    opener: Option<(usize, ScreenOpen)>,
    /// Uma tela aberta por cima: esta não recebe cliques até ela fechar.
    blocked: bool,
    closed: bool,
}

type Shared = Rc<RefCell<Vec<Screen>>>;

type ScreenMaps = (
    HashMap<String, String>,
    HashMap<String, (String, String)>,
    Vec<(String, String, String)>,
    Vec<(Vec<String>, String)>,
);

fn screen_maps(design: &str) -> ScreenMaps {
    let mut tags = HashMap::new();
    let mut handlers = HashMap::new();
    let mut bindings = Vec::new();
    let mut two_way = Vec::new();
    let Ok(document) = ferro_tela::parse(design) else {
        return (tags, handlers, bindings, two_way);
    };
    let mut elements = vec![&document.root];
    elements.extend(document.descendants());
    for (index, element) in elements.into_iter().enumerate() {
        let control = if index == 0 {
            String::new()
        } else {
            match element.control_name() {
                Some(name) => name.value.clone(),
                None => continue,
            }
        };
        if !control.is_empty() {
            tags.insert(control.clone(), element.name.text.clone());
        }
        for attribute in &element.attributes {
            let name = attribute.name.text.as_str();
            let value = attribute.value.trim();
            if name.starts_with("Ao") && !value.is_empty() {
                handlers
                    .entry(value.to_owned())
                    .or_insert_with(|| (control.clone(), name.to_owned()));
                bindings.push((control.clone(), name.to_owned(), value.to_owned()));
            }
            if !control.is_empty()
                && matches!(name, "Texto" | "Valor" | "Marcado")
                && let Some(path) = value
                    .strip_prefix("{dados.")
                    .and_then(|rest| rest.strip_suffix('}'))
                    .filter(|path| {
                        path.chars()
                            .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
                    })
            {
                two_way.push((
                    path.split('.').map(str::to_owned).collect(),
                    control.clone(),
                ));
            }
        }
    }
    (tags, handlers, bindings, two_way)
}

fn field_at<'a>(json: &'a Json, path: &[String]) -> Option<&'a Json> {
    path.iter().try_fold(json, |value, key| value.get(key))
}

/// Leva para a VM o que o usuário mudou na janela desde o último retrato.
fn sync_inputs(screen: &mut Screen) {
    let read = |ui: &ComponentInstance, control: &str, field: &str| {
        ui.get_property(&slint_name(&format!("{control}-{field}")))
            .ok()
            .map(|value| to_json(&value))
    };
    let mut inputs: Vec<(String, Json)> = Vec::new();
    if let Some(controls) = screen.last["controles"].as_object() {
        for (control, fields) in controls {
            let Some(tag) = screen.tags.get(control) else {
                continue;
            };
            let changed = |field: &str| match (read(&screen.ui, control, field), fields.get(field))
            {
                (Some(now), Some(before)) => !same(&now, before),
                _ => false,
            };
            let current = |field: &str| read(&screen.ui, control, field).unwrap_or(Json::Null);
            let value = match tag.as_str() {
                "CaixaTexto" if changed("texto") => Some(current("texto")),
                "Deslizante" | "CaixaNumero" if changed("valor") => Some(current("valor")),
                "CaixaSelecao" | "Interruptor" | "BotaoOpcao" if changed("marcado") => {
                    Some(current("marcado"))
                }
                "Lista" | "Combo" | "Tabela" if changed("selecionado") => {
                    Some(current("selecionado"))
                }
                "Abas" if changed("aba_atual") => Some(current("aba_atual")),
                "SeletorData" if changed("ano") || changed("mes") || changed("dia") => {
                    Some(json!(format!(
                        "{:04}-{:02}-{:02}",
                        current("ano").as_i64().unwrap_or(2000),
                        current("mes").as_i64().unwrap_or(1),
                        current("dia").as_i64().unwrap_or(1)
                    )))
                }
                "SeletorHora" if changed("hora") || changed("minuto") => Some(json!(format!(
                    "{:02}:{:02}",
                    current("hora").as_i64().unwrap_or(0),
                    current("minuto").as_i64().unwrap_or(0)
                ))),
                _ => None,
            };
            if let Some(value) = value {
                inputs.push((control.clone(), value));
            }
        }
    }
    // Controles ligados a `dados` mudam o `dados` do Slint, não a propriedade deles.
    if !screen.two_way.is_empty()
        && let Ok(data) = screen.ui.get_property("dados")
    {
        let data = to_json(&data);
        for (path, control) in &screen.two_way {
            if let (Some(now), before) =
                (field_at(&data, path), field_at(&screen.last["dados"], path))
                && before.is_none_or(|before| !same(now, before))
            {
                inputs.push((control.clone(), now.clone()));
            }
        }
    }
    for (control, value) in inputs {
        let event = ScreenEvent {
            control,
            event: String::new(),
            value: Some(value),
        };
        if let Ok(step) = screen.run.dispatch(&event) {
            screen.last = step.snapshot;
        }
    }
}

/// Um callback do Slint: o handler da tela, depois de levar as entradas à VM.
fn handle_event(screens: &Shared, index: usize, handler: &str) {
    // Mudanças feitas por nós mesmos (ao desenhar) não são do usuário.
    let Ok(mut all) = screens.try_borrow_mut() else {
        return;
    };
    let Some(screen) = all.get_mut(index).filter(|s| !s.closed && !s.blocked) else {
        return;
    };
    sync_inputs(screen);
    let Some((control, event)) = screen.handlers.get(handler).cloned() else {
        return;
    };
    let step = match screen.run.dispatch(&ScreenEvent {
        control,
        event,
        value: None,
    }) {
        Ok(step) => step,
        Err(error) => {
            eprintln!("{error}");
            render(&screen.ui, &screen.window, &screen.tags, &screen.last);
            return;
        }
    };
    print_output(&step.output);
    render(&screen.ui, &screen.window, &screen.tags, &step.snapshot);
    screen.last = step.snapshot.clone();
    drop(all);
    after_step(screens, index, &step);
}

/// Atende `Telas.abrir` e `Telas.concluir`/`Telas.fechar` de um passo.
fn after_step(screens: &Shared, index: usize, step: &ScreenStep) {
    if let Some(open) = &step.open {
        if let Err(error) = open_child(screens, index, open) {
            eprintln!("{error}");
        }
    } else if let Some(accept) = step.close {
        close_screen(screens, index, accept);
    }
}

fn open_child(screens: &Shared, parent: usize, open: &ScreenOpen) -> Result<(), String> {
    let title = screens.borrow()[parent].window.clone();
    let dir = PROJECT_DIR.with(|dir| dir.borrow().clone());
    let (design_path, design, code) = read_screen(&dir, &open.screen)?;
    let linked = PROGRAMA.with(|programa| {
        programa
            .borrow()
            .as_ref()
            .map(|programa| link_screen(programa, &design_path, &design))
            .transpose()
    })?;
    let (mut run, step) = {
        let all = screens.borrow();
        let parent = &all[parent].run;
        match &linked {
            Some(program) => {
                parent.open_analyzed(open, &design, program, host_factory(title.clone()))
            }
            None => parent.open(open, &design, &code),
        }
        .map_err(|error| error.to_string())?
    };
    if linked.is_none() {
        run.set_host(host_factory(title));
    }
    screens.borrow_mut()[parent].blocked = true;
    show_screen(
        screens,
        run,
        &design_path,
        &design,
        &code,
        step,
        Some((parent, open.clone())),
        linked.as_ref(),
    )?;
    Ok(())
}

thread_local! {
    static PROJECT_DIR: RefCell<PathBuf> = const { RefCell::new(PathBuf::new()) };
    static PROGRAMA: RefCell<Option<Programa>> = const { RefCell::new(None) };
}

fn link_screen(
    programa: &Programa,
    path: &Path,
    design: &str,
) -> Result<ferro_hir::Program, String> {
    analyze_programa_screen(programa, path, design)
        .map(|analyzed| analyzed.program)
        .map_err(|errors| {
            format!(
                "{}: {}",
                path.display(),
                errors
                    .into_iter()
                    .map(|error| error.message)
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        })
}

fn close_screen(screens: &Shared, index: usize, accept: bool) {
    let (opener, answer, last_window) = {
        let mut all = screens.borrow_mut();
        let Some(screen) = all.get_mut(index).filter(|s| !s.closed) else {
            return;
        };
        screen.closed = true;
        let _ = screen.ui.hide();
        let answer = if accept { screen.run.data() } else { None };
        let opener = screen.opener.take();
        let last_window = all.iter().all(|s| s.closed);
        (opener, answer, last_window)
    };
    if last_window {
        let _ = slint_interpreter::quit_event_loop();
        return;
    }
    let Some((parent, open)) = opener else {
        // A janela principal fechou: o app termina com ela.
        let _ = slint_interpreter::quit_event_loop();
        return;
    };
    let step = {
        let mut all = screens.borrow_mut();
        let Some(screen) = all.get_mut(parent).filter(|s| !s.closed) else {
            return;
        };
        screen.blocked = false;
        match screen.run.resume(&open, answer) {
            Ok(step) => {
                print_output(&step.output);
                render(&screen.ui, &screen.window, &screen.tags, &step.snapshot);
                screen.last = step.snapshot.clone();
                step
            }
            Err(error) => {
                eprintln!("{error}");
                return;
            }
        }
    };
    after_step(screens, parent, &step);
}

#[allow(clippy::too_many_arguments)]
fn show_screen(
    screens: &Shared,
    run: ScreenRun,
    design_path: &Path,
    design: &str,
    code: &str,
    step: ScreenStep,
    opener: Option<(usize, ScreenOpen)>,
    linked: Option<&ferro_hir::Program>,
) -> Result<usize, String> {
    let definition = match linked {
        Some(program) => compile_slint(
            design_path,
            ferro_rust::screen_slint_analyzed(design, program)?.slint,
        )?,
        None => compile_screen(design_path, design, code)?,
    };
    let ui = definition.create().map_err(|error| error.to_string())?;
    let window = ferro_tela::parse(design)
        .ok()
        .and_then(|document| document.root.control_name().map(|name| name.value.clone()))
        .unwrap_or_default();
    let (tags, handlers, bindings, two_way) = screen_maps(design);
    let index = screens.borrow().len();
    for callback in definition.callbacks() {
        let shared = Rc::clone(screens);
        let handler = callback.clone();
        let _ = ui.set_callback(&callback, move |_| {
            handle_event(&shared, index, &handler);
            Value::Void
        });
    }
    let shared = Rc::clone(screens);
    ui.window().on_close_requested(move || {
        close_screen(&shared, index, false);
        CloseRequestResponse::HideWindow
    });
    render(&ui, &window, &tags, &step.snapshot);
    print_output(&step.output);
    ui.show().map_err(|error| error.to_string())?;
    screens.borrow_mut().push(Screen {
        window,
        ui,
        run,
        last: step.snapshot.clone(),
        tags,
        handlers,
        bindings,
        two_way,
        opener,
        blocked: false,
        closed: false,
    });
    after_step(screens, index, &step);
    Ok(index)
}

/// Roda o app do projeto em `dir`: abre a `JanelaInicial` e espera as janelas
/// fecharem. `files_dir` é a base do `Arquivos` (a pasta do executável, no app
/// gerado; a do projeto, na IDE).
pub fn run(dir: &Path, files_dir: &Path) -> Result<(), String> {
    run_screen(dir, None, files_dir)
}

/// Como [`run`], abrindo `screen` no lugar da `JanelaInicial` (o Executar da
/// IDE roda a tela aberta no editor).
pub fn run_screen(dir: &Path, screen: Option<&str>, files_dir: &Path) -> Result<(), String> {
    let project = load_project(dir)?;
    run_project_screen(&project, screen, files_dir)
}

/// Executa o `.projeto` indicado (sem escolher outro manifesto da pasta).
pub fn run_manifest(path: &Path) -> Result<(), String> {
    let project = load_manifest(path)?;
    let Some(game) = &project.game else {
        return run_project_screen(&project, None, &project.dir);
    };
    let entry = project.dir.join(&game.entry);
    let source = std::fs::read_to_string(&entry)
        .map_err(|error| format!("Não foi possível ler {}: {error}", entry.display()))?;
    let module = crate::compile(&game.entry, &source)?;
    crate::programa::Game {
        module,
        window: game.window.clone(),
        sources: [(ferro_hir::SourceId::default(), (game.entry.clone(), source))].into(),
        programa_arquivos: None,
    }
    .run(project.dir.clone(), project.dir)
}

fn run_project_screen(
    project: &Project,
    screen: Option<&str>,
    files_dir: &Path,
) -> Result<(), String> {
    let dir = &project.dir;
    PROJECT_DIR.with(|cell| *cell.borrow_mut() = dir.clone());
    let start = screen.unwrap_or(&project.start);
    let (design_path, design, code) = read_screen(dir, start)?;
    let (mut run, step) = ScreenRun::start(&design, &code).map_err(|error| error.to_string())?;
    run.set_project(project.permissions.clone(), Some(files_dir.to_path_buf()));
    run.set_host(host_factory(project.name.clone()));
    let screens: Shared = Rc::new(RefCell::new(Vec::new()));
    show_screen(
        &screens,
        run,
        &design_path,
        &design,
        &code,
        step,
        None,
        None,
    )?;
    slint_interpreter::run_event_loop().map_err(|error| format!("A janela não abriu: {error}"))
}

pub(crate) fn start_programa_screen(
    programa: &Programa,
    path: &Path,
    design: &str,
    files_dir: &Path,
    host: ferro_service::ScreenHostFactory,
) -> Result<(ScreenRun, ScreenStep, ferro_hir::Program), String> {
    let linked = link_screen(programa, path, design)?;
    let (run, step) = ScreenRun::start_analyzed(
        design,
        &linked,
        programa.initial_project().manifest.permissions.clone(),
        files_dir.to_path_buf(),
        programa.root.clone(),
        host,
    )
    .map_err(|error| error.to_string())?;
    Ok((run, step, linked))
}

pub(crate) fn run_programa_screen(
    programa: Programa,
    dir: &Path,
    files_dir: &Path,
) -> Result<(), String> {
    let manifest = &programa.initial_project().manifest;
    let (path, design, code) = read_screen(dir, &manifest.start_window)?;
    let (run, step, linked) = start_programa_screen(
        &programa,
        &path,
        &design,
        files_dir,
        host_factory(manifest.name.clone()),
    )?;
    PROJECT_DIR.with(|cell| *cell.borrow_mut() = dir.to_path_buf());
    PROGRAMA.with(|cell| *cell.borrow_mut() = Some(programa));
    let screens: Shared = Rc::new(RefCell::new(Vec::new()));
    let result = show_screen(
        &screens,
        run,
        &path,
        &design,
        &code,
        step,
        None,
        Some(&linked),
    )
    .and_then(|_| {
        slint_interpreter::run_event_loop().map_err(|error| format!("A janela não abriu: {error}"))
    });
    PROGRAMA.with(|cell| cell.borrow_mut().take());
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programa_package_preserves_hidden_nested_root_boundary_and_declared_asset() {
        let root = crate::programa::tests::fixture();
        let dir = root.path();
        let nested = dir.join("Telas/App/Interno");
        std::fs::create_dir_all(nested.join(".imagens")).unwrap();
        std::fs::write(nested.join(".interno.programa"), r#"<Programa Nome="Interno" Formato="1" ProjetoInicial="Interno"><Projeto Nome="Interno" Caminho="interno.projeto" /></Programa>"#).unwrap();
        std::fs::write(nested.join("interno.projeto"), r#"<Projeto Nome="Interno" Tipo="Jogo" Entrada="principal.fer"><Janela Titulo="Interno" Largura="640" Altura="480" Fps="60" /></Projeto>"#).unwrap();
        std::fs::write(nested.join("principal.fer"), "funcao inicio() {}").unwrap();
        std::fs::copy(
            dir.join("Bibliotecas/Arte/recursos/jogador.gif"),
            nested.join(".imagens/jogador.gif"),
        )
        .unwrap();
        std::fs::write(dir.join("Telas/App/Principal.design"), r#"<Janela Nome="Principal" Titulo="Teste" Largura="640" Altura="480" AoAbrir="abrir">
            <Imagem Nome="foto" Arquivo="Interno/.imagens/jogador.gif" X="0" Y="0" Largura="20" Altura="20" />
        </Janela>"#).unwrap();

        let sources_at = |root: &Path| {
            let programa = ferro_service::programa::load_programa(root).unwrap();
            programa
                .sources
                .iter()
                .map(|source| {
                    (
                        source.project.clone(),
                        source
                            .path
                            .strip_prefix(&programa.root)
                            .unwrap()
                            .to_path_buf(),
                    )
                })
                .collect::<BTreeSet<_>>()
        };
        let original = sources_at(dir);
        assert!(
            !original
                .iter()
                .any(|(_, source)| source.ends_with("Interno/principal.fer"))
        );
        let package = project_package(dir).unwrap();
        let staged = tempfile::tempdir().unwrap();
        package.write_to(staged.path()).unwrap();
        assert!(
            staged
                .path()
                .join("Telas/App/Interno/.imagens/jogador.gif")
                .is_file()
        );
        assert_eq!(sources_at(staged.path()), original);
    }

    #[test]
    fn programa_package_public_check_accepts_a_programa_root() {
        let root = crate::programa::tests::fixture();
        check_project(root.path()).unwrap();
        let package = project_package(root.path()).unwrap();
        assert!(package.is_programa());
    }

    #[test]
    fn programa_package_preserves_declared_paths_but_not_build_or_hidden_files() {
        let root = crate::programa::tests::fixture();
        let dir = root.path();
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::rename(dir.join("Bibliotecas/Arte"), dir.join("target/Arte")).unwrap();
        let manifest = dir.join("app.programa");
        let text = std::fs::read_to_string(&manifest)
            .unwrap()
            .replace("Bibliotecas/Arte", "target/Arte");
        std::fs::write(manifest, text).unwrap();
        let library = dir.join("target/Arte/sprites.projeto");
        let text = std::fs::read_to_string(&library)
            .unwrap()
            .replace("recursos/jogador.gif", ".imagens/jogador.gif");
        std::fs::write(library, text).unwrap();
        std::fs::rename(
            dir.join("target/Arte/recursos"),
            dir.join("target/Arte/.imagens"),
        )
        .unwrap();
        std::fs::create_dir_all(dir.join("Telas/App/.imagens")).unwrap();
        std::fs::copy(
            dir.join("target/Arte/.imagens/jogador.gif"),
            dir.join("Telas/App/.imagens/jogador.gif"),
        )
        .unwrap();
        std::fs::write(
            dir.join("Telas/App/Principal.design"),
            r#"<Janela Nome="Principal" Titulo="Teste" Largura="640" Altura="480">
                <Imagem Nome="foto" Arquivo=".imagens/jogador.gif" X="0" Y="0" Largura="20" Altura="20" />
            </Janela>"#,
        ).unwrap();
        let unrelated = [
            ".git/config",
            ".privado",
            "target/artefato",
            "Telas/App/dist/log",
            "Regras/.cache/ignorar.fer",
            "target/Arte/arquivo-particular",
        ];
        for relative in unrelated {
            let path = dir.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "não empacotar").unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join(".privado"), dir.join("link")).unwrap();
        let package = project_package(dir).unwrap();
        let names: Vec<_> = package
            .files
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert!(names.contains(&"target/Arte/sprites.projeto"));
        assert!(names.contains(&"target/Arte/.imagens/jogador.gif"));
        assert!(names.contains(&"Telas/App/.imagens/jogador.gif"));
        assert!(
            unrelated
                .into_iter()
                .chain(["link"])
                .all(|p| !names.contains(&p)),
            "{names:?}"
        );
        let copy = tempfile::tempdir().unwrap();
        package.write_to(copy.path()).unwrap();
        crate::programa::check(&copy.path().join("app.programa")).unwrap();
    }

    #[test]
    fn programa_package_starts_with_the_root_manifest() {
        let root = crate::programa::tests::fixture();
        let package = project_package(root.path()).unwrap();
        assert_eq!(package.files[0].0, "app.programa");
        assert!(package.is_programa());
        assert!(package.is_window_app());
        assert!(
            package
                .files
                .iter()
                .any(|(path, _)| path == "Jogos/Demo/jogo.projeto")
        );
    }

    fn example(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ferro-projeto/assets/exemplos")
            .join(name)
    }

    #[test]
    fn os_exemplos_compilam_para_o_slint() {
        for name in ["contador", "estudos"] {
            let dir = example(name);
            for design_path in designs_in(&dir) {
                let design = std::fs::read_to_string(&design_path).unwrap();
                let code =
                    std::fs::read_to_string(design_path.with_extension("fer")).unwrap_or_default();
                compile_screen(&design_path, &design, &code)
                    .unwrap_or_else(|error| panic!("{}: {error}", design_path.display()));
            }
        }
    }

    #[test]
    fn clicar_chama_o_handler_na_vm_e_redesenha() {
        // Sem janela de verdade: no macOS, só a thread principal pode criar uma.
        i_slint_backend_testing::init_no_event_loop();
        let dir = example("contador");
        let (design_path, design, code) = read_screen(&dir, "JanelaPrincipal").unwrap();
        let definition = compile_screen(&design_path, &design, &code).unwrap();
        let ui = definition.create().unwrap();
        let (run, step) = ScreenRun::start(&design, &code).unwrap();
        let (tags, handlers, bindings, two_way) = screen_maps(&design);
        render(&ui, "JanelaPrincipal", &tags, &step.snapshot);
        let screens: Shared = Rc::new(RefCell::new(vec![Screen {
            window: "JanelaPrincipal".into(),
            ui: ui.clone_strong(),
            run,
            last: step.snapshot,
            tags,
            handlers,
            bindings,
            two_way,
            opener: None,
            blocked: false,
            closed: false,
        }]));
        let handler = definition
            .callbacks()
            .next()
            .expect("o contador tem um botão");
        for _ in 0..3 {
            handle_event(&screens, 0, &handler);
        }
        let data = to_json(&ui.get_property("dados").unwrap());
        assert_eq!(data["contagem"], json!(3));
    }

    /// O cenário de paridade do Diário de Estudos (`cenario.txt`, o mesmo que a
    /// VM e o Rust exportado rodam), agora pela ponte Slint: cliques, texto
    /// digitado, abas, `Telas.abrir` e `Telas.concluir`.
    #[test]
    fn cenario_do_diario_de_estudos_pela_ponte_slint() {
        i_slint_backend_testing::init_no_event_loop();
        let dir = std::env::temp_dir().join(format!("ferro-estudos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy_dir(&example("estudos"), &dir);
        std::fs::write(
            dir.join("Estudos.projeto"),
            "<Projeto Nome=\"Estudos\" Versao=\"0.1.0\" JanelaInicial=\"JanelaPrincipal\" />\n",
        )
        .unwrap();
        PROJECT_DIR.with(|cell| *cell.borrow_mut() = dir.clone());
        let screens: Shared = Rc::new(RefCell::new(Vec::new()));
        let scenario = std::fs::read_to_string(dir.join("cenario.txt")).unwrap();
        let find = |name: &str| {
            screens
                .borrow()
                .iter()
                .position(|screen| screen.window == name && !screen.closed)
        };
        for (number, line) in scenario.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let words: Vec<&str> = line.splitn(4, ' ').collect();
            let at = |name: &str| {
                find(name)
                    .unwrap_or_else(|| panic!("linha {}: `{name}` não está aberta", number + 1))
            };
            match words[0] {
                "inicio" => {
                    let (design_path, design, code) = read_screen(&dir, words[1]).unwrap();
                    let (run, step) = ScreenRun::start(&design, &code).unwrap();
                    show_screen(
                        &screens,
                        run,
                        &design_path,
                        &design,
                        &code,
                        step,
                        None,
                        None,
                    )
                    .unwrap();
                }
                "clicar" => {
                    let index = at(words[1]);
                    let handler = screens.borrow()[index]
                        .bindings
                        .iter()
                        .find(|(control, event, _)| control == words[2] && event == "AoClicar")
                        .map(|(_, _, handler)| handler.clone())
                        .unwrap_or_else(|| {
                            panic!("linha {}: `{}` não tem AoClicar", number + 1, words[2])
                        });
                    handle_event(&screens, index, &handler);
                }
                "digitar" => {
                    let index = at(words[1]);
                    let all = screens.borrow();
                    let screen = &all[index];
                    let text = Value::String(words[3].into());
                    // Num campo ligado a `{dados.x}`, digitar muda o `dados` (é o `<=>` do Slint).
                    if let Some((path, _)) = screen
                        .two_way
                        .iter()
                        .find(|(_, control)| control == words[2])
                    {
                        let mut data = to_json(&screen.ui.get_property("dados").unwrap());
                        let mut slot = &mut data;
                        for key in path {
                            slot = &mut slot[key.as_str()];
                        }
                        *slot = json!(words[3]);
                        screen.ui.set_property("dados", to_slint(&data)).unwrap();
                    } else {
                        screen
                            .ui
                            .set_property(&slint_name(&format!("{}-texto", words[2])), text)
                            .unwrap();
                    }
                }
                "aba" => {
                    let index = at(words[1]);
                    let all = screens.borrow();
                    let position: f64 = words[3].parse().unwrap();
                    all[index]
                        .ui
                        .set_property(
                            &slint_name(&format!("{}-aba-atual", words[2])),
                            Value::Number(position),
                        )
                        .unwrap();
                }
                "confere" => {
                    let index = at(words[1]);
                    let all = screens.borrow();
                    let (control, field) = words[2].split_once('.').unwrap();
                    let value = to_json(
                        &all[index]
                            .ui
                            .get_property(&slint_name(&format!("{control}-{field}")))
                            .unwrap(),
                    );
                    let shown = match value {
                        Json::Bool(true) => "verdadeiro".to_owned(),
                        Json::Bool(false) => "falso".to_owned(),
                        Json::String(text) => text,
                        other => other.to_string(),
                    };
                    assert_eq!(shown, words[3], "linha {}: {line}", number + 1);
                }
                "aberta" => assert!(find(words[1]).is_some(), "linha {}: {line}", number + 1),
                "fechada" => assert!(find(words[1]).is_none(), "linha {}: {line}", number + 1),
                other => panic!("passo desconhecido: {other}"),
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                copy_dir(&path, &to.join(entry.file_name()));
            } else {
                std::fs::copy(&path, to.join(entry.file_name())).unwrap();
            }
        }
    }

    #[test]
    fn o_pacote_do_projeto_comeca_pelo_projeto_e_deixa_dist_de_fora() {
        let dir = std::env::temp_dir().join(format!("ferro-pacote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy_dir(&example("contador"), &dir);
        std::fs::write(
            dir.join("Contador.projeto"),
            "<Projeto Nome=\"Contador\" Versao=\"1.0.0\" JanelaInicial=\"JanelaPrincipal\" />\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.join("dist")).unwrap();
        std::fs::write(dir.join("dist/velho"), "x").unwrap();
        let package = project_package(&dir).unwrap();
        assert!(package.is_window_app());
        let paths: Vec<&str> = package
            .files
            .iter()
            .map(|(path, _)| path.as_str())
            .collect();
        assert_eq!(
            paths,
            [
                "Contador.projeto",
                "JanelaPrincipal.design",
                "JanelaPrincipal.fer"
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn projeto_de_jogo_confere_a_entrada_e_empacota_os_recursos() {
        let dir = std::env::temp_dir().join(format!("ferro-pacote-jogo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("recursos/sons")).unwrap();
        std::fs::write(
            dir.join("meu-jogo.projeto"),
            "<Projeto Tipo=\"Jogo\" Nome=\"Meu Jogo\" Versao=\"0.1.0\" Entrada=\"principal.fer\" Formato=\"1\">\n\
             <Janela Titulo=\"Meu Jogo\" Largura=\"800\" Altura=\"600\" Fps=\"60\" />\n</Projeto>\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("principal.fer"),
            "funcao inicio() {\n    Graficos.iniciar_modo_grafico(verdadeiro);\n    Graficos.renderizar();\n}\n",
        )
        .unwrap();
        std::fs::write(dir.join("recursos/sons/bip.wav"), b"RIFF").unwrap();

        let project = load_project(&dir).unwrap();
        let game = project.game.as_ref().expect("é um jogo");
        assert_eq!(game.entry, "principal.fer");
        check_project(&dir).unwrap();

        let package = project_package(&dir).unwrap();
        assert!(package.is_window_app());
        let paths: Vec<&str> = package.files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(paths[0], "meu-jogo.projeto");
        assert!(paths.contains(&"principal.fer"));
        assert!(paths.contains(&"recursos/sons/bip.wav"), "{paths:?}");

        // Uma entrada com biblioteca de tela não vira executável de jogo.
        std::fs::write(
            dir.join("principal.fer"),
            "funcao inicio() {\n    Dialogo.mensagem(\"oi\");\n}\n",
        )
        .unwrap();
        assert!(check_project(&dir).unwrap_err().contains("Dialogo"));
        std::fs::remove_file(dir.join("principal.fer")).unwrap();
        assert!(check_project(&dir).unwrap_err().contains("principal.fer"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn programa_de_jogo_vira_app_com_todos_os_projetos() {
        let dir =
            std::env::temp_dir().join(format!("ferro-pacote-programa-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let template = ferro_projeto::project::game_template("Meu Jogo").unwrap();
        for folder in &template.directories {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        for file in &template.files {
            std::fs::write(dir.join(&file.path), &file.content).unwrap();
        }
        for asset in &template.assets {
            std::fs::write(dir.join(&asset.path), asset.content).unwrap();
        }
        let programa = check_programa(&dir).unwrap();
        assert_eq!(programa.name, "Meu Jogo");
        let package = programa_package(&dir).unwrap();
        assert!(package.is_window_app());
        let paths: Vec<&str> = package.files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(paths[0], "meu-jogo.programa");
        for path in [
            "Jogo/jogo.projeto",
            "Jogo/principal.fer",
            "Regras/regras.fer",
            "Sprites/recursos/sprites/nave_azul.png",
        ] {
            assert!(paths.contains(&path), "{path} em {paths:?}");
        }

        // Um jogo de partida que usa biblioteca de tela não vira app.
        std::fs::write(
            dir.join("Jogo/principal.fer"),
            "funcao inicio() {\n    Dialogo.mensagem(\"oi\");\n}\n",
        )
        .unwrap();
        assert!(check_programa(&dir).unwrap_err().contains("Dialogo"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn json_e_slint_ida_e_volta() {
        let value = json!({"nome": "Ana", "idade": 16, "notas": [7.5, 8], "ativo": true, "data_nascimento": "2008"});
        assert!(same(&to_json(&to_slint(&value)), &value));
    }
}
