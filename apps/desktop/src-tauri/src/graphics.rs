//! Janela da biblioteca Graficos. A VM (com o depurador) roda na IDE e a
//! janela é a do executor (`ferro-executor --janela-grafica`), a mesma janela
//! Slint do app gerado: os pedidos vão por pipe e o teclado e o mouse voltam
//! como eventos (protocolo em `ferro_executor::remoto`).

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use ferro_service::{
    FileFilter, Host, RunObserver, Sound,
    graphics::{InputState, WindowCommand},
};
use tauri::{AppHandle, Manager};

use super::Runs;
use ferro_executor::remoto::{RemoteWindow, Request as WindowRequest};
use ferro_executor::som::AudioOutput;

pub struct DesktopHost {
    app: AppHandle,
    id: u32,
    observer: Arc<dyn RunObserver>,
    interrupt: Arc<AtomicBool>,
    audio: AudioOutput,
    /// Aberta no primeiro uso de Graficos.
    window: Option<RemoteWindow>,
}

impl DesktopHost {
    pub fn new(
        app: AppHandle,
        id: u32,
        observer: Arc<dyn RunObserver>,
        interrupt: Arc<AtomicBool>,
    ) -> Self {
        Self {
            app,
            id,
            observer,
            interrupt,
            audio: AudioOutput::default(),
            window: None,
        }
    }

    fn window(&mut self) -> Result<&mut RemoteWindow, String> {
        if self.window.is_none() {
            let executor = crate::executables::host_executor(&self.app)
                .ok_or_else(|| crate::screen_app::MISSING_EXECUTOR.to_string())?;
            let app = self.app.clone();
            let id = self.id;
            // Fechar a janela para a execução.
            let window = RemoteWindow::spawn(&executor, move || {
                app.state::<Runs>().with_current(id, |handle| handle.stop());
            })?;
            self.window = Some(window);
        }
        Ok(self.window.as_mut().expect("janela aberta"))
    }

    fn request(&mut self, request: WindowRequest) -> Result<Vec<u8>, String> {
        let interrupt = Arc::clone(&self.interrupt);
        self.window()?.request(&request, &interrupt)
    }
}

impl Host for DesktopHost {
    fn load_sound(&mut self, path: &Path) -> Result<Box<dyn Sound>, String> {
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

    fn select_file(
        &mut self,
        filters: &[FileFilter],
        accept_all: bool,
    ) -> Result<Option<String>, String> {
        Ok(self.observer.select_file(filters, accept_all))
    }

    fn graphics_open(&mut self, width: i32, height: i32) -> Result<(), String> {
        self.window()?.input().reopen();
        self.request(WindowRequest::Open { width, height })
            .map(|_| ())
    }

    fn graphics_close(&mut self) {
        if self.window.is_some() {
            let _ = self.request(WindowRequest::Close);
        }
    }

    fn graphics_present(&mut self, frame: Vec<u8>) -> Result<(), String> {
        self.request(WindowRequest::Present(frame)).map(|_| ())
    }

    fn graphics_snapshot(
        &mut self,
        frame: Vec<u8>,
        width: i32,
        height: i32,
    ) -> Result<Vec<u8>, String> {
        self.request(WindowRequest::Snapshot {
            frame,
            width,
            height,
        })
    }

    fn graphics_window(&mut self, command: WindowCommand) -> Result<(), String> {
        self.request(WindowRequest::Window(command)).map(|_| ())
    }

    fn screen_size(&mut self) -> Result<(i32, i32), String> {
        ferro_executor::remoto::screen_size(&self.request(WindowRequest::ScreenSize)?)
    }

    fn input(&mut self) -> Option<Arc<InputState>> {
        self.window.as_ref().map(RemoteWindow::input)
    }
}

impl Drop for DesktopHost {
    fn drop(&mut self) {
        self.graphics_close();
    }
}
