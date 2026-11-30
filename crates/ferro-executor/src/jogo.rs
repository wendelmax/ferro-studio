//! A janela dos jogos pelo Macroquad: `Graficos`, `Teclado` e `Mouse` sem o
//! Slint. O laço do Macroquad fica na thread principal (o macOS exige); a VM
//! roda numa thread própria e manda cada quadro (protocolo em
//! `ferro_vm::graphics`) por um canal. O quadro vira uma lista de desenho já
//! resolvida (cores, texturas, fontes) que a janela repinta a cada volta do
//! laço até chegar o próximo.
//!
//! A janela nasce no primeiro quadro, com o título e o tamanho pedidos até
//! ali: o Macroquad não troca o título de uma janela aberta.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use ferro_vm::graphics::{InputState, WindowCommand, op};
use ferro_vm::{Host, Sound};
use macroquad::prelude::*;

use crate::remoto::Event;
use crate::som::AudioOutput;

const CLOSED: &str = "A janela gráfica foi fechada.";

/// Direções dos gradientes: início (x, y) e fim (x, y) relativos à caixa.
const GRADIENT_DIRECTIONS: [[f32; 4]; 8] = [
    [0.0, 0.0, 1.0, 0.0],
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
    [0.0, 0.0, 1.0, 1.0],
    [1.0, 0.0, 0.0, 1.0],
    [0.0, 1.0, 1.0, 0.0],
    [1.0, 1.0, 0.0, 0.0],
];

const BUILTIN_FAMILY: &str = "FerroSans";
const ITALIC: u8 = 1;
const BOLD: u8 = 2;
const UNDERLINE: u8 = 4;

/// Pedidos da VM para a janela.
enum Request {
    Open(i32, i32),
    Frame(Vec<u8>),
    Window(WindowCommand),
}

/// O que a thread da VM e a da janela compartilham.
struct Shared {
    input: Arc<InputState>,
    interrupt: Arc<AtomicBool>,
    closed_by_user: AtomicBool,
    size: Mutex<(i32, i32)>,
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

    fn stop(&self) {
        self.interrupt.store(true, Ordering::Relaxed);
        self.input.close();
    }
}

/// Roda `program` numa thread com um [`Host`] cuja janela gráfica é do
/// Macroquad, e o laço da janela na thread atual (a principal).
pub fn run_with_events<R: Send + 'static>(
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
    // Canal sem buffer: a VM espera a janela pegar cada quadro, e o ritmo do
    // jogo fica o da tela.
    let (requests, received) = mpsc::sync_channel::<Request>(0);
    let worker_shared = Arc::clone(&shared);
    let worker = std::thread::Builder::new()
        .name("ferro-vm".into())
        .stack_size(64 << 20)
        .spawn(move || {
            let interrupt = Arc::clone(&worker_shared.interrupt);
            let host = GameHost {
                shared: worker_shared,
                requests,
                audio: AudioOutput::default(),
                snapshots: crate::quadro::Renderer::default(),
                opened: false,
            };
            program(Box::new(host), interrupt)
        })
        .map_err(|error| format!("Não foi possível iniciar o programa: {error}"))?;

    // Antes da janela: junta tamanho e título até o primeiro quadro.
    let mut title = String::from("Modo gráfico");
    let mut first = None;
    while first.is_none() {
        match received.recv() {
            Ok(Request::Open(width, height)) => set_size(&shared, width, height),
            Ok(Request::Window(WindowCommand::Resize { width, height })) => {
                set_size(&shared, width, height)
            }
            Ok(Request::Window(WindowCommand::Title(text))) => title = text,
            Ok(Request::Window(_)) => {}
            Ok(Request::Frame(frame)) => first = Some(frame),
            // O programa terminou sem desenhar nada.
            Err(_) => break,
        }
    }

    if let Some(first) = first {
        let (width, height) = shared.size();
        let conf = Conf {
            window_title: title,
            window_width: width,
            window_height: height,
            high_dpi: true,
            window_resizable: false,
            // Bordas suaves nas formas (o Macroquad desenha triângulos sem
            // antisserrilhado): estrelas, naves e círculos sem degraus.
            sample_count: 4,
            // Wayland nativo, quando houver: a escala da tela vem certa (pelo
            // XWayland a janela sai sem HiDPI).
            platform: miniquad::conf::Platform {
                linux_backend: miniquad::conf::LinuxBackend::WaylandWithX11Fallback,
                ..Default::default()
            },
            ..Conf::default()
        };
        let state = Arc::clone(&shared);
        macroquad::Window::from_config(conf, window_loop(state, received, first));
    } else {
        drop(received);
    }
    shared.stop();
    let result = worker
        .join()
        .map_err(|_| "O programa terminou de forma inesperada.".to_string())?;
    Ok((result, shared.closed_by_user.load(Ordering::Relaxed)))
}

