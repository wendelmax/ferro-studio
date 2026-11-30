//! Biblioteca Sons. A VM controla os endereços e volumes, e o host faz a
//! decodificação e reprodução do áudio.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use super::{NativeContext, NativeFn, arity, boolean, int};
use crate::{Sound, Value};

struct Entry {
    path: PathBuf,
    sound: Box<dyn Sound>,
    volume: i32,
}

pub(crate) struct Sounds {
    entries: HashMap<i32, Entry>,
    next: i32,
    volume: i32,
}

impl Default for Sounds {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            next: 0,
            volume: 100,
        }
    }
}

pub fn function(name: &str) -> Option<NativeFn> {
    Some(match name {
        "carregar_som" => load,
        "liberar_som" => release,
        "reproduzir_som" => play,
        "pausar_som" => pause,
        "interromper_som" => stop,
        "obter_tamanho_musica" => duration,
        "obter_posicao_atual_musica" => position,
        "definir_posicao_atual_musica" => seek,
        "definir_volume" => set_volume,
        "definir_volume_reproducao" => set_clip_volume,
        "obter_volume" => volume,
        "obter_volume_reproducao" => clip_volume,
        "tocar_tom" => tone,
        "tocar_chiado" => hiss,
        _ => return None,
    })
}

fn gain(master: i32, clip: i32) -> f32 {
    // SonsUtils.linearParaExponencial usa a terceira potência.
    (master.clamp(0, 100) as f32 * clip as f32 / 10_000.0).powi(3)
}

fn milliseconds(duration: Duration) -> i32 {
    i32::try_from(duration.as_millis()).unwrap_or(i32::MAX)
}

fn load(ctx: &mut NativeContext, args: &[Value]) -> Result<Value, String> {
    arity(args, 1, "carregar_som")?;
    let (_, path) = super::media_path(ctx, &args[0], ferro_hir::ResourceKind::Sound)?;
    let path = match &args[0] {
        Value::Resource(_) => path,
        _ => path.canonicalize().unwrap_or(path),
    };
    if let Some((&id, _)) = ctx
        .sounds
        .entries
        .iter()
        .find(|(_, entry)| entry.path == path)
    {
        return Ok(Value::Int(id));
    }
    let mut sound = ctx.host.load_sound(&path)?;
    let id = ctx.sounds.next;
    ctx.sounds.next = id
        .checked_add(1)
        .ok_or("Limite de sons carregados atingido.")?;
    sound.set_gain(gain(ctx.sounds.volume, 100));
    ctx.sounds.entries.insert(
        id,
        Entry {
            path,
            sound,
            volume: 100,
        },
    );
    Ok(Value::Int(id))
}

fn release(ctx: &mut NativeContext, args: &[Value]) -> Result<Value, String> {
    arity(args, 1, "liberar_som")?;
    ctx.sounds.entries.remove(&int(&args[0])?);
    Ok(Value::Void)
}

fn play(ctx: &mut NativeContext, args: &[Value]) -> Result<Value, String> {
    arity(args, 2, "reproduzir_som")?;
    let id = int(&args[0])?;
    let looping = boolean(&args[1])?;
    let entry = ctx
        .sounds
        .entries
        .get_mut(&id)
        .ok_or_else(|| format!("Endereço de som inválido ({id})!"))?;
    entry.sound.play(looping)?;
    Ok(Value::Int(id))
}

fn pause(ctx: &mut NativeContext, args: &[Value]) -> Result<Value, String> {
    arity(args, 1, "pausar_som")?;
    if let Some(entry) = ctx.sounds.entries.get_mut(&int(&args[0])?) {
        entry.sound.pause();
    }
    Ok(Value::Void)
}

fn stop(ctx: &mut NativeContext, args: &[Value]) -> Result<Value, String> {
    arity(args, 1, "interromper_som")?;
    if let Some(entry) = ctx.sounds.entries.get_mut(&int(&args[0])?) {
        entry.sound.stop();
    }
    Ok(Value::Void)
}

fn duration(ctx: &mut NativeContext, args: &[Value]) -> Result<Value, String> {
    arity(args, 1, "obter_tamanho_musica")?;
    Ok(Value::Int(
        ctx.sounds
            .entries
            .get(&int(&args[0])?)
            .map_or(0, |entry| milliseconds(entry.sound.duration())),
    ))
}

fn position(ctx: &mut NativeContext, args: &[Value]) -> Result<Value, String> {
    arity(args, 1, "obter_posicao_atual_musica")?;
    Ok(Value::Int(
        ctx.sounds
            .entries
            .get(&int(&args[0])?)
            .map_or(0, |entry| milliseconds(entry.sound.position())),
    ))
}

fn seek(ctx: &mut NativeContext, args: &[Value]) -> Result<Value, String> {
    arity(args, 2, "definir_posicao_atual_musica")?;
    let id = int(&args[0])?;
    let millis = int(&args[1])?.max(0) as u64;
    if let Some(entry) = ctx.sounds.entries.get_mut(&id) {
        entry.sound.seek(Duration::from_millis(millis))?;
    }
    Ok(Value::Void)
}

fn set_volume(ctx: &mut NativeContext, args: &[Value]) -> Result<Value, String> {
    arity(args, 1, "definir_volume")?;
    let volume = int(&args[0])?;
    ctx.sounds.volume = volume;
    for entry in ctx.sounds.entries.values_mut() {
        entry.sound.set_gain(gain(volume, entry.volume));
    }
    Ok(Value::Void)
}

