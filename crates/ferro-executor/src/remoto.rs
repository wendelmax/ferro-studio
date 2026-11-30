//! A janela gráfica do executor a serviço de outro processo: a IDE roda a VM
//! (com o depurador) e manda os pedidos de `Graficos` para
//! `ferro-executor --janela-grafica`, que mostra a mesma janela Slint do app
//! gerado e devolve o teclado e o mouse.
//!
//! # Protocolo
//!
//! Mensagens com `u32` (tamanho) + conteúdo, little-endian. Pedidos (na
//! entrada do executor) começam por um número `u32` e o código; o executor
//! responde a cada pedido com [`Event::Reply`] e o mesmo número. Os eventos
//! de entrada saem pela mesma saída, a qualquer momento.

use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use ferro_vm::graphics::{InputState, WindowCommand};

/// Argumento que põe o executor no modo de janela a serviço da IDE.
pub const SERVE_FLAG: &str = "--janela-grafica";

/// Pedido de quem roda a VM para a janela.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Open {
        width: i32,
        height: i32,
    },
    Close,
    Present(Vec<u8>),
    Snapshot {
        frame: Vec<u8>,
        width: i32,
        height: i32,
    },
    Window(WindowCommand),
    ScreenSize,
}

/// O que a janela manda de volta.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Reply {
        id: u32,
        result: Result<Vec<u8>, String>,
    },
    KeyDown(i32),
    KeyUp(i32),
    MouseMove(i32, i32),
    ButtonDown(i32),
    ButtonUp(i32),
    FocusLost,
    /// O usuário fechou a janela.
    Closed,
}

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, value: u8) -> &mut Self {
        self.0.push(value);
        self
    }
    fn i32(&mut self, value: i32) -> &mut Self {
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }
    fn u32(&mut self, value: u32) -> &mut Self {
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }
    fn bytes(&mut self, value: &[u8]) -> &mut Self {
        self.u32(value.len() as u32);
        self.0.extend_from_slice(value);
        self
    }
}

struct Reader<'a>(&'a [u8]);

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "mensagem da janela gráfica inválida",
    )
}

impl Reader<'_> {
    fn take(&mut self, len: usize) -> io::Result<&[u8]> {
        if len > self.0.len() {
            return Err(invalid());
        }
        let (head, tail) = self.0.split_at(len);
        self.0 = tail;
        Ok(head)
    }
    fn u8(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn i32(&mut self) -> io::Result<i32> {
        Ok(i32::from_le_bytes(
            self.take(4)?.try_into().expect("4 bytes"),
        ))
    }
    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("4 bytes"),
        ))
    }
    fn bytes(&mut self) -> io::Result<Vec<u8>> {
        let len = self.u32()? as usize;
        Ok(self.take(len)?.to_vec())
    }
    fn text(&mut self) -> io::Result<String> {
        String::from_utf8(self.bytes()?).map_err(|_| invalid())
    }
}

fn write_message(out: &mut impl Write, body: &[u8]) -> io::Result<()> {
    out.write_all(&(body.len() as u32).to_le_bytes())?;
    out.write_all(body)?;
    out.flush()
}

/// `Ok(None)` no fim do fluxo.
fn read_message(input: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut len = [0u8; 4];
    match input.read_exact(&mut len) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    let mut body = vec![0u8; u32::from_le_bytes(len) as usize];
    input.read_exact(&mut body)?;
    Ok(Some(body))
}

pub fn write_request(out: &mut impl Write, id: u32, request: &Request) -> io::Result<()> {
    let mut w = Writer::default();
    w.u32(id);
    match request {
        Request::Open { width, height } => {
            w.u8(1).i32(*width).i32(*height);
        }
        Request::Close => {
            w.u8(2);
        }
        Request::Present(frame) => {
            w.u8(3).bytes(frame);
        }
        Request::Snapshot {
            frame,
            width,
            height,
        } => {
            w.u8(4).i32(*width).i32(*height).bytes(frame);
        }
        Request::Window(command) => {
            w.u8(5);
            match command {
                WindowCommand::Resize { width, height } => {
                    w.u8(1).i32(*width).i32(*height);
                }
                WindowCommand::Title(title) => {
                    w.u8(2).bytes(title.as_bytes());
                }
                WindowCommand::Minimize => {
                    w.u8(3);
                }
                WindowCommand::Restore => {
                    w.u8(4);
                }
                WindowCommand::Decorations(on) => {
                    w.u8(5).u8(u8::from(*on));
                }
                WindowCommand::FullScreen(on) => {
                    w.u8(6).u8(u8::from(*on));
                }
                WindowCommand::Icon {
                    width,
                    height,
                    rgba,
                } => {
                    w.u8(7).u32(*width).u32(*height).bytes(rgba);
                }
                WindowCommand::CursorVisible(on) => {
                    w.u8(8).u8(u8::from(*on));
                }
            }
        }
        Request::ScreenSize => {
            w.u8(6);
        }
    }
    write_message(out, &w.0)
}

