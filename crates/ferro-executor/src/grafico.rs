//! A janela gráfica do executor: `Graficos`, `Teclado`, `Mouse` e `Sons` sem
//! a IDE. A VM roda numa thread própria; o laço de eventos do Slint fica na
//! thread principal (o macOS exige) e mostra cada quadro, desenhado pelo
//! [`crate::quadro::Renderer`], numa `Image` que ocupa a janela.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use ferro_vm::graphics::{InputState, WindowCommand};
use ferro_vm::{Host, Sound};
use i_slint_backend_winit::WinitWindowAccessor;
use slint_interpreter::{
    CloseRequestResponse, Compiler, ComponentHandle, ComponentInstance, Image, Rgba8Pixel,
    SharedPixelBuffer, Value,
};

use crate::quadro::Renderer;
use crate::remoto::Event;
use crate::som::AudioOutput;

const WINDOW: &str = r#"
export component JanelaGrafica inherits Window {
    in property <image> quadro;
    in property <int> largura: 640;
    in property <int> altura: 480;
    in property <string> titulo: "Modo gráfico";
    in property <bool> moldura: true;
    in property <bool> cursor-visivel: true;
    in property <image> icone;
    callback tecla(string, bool, bool, bool);
    callback ponteiro(float, float);
    callback botao(int, bool);
    callback foco-perdido();
    title: root.titulo;
    icon: root.icone;
    no-frame: !root.moldura;
    width: root.largura * 1px;
    height: root.altura * 1px;
    background: black;
    teclas := FocusScope {
        key-pressed(event) => {
            root.tecla(event.text, true, event.repeat, event.modifiers.shift);
            accept
        }
        key-released(event) => {
            root.tecla(event.text, false, false, event.modifiers.shift);
            accept
        }
        focus-lost(reason) => { root.foco-perdido(); }
        TouchArea {
            mouse-cursor: root.cursor-visivel ? MouseCursor.default : MouseCursor.none;
            changed mouse-x => { root.ponteiro(self.mouse-x / self.width, self.mouse-y / self.height); }
            changed mouse-y => { root.ponteiro(self.mouse-x / self.width, self.mouse-y / self.height); }
            pointer-event(event) => {
                if (event.kind == PointerEventKind.down || event.kind == PointerEventKind.up) {
                    root.botao(
                        event.button == PointerEventButton.left ? 0
                            : event.button == PointerEventButton.right ? 1
                            : event.button == PointerEventButton.middle ? 2 : -1,
                        event.kind == PointerEventKind.down);
                }
            }
            Image {
                source: root.quadro;
                width: parent.width;
                height: parent.height;
                image-fit: fill;
                image-rendering: smooth;
            }
        }
    }
    init => { teclas.focus(); }
}
"#;

/// Um quadro a cada 1/60 s, no máximo: como o `renderizar()` da IDE, que
/// espera a tela ser pintada.
const FRAME_INTERVAL: Duration = Duration::from_micros(16_667);
const CLOSED: &str = "A janela gráfica foi fechada.";

/// O que a thread da VM e a da janela compartilham.
struct Shared {
    input: Arc<InputState>,
    interrupt: Arc<AtomicBool>,
    /// O usuário fechou a janela: o programa para sem erro.
    closed_by_user: AtomicBool,
    size: Mutex<(i32, i32)>,
    /// No modo `--janela-grafica`: repassa a entrada a quem roda a VM.
    events: Option<Arc<dyn Fn(Event) + Send + Sync>>,
}

impl Shared {
    fn size(&self) -> (i32, i32) {
        *self.size.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn forward(&self, event: Event) {
        if let Some(events) = &self.events {
            events(event);
        }
    }
}

thread_local! {
    static UI: RefCell<Option<ComponentInstance>> = const { RefCell::new(None) };
}

/// Roda `program` numa thread com um [`Host`] que tem a janela gráfica, e o
/// laço de eventos na thread atual (a principal). Devolve o resultado do
/// programa e se ele parou porque o usuário fechou a janela.
pub fn run<R: Send + 'static>(
    program: impl FnOnce(Box<dyn Host>, Arc<AtomicBool>) -> R + Send + 'static,
) -> Result<(R, bool), String> {
    run_with_events(program, None)
}