fn set_clip_volume(ctx: &mut NativeContext, args: &[Value]) -> Result<Value, String> {
    arity(args, 2, "definir_volume_reproducao")?;
    let id = int(&args[0])?;
    let volume = int(&args[1])?.clamp(0, 100);
    if let Some(entry) = ctx.sounds.entries.get_mut(&id) {
        entry.volume = volume;
        entry.sound.set_gain(gain(ctx.sounds.volume, volume));
    }
    Ok(Value::Void)
}

fn volume(ctx: &mut NativeContext, args: &[Value]) -> Result<Value, String> {
    arity(args, 0, "obter_volume")?;
    Ok(Value::Int(ctx.sounds.volume))
}

fn clip_volume(ctx: &mut NativeContext, args: &[Value]) -> Result<Value, String> {
    arity(args, 1, "obter_volume_reproducao")?;
    Ok(Value::Int(
        ctx.sounds
            .entries
            .get(&int(&args[0])?)
            .map_or(-1, |entry| entry.volume),
    ))
}

/// `Sons.tocar_tom(frequencia, duracao)`: um tom puro, sintetizado na hora,
/// sem arquivo. Não espera o tom terminar; o volume geral vale. Sem saída de
/// áudio (ou num ambiente sem som), o tom é ignorado: o som não pode
/// derrubar um jogo.
fn tone(ctx: &mut NativeContext, args: &[Value]) -> Result<Value, String> {
    arity(args, 2, "tocar_tom")?;
    let frequency = int(&args[0])?;
    let duration = int(&args[1])?;
    if !(20..=20_000).contains(&frequency) {
        return Err(format!(
            "A frequência precisa estar entre 20 e 20000 Hz (recebeu {frequency})."
        ));
    }
    if !(1..=10_000).contains(&duration) {
        return Err(format!(
            "A duração precisa estar entre 1 e 10000 ms (recebeu {duration})."
        ));
    }
    let gain = gain(ctx.sounds.volume, 100);
    let _ = ctx.host.play_tone(
        frequency as f32,
        Duration::from_millis(duration as u64),
        gain,
    );
    Ok(Value::Void)
}

/// `Sons.tocar_chiado(duracao, brilho, volume)`: ruído filtrado, como vento,
/// vapor ou um jato. `brilho` (0 a 100) vai do abafado ("uuu") ao agudo
/// ("shhh"); `volume` (0 a 100) é deste som, junto com o volume geral. Como o
/// tom, não espera terminar e é ignorado sem saída de áudio.
fn hiss(ctx: &mut NativeContext, args: &[Value]) -> Result<Value, String> {
    arity(args, 3, "tocar_chiado")?;
    let duration = int(&args[0])?;
    let brightness = int(&args[1])?;
    let volume = int(&args[2])?;
    if !(1..=10_000).contains(&duration) {
        return Err(format!(
            "A duração precisa estar entre 1 e 10000 ms (recebeu {duration})."
        ));
    }
    if !(0..=100).contains(&brightness) {
        return Err(format!(
            "O brilho precisa estar entre 0 e 100 (recebeu {brightness})."
        ));
    }
    if !(0..=100).contains(&volume) {
        return Err(format!(
            "O volume precisa estar entre 0 e 100 (recebeu {volume})."
        ));
    }
    let gain = gain(ctx.sounds.volume, volume);
    let _ = ctx.host.play_noise(
        Duration::from_millis(duration as u64),
        brightness as f32 / 100.0,
        gain,
    );
    Ok(Value::Void)
}

#[cfg(test)]
mod tests {
    use crate::{BufferIo, Vm};

    fn run(source: &str) -> Result<String, String> {
        let program = ferro_frontend::lower(source).map_err(|e| format!("{e:?}"))?;
        let module = ferro_bytecode::compile_ferro(&program).map_err(|e| format!("{e:?}"))?;
        let mut io = BufferIo::new("");
        Vm::new(&module, &mut io).run().map_err(|e| e.message)?;
        Ok(io.output)
    }

    #[test]
    fn tocar_tom_sem_audio_nao_derruba_o_programa() {
        let saida =
            run("funcao inicio() {\n    Sons.tocar_tom(440, 100);\n    escreva(\"seguiu\");\n}\n");
        assert_eq!(saida, Ok("seguiu".to_string()));
    }

    #[test]
    fn tocar_chiado_sem_audio_segue_e_confere_os_limites() {
        let saida = run(
            "funcao inicio() {\n    Sons.tocar_chiado(200, 80, 50);\n    escreva(\"seguiu\");\n}\n",
        );
        assert_eq!(saida, Ok("seguiu".to_string()));
        let erro = run("funcao inicio() {\n    Sons.tocar_chiado(200, 101, 50);\n}\n").unwrap_err();
        assert!(erro.contains("brilho"), "{erro}");
        let erro = run("funcao inicio() {\n    Sons.tocar_chiado(200, 50, -1);\n}\n").unwrap_err();
        assert!(erro.contains("volume"), "{erro}");
    }

    #[test]
    fn tocar_tom_confere_frequencia_e_duracao() {
        let erro = run("funcao inicio() {\n    Sons.tocar_tom(5, 100);\n}\n").unwrap_err();
        assert!(erro.contains("frequência"), "{erro}");
        let erro = run("funcao inicio() {\n    Sons.tocar_tom(440, 0);\n}\n").unwrap_err();
        assert!(erro.contains("duração"), "{erro}");
    }
}