pub fn read_request(input: &mut impl Read) -> io::Result<Option<(u32, Request)>> {
    let Some(body) = read_message(input)? else {
        return Ok(None);
    };
    let mut r = Reader(&body);
    let id = r.u32()?;
    let request = match r.u8()? {
        1 => Request::Open {
            width: r.i32()?,
            height: r.i32()?,
        },
        2 => Request::Close,
        3 => Request::Present(r.bytes()?),
        4 => {
            let (width, height) = (r.i32()?, r.i32()?);
            Request::Snapshot {
                frame: r.bytes()?,
                width,
                height,
            }
        }
        5 => Request::Window(match r.u8()? {
            1 => WindowCommand::Resize {
                width: r.i32()?,
                height: r.i32()?,
            },
            2 => WindowCommand::Title(r.text()?),
            3 => WindowCommand::Minimize,
            4 => WindowCommand::Restore,
            5 => WindowCommand::Decorations(r.u8()? != 0),
            6 => WindowCommand::FullScreen(r.u8()? != 0),
            7 => WindowCommand::Icon {
                width: r.u32()?,
                height: r.u32()?,
                rgba: r.bytes()?,
            },
            8 => WindowCommand::CursorVisible(r.u8()? != 0),
            _ => return Err(invalid()),
        }),
        6 => Request::ScreenSize,
        _ => return Err(invalid()),
    };
    Ok(Some((id, request)))
}

pub fn write_event(out: &mut impl Write, event: &Event) -> io::Result<()> {
    let mut w = Writer::default();
    match event {
        Event::Reply { id, result } => match result {
            Ok(data) => {
                w.u8(0).u32(*id).bytes(data);
            }
            Err(message) => {
                w.u8(1).u32(*id).bytes(message.as_bytes());
            }
        },
        Event::KeyDown(code) => {
            w.u8(10).i32(*code);
        }
        Event::KeyUp(code) => {
            w.u8(11).i32(*code);
        }
        Event::MouseMove(x, y) => {
            w.u8(12).i32(*x).i32(*y);
        }
        Event::ButtonDown(button) => {
            w.u8(13).i32(*button);
        }
        Event::ButtonUp(button) => {
            w.u8(14).i32(*button);
        }
        Event::FocusLost => {
            w.u8(15);
        }
        Event::Closed => {
            w.u8(16);
        }
    }
    write_message(out, &w.0)
}

pub fn read_event(input: &mut impl Read) -> io::Result<Option<Event>> {
    let Some(body) = read_message(input)? else {
        return Ok(None);
    };
    let mut r = Reader(&body);
    Ok(Some(match r.u8()? {
        0 => Event::Reply {
            id: r.u32()?,
            result: Ok(r.bytes()?),
        },
        1 => Event::Reply {
            id: r.u32()?,
            result: Err(r.text()?),
        },
        10 => Event::KeyDown(r.i32()?),
        11 => Event::KeyUp(r.i32()?),
        12 => Event::MouseMove(r.i32()?, r.i32()?),
        13 => Event::ButtonDown(r.i32()?),
        14 => Event::ButtonUp(r.i32()?),
        15 => Event::FocusLost,
        16 => Event::Closed,
        _ => return Err(invalid()),
    }))
}

const CLOSED: &str = "A janela gráfica foi fechada.";

/// A janela do executor vista de quem roda a VM (a IDE): cada método espera a
/// resposta; o teclado e o mouse chegam em [`RemoteWindow::input`].
pub struct RemoteWindow {
    child: Child,
    stdin: ChildStdin,
    replies: mpsc::Receiver<(u32, Result<Vec<u8>, String>)>,
    next_id: u32,
    input: Arc<InputState>,
    gone: Arc<AtomicBool>,
}

