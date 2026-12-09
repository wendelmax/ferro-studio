//! Comandos e estado de execução (VM educacional, Rust/Cargo) e depuração.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use ferro_service::{
    DebugInfo, DiagnosticInfo, FileFilter, RunHandle, RunObserver, RunOptions, RunOutcome,
};
use tauri_plugin_dialog::DialogExt;

use crate::{graphics, workspace};

#[derive(Default)]
pub struct Runs {
    next_id: AtomicU32,
    current: Mutex<Option<(u32, RunHandle)>>,
    rust_source_cancellations: Mutex<HashMap<u32, Arc<AtomicBool>>>,
    ferro_rs_input_senders: Mutex<HashMap<u32, mpsc::Sender<String>>>,
    ferro_rs_input_receivers: Mutex<HashMap<u32, mpsc::Receiver<String>>>,
}

impl Runs {
    fn register_rust_source(&self) -> Result<u32, String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        let mut cancellations = self
            .rust_source_cancellations
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        match cancellations.entry(id) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(Arc::new(AtomicBool::new(false)));
            }
            std::collections::hash_map::Entry::Occupied(_) => {
                return Err("Já existe uma execução Rust com este identificador.".into());
            }
        }
        Ok(id)
    }

    fn register_ferro_rs(&self) -> Result<u32, String> {
        let id = self.register_rust_source()?;
        let (sender, receiver) = mpsc::channel();
        self.ferro_rs_input_senders
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .insert(id, sender);
        self.ferro_rs_input_receivers
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .insert(id, receiver);
        Ok(id)
    }

    fn request_stop(&self, id: u32) -> bool {
        {
            let current = self
                .current
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            if let Some((current_id, handle)) = current.as_ref()
                && *current_id == id
            {
                handle.stop();
                return true;
            }
        }
        let cancellations = self
            .rust_source_cancellations
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some(cancel) = cancellations.get(&id) {
            cancel.store(true, Ordering::Release);
            true
        } else {
            false
        }
    }

    pub(crate) fn with_current(&self, id: u32, action: impl FnOnce(&RunHandle)) {
        let current = self.current.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((current_id, handle)) = current.as_ref()
            && *current_id == id
        {
            action(handle);
        }
    }

    pub(crate) fn with_current_result(
        &self,
        id: u32,
        action: impl FnOnce(&RunHandle) -> Result<(), String>,
    ) -> Result<(), String> {
        let current = self.current.lock().unwrap_or_else(|e| e.into_inner());
        let Some((current_id, handle)) =
            current.as_ref().filter(|(current_id, _)| *current_id == id)
        else {
            return Err("A execução do depurador não está mais ativa.".to_owned());
        };
        let _ = current_id;
        action(handle)
    }
}

#[derive(Clone, Serialize)]
struct OutputEvent<'a> {
    id: u32,
    text: &'a str,
}

#[derive(Clone, Serialize)]
struct IdEvent {
    id: u32,
}

#[derive(Clone, Serialize)]
struct InputEvent {
    id: u32,
    expected: String,
}

#[derive(Clone, Serialize)]
struct FinishedEvent {
    id: u32,
    outcome: RunOutcome,
}

#[derive(Clone, Serialize)]
struct PausedEvent {
    id: u32,
    info: DebugInfo,
}

struct EventSink {
    app: AppHandle,
    id: u32,
}

impl RunObserver for EventSink {
    fn output(&self, text: &str) {
        let _ = self
            .app
            .emit("run:output", OutputEvent { id: self.id, text });
    }

    fn clear(&self) {
        let _ = self.app.emit("run:clear", IdEvent { id: self.id });
    }

    fn input_requested(&self, expected: &'static str) {
        let _ = self.app.emit(
            "run:input",
            InputEvent {
                id: self.id,
                expected: expected.to_owned(),
            },
        );
    }

    fn select_file(&self, filters: &[FileFilter], accept_all: bool) -> Option<String> {
        let mut dialog = self.app.dialog().file().set_title("Selecionar arquivo");
        for filter in filters {
            let extensions: Vec<&str> = filter.extensions.iter().map(String::as_str).collect();
            dialog = dialog.add_filter(&filter.description, &extensions);
        }
        if accept_all {
            dialog = dialog.add_filter("Todos os arquivos", &["*"]);
        }
        // Chamado da thread da VM, nunca da thread principal.
        dialog
            .blocking_pick_file()
            .and_then(|path| path.into_path().ok())
            .map(|path| path.display().to_string())
    }

    fn paused(&self, info: DebugInfo) {
        let _ = self
            .app
            .emit("run:paused", PausedEvent { id: self.id, info });
    }

