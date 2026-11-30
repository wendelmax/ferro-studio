//! Bibliotecas multimídia da VM (`Graficos`, `Teclado`, `Mouse`, `Sons`)
//! e contexto nativo de host compartilhado pela execução FERRO.
//!
//! As bibliotecas de console FERRO (`Matematica`, `Texto`, `Tipos`, `Util`,
//! `Calendario`, `Arquivos`, `Json`, `Internet`) vivem em [`crate::ferro_libs`].

mod fontes;
mod graficos;
mod sons;
mod teclado_mouse;

use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use ferro_hir::ResourceKind;

use crate::host::{Host, NoHost};
use crate::value::Value;

pub type NativeFn = fn(&mut NativeContext, &[Value]) -> Result<Value, String>;

/// Relógio usado para animações de GIF e testes determinísticos.
enum Clock {
    Real(Instant),
    /// Tempo simulado em milissegundos desde o início, a partir de um instante fixo.
    Simulated {
        elapsed_ms: u64,
    },
}

/// Estado compartilhado pelas funções nativas de multimídia e host.
pub struct NativeContext {
    rng: u64,
    clock: Clock,
    /// Base dos caminhos relativos para carregamento de imagens, fontes e sons.
    work_dir: PathBuf,
    confined_media: bool,
    pub(crate) host: Box<dyn Host>,
    pub(crate) graphics: graficos::Graphics,
    pub(crate) sounds: sons::Sounds,
    /// Sinal de interrupção da VM, para esperas como `ler_tecla`.
    pub(crate) interrupt: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl NativeContext {
    pub fn new() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self::with_seed(seed)
    }

    pub fn with_seed(seed: u64) -> Self {
        NativeContext {
            // xorshift não aceita estado zero.
            rng: seed | 1,
            clock: Clock::Real(Instant::now()),
            work_dir: std::env::current_dir().unwrap_or_default(),
            confined_media: false,
            host: Box::new(NoHost),
            graphics: graficos::Graphics::default(),
            sounds: sons::Sounds::default(),
            interrupt: Default::default(),
        }
    }

    pub(crate) fn reseed(&mut self, seed: u64) {
        self.rng = seed | 1;
    }

    /// Define a raiz usada pelas bibliotecas nativas de multimídia.
    pub fn set_root(&mut self, root: PathBuf) {
        self.work_dir = root;
    }

    pub(crate) fn confine_media(&mut self, root: PathBuf) {
        self.set_root(root);
        self.confined_media = true;
    }

    pub(crate) fn media_is_confined(&self) -> bool {
        self.confined_media
    }

    /// Troca o relógio real por um simulado (para testes determinísticos).
    pub fn simulate_time(&mut self, _epoch_ms: u64) {
        self.clock = Clock::Simulated { elapsed_ms: 0 };
    }

    /// Milissegundos desde o início da execução.
    pub(crate) fn elapsed_ms(&self) -> u64 {
        match &self.clock {
            Clock::Real(start) => start.elapsed().as_millis() as u64,
            Clock::Simulated { elapsed_ms } => *elapsed_ms,
        }
    }

    /// xorshift64*: suficiente para sorteios didáticos.
    fn next_u64(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Inteiro uniforme em `[0, bound)`.
    fn below(&mut self, bound: u64) -> u64 {
        // Rejeição para evitar viés do módulo.
        let zone = u64::MAX - u64::MAX % bound;
        loop {
            let value = self.next_u64();
            if value < zone {
                return value % bound;
            }
        }
    }
}

impl Default for NativeContext {
    fn default() -> Self {
        Self::new()
    }
}

fn resolve_path(ctx: &NativeContext, path: &str) -> PathBuf {
    let path = Path::new(path);
    let full = if path.is_absolute() {
        path.to_path_buf()
    } else {
        ctx.work_dir.join(path)
    };
    std::path::absolute(&full).unwrap_or(full)
}

/// Caminhos em cadeia só são confinados no modo opt-in. A escrita admite
/// componentes ainda inexistentes (como a pasta de uma nova imagem).
fn string_media_path(ctx: &NativeContext, raw: &str, writing: bool) -> Result<PathBuf, String> {
    if ctx.confined_media {
        confined_media_path(ctx, raw, writing)
    } else {
        Ok(resolve_path(ctx, raw))
    }
}

/// Recursos tipados sempre exigem arquivo regular dentro da raiz, sem links.
fn media_path<'a>(
    ctx: &NativeContext,
    value: &'a Value,
    expected: ResourceKind,
) -> Result<(&'a str, PathBuf), String> {
    let Value::Resource(resource) = value else {
        let raw = text(value)?;
        return Ok((raw, string_media_path(ctx, raw, false)?));
    };
    let raw = resource.path.as_str();
    if raw.is_empty() {
        return Err("Recurso não configurado.".into());
    }
    if resource.kind != expected {
        return Err(format!(
            "Esperado `{}`, recebido `{}`.",
            expected.type_label(),
            resource.kind.type_label()
        ));
    }
    Ok((raw, confined_media_path(ctx, raw, false)?))
}