/// `ferro-executor --janela-grafica`: a janela atende os pedidos da entrada
/// padrão e manda respostas e eventos pela saída (veja [`crate::remoto`]).
pub fn serve_stdio() -> Result<(), String> {
    let out = Arc::new(Mutex::new(std::io::stdout()));
    let events_out = Arc::clone(&out);
    let events: Arc<dyn Fn(Event) + Send + Sync> = Arc::new(move |event| {
        let mut out = events_out.lock().unwrap_or_else(|e| e.into_inner());
        let _ = crate::remoto::write_event(&mut *out, &event);
    });
    run_with_events(
        move |mut host, _| {
            let mut input = std::io::stdin().lock();
            crate::remoto::serve(host.as_mut(), &mut input, &out);
        },
        Some(events),
    )
    .map(|_| ())
}

fn run_with_events<R: Send + 'static>(
    program: impl FnOnce(Box<dyn Host>, Arc<AtomicBool>) -> R + Send + 'static,
    events: Option<Arc<dyn Fn(Event) + Send + Sync>>,
) -> Result<(R, bool), String> {
    let shared = Arc::new(Shared {
        input: Arc::new(InputState::default()),
        interrupt: Arc::new(AtomicBool::new(false)),
        closed_by_user: AtomicBool::new(false),
        size: Mutex::new((640, 480)),
        events,
    });
    // A plataforma (e o laço de eventos) nasce na thread principal, antes
    // de a VM pedir a janela.
    i_slint_backend_selector::with_platform(|_| Ok(()))
        .map_err(|error| format!("A janela gráfica não abriu: {error}"))?;
    let worker_shared = Arc::clone(&shared);
    let worker = std::thread::Builder::new()
        .name("ferro-vm".into())
        .stack_size(64 << 20)
        .spawn(move || {
            let interrupt = Arc::clone(&worker_shared.interrupt);
            let host = GameHost::new(worker_shared);
            let result = program(Box::new(host), interrupt);
            let _ = slint_interpreter::invoke_from_event_loop(|| {
                UI.with(|ui| {
                    if let Some(ui) = ui.borrow_mut().take() {
                        let _ = ui.hide();
                    }
                });
                let _ = slint_interpreter::quit_event_loop();
            });
            result
        })
        .map_err(|error| format!("Não foi possível iniciar o programa: {error}"))?;

    let event_loop = i_slint_backend_selector::with_platform(|platform| {
        // A janela some e volta (`encerrar_modo_grafico`): o laço só termina
        // com o programa.
        #[allow(deprecated)]
        platform.set_event_loop_quit_on_last_window_closed(false);
        platform.run_event_loop()
    });
    if let Err(error) = event_loop {
        shared.interrupt.store(true, Ordering::Relaxed);
        shared.input.close();
        let _ = worker.join();
        return Err(format!("A janela gráfica não abriu: {error}"));
    }
    let result = worker
        .join()
        .map_err(|_| "O programa terminou de forma inesperada.".to_string())?;
    Ok((result, shared.closed_by_user.load(Ordering::Relaxed)))
}

