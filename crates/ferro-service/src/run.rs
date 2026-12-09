//! Execução em segundo plano.
//!
//! A VM roda numa thread própria. A saída é acumulada e entregue em lotes
//! (a cada [`FLUSH_INTERVAL`]) por uma segunda thread, para não inundar a
//! ponte com a janela quando o programa escreve num laço apertado. Toda
//! entrega ao observador acontece com o buffer travado, o que mantém a ordem
//! entre saída, `limpa` e pedidos de `leia`.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::Serialize;

use ferro_bytecode::ValueType;
use ferro_hir::{Diagnostic, SourceId, Span};
use ferro_vm::debug::{DebugCommand, DebugControl, PausedInfo};
use ferro_vm::{FileFilter, Host, Io, Vm};

use crate::position::{LineIndex, Position};
use crate::{DiagnosticInfo, describe, describe_with};

/// `(arquivo, texto)` de cada fonte. Um arquivo vazio significa "fonte única
/// sem nome", o caso dos fluxos `.fer` que não passam por um `.programa`.
pub type Sources = BTreeMap<SourceId, (String, String)>;

/// Hash estável do conteúdo usado como revisão de um documento em execução.
pub fn source_revision_hash(source: &str) -> u32 {
    source.as_bytes().iter().fold(0x811c_9dc5u32, |hash, byte| {
        (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    })
}

fn line_span(source: SourceId, index: &LineIndex<'_>, line: u32) -> Span {
    let span = index.line_span(line);
    Span::in_source(source, span.start, span.end)
}

fn source_text(sources: &Sources, source: SourceId) -> &str {
    sources
        .get(&source)
        .map(|(_, text)| text.as_str())
        .unwrap_or("")
}

fn source_file(sources: &Sources, source: SourceId) -> Option<String> {
    sources
        .get(&source)
        .map(|(file, _)| file.clone())
        .filter(|file| !file.is_empty())
}

/// Diagnóstico de uma fonte específica: o índice de linhas e o nome do arquivo
/// vêm do `SourceId` presente no span.
fn describe_in_sources(sources: &Sources, diagnostic: &Diagnostic) -> DiagnosticInfo {
    let source = diagnostic.span.source;
    describe_with(
        &LineIndex::new(source_text(sources, source)),
        diagnostic,
        source_file(sources, source).as_deref(),
    )
}

const FLUSH_INTERVAL: Duration = Duration::from_millis(30);
/// Acima disso o lote é entregue na hora, sem esperar o intervalo.
const MAX_BUFFER: usize = 64 * 1024;
const FERRO_DEBUG_RUNTIME_LIMIT: Duration = Duration::from_secs(3);
const FERRO_DEBUG_OUTPUT_LIMIT: usize = 1_048_576;
const FERRO_DEBUG_STRING_LIMIT: usize = 16 * 1024 * 1024;

/// Variável exposta no inspetor, já com posições para a interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DebugVarInfo {
    pub name: String,
    pub ty: String,
    pub value: String,
    /// `"global"` ou `"local"`.
    pub scope: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DebugFrameInfo {
    pub function: String,
    pub position: Position,
    /// Arquivo da fonte que originou o quadro, quando conhecido.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// Nó HIR e instrução bytecode que originaram a pausa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugMappingInfo {
    pub hir_node: String,
    pub hir_start: Position,
    pub hir_end: Position,
    pub bytecode_offset: u32,
}

/// Estado publicado a cada pausa do depurador.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugInfo {
    pub position: Position,
    /// `true` quando a VM pausou porque uma instrução correspondeu a breakpoint.
    pub breakpoint_hit: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breakpoint_condition_error: Option<String>,
    /// Arquivo da fonte onde a VM parou, quando conhecido.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Da função atual para a de entrada.
    pub stack: Vec<DebugFrameInfo>,
    pub variables: Vec<DebugVarInfo>,
    /// Rótulo HIR da instrução pausada, quando disponível.
    pub mapping: Option<DebugMappingInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionalBreakpoint {
    pub line: u32,
    pub condition: String,
}

/// Recebe os eventos de uma execução. Chamado de outras threads.
pub trait RunObserver: Send + Sync + 'static {
    fn output(&self, text: &str);
    fn clear(&self);
    /// O programa parou num `leia`; `expected` é o nome do tipo esperado.
    fn input_requested(&self, expected: &'static str);
    /// A VM parou num ponto de parada ou comando de passo.
    fn paused(&self, _info: DebugInfo) {}
    fn finished(&self, outcome: RunOutcome);
    /// Diálogo de `Arquivos.selecionar_arquivo`. Bloqueia a thread da VM até
    /// o usuário escolher; `None` quando cancela.
    fn select_file(&self, filters: &[FileFilter], accept_all: bool) -> Option<String> {
        let _ = (filters, accept_all);
        None
    }
}

/// Opções de uma execução.
#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    /// Parâmetros de `funcao inicio(cadeia params[])`.
    pub args: Vec<String>,
    /// Base dos caminhos relativos da biblioteca Arquivos (a pasta do
    /// programa, como no original). `None` usa a pasta atual do processo.
    pub working_dir: Option<std::path::PathBuf>,
    /// Linhas (base 1) com ponto de parada.
    pub breakpoints: Vec<u32>,
    /// Condições vinculadas ao snapshot do documento abaixo.
    pub conditional_breakpoints: Vec<ConditionalBreakpoint>,
    pub breakpoint_source: Option<String>,
    pub breakpoint_source_revision: Option<u32>,
    pub breakpoint_source_id: Option<SourceId>,
    /// Solicita uma pausa antes da primeira instrução.
    pub pause_on_start: bool,
    /// Num projeto de jogo, o título, a largura e a altura da `<Janela>`.
    pub game_window: Option<(String, i32, i32)>,
}