fn confined_media_path(ctx: &NativeContext, raw: &str, writing: bool) -> Result<PathBuf, String> {
    use crate::path_guard::is_strict_component;
    use std::path::Component;

    let outside = || "Caminho de recurso fora da raiz do programa não é permitido.".to_owned();
    let path = Path::new(raw);
    if raw.is_empty()
        || path
            .components()
            .any(|part| !matches!(part, Component::Normal(name) if is_strict_component(name)))
    {
        return Err(outside());
    }
    let root = ctx
        .work_dir
        .canonicalize()
        .map_err(|err| format!("Raiz do programa inacessível: {err}"))?;
    // O conteúdo pode ter mudado desde a validação do manifesto.
    let mut target = root.clone();
    let mut components = path.components().peekable();
    while let Some(component) = components.next() {
        target.push(component.as_os_str());
        if !target.starts_with(&root) {
            return Err(outside());
        }
        let kind = match target.symlink_metadata() {
            Ok(metadata) => metadata.file_type(),
            Err(error) if writing && error.kind() == std::io::ErrorKind::NotFound => {
                // Todos os ancestrais existentes já foram verificados.
                target.extend(components.map(|component| component.as_os_str()));
                return if target.starts_with(&root) {
                    Ok(target)
                } else {
                    Err(outside())
                };
            }
            Err(_) => return Err(format!("Recurso '{raw}' não encontrado.")),
        };
        if kind.is_symlink() {
            return Err(format!("Recurso '{raw}': link simbólico não é permitido."));
        }
        if components.peek().is_some() {
            if !kind.is_dir() {
                return Err(format!(
                    "Recurso '{raw}': caminho intermediário não é uma pasta."
                ));
            }
        } else if !kind.is_file() {
            return Err(format!("O recurso '{raw}' deve ser um arquivo regular."));
        }
        target = target
            .canonicalize()
            .map_err(|_| format!("Recurso '{raw}' não encontrado."))?;
        if !target.starts_with(&root) {
            return Err(outside());
        }
    }
    Ok(target)
}

pub fn native(library: &str, name: &str) -> Option<NativeFn> {
    match library {
        "Graficos" => graficos::function(name),
        "Teclado" => teclado_mouse::teclado(name),
        "Mouse" => teclado_mouse::mouse(name),
        "Sons" => sons::function(name),
        _ => None,
    }
}

pub fn constant(library: &str, name: &str) -> Option<Value> {
    match (library, name) {
        ("Graficos", name) => graficos::constant(name),
        ("Teclado", name) => teclado_mouse::teclado_constant(name),
        ("Mouse", name) => teclado_mouse::mouse_constant(name),
        _ => None,
    }
}

/// `sorteia`: intervalo fechado `[min, max]`.
pub fn sorteia(ctx: &mut NativeContext, min: i32, max: i32) -> Result<i32, String> {
    if min > max {
        return Err(format!(
            "O valor mínimo ({min}) é maior do que o valor máximo ({max})"
        ));
    }
    if min == max {
        return Err(format!("Os valores mínimo e máximo são iguais: {min}"));
    }
    let span = (max as i64 - min as i64 + 1) as u64;
    Ok((min as i64 + ctx.below(span) as i64) as i32)
}

fn arity(args: &[Value], expected: usize, name: &str) -> Result<(), String> {
    if args.len() == expected {
        Ok(())
    } else {
        Err(format!(
            "a função \"{name}\" espera {expected} argumento(s), mas recebeu {}",
            args.len()
        ))
    }
}

fn real(value: &Value) -> Result<f64, String> {
    match value {
        Value::Real(v) => Ok(*v),
        Value::Int(v) => Ok(*v as f64),
        Value::Char(c) => Ok(*c as u32 as f64),
        other => Err(expected("real", other)),
    }
}

fn int(value: &Value) -> Result<i32, String> {
    match value {
        Value::Int(v) => Ok(*v),
        Value::Real(v) => Ok(*v as i32),
        Value::Char(c) => Ok(*c as i32),
        other => Err(expected("inteiro", other)),
    }
}

fn text(value: &Value) -> Result<&str, String> {
    match value {
        Value::Str(s) => Ok(s),
        other => Err(expected("cadeia", other)),
    }
}

fn boolean(value: &Value) -> Result<bool, String> {
    match value {
        Value::Bool(b) => Ok(*b),
        other => Err(expected("logico", other)),
    }
}

fn expected(ty: &str, value: &Value) -> String {
    format!(
        "esperava um argumento do tipo {ty}, mas recebeu {}",
        value.type_name()
    )
}