fn set_size(shared: &Shared, width: i32, height: i32) {
    if width > 0 && height > 0 {
        *shared.size.lock().unwrap_or_else(|e| e.into_inner()) = (width, height);
    }
}

async fn window_loop(shared: Arc<Shared>, received: mpsc::Receiver<Request>, first: Vec<u8>) {
    prevent_quit();
    let mut renderer = Renderer::default();
    let mut input = InputTracker::default();
    let mut scene = renderer.ingest(&first).unwrap_or_default();
    let mut windowed_size = None;
    loop {
        input.poll(&shared);
        if is_quit_requested() {
            shared.closed_by_user.store(true, Ordering::Relaxed);
            shared.stop();
            shared.forward(Event::Closed);
            break;
        }
        let mut finished = false;
        loop {
            match received.try_recv() {
                Ok(Request::Frame(frame)) => {
                    match renderer.ingest(&frame) {
                        Ok(list) => scene = list,
                        Err(error) => eprintln!("{error}"),
                    }
                    // Um quadro por volta: a VM anda no ritmo da tela.
                    break;
                }
                Ok(Request::Open(width, height)) => {
                    set_size(&shared, width, height);
                    request_new_screen_size(width as f32, height as f32);
                }
                Ok(Request::Window(command)) => {
                    apply_window(&shared, command, &mut windowed_size);
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    finished = true;
                    break;
                }
            }
        }
        if finished {
            break;
        }
        clear_background(BLACK);
        let (width, height) = shared.size();
        // O programa desenha em pixels lógicos do tamanho pedido; a janela
        // pode ter outro tamanho (tela cheia).
        let scale_x = screen_width() / width as f32;
        let scale_y = screen_height() / height as f32;
        if (scale_x - 1.0).abs() > 0.001 || (scale_y - 1.0).abs() > 0.001 {
            set_camera(&Camera2D::from_display_rect(Rect::new(
                0.0,
                height as f32,
                width as f32,
                -(height as f32),
            )));
        } else {
            set_default_camera();
        }
        renderer.draw(&scene);
        next_frame().await;
    }
    miniquad::window::order_quit();
}

fn apply_window(shared: &Shared, command: WindowCommand, windowed: &mut Option<(i32, i32)>) {
    match command {
        WindowCommand::Resize { width, height } => {
            set_size(shared, width, height);
            request_new_screen_size(width as f32, height as f32);
        }
        WindowCommand::FullScreen(fullscreen) => {
            if fullscreen && windowed.is_none() {
                *windowed = Some(shared.size());
            } else if !fullscreen {
                windowed.take();
            }
            set_fullscreen(fullscreen);
        }
        WindowCommand::CursorVisible(visible) => show_mouse(visible),
        // O Macroquad não troca título, ícone ou moldura de uma janela aberta
        // nem a minimiza.
        WindowCommand::Title(_)
        | WindowCommand::Icon { .. }
        | WindowCommand::Decorations(_)
        | WindowCommand::Minimize
        | WindowCommand::Restore => {}
    }
}

/// O [`Host`] da VM: pede à janela pelo canal.
struct GameHost {
    shared: Arc<Shared>,
    requests: mpsc::SyncSender<Request>,
    audio: AudioOutput,
    /// `renderizar_imagem` desenha fora da janela, por software.
    snapshots: crate::quadro::Renderer,
    opened: bool,
}

impl GameHost {
    fn send(&self, request: Request) -> Result<(), String> {
        if self.shared.interrupt.load(Ordering::Relaxed) {
            return Err(CLOSED.into());
        }
        self.requests.send(request).map_err(|_| CLOSED.to_string())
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
        set_size(&self.shared, width, height);
        self.send(Request::Open(width, height))
    }