    fn finished(&self, outcome: RunOutcome) {
        let _ = self.app.emit(
            "run:finished",
            FinishedEvent {
                id: self.id,
                outcome,
            },
        );
    }
}

#[tauri::command]
pub fn rust_toolchain_available() -> bool {
    ferro_service::rust_toolchain_available()
}

#[tauri::command]
pub async fn run_ferro_rs(
    app: AppHandle,
    runs: State<'_, Runs>,
    session: State<'_, workspace::WorkspaceSession>,
    id: u32,
    source: String,
    workspace_id: Option<String>,
    relative_source: Option<String>,
) -> Result<ferro_service::FerroRustRunResult, String> {
    let cancellation = runs
        .rust_source_cancellations
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(&id)
        .cloned()
        .ok_or_else(|| "A execução Ferro não está mais registrada.".to_string())?;
    let receiver = runs
        .ferro_rs_input_receivers
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .remove(&id)
        .ok_or_else(|| "O canal de entrada Ferro não está mais registrado.".to_string())?;
    let input_app = app.clone();
    let output_app = app;
    let session = session.inner().clone();
    let joined = tauri::async_runtime::spawn_blocking(move || {
        check_ferro_rust_context(
            &session,
            workspace_id.as_deref(),
            relative_source.as_deref(),
        )?;
        ferro_service::run_ferro_rs_with_io(
            &source,
            &cancellation,
            |expected| {
                input_app
                    .emit(
                        "run:input",
                        InputEvent {
                            id,
                            expected: expected.to_owned(),
                        },
                    )
                    .map_err(|error| error.to_string())?;
                loop {
                    match receiver.recv_timeout(std::time::Duration::from_millis(50)) {
                        Ok(line) => return Ok(line),
                        Err(mpsc::RecvTimeoutError::Timeout)
                            if !cancellation.load(std::sync::atomic::Ordering::Acquire) => {}
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            return Ok(String::new());
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => {
                            return Err("O canal de entrada Ferro foi encerrado.".into());
                        }
                    }
                }
            },
            |text| {
                let _ = output_app.emit("run:output", OutputEvent { id, text });
            },
        )
        .map_err(|error| error.to_string())
    })
    .await;
    runs.rust_source_cancellations
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .remove(&id);
    runs.ferro_rs_input_senders
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .remove(&id);
    joined.map_err(|error| error.to_string())?
}

pub(crate) fn check_ferro_rust_context(
    session: &workspace::WorkspaceSession,
    workspace_id: Option<&str>,
    relative_source: Option<&str>,
) -> Result<(), String> {
    let (id, relative) = match (workspace_id, relative_source) {
        (None, None) => return Ok(()),
        (Some(id), Some(relative)) => (id, relative),
        _ => return Err("Informe a pasta de trabalho e o caminho da fonte Ferro.".into()),
    };
    let root = session.root(id)?;
    let path = workspace::checked_file(&root, std::path::Path::new(relative), false)?;
    if !path.starts_with(&root) {
        return Err("O arquivo está fora da pasta de trabalho registrada.".into());
    }
    if ferro_formatos::classify_path(&path)
        .is_none_or(|file| file.kind() != ferro_formatos::Kind::Source)
    {
        return Err("A origem da execução deve ser um arquivo .fer.".into());
    }
    let folder = path
        .parent()
        .ok_or("O arquivo Ferro não está numa pasta.")?;
    let game = game_project_of_in(folder, &root)
        .map_err(|error| format!("Não foi possível verificar o projeto Ferro: {error}"))?;
    if game.is_some()
        && let Some(message) = ferro_rust::programa::rust_run_unavailable_message(
            ferro_projeto::project::ProjectKind::Game,
        )
    {
        return Err(message.into());
    }
    Ok(())
}

#[tauri::command]
pub fn register_rust_source_run(runs: State<'_, Runs>) -> Result<u32, String> {
    runs.register_rust_source()
}

#[tauri::command]
pub fn register_ferro_rs_run(runs: State<'_, Runs>) -> Result<u32, String> {
    runs.register_ferro_rs()
}

#[tauri::command]
pub fn cargo_toolchain_available() -> bool {
    ferro_service::cargo_available()
}