/// Executa `f` na thread da janela e espera o resultado.
fn on_ui<T: Send + 'static>(
    shared: &Arc<Shared>,
    f: impl FnOnce(&ComponentInstance) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (reply, answer) = mpsc::sync_channel(1);
    let state = Arc::clone(shared);
    slint_interpreter::invoke_from_event_loop(move || {
        let result = UI.with(|cell| {
            let mut cell = cell.borrow_mut();
            if cell.is_none() {
                *cell = Some(create_window(&state)?);
            }
            f(cell.as_ref().expect("janela criada"))
        });
        let _ = reply.send(result);
    })
    .map_err(|error| format!("A janela gráfica não está disponível: {error}"))?;
    loop {
        match answer.recv_timeout(Duration::from_millis(100)) {
            Ok(result) => return result,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if shared.interrupt.load(Ordering::Relaxed) {
                    return Err(CLOSED.into());
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(CLOSED.into()),
        }
    }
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

fn compile_window() -> Result<slint_interpreter::ComponentDefinition, String> {
    let result =
        block_on(Compiler::default().build_from_source(WINDOW.into(), "janela.slint".into()));
    let errors: Vec<String> = result
        .diagnostics()
        .filter(|d| d.level() == slint_interpreter::DiagnosticLevel::Error)
        .map(|d| d.to_string())
        .collect();
    if !errors.is_empty() {
        return Err(format!(
            "A janela gráfica não compilou:\n{}",
            errors.join("\n")
        ));
    }
    result
        .component("JanelaGrafica")
        .ok_or_else(|| "A janela gráfica não compilou.".to_string())
}

fn create_window(shared: &Arc<Shared>) -> Result<ComponentInstance, String> {
    let ui = compile_window()?
        .create()
        .map_err(|error| format!("A janela gráfica não abriu: {error}"))?;

    let keys = Rc::new(RefCell::new(KeyTracker::default()));
    let state = Arc::clone(shared);
    let tracker = Rc::clone(&keys);
    ui.set_callback("tecla", move |args| {
        let text = match args.first() {
            Some(Value::String(text)) => text.to_string(),
            _ => String::new(),
        };
        let flag = |i: usize| matches!(args.get(i), Some(Value::Bool(true)));
        let mut tracker = tracker.borrow_mut();
        if flag(1) {
            if !flag(2)
                && let Some(code) = tracker.press(&text, flag(3))
            {
                state.input.key_pressed(code);
                state.forward(Event::KeyDown(code));
            }
        } else if let Some(code) = tracker.release(&text, flag(3)) {
            state.input.key_released(code);
            state.forward(Event::KeyUp(code));
        }
        Value::Void
    })
    .map_err(|error| error.to_string())?;

    let state = Arc::clone(shared);
    ui.set_callback("ponteiro", move |args| {
        let ratio = |i: usize| match args.get(i) {
            Some(Value::Number(n)) if n.is_finite() => *n,
            _ => 0.0,
        };
        let (width, height) = state.size();
        let x = (ratio(0) * f64::from(width)).floor() as i32;
        let y = (ratio(1) * f64::from(height)).floor() as i32;
        state.input.mouse_moved(x, y);
        state.forward(Event::MouseMove(x, y));
        Value::Void
    })
    .map_err(|error| error.to_string())?;

    let state = Arc::clone(shared);
    let buttons = Rc::new(RefCell::new([false; 3]));
    ui.set_callback("botao", move |args| {
        let button = match args.first() {
            Some(Value::Number(n)) => *n as i32,
            _ => -1,
        };
        let pressed = matches!(args.get(1), Some(Value::Bool(true)));
        let mut buttons = buttons.borrow_mut();
        if let Some(down) = usize::try_from(button)
            .ok()
            .and_then(|i| buttons.get_mut(i))
            && *down != pressed
        {
            *down = pressed;
            if pressed {
                state.input.button_pressed(button);
                state.forward(Event::ButtonDown(button));
            } else {
                state.input.button_released(button);
                state.forward(Event::ButtonUp(button));
            }
        }
        Value::Void
    })
    .map_err(|error| error.to_string())?;

    let state = Arc::clone(shared);
    ui.set_callback("foco-perdido", move |_| {
        keys.borrow_mut().clear();
        state.input.focus_lost();
        state.forward(Event::FocusLost);
        Value::Void
    })
    .map_err(|error| error.to_string())?;

    let state = Arc::clone(shared);
    ui.window().on_close_requested(move || {
        state.closed_by_user.store(true, Ordering::Relaxed);
        state.interrupt.store(true, Ordering::Relaxed);
        state.input.close();
        state.forward(Event::Closed);
        CloseRequestResponse::HideWindow
    });
    Ok(ui)
}

fn set(ui: &ComponentInstance, name: &str, value: Value) -> Result<(), String> {
    ui.set_property(name, value)
        .map_err(|error| format!("A janela gráfica recusou `{name}`: {error}"))
}

/// O [`Host`] da VM no executor.
struct GameHost {
    shared: Arc<Shared>,
    renderer: Renderer,
    audio: AudioOutput,
    opened: bool,
    windowed_size: Option<(i32, i32)>,
    last_frame: Option<Instant>,
    /// Escala da tela onde a janela está, para desenhar nítido.
    scale: f32,
}

impl GameHost {
    fn new(shared: Arc<Shared>) -> Self {
        Self {
            shared,
            renderer: Renderer::default(),
            audio: AudioOutput::default(),
            opened: false,
            windowed_size: None,
            last_frame: None,
            scale: 1.0,
        }
    }

    fn set_size(&mut self, width: i32, height: i32) -> Result<(), String> {
        *self.shared.size.lock().unwrap_or_else(|e| e.into_inner()) = (width, height);
        on_ui(&self.shared, move |ui| {
            set(ui, "largura", Value::Number(f64::from(width)))?;
            set(ui, "altura", Value::Number(f64::from(height)))
        })
    }

    fn pace(&mut self) {
        if let Some(last) = self.last_frame {
            let wait = FRAME_INTERVAL.saturating_sub(last.elapsed());
            if !wait.is_zero() {
                std::thread::sleep(wait);
            }
        }
        self.last_frame = Some(Instant::now());
    }
}

impl Host for GameHost {
    fn load_sound(&mut self, path: &Path) -> Result<Box<dyn Sound>, String> {
        self.audio.load(path)
    }

    fn play_tone(&mut self, frequency: f32, duration: Duration, gain: f32) -> Result<(), String> {
        self.audio.tone(frequency, duration, gain)
    }

    fn play_noise(&mut self, duration: Duration, brightness: f32, gain: f32) -> Result<(), String> {
        self.audio.noise(duration, brightness, gain)
    }

    fn graphics_open(&mut self, width: i32, height: i32) -> Result<(), String> {
        if width <= 0 || height <= 0 {
            return Err("As dimensões da janela precisam ser positivas.".into());
        }
        self.shared.input.reopen();
        self.opened = true;
        self.set_size(width, height)?;
        self.scale = on_ui(&self.shared, |ui| {
            ui.show()
                .map_err(|error| format!("A janela gráfica não abriu: {error}"))?;
            Ok(ui.window().scale_factor())
        })?;
        Ok(())
    }

    fn graphics_close(&mut self) {
        if !self.opened {
            return;
        }
        self.opened = false;
        self.windowed_size = None;
        self.shared.input.close();
        let _ = on_ui(&self.shared, |ui| {
            ui.hide().map_err(|error| error.to_string())
        });
    }

    fn graphics_present(&mut self, frame: Vec<u8>) -> Result<(), String> {
        if self.shared.interrupt.load(Ordering::Relaxed) {
            return Err(CLOSED.into());
        }
        let (width, height) = self.shared.size();
        let pixmap = self.renderer.present(&frame, width, height, self.scale)?;
        self.pace();
        let (w, h) = (pixmap.width(), pixmap.height());
        let pixels = pixmap.take();
        on_ui(&self.shared, move |ui| {
            let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&pixels, w, h);
            set(
                ui,
                "quadro",
                Value::Image(Image::from_rgba8_premultiplied(buffer)),
            )?;
            // A janela pode ter ido para outra tela: o próximo quadro usa a
            // escala nova.
            Ok(ui.window().scale_factor())
        })
        .map(|scale| self.scale = scale)
    }

    fn graphics_snapshot(
        &mut self,
        frame: Vec<u8>,
        width: i32,
        height: i32,
    ) -> Result<Vec<u8>, String> {
        self.renderer.snapshot(&frame, width, height)
    }

    fn graphics_window(&mut self, command: WindowCommand) -> Result<(), String> {
        match command {
            WindowCommand::Resize { width, height } => {
                if width <= 0 || height <= 0 {
                    return Err("As dimensões da janela precisam ser positivas.".into());
                }
                self.set_size(width, height)
            }
            WindowCommand::Title(title) => on_ui(&self.shared, move |ui| {
                set(ui, "titulo", Value::String(title.into()))
            }),
            WindowCommand::Minimize => on_ui(&self.shared, |ui| {
                ui.window().set_minimized(true);
                Ok(())
            }),
            WindowCommand::Restore => on_ui(&self.shared, |ui| {
                ui.window().set_minimized(false);
                Ok(())
            }),
            WindowCommand::Decorations(decorations) => on_ui(&self.shared, move |ui| {
                set(ui, "moldura", Value::Bool(decorations))
            }),
            WindowCommand::FullScreen(fullscreen) => {
                if fullscreen && self.windowed_size.is_none() {
                    let screen = self.screen_size()?;
                    self.windowed_size = Some(self.shared.size());
                    self.set_size(screen.0, screen.1)?;
                } else if !fullscreen && let Some((width, height)) = self.windowed_size.take() {
                    self.set_size(width, height)?;
                }
                on_ui(&self.shared, move |ui| {
                    ui.window().set_fullscreen(fullscreen);
                    Ok(())
                })
            }
            WindowCommand::Icon {
                width,
                height,
                rgba,
            } => on_ui(&self.shared, move |ui| {
                let buffer =
                    SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&rgba, width, height);
                set(ui, "icone", Value::Image(Image::from_rgba8(buffer)))
            }),
            WindowCommand::CursorVisible(visible) => on_ui(&self.shared, move |ui| {
                set(ui, "cursor-visivel", Value::Bool(visible))
            }),
        }
    }

    fn screen_size(&mut self) -> Result<(i32, i32), String> {
        on_ui(&self.shared, |ui| {
            let size = ui.window().with_winit_window(|window| {
                window
                    .current_monitor()
                    .or_else(|| window.primary_monitor())
                    .or_else(|| window.available_monitors().next())
                    .map(|monitor| {
                        let size = monitor.size().to_logical::<f64>(monitor.scale_factor());
                        (size.width.round() as i32, size.height.round() as i32)
                    })
            });
            // A janela nativa só existe depois de aberta (no Wayland); antes
            // disso, a resolução mais comum.
            Ok(size.flatten().unwrap_or((1920, 1080)))
        })
    }

    fn input(&mut self) -> Option<Arc<InputState>> {
        self.opened.then(|| Arc::clone(&self.shared.input))
    }
}