    fn graphics_close(&mut self) {
        // A janela do Macroquad não fecha e reabre: fica até o fim do programa.
        self.opened = false;
    }

    fn graphics_present(&mut self, frame: Vec<u8>) -> Result<(), String> {
        self.send(Request::Frame(frame))
    }

    fn graphics_snapshot(
        &mut self,
        frame: Vec<u8>,
        width: i32,
        height: i32,
    ) -> Result<Vec<u8>, String> {
        self.snapshots.snapshot(&frame, width, height)
    }

    fn graphics_window(&mut self, command: WindowCommand) -> Result<(), String> {
        if let WindowCommand::Resize { width, height } = command
            && (width <= 0 || height <= 0)
        {
            return Err("As dimensões da janela precisam ser positivas.".into());
        }
        self.send(Request::Window(command))
    }

    fn screen_size(&mut self) -> Result<(i32, i32), String> {
        Ok((1920, 1080))
    }

    fn input(&mut self) -> Option<Arc<InputState>> {
        self.opened.then(|| Arc::clone(&self.shared.input))
    }
}

/// Teclado e mouse do Macroquad para a VM.
#[derive(Default)]
struct InputTracker {
    mouse: (i32, i32),
    buttons: [bool; 3],
}

impl InputTracker {
    fn poll(&mut self, shared: &Shared) {
        for key in get_keys_pressed() {
            if let Some(code) = java_key(key) {
                shared.input.key_pressed(code);
                shared.forward(Event::KeyDown(code));
            }
        }
        for key in get_keys_released() {
            if let Some(code) = java_key(key) {
                shared.input.key_released(code);
                shared.forward(Event::KeyUp(code));
            }
        }
        let (width, height) = shared.size();
        let (mx, my) = mouse_position();
        let x = (mx * width as f32 / screen_width().max(1.0)).floor() as i32;
        let y = (my * height as f32 / screen_height().max(1.0)).floor() as i32;
        if (x, y) != self.mouse {
            self.mouse = (x, y);
            shared.input.mouse_moved(x, y);
            shared.forward(Event::MouseMove(x, y));
        }
        // Pelos eventos, não pelo estado: um clique rápido aperta e solta no
        // mesmo quadro.
        for (index, button) in [MouseButton::Left, MouseButton::Right, MouseButton::Middle]
            .into_iter()
            .enumerate()
        {
            let code = index as i32;
            if is_mouse_button_pressed(button) && !self.buttons[index] {
                self.buttons[index] = true;
                shared.input.button_pressed(code);
                shared.forward(Event::ButtonDown(code));
            }
            if is_mouse_button_released(button) && self.buttons[index] {
                self.buttons[index] = false;
                shared.input.button_released(code);
                shared.forward(Event::ButtonUp(code));
            }
        }
    }
}

/// Tecla do Macroquad para o código `KeyEvent.VK_*` do Java, o que a VM usa.
fn java_key(key: KeyCode) -> Option<i32> {
    use KeyCode as K;
    let code = key as i32;
    Some(match key {
        K::A
        | K::B
        | K::C
        | K::D
        | K::E
        | K::F
        | K::G
        | K::H
        | K::I
        | K::J
        | K::K
        | K::L
        | K::M
        | K::N
        | K::O
        | K::P
        | K::Q
        | K::R
        | K::S
        | K::T
        | K::U
        | K::V
        | K::W
        | K::X
        | K::Y
        | K::Z => code,
        K::Key0
        | K::Key1
        | K::Key2
        | K::Key3
        | K::Key4
        | K::Key5
        | K::Key6
        | K::Key7
        | K::Key8
        | K::Key9 => code,
        K::Space => 32,
        K::Enter | K::KpEnter => 10,
        K::Escape => 27,
        K::Backspace => 8,
        K::Tab => 9,
        K::Delete => 127,
        K::Left => 37,
        K::Up => 38,
        K::Right => 39,
        K::Down => 40,
        K::LeftShift | K::RightShift => 16,
        K::LeftControl | K::RightControl => 17,
        K::LeftAlt | K::RightAlt => 18,
        K::LeftSuper | K::RightSuper => {
            if cfg!(target_os = "macos") {
                157
            } else {
                524
            }
        }
        K::CapsLock => 20,
        K::Home => 36,
        K::End => 35,
        K::PageUp => 33,
        K::PageDown => 34,
        K::Insert => 155,
        K::Pause => 19,
        K::F1 => 112,
        K::F2 => 113,
        K::F3 => 114,
        K::F4 => 115,
        K::F5 => 116,
        K::F6 => 117,
        K::F7 => 118,
        K::F8 => 119,
        K::F9 => 120,
        K::F10 => 121,
        K::F11 => 122,
        K::F12 => 123,
        K::Comma => 44,
        K::Minus => 45,
        K::Period => 46,
        K::Slash => 47,
        K::Semicolon => 59,
        K::Equal => 61,
        K::LeftBracket => 91,
        K::Backslash => 92,
        K::RightBracket => 93,
        K::GraveAccent => 192,
        K::Apostrophe => 222,
        K::Kp0 => 96,
        K::Kp1 => 97,
        K::Kp2 => 98,
        K::Kp3 => 99,
        K::Kp4 => 100,
        K::Kp5 => 101,
        K::Kp6 => 102,
        K::Kp7 => 103,
        K::Kp8 => 104,
        K::Kp9 => 105,
        _ => return None,
    })
}