struct ServiceHost {
    observer: Arc<dyn RunObserver>,
}

impl Host for ServiceHost {
    fn select_file(
        &mut self,
        filters: &[FileFilter],
        accept_all: bool,
    ) -> Result<Option<String>, String> {
        Ok(self.observer.select_file(filters, accept_all))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraceFrame {
    pub function: String,
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum RunOutcome {
    Finished,
    Stopped,
    RuntimeLimit {
        reason: RunLimitReason,
    },
    Error {
        message: String,
        start: Position,
        end: Position,
        trace: Vec<TraceFrame>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunLimitReason {
    Time,
    Output,
    StringMemory,
}

#[derive(Clone, Copy)]
struct VmLimits {
    runtime: Option<Duration>,
    output_bytes: usize,
    string_bytes: usize,
}

/// Controle de uma execução em andamento.
pub struct RunHandle {
    input: Sender<Option<String>>,
    interrupt: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    debug: DebugControl,
    sources: Arc<Sources>,
    conditional_source_id: Option<SourceId>,
}

impl RunHandle {
    /// Responde a um `leia`.
    pub fn send_input(&self, line: String) {
        let _ = self.input.send(Some(line));
    }

    /// Interrompe o programa, inclusive se estiver parado no depurador ou
    /// esperando um `leia`.
    pub fn stop(&self) {
        self.debug.stop();
        self.interrupt.store(true, Ordering::Relaxed);
        let _ = self.input.send(None);
    }

    /// Atualiza as linhas com ponto de parada durante a execução (fonte única).
    pub fn set_breakpoints(&self, lines: &[u32], source: &str) {
        let index = LineIndex::new(source);
        self.debug.set_breakpoints(
            lines
                .iter()
                .map(|&line| line_span(SourceId::DEFAULT, &index, line))
                .collect(),
        );
    }

    /// Atualiza condições somente quando o texto e o revision hash ainda
    /// correspondem ao snapshot com que esta execução foi iniciada.
    pub fn set_conditional_breakpoints(
        &self,
        source: &str,
        source_revision: u32,
        breakpoints: &[ConditionalBreakpoint],
    ) -> Result<(), String> {
        let Some(source_id) = self.conditional_source_id.filter(|source_id| {
            self.sources
                .get(source_id)
                .is_some_and(|(_, text)| text == source)
        }) else {
            self.debug.set_conditional_breakpoints(Vec::new());
            return Err("A fonte da execução não está disponível.".to_owned());
        };
        if source_revision != source_revision_hash(source) {
            self.debug.set_conditional_breakpoints(Vec::new());
            return Err(
                "Condição descartada: o documento mudou desde o início da execução.".to_owned(),
            );
        }
        let index = LineIndex::new(source);
        let spans = breakpoints
            .iter()
            .filter(|breakpoint| !breakpoint.condition.trim().is_empty())
            .map(|breakpoint| {
                (
                    line_span(source_id, &index, breakpoint.line),
                    breakpoint.condition.clone(),
                )
            })
            .collect();
        self.debug.set_conditional_breakpoints(spans);
        Ok(())
    }

    /// Atualiza pontos de parada em vários arquivos usando o índice de cada fonte.
    pub fn set_breakpoints_in_sources(&self, breakpoints: &[(SourceId, u32)]) {
        let spans = breakpoints
            .iter()
            .filter_map(|&(source, line)| {
                let (_, text) = self.sources.get(&source)?;
                Some(line_span(source, &LineIndex::new(text), line))
            })
            .collect();
        self.debug.set_breakpoints(spans);
    }

    /// Pede uma pausa na próxima instrução.
    pub fn pause(&self) {
        self.debug.request_pause();
    }

    pub fn continue_run(&self) {
        self.debug.command(DebugCommand::Continue);
    }

    pub fn step_over(&self) {
        self.debug.command(DebugCommand::StepOver);
    }

    pub fn step_into(&self) {
        self.debug.command(DebugCommand::StepInto);
    }

    pub fn step_out(&self) {
        self.debug.command(DebugCommand::StepOut);
    }

    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(|t| t.is_finished())
    }

    /// Espera a execução terminar.
    pub fn join(mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Lower, compila e inicia uma sessão de depuração Ferro na VM.
/// A execução normal do dialeto continua usando o backend Rust (`rustc`).
pub fn start_ferro_rs(
    source: &str,
    options: RunOptions,
    observer: Arc<dyn RunObserver>,
) -> Result<RunHandle, Vec<DiagnosticInfo>> {
    let host_observer = Arc::clone(&observer);
    start_ferro_rs_with_host(source, options, observer, move |_| {
        Box::new(ServiceHost {
            observer: host_observer,
        })
    })
}

/// Variante com host próprio para manter a integração gráfica/arquivos da IDE.
pub fn start_ferro_rs_with_host(
    source: &str,
    options: RunOptions,
    observer: Arc<dyn RunObserver>,
    make_host: impl FnOnce(Arc<AtomicBool>) -> Box<dyn Host> + Send + 'static,
) -> Result<RunHandle, Vec<DiagnosticInfo>> {
    let sources = BTreeMap::from([(SourceId::DEFAULT, (String::new(), source.to_owned()))]);
    let index = LineIndex::new(source);
    let program = ferro_frontend::lower(source).map_err(|diagnostics| {
        diagnostics
            .iter()
            .map(|diagnostic| describe(&index, diagnostic))
            .collect::<Vec<_>>()
    })?;
    start_programa_with_host(&sources, &program, &[], options, observer, make_host)
}

/// Compila e executa um `Program` já montado a partir de várias fontes.
/// Os pontos de parada usam o `SourceId` de cada arquivo; `options.breakpoints`
/// continua valendo como atalho para a fonte padrão.
pub fn start_programa_with_host(
    sources: &Sources,
    program: &ferro_hir::Program,
    breakpoints: &[(SourceId, u32)],
    options: RunOptions,
    observer: Arc<dyn RunObserver>,
    make_host: impl FnOnce(Arc<AtomicBool>) -> Box<dyn Host> + Send + 'static,
) -> Result<RunHandle, Vec<DiagnosticInfo>> {
    start_linked(
        sources,
        program,
        breakpoints,
        options,
        observer,
        make_host,
        None,
    )
}

pub(crate) fn start_confined_programa_with_host(
    sources: &Sources,
    program: &ferro_hir::Program,
    breakpoints: &[(SourceId, u32)],
    options: RunOptions,
    observer: Arc<dyn RunObserver>,
    make_host: impl FnOnce(Arc<AtomicBool>) -> Box<dyn Host> + Send + 'static,
    arquivos: bool,
) -> Result<RunHandle, Vec<DiagnosticInfo>> {
    start_linked(
        sources,
        program,
        breakpoints,
        options,
        observer,
        make_host,
        Some(arquivos),
    )
}

fn start_linked(
    sources: &Sources,
    program: &ferro_hir::Program,
    breakpoints: &[(SourceId, u32)],
    options: RunOptions,
    observer: Arc<dyn RunObserver>,
    make_host: impl FnOnce(Arc<AtomicBool>) -> Box<dyn Host> + Send + 'static,
    confined_arquivos: Option<bool>,
) -> Result<RunHandle, Vec<DiagnosticInfo>> {
    let module = ferro_bytecode::compile_ferro(program).map_err(|error| {
        let diagnostic = Diagnostic::error("ferro.debug-compile", error.message, error.span);
        vec![describe_in_sources(sources, &diagnostic)]
    })?;
    let uses_multimedia = module.natives.iter().any(|native| {
        matches!(
            native.library.as_str(),
            "FerroGraficos" | "FerroTeclado" | "FerroMouse" | "FerroSons"
        )
    });
    let mut all_breakpoints = breakpoints.to_vec();
    all_breakpoints.extend(
        options
            .breakpoints
            .iter()
            .map(|&line| (SourceId::DEFAULT, line)),
    );
    start_module(
        sources,
        &all_breakpoints,
        options,
        observer,
        make_host,
        module,
        Some(VmLimits {
            runtime: (!uses_multimedia).then_some(FERRO_DEBUG_RUNTIME_LIMIT),
            output_bytes: FERRO_DEBUG_OUTPUT_LIMIT,
            string_bytes: FERRO_DEBUG_STRING_LIMIT,
        }),
        confined_arquivos,
    )
}

// Interna: cada argumento é uma parte diferente da execução preparada.
#[allow(clippy::too_many_arguments)]
fn start_module(
    sources: &Sources,
    breakpoints: &[(SourceId, u32)],
    options: RunOptions,
    observer: Arc<dyn RunObserver>,
    make_host: impl FnOnce(Arc<AtomicBool>) -> Box<dyn Host> + Send + 'static,
    module: ferro_bytecode::Module,
    limits: Option<VmLimits>,
    #[cfg_attr(not(feature = "stdlib"), allow(unused_variables))] confined_arquivos: Option<bool>,
) -> Result<RunHandle, Vec<DiagnosticInfo>> {
    let (input_tx, input_rx) = mpsc::channel();
    let interrupt = Arc::new(AtomicBool::new(false));
    let output_limited = Arc::new(AtomicBool::new(false));
    let sources = Arc::new(sources.clone());
    let flag = Arc::clone(&interrupt);
    let function_sources: HashMap<String, SourceId> = module
        .functions
        .iter()
        .map(|function| (function.name.clone(), function.span.source))
        .collect();

    let breakpoints: Vec<Span> = breakpoints
        .iter()
        .filter_map(|&(source, line)| {
            let (_, text) = sources.get(&source)?;
            Some(line_span(source, &LineIndex::new(text), line))
        })
        .collect();
    let conditional_breakpoints: Vec<(Span, String)> = if options.conditional_breakpoints.is_empty()
    {
        Vec::new()
    } else {
        let source = options.breakpoint_source.as_deref().unwrap_or_default();
        if options.breakpoint_source_revision != Some(source_revision_hash(source)) {
            let diagnostic = Diagnostic::error(
                "ferro.stale-breakpoint-condition",
                "As condições dos breakpoints pertencem a outra revisão do documento",
                Span::default(),
            );
            return Err(vec![describe_in_sources(&sources, &diagnostic)]);
        }
        let matching_ids: Vec<_> = sources
            .iter()
            .filter(|(_, (_, source_text))| source_text.as_str() == source)
            .map(|(source_id, _)| *source_id)
            .collect();
        let source_id = match options.breakpoint_source_id {
            Some(source_id)
                if sources
                    .get(&source_id)
                    .is_some_and(|(_, text)| text == source) =>
            {
                Some(source_id)
            }
            Some(_) => None,
            None if matching_ids.len() == 1 => matching_ids.first().copied(),
            None => None,
        };
        let Some(source_id) = source_id else {
            let diagnostic = Diagnostic::error(
                "ferro.stale-breakpoint-condition",
                "A fonte das condições não pertence a esta execução",
                Span::default(),
            );
            return Err(vec![describe_in_sources(&sources, &diagnostic)]);
        };
        let index = LineIndex::new(source);
        options
            .conditional_breakpoints
            .iter()
            .filter(|breakpoint| !breakpoint.condition.trim().is_empty())
            .map(|breakpoint| {
                (
                    line_span(source_id, &index, breakpoint.line),
                    breakpoint.condition.clone(),
                )
            })
            .collect()
    };
    let debug = {
        let sources = Arc::clone(&sources);
        let function_sources = function_sources.clone();
        let observer = Arc::clone(&observer);
        DebugControl::new(move |info: &PausedInfo| {
            let source = info.span.source;
            let index = LineIndex::new(source_text(&sources, source));
            observer.paused(DebugInfo {
                position: index.position(info.span.start),
                breakpoint_hit: info.breakpoint_hit,
                breakpoint_condition_error: info.breakpoint_condition_error.clone(),
                file: source_file(&sources, source),
                stack: info
                    .stack
                    .iter()
                    .map(|frame| {
                        let frame_source = function_sources
                            .get(&frame.function)
                            .copied()
                            .unwrap_or(source);
                        let frame_index = LineIndex::new(source_text(&sources, frame_source));
                        DebugFrameInfo {
                            function: frame.function.clone(),
                            position: frame_index.position(frame.offset),
                            file: source_file(&sources, frame_source),
                        }
                    })
                    .collect(),
                variables: info
                    .variables
                    .iter()
                    .map(|variable| DebugVarInfo {
                        name: variable.name.clone(),
                        ty: variable.ty.clone(),
                        value: variable.value.clone(),
                        scope: variable.scope.to_string(),
                    })
                    .collect(),
                mapping: info.mapping.map(|mapping| DebugMappingInfo {
                    hir_node: mapping.node.to_string(),
                    hir_start: index.position(mapping.start),
                    hir_end: index.position(mapping.end),
                    bytecode_offset: info.ip as u32,
                }),
            });
        })
    };
    debug.set_breakpoints(breakpoints);
    debug.set_conditional_breakpoints(conditional_breakpoints);
    if options.pause_on_start {
        debug.request_pause();
    }
    let handle_debug = debug.clone();
    let sources_for_thread = Arc::clone(&sources);

    let thread = thread::Builder::new()
        .name("ferro-vm".to_string())
        .spawn(move || {
            let output = Arc::new(Output {
                buffer: Mutex::new(String::new()),
                observer: Arc::clone(&observer),
                max_bytes: limits.map(|limits| limits.output_bytes),
                written_bytes: std::sync::atomic::AtomicUsize::new(0),
                interrupt: Arc::clone(&flag),
                output_limited: Arc::clone(&output_limited),
            });
            let done = Arc::new(AtomicBool::new(false));
            let flusher = spawn_flusher(Arc::clone(&output), Arc::clone(&done));

            let mut io = ServiceIo {
                output: Arc::clone(&output),
                input: input_rx,
            };
            let condition_parser: Arc<ferro_vm::DebugConditionParser> = Arc::new(|source, bindings| {
                ferro_frontend::parse_debug_condition(source, bindings).map_err(|diagnostics| {
                    diagnostics
                        .into_iter()
                        .map(|diagnostic| diagnostic.message)
                        .collect::<Vec<_>>()
                        .join("; ")
                })
            });
            let mut vm = Vm::new(&module, &mut io)
                .with_args(options.args)
                .with_interrupt(Arc::clone(&flag))
                .with_debug(debug)
                .with_debug_condition_parser(condition_parser)
                .with_host(make_host(Arc::clone(&flag)));
            if let Some(limits) = limits {
                if let Some(runtime) = limits.runtime {
                    vm = vm.with_runtime_limit(runtime);
                }
                vm = vm.with_string_memory_limit(limits.string_bytes);
            }
            #[cfg(feature = "stdlib")]
            if let Some((title, width, height)) = options.game_window {
                vm = vm.with_game_window(title, width, height);
            }
            #[cfg(feature = "stdlib")]
            if let Some(dir) = options.working_dir {
                vm = vm.with_working_dir(dir.clone());
                if let Some(arquivos) = confined_arquivos {
                    vm = vm.with_confined_media_root(&dir);
                    vm = if arquivos {
                        vm.with_confined_ferro_workspace_dir(&dir)
                    } else {
                        vm.with_ferro_workspace_denied(
                            "Serviço não permitido: acrescente `Arquivos` em `Permissoes` no .projeto.",
                        )
                    };
                }
            }
            let result = vm.run();
            drop(vm);

            done.store(true, Ordering::Relaxed);
            let _ = flusher.join();
            output.flush();

            let outcome = match result {
                Ok(()) => RunOutcome::Finished,
                Err(_) if output_limited.load(Ordering::Relaxed) => RunOutcome::RuntimeLimit {
                    reason: RunLimitReason::Output,
                },
                Err(error) if error.limit.is_some() => RunOutcome::RuntimeLimit {
                    reason: match error.limit.unwrap() {
                        ferro_vm::RuntimeLimitReason::Time => RunLimitReason::Time,
                        ferro_vm::RuntimeLimitReason::StringMemory => RunLimitReason::StringMemory,
                    },
                },
                Err(_) if flag.load(Ordering::Relaxed) => RunOutcome::Stopped,
                Err(error) => {
                    let index = LineIndex::new(source_text(&sources_for_thread, error.span.source));
                    RunOutcome::Error {
                        message: error.message,
                        start: index.position(error.span.start),
                        end: index.position(error.span.end.max(error.span.start)),
                        trace: error
                            .trace
                            .iter()
                            .map(|(function, span)| {
                                let frame_index =
                                    LineIndex::new(source_text(&sources_for_thread, span.source));
                                let position = frame_index.position(span.start);
                                TraceFrame {
                                    function: function.clone(),
                                    line: position.line,
                                    column: position.column,
                                }
                            })
                            .collect(),
                    }
                }
            };
            observer.finished(outcome);
        })
        .expect("criar a thread da VM");

    Ok(RunHandle {
        input: input_tx,
        interrupt,
        thread: Some(thread),
        debug: handle_debug,
        conditional_source_id: options.breakpoint_source_id.or_else(|| {
            let source = options.breakpoint_source.as_deref()?;
            let mut ids = sources
                .iter()
                .filter(|(_, (_, text))| text == source)
                .map(|(id, _)| *id);
            let id = ids.next()?;
            ids.next().is_none().then_some(id)
        }),
        sources,
    })
}

struct Output {
    buffer: Mutex<String>,
    observer: Arc<dyn RunObserver>,
    max_bytes: Option<usize>,
    written_bytes: std::sync::atomic::AtomicUsize,
    interrupt: Arc<AtomicBool>,
    output_limited: Arc<AtomicBool>,
}

impl Output {
    fn flush(&self) {
        let mut buffer = self.buffer.lock().unwrap_or_else(|e| e.into_inner());
        if !buffer.is_empty() {
            self.observer.output(&buffer);
            buffer.clear();
        }
    }

    fn append(&self, text: &str) -> bool {
        let mut buffer = self.buffer.lock().unwrap_or_else(|e| e.into_inner());
        let previous = self.written_bytes.load(Ordering::Relaxed);
        let allowed = self.max_bytes.map_or(text.len(), |limit| {
            limit.saturating_sub(previous).min(text.len())
        });
        let mut end = allowed;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        buffer.push_str(&text[..end]);
        self.written_bytes.fetch_add(end, Ordering::Relaxed);
        let exceeded = end < text.len();
        if exceeded {
            self.output_limited.store(true, Ordering::Relaxed);
            self.interrupt.store(true, Ordering::Relaxed);
        }
        exceeded || buffer.len() >= MAX_BUFFER
    }
}

fn spawn_flusher(output: Arc<Output>, done: Arc<AtomicBool>) -> JoinHandle<()> {
    thread::spawn(move || {
        while !done.load(Ordering::Relaxed) {
            thread::sleep(FLUSH_INTERVAL);
            output.flush();
        }
    })
}

struct ServiceIo {
    output: Arc<Output>,
    input: Receiver<Option<String>>,
}

impl Io for ServiceIo {
    fn write(&mut self, text: &str) {
        let full = self.output.append(text);
        if full {
            self.output.flush();
        }
    }

    fn read_line(&mut self, expected: ValueType) -> Option<String> {
        {
            let mut buffer = self.output.buffer.lock().unwrap_or_else(|e| e.into_inner());
            if !buffer.is_empty() {
                self.output.observer.output(&buffer);
                buffer.clear();
            }
            self.output.observer.input_requested(expected.name());
        }
        self.input.recv().ok().flatten()
    }

    fn clear(&mut self) {
        let mut buffer = self.output.buffer.lock().unwrap_or_else(|e| e.into_inner());
        // O que ainda não foi entregue seria apagado mesmo.
        buffer.clear();
        self.output.observer.clear();
    }
}