#[tauri::command]
pub async fn cargo_test_project(
    runs: State<'_, Runs>,
    workspace: State<'_, workspace::WorkspaceSession>,
    id: u32,
    workspace_id: String,
    relative_source: String,
    confirmed: bool,
) -> Result<ferro_service::CargoProjectTestResult, String> {
    let cancellation = runs
        .rust_source_cancellations
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(&id)
        .cloned()
        .ok_or("A execução Cargo não está mais registrada.")?;
    let workspace = workspace.inner().clone();
    let joined = tauri::async_runtime::spawn_blocking(move || {
        if !confirmed {
            return Err("Executar testes Cargo exige consentimento explícito.".into());
        }
        let project =
            workspace::cargo_project_for_source(&workspace, &workspace_id, &relative_source)?
                .ok_or("Nenhum projeto Cargo foi encontrado para esta fonte.")?;
        ferro_service::test_cargo_project_with_cancel(&project, &cancellation)
            .map_err(|error| error.to_string())
    })
    .await;
    runs.rust_source_cancellations
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .remove(&id);
    joined.map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn programa_run_cargo(
    runs: State<'_, Runs>,
    workspace: State<'_, workspace::WorkspaceSession>,
    id: u32,
    workspace_id: String,
    programa_path: String,
    confirmed: bool,
) -> Result<ferro_service::CargoProjectRunResult, String> {
    let cancellation = runs
        .rust_source_cancellations
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&id)
        .cloned()
        .ok_or("A execução Cargo não está mais registrada.")?;
    let workspace = workspace.inner().clone();
    let joined = tauri::async_runtime::spawn_blocking(move || {
        if !confirmed {
            return Err("Executar o workspace Cargo exige consentimento explícito.".into());
        }
        let programa = workspace.programa_for_cargo(&workspace_id, &programa_path)?;
        let project = programa.initial_project();
        let package_name = ferro_rust::cargo_package_name(&project.manifest.name);
        let target = ferro_service::CargoRunTarget {
            target_name: package_name.clone(),
            package_name,
        };
        let exported =
            ferro_service::programa::export_cargo(&programa).map_err(|e| e.to_string())?;
        let temp = tempfile::Builder::new()
            .prefix("ferro-ide-cargo-")
            .tempdir()
            .map_err(|error| format!("Não foi possível preparar o workspace Cargo: {error}"))?;
        ferro_rust::programa::write_programa_cargo(&exported, temp.path())?;
        ferro_service::run_cargo_project_target_with_args_and_cancel(
            temp.path(),
            Some(&target),
            &[],
            &cancellation,
        )
        .map_err(|error| error.to_string())
    })
    .await;
    runs.rust_source_cancellations
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&id);
    joined.map_err(|error| error.to_string())?
}

/// O projeto de jogo que contém a pasta `folder`: sobe até 6 pastas procurando
/// um `.projeto`; o primeiro encontrado decide. Devolve a pasta do projeto e a
/// janela do manifesto, ou `None` se não for um jogo.
pub(crate) fn game_project_of(folder: &std::path::Path) -> Option<GameProjectLocation> {
    find_game_project(folder.ancestors().take(6)).ok().flatten()
}

type GameProjectLocation = (std::path::PathBuf, ferro_projeto::project::GameWindow);

fn game_project_of_in(
    folder: &std::path::Path,
    workspace: &std::path::Path,
) -> std::io::Result<Option<GameProjectLocation>> {
    find_game_project(
        folder
            .ancestors()
            .take_while(|dir| dir.starts_with(workspace)),
    )
}

fn find_game_project<'a>(
    folders: impl Iterator<Item = &'a std::path::Path>,
) -> std::io::Result<Option<GameProjectLocation>> {
    for dir in folders {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case(ferro_projeto::project::MANIFEST_EXTENSION)
            }) && entry.file_type()?.is_file()
            {
                let source = std::fs::read_to_string(path)?;
                let game = ferro_projeto::project::analyze_manifest(&source)
                    .manifest
                    .and_then(|manifest| manifest.game);
                return Ok(game.map(|game| (dir.to_path_buf(), game.window)));
            }
        }
    }
    Ok(None)
}

/// Executa ou depura Ferro na VM educacional, sem depender de `rustc`.
/// Com `pause_on_start` falso é a execução normal: para apenas nos pontos de
/// parada.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramaVmContext {
    workspace_id: String,
    manifest_path: String,
    relative_source: String,
    #[serde(default)]
    source_overrides: Vec<ProgramaSourceOverride>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramaSourceOverride {
    relative_source: String,
    source: String,
}