// ---------------------------------------------------------------- desenho

struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

const INCOMPLETE: &str = "Quadro gráfico incompleto.";

impl<'a> Reader<'a> {
    fn done(&self) -> bool {
        self.offset >= self.bytes.len()
    }

    fn bytes(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self
            .offset
            .checked_add(len)
            .filter(|end| *end <= self.bytes.len())
            .ok_or(INCOMPLETE)?;
        let slice = &self.bytes[self.offset..end];
        self.offset = end;
        Ok(slice)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        Ok(self.bytes(N)?.try_into().expect("tamanho conferido"))
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.array::<1>()?[0])
    }

    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.array()?))
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.array()?))
    }

    fn text(&mut self) -> Result<String, String> {
        let len = self.u32()? as usize;
        Ok(String::from_utf8_lossy(self.bytes(len)?).into_owned())
    }

    fn rotation(&mut self) -> Result<Rotation, String> {
        let angle = self.f32()?;
        let (x, y) = (self.i32()? as f32, self.i32()? as f32);
        Ok(Rotation { angle, x, y })
    }
}

/// Ângulo em radianos em torno de (x, y).
#[derive(Clone, Copy)]
struct Rotation {
    angle: f32,
    x: f32,
    y: f32,
}

impl Rotation {
    fn apply(&self, point: Vec2) -> Vec2 {
        if self.angle == 0.0 {
            return point;
        }
        let (sin, cos) = self.angle.sin_cos();
        let (dx, dy) = (point.x - self.x, point.y - self.y);
        vec2(self.x + dx * cos - dy * sin, self.y + dx * sin + dy * cos)
    }
}

fn color(argb: u32) -> Color {
    Color::from_rgba(
        (argb >> 16) as u8,
        (argb >> 8) as u8,
        argb as u8,
        (argb >> 24) as u8,
    )
}

/// Pintura de uma forma: cor sólida ou gradiente pela caixa.
#[derive(Clone, Copy)]
enum Paint {
    Solid(Color),
    Gradient {
        from: Vec2,
        to: Vec2,
        start: Color,
        end: Color,
    },
}

impl Paint {
    fn at(&self, point: Vec2) -> Color {
        match *self {
            Paint::Solid(color) => color,
            Paint::Gradient {
                from,
                to,
                start,
                end,
            } => {
                let axis = to - from;
                let t = ((point - from).dot(axis) / axis.length_squared()).clamp(0.0, 1.0);
                Color::new(
                    start.r + (end.r - start.r) * t,
                    start.g + (end.g - start.g) * t,
                    start.b + (end.b - start.b) * t,
                    start.a + (end.a - start.a) * t,
                )
            }
        }
    }

    fn first(&self) -> Color {
        match *self {
            Paint::Solid(color) => color,
            Paint::Gradient { start, .. } => start,
        }
    }
}

/// Uma operação de desenho com tudo resolvido.
enum Draw {
    Fill {
        points: Vec<Vec2>,
        paint: Paint,
    },
    Stroke {
        points: Vec<Vec2>,
        closed: bool,
        color: Color,
    },
    Text {
        text: String,
        origin: Vec2,
        angle: f32,
        font: Option<Font>,
        size: f32,
        color: Color,
        underline: Option<(Vec2, Vec2)>,
    },
    Image {
        texture: Texture2D,
        dest: Rect,
        source: Option<Rect>,
        opacity: f32,
        rotation: Rotation,
    },
}

