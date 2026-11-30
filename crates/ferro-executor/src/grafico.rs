//! A janela gráfica do executor: `Graficos`, `Teclado`, `Mouse` e `Sons` sem
//! a IDE. A janela é do Macroquad ([`crate::jogo`]), sem o Slint: o Slint fica
//! só para as telas do designer.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use ferro_vm::Host;

use crate::remoto::Event;

/// Roda `program` numa thread com um [`Host`] que tem a janela gráfica, e o
/// laço da janela na thread atual (a principal). Devolve o resultado do
/// programa e se ele parou porque o usuário fechou a janela.
pub fn run<R: Send + 'static>(
    program: impl FnOnce(Box<dyn Host>, Arc<AtomicBool>) -> R + Send + 'static,
) -> Result<(R, bool), String> {
    crate::jogo::run_with_events(program, None)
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
    crate::jogo::run_with_events(
        move |mut host, _| {
            let mut input = std::io::stdin().lock();
            crate::remoto::serve(host.as_mut(), &mut input, &out);
        },
        Some(events),
    )
    .map(|_| ())
}