impl Drop for GameHost {
    fn drop(&mut self) {
        self.graphics_close();
    }
}

/// Teclas apertadas, para soltar o mesmo código mesmo que o Shift mude o
/// texto entre apertar e soltar (`1` e `!`).
#[derive(Default)]
struct KeyTracker {
    pressed: HashMap<i32, u32>,
}

impl KeyTracker {
    fn press(&mut self, text: &str, shift: bool) -> Option<i32> {
        let code = java_key(text, shift)?;
        let count = self.pressed.entry(code).or_insert(0);
        *count += 1;
        (*count == 1).then_some(code)
    }

    fn release(&mut self, text: &str, shift: bool) -> Option<i32> {
        let candidates = [java_key(text, shift), java_key(text, !shift)];
        let code = candidates
            .into_iter()
            .flatten()
            .find(|code| self.pressed.contains_key(code))?;
        let count = self.pressed.get_mut(&code)?;
        *count -= 1;
        if *count == 0 {
            self.pressed.remove(&code);
            Some(code)
        } else {
            None
        }
    }

    fn clear(&mut self) {
        self.pressed.clear();
    }
}

/// Texto do evento de tecla do Slint para o código `KeyEvent.VK_*` do Java,
/// como a janela gráfica da IDE faz com o `KeyboardEvent` do navegador.
fn java_key(text: &str, shift: bool) -> Option<i32> {
    let mut chars = text.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let code = match c {
        'a'..='z' => c.to_ascii_uppercase() as i32,
        'A'..='Z' | '0'..='9' => c as i32,
        '\u{0008}' => 8,
        '\u{0009}' | '\u{0019}' => 9,
        '\u{000a}' | '\r' => 10,
        '\u{001b}' => 27,
        '\u{007f}' => 127,
        '\u{0010}' | '\u{0015}' => 16,
        '\u{0011}' | '\u{0016}' => 17,
        '\u{0012}' => 18,
        '\u{0013}' => 65406,
        '\u{0014}' => 20,
        '\u{0017}' | '\u{0018}' => {
            if cfg!(target_os = "macos") {
                157
            } else {
                524
            }
        }
        ' ' => 32,
        '\u{F700}' => 38,
        '\u{F701}' => 40,
        '\u{F702}' => 37,
        '\u{F703}' => 39,
        '\u{F704}'..='\u{F70F}' => 112 + (c as i32 - 0xF704),
        '\u{F710}'..='\u{F71B}' => 61_440 + (c as i32 - 0xF710),
        '\u{F727}' => 155,
        '\u{F729}' => 36,
        '\u{F72B}' => 35,
        '\u{F72C}' => 33,
        '\u{F72D}' => 34,
        '\u{F72F}' => 145,
        '\u{F730}' => 19,
        '\u{F731}' => 154,
        '\u{F735}' => 525,
        ',' => 44,
        '-' => 45,
        '.' => 46,
        '/' => 47,
        ';' => 59,
        '=' => 61,
        '[' => 91,
        '\\' => 92,
        ']' => 93,
        '`' => 192,
        '\'' => 222,
        _ if shift => return shifted_key(c),
        _ => return logical_punctuation(c).or_else(|| shifted_key(c)),
    };
    Some(code)
}