#[derive(Clone)]
struct TextFont {
    family: String,
    size: f32,
    style: u8,
}

/// Transforma os quadros da VM em listas de desenho do Macroquad. Cor,
/// gradiente e fonte valem de um quadro para o outro, como no canvas.
struct Renderer {
    images: HashMap<u32, Texture2D>,
    fonts: Vec<(String, u8, Font)>,
    color: Color,
    gradient: Option<(u8, Color, Color)>,
    font: TextFont,
}

impl Default for Renderer {
    fn default() -> Self {
        Self {
            images: HashMap::new(),
            fonts: Vec::new(),
            color: BLACK,
            gradient: None,
            font: TextFont {
                family: BUILTIN_FAMILY.into(),
                size: 12.0,
                style: 0,
            },
        }
    }
}

impl Renderer {
    fn paint(&self, x: f32, y: f32, width: f32, height: f32) -> Paint {
        let Some((direction, start, end)) = self.gradient else {
            return Paint::Solid(self.color);
        };
        let [x0, y0, x1, y1] = GRADIENT_DIRECTIONS
            .get(direction as usize)
            .copied()
            .unwrap_or(GRADIENT_DIRECTIONS[0]);
        let from = vec2(x + x0 * width, y + y0 * height);
        let to = vec2(x + x1 * width, y + y1 * height);
        if from == to {
            Paint::Solid(start)
        } else {
            Paint::Gradient {
                from,
                to,
                start,
                end,
            }
        }
    }

    fn font_for(&self, family: &str, style: u8) -> Option<Font> {
        let style = style & (BOLD | ITALIC);
        let find = |family: &str, exact: bool| {
            self.fonts
                .iter()
                .find(|(f, s, _)| f.eq_ignore_ascii_case(family) && (!exact || *s == style))
                .map(|(_, _, font)| font.clone())
        };
        find(family, true)
            .or_else(|| find(family, false))
            .or_else(|| find(BUILTIN_FAMILY, true))
            .or_else(|| find(BUILTIN_FAMILY, false))
    }

    fn shape(&self, list: &mut Vec<Draw>, points: Vec<Vec2>, fill: bool, bounds: Rect) {
        let paint = self.paint(bounds.x, bounds.y, bounds.w, bounds.h);
        if fill {
            list.push(Draw::Fill { points, paint });
        } else {
            list.push(Draw::Stroke {
                points,
                closed: true,
                color: paint.first(),
            });
        }
    }