impl RemoteWindow {
    /// Abre `executor --janela-grafica`. `on_closed` roda (numa thread de
    /// leitura) quando o usuário fecha a janela.
    pub fn spawn(
        executor: &std::path::Path,
        on_closed: impl Fn() + Send + 'static,
    ) -> Result<Self, String> {
        let mut command = Command::new(executor);
        command
            .arg(SERVE_FLAG)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        no_console_window(&mut command);
        let mut child = command
            .spawn()
            .map_err(|error| format!("Não foi possível abrir a janela gráfica: {error}"))?;
        let stdin = child.stdin.take().expect("entrada canalizada");
        let mut stdout = child.stdout.take().expect("saída canalizada");
        let input = Arc::new(InputState::default());
        let gone = Arc::new(AtomicBool::new(false));
        let (reply, replies) = mpsc::channel();
        let state = Arc::clone(&input);
        let finished = Arc::clone(&gone);
        std::thread::Builder::new()
            .name("ferro-janela-grafica".into())
            .spawn(move || {
                while let Ok(Some(event)) = read_event(&mut stdout) {
                    match event {
                        Event::Reply { id, result } => {
                            let _ = reply.send((id, result));
                        }
                        Event::KeyDown(code) => state.key_pressed(code),
                        Event::KeyUp(code) => state.key_released(code),
                        Event::MouseMove(x, y) => state.mouse_moved(x, y),
                        Event::ButtonDown(button) => state.button_pressed(button),
                        Event::ButtonUp(button) => state.button_released(button),
                        Event::FocusLost => state.focus_lost(),
                        Event::Closed => {
                            state.close();
                            on_closed();
                        }
                    }
                }
                finished.store(true, Ordering::Relaxed);
                state.close();
            })
            .map_err(|error| format!("Não foi possível abrir a janela gráfica: {error}"))?;
        Ok(Self {
            child,
            stdin,
            replies,
            next_id: 0,
            input,
            gone,
        })
    }

    /// O processo da janela terminou (ou não entendeu o pedido).
    pub fn exited(&self) -> bool {
        self.gone.load(Ordering::Relaxed)
    }

    pub fn input(&self) -> Arc<InputState> {
        Arc::clone(&self.input)
    }