#[tauri::command]
// Comando Tauri: os argumentos vêm da IDE e do estado do app.
#[allow(clippy::too_many_arguments)]
pub fn debug_ferro_rs(
    app: AppHandle,
    runs: State<'_, Runs>,
    session: State<'_, workspace::WorkspaceSession>,
    source: String,
    breakpoints: Vec<u32>,
    source_revision: u32,
    conditional_breakpoints: Vec<ConditionalBreakpointInput>,
    pause_on_start: Option<bool>,
    path: Option<String>,
    programa: Option<ProgramaVmContext>,
) -> Result<u32, Vec<DiagnosticInfo>> {
    let id = runs.next_id.fetch_add(1, Ordering::Relaxed) + 1;
    let mut current = runs.current.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, previous)) = current.take() {
        previous.stop();
    }
    let observer: Arc<dyn RunObserver> = Arc::new(EventSink {
        app: app.clone(),
        id,
    });
    let host_observer = Arc::clone(&observer);
    let conditional_breakpoints: Vec<_> = conditional_breakpoints
        .into_iter()
        .map(|breakpoint| ferro_service::ConditionalBreakpoint {
            line: breakpoint.line,
            condition: breakpoint.condition,
        })
        .collect();
    // Num `.programa`, roda o projeto de partida com as bibliotecas ligadas;
    // a raiz do programa é a base de `Arquivos.*` e dos recursos.
    let file = path.as_deref().map(std::path::Path::new);
    let prepared = if let Some(context) = programa {
        let diagnostic = |message| {
            vec![ferro_service::describe_with(
                &ferro_service::LineIndex::new(""),
                &ferro_tela::Diagnostic::error(
                    "programa.run-context",
                    message,
                    ferro_tela::Span::default(),
                ),
                None,
            )]
        };
        let (_, programa) = session
            .programa_for_run(&context.workspace_id, &context.manifest_path)
            .map_err(diagnostic)?;
        if !matches!(
            programa.initial_project().manifest.kind,
            ferro_projeto::project::ProjectKind::Game
                | ferro_projeto::project::ProjectKind::Console
        ) {
            return Err(diagnostic(
                "O projeto de partida não é um jogo nem um aplicativo de console.".into(),
            ));
        }
        let file = workspace::checked_file(
            &programa.root,
            std::path::Path::new(&context.relative_source),
            false,
        )
        .map_err(diagnostic)?;
        let source_overrides = context
            .source_overrides
            .into_iter()
            .map(|override_source| {
                workspace::checked_file(
                    &programa.root,
                    std::path::Path::new(&override_source.relative_source),
                    false,
                )
                .map_err(diagnostic)?;
                Ok((
                    std::path::PathBuf::from(override_source.relative_source),
                    override_source.source,
                ))
            })
            .collect::<Result<Vec<_>, Vec<DiagnosticInfo>>>()?;
        if file
            .extension()
            .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("cena"))
        {
            let prepared = ferro_service::prepare_programa_with_scene_and_sources(
                &programa.root,
                std::path::Path::new(&context.relative_source),
                &source,
                &source_overrides,
            )?
            .ok_or_else(|| diagnostic("A cena não pertence ao programa aberto.".into()))?;
            if !prepared.scene_is_referenced(std::path::Path::new(&context.relative_source)) {
                return Err(diagnostic(
                    "A entrada do jogo não usa a cena aberta; ela não será incluída nesta execução."
                        .into(),
                ));
            }
            Some(prepared)
        } else {
            Some(
                ferro_service::prepare_loaded_programa_with_source_overrides(
                    programa,
                    Some((&file, &source)),
                    &source_overrides,
                )?
                .ok_or_else(|| diagnostic("A fonte não pertence ao programa aberto.".into()))?,
            )
        }
    } else if let Some(file) = file
        && let Some(root) = file.parent().and_then(ferro_service::programa_root_of)
        && let Some(prepared) = ferro_service::prepare_programa(&root, Some((file, &source)))?
        && prepared.runs_initial(file)
    {
        Some(prepared)
    } else {
        None
    };
    if let Some(prepared) = prepared {
        let options = RunOptions {
            pause_on_start: pause_on_start.unwrap_or(true),
            conditional_breakpoints,
            breakpoint_source: Some(source.clone()),
            breakpoint_source_revision: Some(source_revision),
            ..RunOptions::default()
        };
        let handle = ferro_service::start_prepared_programa(
            &prepared,
            &breakpoints,
            options,
            observer,
            move |interrupt| {
                Box::new(graphics::DesktopHost::new(
                    app,
                    id,
                    host_observer,
                    interrupt,
                ))
            },
        )?;
        *current = Some((id, handle));
        return Ok(id);
    }
    // `Arquivos.*` e ativos multimídia ficam confinados à pasta do programa;
    // num projeto de jogo, à pasta do projeto (onde fica `recursos/`), com a
    // janela do `<Janela>` do manifesto.
    let mut working_dir = path
        .as_deref()
        .and_then(|p| std::path::Path::new(p).parent())
        .map(std::path::Path::to_path_buf);
    let game = working_dir.as_deref().and_then(game_project_of);
    let mut game_window = None;
    if let Some((root, window)) = game {
        working_dir = Some(root);
        game_window = Some((window.title, window.width, window.height));
    }
    let options = RunOptions {
        breakpoints,
        pause_on_start: pause_on_start.unwrap_or(true),
        conditional_breakpoints,
        breakpoint_source: Some(source.clone()),
        breakpoint_source_revision: Some(source_revision),
        working_dir,
        game_window,
        ..RunOptions::default()
    };
    let handle =
        ferro_service::start_ferro_rs_with_host(&source, options, observer, move |interrupt| {
            Box::new(graphics::DesktopHost::new(
                app,
                id,
                host_observer,
                interrupt,
            ))
        })?;
    *current = Some((id, handle));
    Ok(id)
}