    /// Lê um quadro: carrega imagens e fontes e devolve o que desenhar.
    fn ingest(&mut self, bytes: &[u8]) -> Result<Vec<Draw>, String> {
        let mut frame = Reader { bytes, offset: 0 };
        let mut list = Vec::new();
        while !frame.done() {
            let code = frame.u8()?;
            match code {
                op::UPLOAD_IMAGE => {
                    let id = frame.u32()?;
                    let (width, height) = (frame.u32()?, frame.u32()?);
                    let len = (width as usize)
                        .checked_mul(height as usize)
                        .and_then(|n| n.checked_mul(4))
                        .ok_or(INCOMPLETE)?;
                    let rgba = frame.bytes(len)?;
                    if let (Ok(w), Ok(h)) = (u16::try_from(width), u16::try_from(height)) {
                        let texture = Texture2D::from_rgba8(w, h, rgba);
                        texture.set_filter(FilterMode::Nearest);
                        self.images.insert(id, texture);
                    }
                }
                op::RELEASE_IMAGE => {
                    self.images.remove(&frame.u32()?);
                }
                op::LOAD_FONT => {
                    let family = frame.text()?;
                    let style = frame.u8()?;
                    let len = frame.u32()? as usize;
                    let bytes = frame.bytes(len)?;
                    if let Ok(font) = load_ttf_font_from_bytes(bytes) {
                        self.fonts
                            .retain(|(f, s, _)| !(f == &family && *s == style));
                        self.fonts.push((family, style, font));
                    }
                }
                op::CLEAR => {
                    let (width, height) = (frame.i32()? as f32, frame.i32()? as f32);
                    let bounds = Rect::new(0.0, 0.0, width, height);
                    self.shape(&mut list, rect_points(bounds), true, bounds);
                }
                op::COLOR => {
                    self.color = color(frame.u32()?);
                    self.gradient = None;
                }
                op::GRADIENT => {
                    let direction = frame.u8()?;
                    let (start, end) = (color(frame.u32()?), color(frame.u32()?));
                    self.gradient = Some((direction, start, end));
                }
                op::FONT => {
                    self.font = TextFont {
                        family: frame.text()?,
                        size: frame.f32()?,
                        style: frame.u8()?,
                    };
                }
                op::RECT | op::ELLIPSE => {
                    let (x, y, w, h) = (frame.i32()?, frame.i32()?, frame.i32()?, frame.i32()?);
                    let rounded = code == op::RECT && frame.u8()? != 0;
                    let fill = frame.u8()? != 0;
                    let rotation = frame.rotation()?;
                    if w < 0 || h < 0 {
                        continue;
                    }
                    let bounds = Rect::new(x as f32, y as f32, w as f32, h as f32);
                    let points = if code == op::ELLIPSE {
                        ellipse_points(bounds)
                    } else if rounded {
                        rounded_points(bounds, (bounds.w.min(bounds.h) * 0.2).floor() / 2.0)
                    } else {
                        rect_points(bounds)
                    };
                    let points = points.into_iter().map(|p| rotation.apply(p)).collect();
                    self.shape(&mut list, points, fill, bounds);
                }
                op::LINE => {
                    let (x, y) = (frame.i32()? as f32, frame.i32()? as f32);
                    let (ex, ey) = (frame.i32()? as f32, frame.i32()? as f32);
                    let rotation = frame.rotation()?;
                    let paint = self.paint(x, y, ex - x, ey - y);
                    list.push(Draw::Stroke {
                        points: vec![rotation.apply(vec2(x, y)), rotation.apply(vec2(ex, ey))],
                        closed: false,
                        color: paint.first(),
                    });
                }
                op::POINT => {
                    let (x, y) = (frame.i32()? as f32, frame.i32()? as f32);
                    let bounds = Rect::new(x, y, 1.0, 1.0);
                    self.shape(&mut list, rect_points(bounds), true, bounds);
                }
                op::POLYGON => {
                    let count = frame.u32()? as usize;
                    let mut points = Vec::with_capacity(count.min(1 << 16));
                    for _ in 0..count {
                        points.push(vec2(frame.i32()? as f32, frame.i32()? as f32));
                    }
                    let fill = frame.u8()? != 0;
                    let rotation = frame.rotation()?;
                    if points.is_empty() {
                        continue;
                    }
                    let (mut min, mut max) = (points[0], points[0]);
                    for p in &points {
                        min = min.min(*p);
                        max = max.max(*p);
                    }
                    let bounds = Rect::new(min.x, min.y, max.x - min.x, max.y - min.y);
                    let points = points.into_iter().map(|p| rotation.apply(p)).collect();
                    self.shape(&mut list, points, fill, bounds);
                }
                op::TEXT => {
                    let (x, y) = (frame.i32()? as f32, frame.i32()? as f32);
                    let text = frame.text()?;
                    let rotation = frame.rotation()?;
                    let TextFont {
                        family,
                        size,
                        style,
                    } = self.font.clone();
                    let font = self.font_for(&family, style);
                    let width = measure_text(&text, font.as_ref(), size.round() as u16, 1.0).width;
                    let paint = self.paint(x, y - size, width, size);
                    let underline = (style & UNDERLINE != 0).then(|| {
                        (
                            rotation.apply(vec2(x, y + 1.0)),
                            rotation.apply(vec2(x + width, y + 1.0)),
                        )
                    });
                    list.push(Draw::Text {
                        text,
                        origin: rotation.apply(vec2(x, y)),
                        angle: rotation.angle,
                        font,
                        size,
                        color: paint.first(),
                        underline,
                    });
                }
                op::IMAGE | op::IMAGE_PART => {
                    let id = frame.u32()?;
                    let (x, y) = (frame.i32()? as f32, frame.i32()? as f32);
                    let crop = if code == op::IMAGE_PART {
                        Some((frame.i32()?, frame.i32()?, frame.i32()?, frame.i32()?))
                    } else {
                        None
                    };
                    let opacity = f32::from(frame.u8()?) / 255.0;
                    let rotation = frame.rotation()?;
                    let texture = self
                        .images
                        .get(&id)
                        .ok_or("Quadro gráfico referencia uma imagem indisponível.")?
                        .clone();
                    let (source, w, h) = match crop {
                        Some((sx, sy, w, h)) => (
                            Some(Rect::new(sx as f32, sy as f32, w as f32, h as f32)),
                            w as f32,
                            h as f32,
                        ),
                        None => (None, texture.width(), texture.height()),
                    };
                    list.push(Draw::Image {
                        texture,
                        dest: Rect::new(x, y, w, h),
                        source,
                        opacity,
                        rotation,
                    });
                }
                other => return Err(format!("Operação gráfica desconhecida: {other}.")),
            }
        }
        Ok(list)
    }