/// Com o Shift, o código é o da tecla (layout americano): `!` é a tecla `1`.
fn shifted_key(c: char) -> Option<i32> {
    let base = match c {
        '!' => '1',
        '@' => '2',
        '#' => '3',
        '$' => '4',
        '%' => '5',
        '^' => '6',
        '&' => '7',
        '*' => '8',
        '(' => '9',
        ')' => '0',
        '_' => '-',
        '+' => '=',
        '{' => '[',
        '}' => ']',
        '|' => '\\',
        ':' => ';',
        '"' => '\'',
        '<' => ',',
        '>' => '.',
        '?' => '/',
        '~' => '`',
        _ => return None,
    };
    java_key(&base.to_string(), false)
}

/// Sem o Shift, símbolos com código próprio no Java (`VK_AMPERSAND`...).
fn logical_punctuation(c: char) -> Option<i32> {
    Some(match c {
        '&' => 150,
        '*' => 151,
        '"' => 152,
        '<' => 153,
        '>' => 160,
        '{' => 161,
        '}' => 162,
        '@' => 512,
        ':' => 513,
        '^' => 514,
        '$' => 515,
        '€' => 516,
        '!' => 517,
        '¡' => 518,
        '(' => 519,
        '#' => 520,
        '+' => 521,
        ')' => 522,
        '_' => 523,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teclas_viram_codigos_do_java() {
        assert_eq!(java_key("a", false), Some(65));
        assert_eq!(java_key("A", true), Some(65));
        assert_eq!(java_key("7", false), Some(55));
        assert_eq!(java_key(" ", false), Some(32));
        assert_eq!(
            java_key("\u{F702}", false),
            Some(37),
            "seta para a esquerda"
        );
        assert_eq!(java_key("\u{F700}", false), Some(38), "seta para cima");
        assert_eq!(java_key("\u{001b}", false), Some(27));
        assert_eq!(java_key("\n", false), Some(10));
        assert_eq!(java_key("\u{F704}", false), Some(112), "F1");
        assert_eq!(java_key("\u{F70F}", false), Some(123), "F12");
        assert_eq!(java_key("\u{F710}", false), Some(61_440), "F13");
        assert_eq!(java_key("\u{0010}", false), Some(16), "Shift");
        assert_eq!(java_key("!", true), Some(49), "Shift+1 é a tecla 1");
        assert_eq!(java_key("!", false), Some(517), "VK_EXCLAMATION_MARK");
        assert_eq!(java_key("ç", false), None);
        assert_eq!(java_key("ab", false), None);
    }

    #[test]
    fn solta_a_mesma_tecla_mesmo_que_o_shift_mude_o_texto() {
        let mut keys = KeyTracker::default();
        assert_eq!(keys.press("!", true), Some(49));
        assert_eq!(keys.release("1", false), Some(49));
        assert_eq!(keys.press("a", false), Some(65));
        assert_eq!(keys.release("A", true), Some(65));
        assert_eq!(keys.release("A", true), None, "já foi solta");
    }

    #[test]
    fn teclado_e_mouse_da_janela_chegam_na_vm() {
        use i_slint_core::api::LogicalPosition;
        use i_slint_core::platform::{PointerEventButton, WindowEvent};

        i_slint_backend_testing::init_no_event_loop();
        let events = Arc::new(Mutex::new(Vec::new()));
        let forwarded = Arc::clone(&events);
        let shared = Arc::new(Shared {
            input: Arc::new(InputState::default()),
            interrupt: Arc::new(AtomicBool::new(false)),
            closed_by_user: AtomicBool::new(false),
            size: Mutex::new((200, 100)),
            events: Some(Arc::new(move |event| forwarded.lock().unwrap().push(event))),
        });
        let ui = create_window(&shared).unwrap();
        set(&ui, "largura", Value::Number(200.0)).unwrap();
        set(&ui, "altura", Value::Number(100.0)).unwrap();
        ui.show().unwrap();
        let window = ui.window();
        let input = &shared.input;

        window.dispatch_event(WindowEvent::KeyPressed { text: "s".into() });
        assert!(input.is_key_down(83), "S apertada");
        window.dispatch_event(WindowEvent::KeyPressRepeated { text: "s".into() });
        window.dispatch_event(WindowEvent::KeyReleased { text: "s".into() });
        assert!(!input.is_key_down(83), "S solta");
        window.dispatch_event(WindowEvent::KeyPressed {
            text: "\u{F702}".into(),
        });
        assert!(input.is_key_down(37), "seta para a esquerda");

        let position = LogicalPosition::new(50.0, 25.0);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        assert_eq!(input.mouse_position(), (50, 25));
        window.dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Right,
        });
        assert!(input.is_button_down(ferro_vm::graphics::BUTTON_RIGHT));
        window.dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Right,
        });
        assert!(!input.is_button_down(ferro_vm::graphics::BUTTON_RIGHT));

        window.dispatch_event(WindowEvent::CloseRequested);
        assert!(shared.closed_by_user.load(Ordering::Relaxed));
        assert!(
            shared.interrupt.load(Ordering::Relaxed),
            "fechar a janela para o programa"
        );
    }

    #[test]
    fn a_janela_compila() {
        i_slint_backend_testing::init_no_event_loop();
        let definition = compile_window().unwrap();
        let names: Vec<String> = definition.callbacks().collect();
        for callback in ["tecla", "ponteiro", "botao", "foco-perdido"] {
            assert!(
                names.iter().any(|n| n == callback),
                "{callback} em {names:?}"
            );
        }
    }
}