    /// Manda o pedido e espera a resposta; desiste se `interrupted` ligar ou
    /// a janela sumir.
    pub fn request(
        &mut self,
        request: &Request,
        interrupted: &AtomicBool,
    ) -> Result<Vec<u8>, String> {
        if self.gone.load(Ordering::Relaxed) {
            return Err(CLOSED.into());
        }
        self.next_id = self.next_id.wrapping_add(1);
        let id = self.next_id;
        write_request(&mut self.stdin, id, request).map_err(|_| CLOSED.to_string())?;
        loop {
            match self.replies.recv_timeout(Duration::from_millis(50)) {
                // Respostas atrasadas de pedidos abandonados ficam para trás.
                Ok((reply_id, result)) if reply_id == id => return result,
                Ok(_) => {}
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if interrupted.load(Ordering::Relaxed) || self.gone.load(Ordering::Relaxed) {
                        return Err(CLOSED.into());
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(CLOSED.into()),
            }
        }
    }
}

impl Drop for RemoteWindow {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// No Windows, um executável de console aberto por um app gráfico ganharia
/// um console preto.
pub fn no_console_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

/// O lado do executor: atende os pedidos da entrada até ela fechar.
pub fn serve(host: &mut dyn ferro_vm::Host, input: &mut impl Read, out: &Mutex<impl Write>) {
    while let Ok(Some((id, request))) = read_request(input) {
        let result = match request {
            Request::Open { width, height } => {
                host.graphics_open(width, height).map(|_| Vec::new())
            }
            Request::Close => {
                host.graphics_close();
                Ok(Vec::new())
            }
            Request::Present(frame) => host.graphics_present(frame).map(|_| Vec::new()),
            Request::Snapshot {
                frame,
                width,
                height,
            } => host.graphics_snapshot(frame, width, height),
            Request::Window(command) => host.graphics_window(command).map(|_| Vec::new()),
            Request::ScreenSize => host.screen_size().map(|(width, height)| {
                let mut data = width.to_le_bytes().to_vec();
                data.extend_from_slice(&height.to_le_bytes());
                data
            }),
        };
        let mut out = out.lock().unwrap_or_else(|e| e.into_inner());
        if write_event(&mut *out, &Event::Reply { id, result }).is_err() {
            break;
        }
    }
}

/// Resolução da tela devolvida por [`Request::ScreenSize`].
pub fn screen_size(reply: &[u8]) -> Result<(i32, i32), String> {
    let mut r = Reader(reply);
    match (r.i32(), r.i32()) {
        (Ok(width), Ok(height)) => Ok((width, height)),
        _ => Err("Resposta da janela gráfica inválida.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pedidos_vao_e_voltam() {
        let requests = [
            Request::Open {
                width: 800,
                height: 600,
            },
            Request::Close,
            Request::Present(vec![1, 2, 3]),
            Request::Snapshot {
                frame: vec![9],
                width: 2,
                height: 3,
            },
            Request::Window(WindowCommand::Title("Pong — Ferro".into())),
            Request::Window(WindowCommand::Icon {
                width: 1,
                height: 1,
                rgba: vec![1, 2, 3, 4],
            }),
            Request::Window(WindowCommand::FullScreen(true)),
            Request::ScreenSize,
        ];
        let mut buffer = Vec::new();
        for (id, request) in requests.iter().enumerate() {
            write_request(&mut buffer, id as u32, request).unwrap();
        }
        let mut input = buffer.as_slice();
        for (id, request) in requests.iter().enumerate() {
            assert_eq!(
                read_request(&mut input).unwrap(),
                Some((id as u32, request.clone()))
            );
        }
        assert_eq!(read_request(&mut input).unwrap(), None);
    }

    #[test]
    fn eventos_vao_e_voltam() {
        let events = [
            Event::Reply {
                id: 7,
                result: Ok(vec![5, 6]),
            },
            Event::Reply {
                id: 8,
                result: Err("falhou".into()),
            },
            Event::KeyDown(37),
            Event::KeyUp(37),
            Event::MouseMove(-1, 20),
            Event::ButtonDown(1),
            Event::ButtonUp(1),
            Event::FocusLost,
            Event::Closed,
        ];
        let mut buffer = Vec::new();
        for event in &events {
            write_event(&mut buffer, event).unwrap();
        }
        let mut input = buffer.as_slice();
        for event in &events {
            assert_eq!(read_event(&mut input).unwrap().as_ref(), Some(event));
        }
        assert_eq!(read_event(&mut input).unwrap(), None);
    }

    #[test]
    fn serve_responde_cada_pedido() {
        struct Fake(Vec<String>);
        impl ferro_vm::Host for Fake {
            fn graphics_open(&mut self, width: i32, height: i32) -> Result<(), String> {
                self.0.push(format!("abrir {width}x{height}"));
                Ok(())
            }
            fn screen_size(&mut self) -> Result<(i32, i32), String> {
                Ok((1920, 1080))
            }
        }
        let mut input = Vec::new();
        write_request(
            &mut input,
            1,
            &Request::Open {
                width: 3,
                height: 4,
            },
        )
        .unwrap();
        write_request(&mut input, 2, &Request::ScreenSize).unwrap();
        write_request(&mut input, 3, &Request::Present(vec![])).unwrap();
        let out = Mutex::new(Vec::new());
        let mut host = Fake(Vec::new());
        serve(&mut host, &mut input.as_slice(), &out);
        assert_eq!(host.0, ["abrir 3x4"]);
        let bytes = out.into_inner().unwrap();
        let mut replies = bytes.as_slice();
        assert_eq!(
            read_event(&mut replies).unwrap(),
            Some(Event::Reply {
                id: 1,
                result: Ok(vec![])
            })
        );
        let Some(Event::Reply {
            id: 2,
            result: Ok(size),
        }) = read_event(&mut replies).unwrap()
        else {
            panic!("resposta da resolução");
        };
        assert_eq!(screen_size(&size), Ok((1920, 1080)));
        let Some(Event::Reply {
            id: 3,
            result: Err(_),
        }) = read_event(&mut replies).unwrap()
        else {
            panic!("o host de teste não desenha");
        };
    }
}