    fn draw(&self, list: &[Draw]) {
        let dpi = screen_dpi_scale().max(1.0);
        for item in list {
            match item {
                Draw::Fill { points, paint } => fill(points, paint),
                Draw::Stroke {
                    points,
                    closed,
                    color,
                } => {
                    for pair in points.windows(2) {
                        draw_line(pair[0].x, pair[0].y, pair[1].x, pair[1].y, 1.0, *color);
                    }
                    if *closed
                        && points.len() > 2
                        && let (Some(last), Some(first)) = (points.last(), points.first())
                    {
                        draw_line(last.x, last.y, first.x, first.y, 1.0, *color);
                    }
                }
                Draw::Text {
                    text,
                    origin,
                    angle,
                    font,
                    size,
                    color,
                    underline,
                } => {
                    // Rasteriza na resolução da tela e reduz: nítido em HiDPI.
                    draw_text_ex(
                        text,
                        origin.x,
                        origin.y,
                        TextParams {
                            font: font.as_ref(),
                            font_size: (size * dpi).round().max(1.0) as u16,
                            font_scale: 1.0 / dpi,
                            rotation: *angle,
                            color: *color,
                            ..Default::default()
                        },
                    );
                    if let Some((from, to)) = underline {
                        draw_line(from.x, from.y, to.x, to.y, (size / 16.0).max(1.0), *color);
                    }
                }
                Draw::Image {
                    texture,
                    dest,
                    source,
                    opacity,
                    rotation,
                } => {
                    draw_texture_ex(
                        texture,
                        dest.x,
                        dest.y,
                        Color::new(1.0, 1.0, 1.0, *opacity),
                        DrawTextureParams {
                            dest_size: Some(vec2(dest.w, dest.h)),
                            source: *source,
                            rotation: rotation.angle,
                            pivot: Some(vec2(rotation.x, rotation.y)),
                            ..Default::default()
                        },
                    );
                }
            }
        }
    }
}

fn rect_points(r: Rect) -> Vec<Vec2> {
    vec![
        vec2(r.x, r.y),
        vec2(r.x + r.w, r.y),
        vec2(r.x + r.w, r.y + r.h),
        vec2(r.x, r.y + r.h),
    ]
}

fn ellipse_points(r: Rect) -> Vec<Vec2> {
    let (rx, ry) = (r.w / 2.0, r.h / 2.0);
    let center = vec2(r.x + rx, r.y + ry);
    let steps = ((rx + ry) * 1.5).clamp(16.0, 160.0) as usize;
    (0..steps)
        .map(|i| {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            center + vec2(a.cos() * rx, a.sin() * ry)
        })
        .collect()
}

fn rounded_points(r: Rect, radius: f32) -> Vec<Vec2> {
    if radius <= 0.0 {
        return rect_points(r);
    }
    let corners = [
        (vec2(r.x + r.w - radius, r.y + radius), -90.0f32),
        (vec2(r.x + r.w - radius, r.y + r.h - radius), 0.0),
        (vec2(r.x + radius, r.y + r.h - radius), 90.0),
        (vec2(r.x + radius, r.y + radius), 180.0),
    ];
    let mut points = Vec::new();
    for (center, start) in corners {
        for step in 0..=6 {
            let a = (start + step as f32 * 15.0).to_radians();
            points.push(center + vec2(a.cos(), a.sin()) * radius);
        }
    }
    points
}