#[tauri::command]
pub fn send_input(runs: State<'_, Runs>, id: u32, line: String) {
    let mut line = Some(line);
    runs.with_current(id, |handle| {
        handle.send_input(line.take().unwrap_or_default())
    });
    if let Some(line) = line
        && let Some(sender) = runs
            .ferro_rs_input_senders
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .get(&id)
    {
        let _ = sender.send(line);
    }
}

#[tauri::command]
pub fn stop(runs: State<'_, Runs>, id: u32) -> bool {
    runs.request_stop(id)
}

#[tauri::command]
pub fn debug_pause(runs: State<'_, Runs>, id: u32) {
    runs.with_current(id, RunHandle::pause);
}

#[tauri::command]
pub fn debug_continue(runs: State<'_, Runs>, id: u32) {
    runs.with_current(id, RunHandle::continue_run);
}

#[tauri::command]
pub fn debug_step_over(runs: State<'_, Runs>, id: u32) {
    runs.with_current(id, RunHandle::step_over);
}

#[tauri::command]
pub fn debug_step_into(runs: State<'_, Runs>, id: u32) {
    runs.with_current(id, RunHandle::step_into);
}

#[tauri::command]
pub fn debug_step_out(runs: State<'_, Runs>, id: u32) {
    runs.with_current(id, RunHandle::step_out);
}

#[tauri::command]
pub fn debug_set_breakpoints(
    runs: State<'_, Runs>,
    id: u32,
    source: String,
    source_revision: u32,
    lines: Vec<u32>,
    conditional_breakpoints: Vec<ConditionalBreakpointInput>,
) -> Result<(), String> {
    runs.with_current_result(id, |handle| {
        handle.set_breakpoints(&lines, &source);
        let conditions: Vec<_> = conditional_breakpoints
            .into_iter()
            .map(|breakpoint| ferro_service::ConditionalBreakpoint {
                line: breakpoint.line,
                condition: breakpoint.condition,
            })
            .collect();
        handle.set_conditional_breakpoints(&source, source_revision, &conditions)
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConditionalBreakpointInput {
    line: u32,
    condition: String,
}

#[cfg(test)]
mod tests {
    use super::Runs;
    use std::sync::atomic::Ordering;

    #[test]
    fn stop_targets_only_a_registered_rust_run() {
        let runs = Runs::default();
        let id = runs.register_rust_source().expect("id deve ser registrado");

        assert!(!runs.request_stop(id + 1));
        assert!(runs.request_stop(id));
        let cancellations = runs
            .rust_source_cancellations
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        assert!(cancellations[&id].load(Ordering::Acquire));
    }

    #[test]
    fn each_rust_run_gets_a_unique_id_and_stop_acceptance() {
        let runs = Runs::default();
        let first = runs.register_rust_source().unwrap();
        let second = runs.register_rust_source().unwrap();

        assert_ne!(first, second);
        assert!(runs.request_stop(first));
        assert!(!runs.request_stop(u32::MAX));
    }

    #[test]
    fn ferro_rs_run_registers_a_stoppable_input_channel() {
        let runs = Runs::default();
        let id = runs.register_ferro_rs().unwrap();
        let sender = runs
            .ferro_rs_input_senders
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .get(&id)
            .unwrap()
            .clone();
        let receiver = runs
            .ferro_rs_input_receivers
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .remove(&id)
            .unwrap();

        sender.send("42".into()).unwrap();
        assert_eq!(receiver.recv().unwrap(), "42");
        assert!(runs.request_stop(id));
    }
}