/// Preenche o polígono (convexo ou não) com triângulos coloridos por vértice:
/// o gradiente linear sai exato da interpolação.
fn fill(points: &[Vec2], paint: &Paint) {
    if points.len() < 3 || points.len() > u16::MAX as usize {
        return;
    }
    let indices = triangulate(points);
    if indices.is_empty() {
        return;
    }
    let vertices = points
        .iter()
        .map(|p| macroquad::models::Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, paint.at(*p)))
        .collect();
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
}

fn signed_area(points: &[Vec2]) -> f32 {
    let mut area = 0.0;
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        area += a.x * b.y - b.x * a.y;
    }
    area / 2.0
}

/// Triangulação por orelhas: polígonos simples, convexos ou côncavos (como
/// as estrelas). Polígonos que se cruzam saem aproximados.
fn triangulate(points: &[Vec2]) -> Vec<u16> {
    let n = points.len();
    let mut remaining: Vec<usize> = (0..n).collect();
    if signed_area(points) < 0.0 {
        remaining.reverse();
    }
    let mut indices = Vec::with_capacity((n - 2) * 3);
    let cross = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
    let mut guard = 0;
    while remaining.len() > 3 && guard < n * n {
        guard += 1;
        let len = remaining.len();
        let mut clipped = false;
        for i in 0..len {
            let (ia, ib, ic) = (
                remaining[(i + len - 1) % len],
                remaining[i],
                remaining[(i + 1) % len],
            );
            let (a, b, c) = (points[ia], points[ib], points[ic]);
            if cross(a, b, c) <= 0.0 {
                continue;
            }
            let inside = remaining.iter().any(|&j| {
                j != ia
                    && j != ib
                    && j != ic
                    && cross(a, b, points[j]) >= 0.0
                    && cross(b, c, points[j]) >= 0.0
                    && cross(c, a, points[j]) >= 0.0
            });
            if inside {
                continue;
            }
            indices.extend([ia as u16, ib as u16, ic as u16]);
            remaining.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            // Polígono degenerado ou que se cruza: leque com o que sobrou.
            for i in 1..remaining.len() - 1 {
                indices.extend([
                    remaining[0] as u16,
                    remaining[i] as u16,
                    remaining[i + 1] as u16,
                ]);
            }
            return indices;
        }
    }
    if remaining.len() == 3 {
        indices.extend(remaining.iter().map(|&i| i as u16));
    }
    indices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teclas_do_macroquad_viram_codigos_do_java() {
        assert_eq!(java_key(KeyCode::A), Some(65));
        assert_eq!(java_key(KeyCode::Key7), Some(55));
        assert_eq!(java_key(KeyCode::Space), Some(32));
        assert_eq!(java_key(KeyCode::Left), Some(37));
        assert_eq!(java_key(KeyCode::Up), Some(38));
        assert_eq!(java_key(KeyCode::Escape), Some(27));
        assert_eq!(java_key(KeyCode::Enter), Some(10));
        assert_eq!(java_key(KeyCode::F12), Some(123));
    }

    #[test]
    fn triangula_uma_estrela_concava() {
        let mut star = Vec::new();
        for i in 0..10 {
            let radius = if i % 2 == 0 { 50.0 } else { 20.0 };
            let a = i as f32 * std::f32::consts::TAU / 10.0;
            star.push(vec2(a.cos() * radius, a.sin() * radius));
        }
        let indices = triangulate(&star);
        assert_eq!(indices.len(), (star.len() - 2) * 3);
        let area: f32 = indices
            .chunks(3)
            .map(|t| {
                let (a, b, c) = (
                    star[t[0] as usize],
                    star[t[1] as usize],
                    star[t[2] as usize],
                );
                ((b - a).perp_dot(c - a) / 2.0).abs()
            })
            .sum();
        assert!((area - signed_area(&star).abs()).abs() < 0.01, "{area}");
    }

    #[test]
    fn gradiente_e_interpolado_pela_caixa() {
        let paint = Paint::Gradient {
            from: vec2(0.0, 0.0),
            to: vec2(10.0, 0.0),
            start: BLACK,
            end: WHITE,
        };
        assert_eq!(paint.at(vec2(0.0, 5.0)).r, 0.0);
        assert!((paint.at(vec2(5.0, 5.0)).r - 0.5).abs() < 1e-6);
        assert_eq!(paint.at(vec2(20.0, 0.0)).r, 1.0);
    }
}
