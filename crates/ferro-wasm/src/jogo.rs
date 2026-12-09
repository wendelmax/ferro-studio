//! Runtime WebAssembly de jogos Ferro (`iniciar` / `atualizar` / `desenhar`)
//! para execução direta no navegador via Canvas 2D + WebAudio, sem exigir
//! compilação Rust/Cargo na máquina do usuário.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ferro_bytecode::Module;
use ferro_vm::{BufferIo, Value, Vm};
use serde::Deserialize;
use serde_json::{Value as Json, json};

const MAX_SESSIONS: usize = 16;
const DEFAULT_STEP_BUDGET: usize = 2_000_000;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StartPayload {
    module: Module,
    #[serde(default = "default_width")]
    width: i32,
    #[serde(default = "default_height")]
    height: i32,
    #[serde(default)]
    title: String,
    #[serde(default)]
    images: HashMap<String, ImageMeta>,
    #[serde(default)]
    sounds: HashMap<String, SoundMeta>,
}

fn default_width() -> i32 {
    800
}

fn default_height() -> i32 {
    600
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct ImageMeta {
    width: i32,
    height: i32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SoundMeta {
    #[serde(default)]
    #[allow(dead_code)]
    duration_ms: i32,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct StepInput {
    #[serde(default)]
    dt: f64,
    #[serde(default)]
    keys_down: Vec<i32>,
    #[serde(default)]
    mouse_x: i32,
    #[serde(default)]
    mouse_y: i32,
    #[serde(default)]
    mouse_buttons: [bool; 3],
}

#[derive(Debug, Clone)]
struct LoadedImage {
    path: String,
    width: i32,
    height: i32,
}

struct GameHostState {
    width: i32,
    height: i32,
    title: String,
    color: u32,
    opacity: i32,
    gradient: Option<(i32, u32, u32)>,
    rotation_deg: i32,
    text_size: f64,
    text_italic: bool,
    text_bold: bool,
    text_underline: bool,
    font_name: String,
    image_catalog: HashMap<String, ImageMeta>,
    sound_catalog: HashMap<String, SoundMeta>,
    images: HashMap<i32, LoadedImage>,
    sounds: HashMap<i32, String>,
    next_image_id: i32,
    next_sound_id: i32,
    volume: i32,
    keys_down: HashSet<i32>,
    mouse_x: i32,
    mouse_y: i32,
    mouse_buttons: [bool; 3],
    elapsed_ms: u64,
    draws: Vec<Json>,
    audio: Vec<Json>,
    rng: u64,
}

impl GameHostState {
    fn new(payload: &StartPayload) -> Self {
        Self {
            width: payload.width.max(1),
            height: payload.height.max(1),
            title: payload.title.clone(),
            color: 0xFF00_0000,
            opacity: 255,
            gradient: None,
            rotation_deg: 0,
            text_size: 16.0,
            text_italic: false,
            text_bold: false,
            text_underline: false,
            font_name: "sans-serif".to_owned(),
            image_catalog: payload.images.clone(),
            sound_catalog: payload.sounds.clone(),
            images: HashMap::new(),
            sounds: HashMap::new(),
            next_image_id: 1,
            next_sound_id: 1,
            volume: 100,
            keys_down: HashSet::new(),
            mouse_x: 0,
            mouse_y: 0,
            mouse_buttons: [false; 3],
            elapsed_ms: 0,
            draws: Vec::new(),
            audio: Vec::new(),
            rng: 0x9E37_79B9_7F4A_7C15,
        }
    }

    fn paint_json(&self) -> Json {
        match self.gradient {
            Some((direction, start, end)) => json!({
                "kind": "gradient",
                "direction": direction,
                "start": start,
                "end": end,
                "opacity": self.opacity,
            }),
            None => json!({
                "kind": "solid",
                "color": self.color,
                "opacity": self.opacity,
            }),
        }
    }

    fn next_random(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
    }
}

struct GameSession {
    module: Module,
    globals: Vec<Value>,
    game_state: Value,
    host: GameHostState,
}

#[derive(Default)]
struct Store {
    next: u32,
    sessions: HashMap<u32, GameSession>,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

fn error(message: impl Into<String>) -> String {
    json!({ "ok": false, "error": message.into() }).to_string()
}

fn ok_value(value: Value) -> Value {
    Value::Array(Rc::new(RefCell::new(vec![Value::Int(0), value])))
}

fn err_value(message: impl Into<String>) -> Value {
    Value::Array(Rc::new(RefCell::new(vec![
        Value::Int(1),
        Value::str(message.into()),
    ])))
}

fn as_int(value: &Value) -> Result<i32, String> {
    match value {
        Value::Int(n) => Ok(*n),
        Value::Real(n) => Ok(*n as i32),
        _ => Err("Valor inteiro esperado.".to_owned()),
    }
}

fn as_real(value: &Value) -> Result<f64, String> {
    match value {
        Value::Real(n) => Ok(*n),
        Value::Int(n) => Ok(f64::from(*n)),
        _ => Err("Valor real esperado.".to_owned()),
    }
}

fn as_bool(value: &Value) -> Result<bool, String> {
    match value {
        Value::Bool(b) => Ok(*b),
        _ => Err("Valor lógico esperado.".to_owned()),
    }
}

fn as_str(value: &Value) -> Result<String, String> {
    match value {
        Value::Str(s) => Ok(s.to_string()),
        _ => Err("Valor cadeia esperado.".to_owned()),
    }
}

fn resource_or_path(value: &Value) -> Result<String, String> {
    let raw = match value {
        Value::Resource(res) => res.path.clone(),
        Value::Str(s) => s.to_string(),
        _ => return Err("Recurso ou caminho esperado.".to_owned()),
    };
    let normalized = raw.replace('\\', "/");
    Ok(normalized
        .strip_prefix("../")
        .unwrap_or(&normalized)
        .to_owned())
}

fn resolve_const(library: &str, name: &str) -> Option<Value> {
    match library {
        "Graficos" | "FerroGraficos" => {
            let v = match name {
                "COR_PRETO" => 0xFF00_0000_u32 as i32,
                "COR_BRANCO" => 0xFFFF_FFFF_u32 as i32,
                "COR_AZUL" => 0xFF00_00FF_u32 as i32,
                "COR_VERMELHO" => 0xFFFF_0000_u32 as i32,
                "COR_VERDE" => 0xFF00_FF00_u32 as i32,
                "COR_AMARELO" => 0xFFFF_FF00_u32 as i32,
                "GRADIENTE_DIREITA" => 0,
                "GRADIENTE_ESQUERDA" => 1,
                "GRADIENTE_ACIMA" => 2,
                "GRADIENTE_ABAIXO" => 3,
                "GRADIENTE_INFERIOR_DIREITO" => 4,
                "GRADIENTE_INFERIOR_ESQUERDO" => 5,
                "GRADIENTE_SUPERIOR_DIREITO" => 6,
                "GRADIENTE_SUPERIOR_ESQUERDO" => 7,
                "CANAL_R" => 0,
                "CANAL_G" => 1,
                "CANAL_B" => 2,
                _ => return None,
            };
            Some(Value::Int(v))
        }
        "Teclado" | "FerroTeclado" => {
            if let Some(letter) = name
                .strip_prefix("TECLA_")
                .filter(|rest| rest.len() == 1 && rest.as_bytes()[0].is_ascii_uppercase())
            {
                return Some(Value::Int(i32::from(letter.as_bytes()[0])));
            }
            if let Some(digit) = name
                .strip_prefix("TECLA_")
                .filter(|rest| rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit())
            {
                return Some(Value::Int(i32::from(digit.as_bytes()[0])));
            }
            let code = match name {
                "TECLA_ENTER" => 10,
                "TECLA_BACKSPACE" => 8,
                "TECLA_TAB" => 9,
                "TECLA_SHIFT" => 16,
                "TECLA_CONTROL" => 17,
                "TECLA_ALT" => 18,
                "TECLA_PAUSE" => 19,
                "TECLA_CAPS_LOCK" => 20,
                "TECLA_ESC" => 27,
                "TECLA_ESPACO" => 32,
                "TECLA_PAGE_UP" => 33,
                "TECLA_PAGE_DOWN" => 34,
                "TECLA_END" => 35,
                "TECLA_HOME" => 36,
                "TECLA_SETA_ESQUERDA" => 37,
                "TECLA_SETA_ACIMA" => 38,
                "TECLA_SETA_DIREITA" => 39,
                "TECLA_SETA_ABAIXO" => 40,
                "TECLA_DELETAR" => 127,
                "TECLA_INSERT" => 155,
                "TECLA_F1" => 112,
                "TECLA_F2" => 113,
                "TECLA_F3" => 114,
                "TECLA_F4" => 115,
                "TECLA_F5" => 116,
                "TECLA_F6" => 117,
                "TECLA_F7" => 118,
                "TECLA_F8" => 119,
                "TECLA_F9" => 120,
                "TECLA_F10" => 121,
                "TECLA_F11" => 122,
                "TECLA_F12" => 123,
                _ => return None,
            };
            Some(Value::Int(code))
        }
        "Mouse" | "FerroMouse" => {
            let code = match name {
                "BOTAO_ESQUERDO" => 0,
                "BOTAO_DIREITO" => 1,
                "BOTAO_MEIO" => 2,
                _ => return None,
            };
            Some(Value::Int(code))
        }
        _ => None,
    }
}

fn handle_native(
    host: &mut GameHostState,
    library: &str,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    match (library, name) {
        ("Graficos" | "FerroGraficos", _) => handle_graficos(host, name, args),
        ("Teclado" | "FerroTeclado", _) => handle_teclado(host, name, args),
        ("Mouse" | "FerroMouse", _) => handle_mouse(host, name, args),
        ("Sons" | "FerroSons", _) => handle_sons(host, name, args),
        ("Util" | "FerroUtil", "tempo_decorrido") => {
            Some(Ok(Value::Int(host.elapsed_ms.min(i32::MAX as u64) as i32)))
        }
        ("Util" | "FerroUtil", "sorteia") if args.len() == 2 => {
            let min = match as_int(&args[0]) {
                Ok(v) => v,
                Err(e) => return Some(Err(e)),
            };
            let max = match as_int(&args[1]) {
                Ok(v) => v,
                Err(e) => return Some(Err(e)),
            };
            if min > max {
                return Some(Ok(err_value(format!(
                    "O valor mínimo ({min}) é maior do que o valor máximo ({max})."
                ))));
            }
            let span = (i64::from(max) - i64::from(min) + 1) as u64;
            let val = (i64::from(min) + (host.next_random() % span) as i64) as i32;
            Some(Ok(ok_value(Value::Int(val))))
        }
        _ => None,
    }
}

fn handle_graficos(
    host: &mut GameHostState,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    let res: Result<Value, String> = (|| match name {
        "iniciar_modo_grafico" | "encerrar_modo_grafico" | "renderizar" => Ok(Value::Void),
        "largura_janela" => Ok(Value::Int(host.width)),
        "altura_janela" => Ok(Value::Int(host.height)),
        "definir_titulo_janela" => {
            if let Some(arg) = args.first() {
                host.title = as_str(arg)?;
            }
            Ok(Value::Void)
        }
        "definir_dimensoes_janela" => {
            if args.len() >= 2 {
                host.width = as_int(&args[0])?.max(1);
                host.height = as_int(&args[1])?.max(1);
            }
            Ok(Value::Void)
        }
        "definir_cor" => {
            host.color = as_int(args.first().ok_or("Faltou a cor.")?)? as u32;
            host.gradient = None;
            Ok(Value::Void)
        }
        "criar_cor" => {
            if args.len() != 3 {
                return Err("`criar_cor` espera 3 argumentos (r, g, b).".to_owned());
            }
            let r = as_int(&args[0])?;
            let g = as_int(&args[1])?;
            let b = as_int(&args[2])?;
            if [r, g, b].iter().any(|v| !(0..=255).contains(v)) {
                return Ok(err_value(
                    "Cada componente de cor deve estar entre 0 e 255.",
                ));
            }
            let color =
                (0xFF00_0000_u32 | ((r as u32) << 16) | ((g as u32) << 8) | b as u32) as i32;
            Ok(ok_value(Value::Int(color)))
        }
        "obter_rgb" | "obter_RGB" => {
            let color = as_int(args.first().ok_or("Faltou a cor.")?)? as u32;
            let canal = as_int(args.get(1).ok_or("Faltou o canal.")?)?;
            let out = match canal {
                0 => (color >> 16) & 255,
                1 => (color >> 8) & 255,
                2 => color & 255,
                _ => 0,
            };
            Ok(Value::Int(out as i32))
        }
        "definir_gradiente" => {
            if args.len() >= 3 {
                let tipo = as_int(&args[0])?;
                let c1 = as_int(&args[1])? as u32;
                let c2 = as_int(&args[2])? as u32;
                host.gradient = Some((tipo, c1, c2));
            }
            Ok(Value::Void)
        }
        "definir_opacidade" => {
            if let Some(arg) = args.first() {
                host.opacity = as_int(arg)?.clamp(0, 255);
            }
            Ok(Value::Void)
        }
        "definir_rotacao" => {
            if let Some(arg) = args.first() {
                host.rotation_deg = as_int(arg)?;
            }
            Ok(Value::Void)
        }
        "definir_tamanho_texto" => {
            if let Some(arg) = args.first() {
                host.text_size = as_real(arg)?.max(1.0);
            }
            Ok(Value::Void)
        }
        "definir_estilo_texto" => {
            if args.len() >= 3 {
                host.text_italic = as_bool(&args[0])?;
                host.text_bold = as_bool(&args[1])?;
                host.text_underline = as_bool(&args[2])?;
            }
            Ok(Value::Void)
        }
        "definir_fonte_texto" => {
            if let Some(arg) = args.first() {
                host.font_name = as_str(arg)?;
            }
            Ok(Value::Void)
        }
        "carregar_fonte" => Ok(ok_value(Value::Bool(true))),
        "limpar" => {
            host.draws.push(json!({
                "op": "clear",
                "paint": host.paint_json(),
            }));
            Ok(Value::Void)
        }
        "desenhar_retangulo" => {
            if args.len() < 6 {
                return Err("`desenhar_retangulo` espera 6 argumentos.".to_owned());
            }
            host.draws.push(json!({
                "op": "rect",
                "x": as_int(&args[0])?,
                "y": as_int(&args[1])?,
                "w": as_int(&args[2])?,
                "h": as_int(&args[3])?,
                "rounded": as_bool(&args[4])?,
                "filled": as_bool(&args[5])?,
                "rotation": host.rotation_deg,
                "paint": host.paint_json(),
            }));
            Ok(Value::Void)
        }
        "desenhar_elipse" => {
            if args.len() < 5 {
                return Err("`desenhar_elipse` espera 5 argumentos.".to_owned());
            }
            host.draws.push(json!({
                "op": "ellipse",
                "x": as_int(&args[0])?,
                "y": as_int(&args[1])?,
                "w": as_int(&args[2])?,
                "h": as_int(&args[3])?,
                "filled": as_bool(&args[4])?,
                "rotation": host.rotation_deg,
                "paint": host.paint_json(),
            }));
            Ok(Value::Void)
        }
        "desenhar_linha" => {
            if args.len() < 4 {
                return Err("`desenhar_linha` espera 4 argumentos.".to_owned());
            }
            host.draws.push(json!({
                "op": "line",
                "x1": as_int(&args[0])?,
                "y1": as_int(&args[1])?,
                "x2": as_int(&args[2])?,
                "y2": as_int(&args[3])?,
                "paint": host.paint_json(),
            }));
            Ok(Value::Void)
        }
        "desenhar_ponto" => {
            if args.len() < 2 {
                return Err("`desenhar_ponto` espera 2 argumentos.".to_owned());
            }
            host.draws.push(json!({
                "op": "point",
                "x": as_int(&args[0])?,
                "y": as_int(&args[1])?,
                "paint": host.paint_json(),
            }));
            Ok(Value::Void)
        }
        "desenhar_poligono" => {
            let (points, filled) = if args.len() == 3 {
                let (Value::Array(xs), Value::Array(ys)) = (&args[0], &args[1]) else {
                    return Err("`desenhar_poligono` espera vetores de inteiros.".to_owned());
                };
                let xs = xs.borrow();
                let ys = ys.borrow();
                if xs.len() != ys.len() {
                    return Ok(err_value("Os vetores X e Y devem ter o mesmo tamanho."));
                }
                let mut pts = Vec::with_capacity(xs.len());
                for (x, y) in xs.iter().zip(ys.iter()) {
                    pts.push([as_int(x)?, as_int(y)?]);
                }
                (pts, as_bool(&args[2])?)
            } else if args.len() == 2 {
                let Value::Matrix(mat) = &args[0] else {
                    return Err("`desenhar_poligono` espera matriz de pontos.".to_owned());
                };
                let mat = mat.borrow();
                let mut pts = Vec::with_capacity(mat.rows);
                for r in 0..mat.rows {
                    let x = as_int(&mat.data[r * mat.cols])?;
                    let y = as_int(&mat.data[r * mat.cols + 1])?;
                    pts.push([x, y]);
                }
                (pts, as_bool(&args[1])?)
            } else {
                return Err("`desenhar_poligono` com aridade inválida.".to_owned());
            };
            host.draws.push(json!({
                "op": "polygon",
                "points": points,
                "filled": filled,
                "rotation": host.rotation_deg,
                "paint": host.paint_json(),
            }));
            Ok(ok_value(Value::Bool(true)))
        }
        "desenhar_texto" => {
            if args.len() < 3 {
                return Err("`desenhar_texto` espera 3 argumentos.".to_owned());
            }
            host.draws.push(json!({
                "op": "text",
                "x": as_int(&args[0])?,
                "y": as_int(&args[1])?,
                "text": as_str(&args[2])?,
                "size": host.text_size,
                "italic": host.text_italic,
                "bold": host.text_bold,
                "underline": host.text_underline,
                "font": host.font_name,
                "rotation": host.rotation_deg,
                "paint": host.paint_json(),
            }));
            Ok(Value::Void)
        }
        "largura_texto" => {
            let text = as_str(args.first().ok_or("Faltou o texto.")?)?;
            let approx = (text.chars().count() as f64 * host.text_size * 0.6).round() as i32;
            Ok(Value::Int(approx))
        }
        "altura_texto" => Ok(Value::Int(host.text_size.round() as i32)),
        "carregar_imagem" => {
            let path = resource_or_path(args.first().ok_or("Faltou o caminho da imagem.")?)?;
            let Some(meta) = host.image_catalog.get(&path).copied() else {
                return Ok(err_value(format!(
                    "Imagem `{path}` não encontrada nos recursos exportados."
                )));
            };
            let id = host.next_image_id;
            host.next_image_id += 1;
            host.images.insert(
                id,
                LoadedImage {
                    path,
                    width: meta.width,
                    height: meta.height,
                },
            );
            Ok(ok_value(Value::Int(id)))
        }
        "liberar_imagem" => {
            if let Some(arg) = args.first() {
                let id = as_int(arg)?;
                host.images.remove(&id);
            }
            Ok(Value::Void)
        }
        "largura_imagem" => {
            let id = as_int(args.first().ok_or("Faltou o id da imagem.")?)?;
            match host.images.get(&id) {
                Some(img) => Ok(ok_value(Value::Int(img.width))),
                None => Ok(err_value("Imagem não encontrada.")),
            }
        }
        "altura_imagem" => {
            let id = as_int(args.first().ok_or("Faltou o id da imagem.")?)?;
            match host.images.get(&id) {
                Some(img) => Ok(ok_value(Value::Int(img.height))),
                None => Ok(err_value("Imagem não encontrada.")),
            }
        }
        "desenhar_imagem" | "desenhar_quadro_atual_gif" => {
            if args.len() < 3 {
                return Err("`desenhar_imagem` espera 3 argumentos.".to_owned());
            }
            let x = as_int(&args[0])?;
            let y = as_int(&args[1])?;
            let id = as_int(&args[2])?;
            if let Some(img) = host.images.get(&id) {
                host.draws.push(json!({
                    "op": "image",
                    "path": img.path,
                    "x": x,
                    "y": y,
                    "opacity": host.opacity,
                    "rotation": host.rotation_deg,
                }));
            }
            Ok(Value::Void)
        }
        "desenhar_porcao_imagem" => {
            if args.len() < 7 {
                return Err("`desenhar_porcao_imagem` espera 7 argumentos.".to_owned());
            }
            let x = as_int(&args[0])?;
            let y = as_int(&args[1])?;
            let sx = as_int(&args[2])?;
            let sy = as_int(&args[3])?;
            let w = as_int(&args[4])?;
            let h = as_int(&args[5])?;
            let id = as_int(&args[6])?;
            if let Some(img) = host.images.get(&id) {
                host.draws.push(json!({
                    "op": "image_part",
                    "path": img.path,
                    "x": x,
                    "y": y,
                    "sx": sx,
                    "sy": sy,
                    "w": w,
                    "h": h,
                    "opacity": host.opacity,
                    "rotation": host.rotation_deg,
                }));
            }
            Ok(Value::Void)
        }
        _ => Err(format!(
            "Função não suportada no navegador: `Graficos.{name}`."
        )),
    })();
    Some(res)
}

fn handle_teclado(
    host: &mut GameHostState,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    let res: Result<Value, String> = (|| match name {
        "tecla_pressionada" => {
            let code = as_int(args.first().ok_or("Faltou o código da tecla.")?)?;
            Ok(Value::Bool(host.keys_down.contains(&code)))
        }
        "alguma_tecla_pressionada" => Ok(Value::Bool(!host.keys_down.is_empty())),
        "caracter_tecla" => {
            let code = as_int(args.first().ok_or("Faltou o código da tecla.")?)?;
            let ch = char::from_u32(code as u32).unwrap_or('\0');
            Ok(Value::Char(ch))
        }
        _ => Err(format!(
            "Função não suportada no navegador: `Teclado.{name}`."
        )),
    })();
    Some(res)
}

fn handle_mouse(
    host: &mut GameHostState,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    let res: Result<Value, String> = (|| match name {
        "botao_pressionado" => {
            let btn = as_int(args.first().ok_or("Faltou o botão do mouse.")?)?;
            let down = host
                .mouse_buttons
                .get(btn as usize)
                .copied()
                .unwrap_or(false);
            Ok(Value::Bool(down))
        }
        "algum_botao_pressionado" => Ok(Value::Bool(host.mouse_buttons.iter().any(|&b| b))),
        "posicao_x" => Ok(Value::Int(host.mouse_x)),
        "posicao_y" => Ok(Value::Int(host.mouse_y)),
        "ocultar_cursor" | "exibir_cursor" => Ok(Value::Void),
        _ => Err(format!(
            "Função não suportada no navegador: `Mouse.{name}`."
        )),
    })();
    Some(res)
}

fn handle_sons(
    host: &mut GameHostState,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    let res: Result<Value, String> = (|| match name {
        "carregar_som" => {
            let path = resource_or_path(args.first().ok_or("Faltou o caminho do som.")?)?;
            if !host.sound_catalog.contains_key(&path) {
                return Ok(err_value(format!(
                    "Som `{path}` não encontrado nos recursos exportados."
                )));
            }
            let id = host.next_sound_id;
            host.next_sound_id += 1;
            host.sounds.insert(id, path);
            Ok(ok_value(Value::Int(id)))
        }
        "liberar_som" => {
            if let Some(arg) = args.first() {
                let id = as_int(arg)?;
                host.sounds.remove(&id);
            }
            Ok(Value::Void)
        }
        "reproduzir_som" => {
            if args.len() < 2 {
                return Err("`reproduzir_som` espera 2 argumentos.".to_owned());
            }
            let id = as_int(&args[0])?;
            let looping = as_bool(&args[1])?;
            let Some(path) = host.sounds.get(&id).cloned() else {
                return Ok(err_value("Identificador de som não encontrado."));
            };
            host.audio.push(json!({
                "op": "play",
                "id": id,
                "path": path,
                "loop": looping,
                "volume": host.volume,
            }));
            Ok(ok_value(Value::Int(id)))
        }
        "pausar_som" => {
            let id = as_int(args.first().ok_or("Faltou o id do som.")?)?;
            host.audio.push(json!({ "op": "pause", "id": id }));
            Ok(Value::Void)
        }
        "interromper_som" => {
            let id = as_int(args.first().ok_or("Faltou o id do som.")?)?;
            host.audio.push(json!({ "op": "stop", "id": id }));
            Ok(Value::Void)
        }
        "definir_volume" => {
            if let Some(arg) = args.first() {
                host.volume = as_int(arg)?.clamp(0, 100);
            }
            Ok(Value::Void)
        }
        "obter_volume" => Ok(Value::Int(host.volume)),
        "definir_volume_reproducao" => {
            if args.len() >= 2 {
                let id = as_int(&args[0])?;
                let vol = as_int(&args[1])?.clamp(0, 100);
                host.audio
                    .push(json!({ "op": "volume", "id": id, "volume": vol }));
            }
            Ok(Value::Void)
        }
        "tocar_tom" => {
            if args.len() >= 2 {
                let freq = as_int(&args[0])?;
                let dur = as_int(&args[1])?;
                if freq > 0 && dur > 0 {
                    host.audio.push(json!({
                        "op": "tone",
                        "frequency": freq,
                        "durationMs": dur.min(10_000),
                        "volume": host.volume,
                    }));
                }
            }
            Ok(Value::Void)
        }
        "tocar_chiado" => {
            if args.len() >= 3 {
                let dur = as_int(&args[0])?;
                let brightness = as_int(&args[1])?.clamp(0, 100);
                let vol = as_int(&args[2])?.clamp(0, 100);
                if dur > 0 {
                    host.audio.push(json!({
                        "op": "noise",
                        "durationMs": dur.min(10_000),
                        "brightness": brightness,
                        "volume": vol,
                    }));
                }
            }
            Ok(Value::Void)
        }
        _ => Err(format!("Função não suportada no navegador: `Sons.{name}`.")),
    })();
    Some(res)
}

/// Inicia uma sessão de jogo a partir do JSON `{ module, width, height, title, images, sounds }`.
pub fn start(payload_json: &str) -> String {
    let payload: StartPayload = match serde_json::from_str(payload_json) {
        Ok(p) => p,
        Err(err) => return error(format!("Payload de jogo inválido: {err}")),
    };
    let mut host = GameHostState::new(&payload);
    let module = payload.module;
    let mut io = BufferIo::default();
    let (game_state, globals) = {
        let mut native_handler =
            |lib: &str, name: &str, args: &[Value]| handle_native(&mut host, lib, name, args);
        let mut const_handler = |lib: &str, name: &str| resolve_const(lib, name);
        let mut vm = Vm::new(&module, &mut io)
            .with_native_handler(&mut native_handler)
            .with_const_handler(&mut const_handler);
        let state = match vm.call_function("iniciar", Vec::new(), DEFAULT_STEP_BUDGET) {
            Ok(state) => state,
            Err(err) => return error(err.message),
        };
        let globals = vm.globals().to_vec();
        (state, globals)
    };
    let initial_draws = std::mem::take(&mut host.draws);
    let initial_audio = std::mem::take(&mut host.audio);
    let width = host.width;
    let height = host.height;
    let title = host.title.clone();

    let session_id = STORE.with(|store| {
        let mut store = store.borrow_mut();
        if store.sessions.len() >= MAX_SESSIONS {
            return Err("Muitos jogos abertos ao mesmo tempo.".to_owned());
        }
        store.next = store.next.wrapping_add(1).max(1);
        let id = store.next;
        store.sessions.insert(
            id,
            GameSession {
                module,
                globals,
                game_state,
                host,
            },
        );
        Ok(id)
    });

    match session_id {
        Ok(id) => json!({
            "ok": true,
            "session": id,
            "width": width,
            "height": height,
            "title": title,
            "draws": initial_draws,
            "audio": initial_audio,
        })
        .to_string(),
        Err(msg) => error(msg),
    }
}

/// Avança um quadro (`atualizar` + `desenhar`) com o estado de entrada em JSON.
pub fn step(session_id: u32, input_json: &str) -> String {
    let input: StepInput = match serde_json::from_str(input_json) {
        Ok(i) => i,
        Err(err) => return error(format!("Entrada de quadro inválida: {err}")),
    };
    STORE.with(|store| {
        let mut store = store.borrow_mut();
        let Some(session) = store.sessions.get_mut(&session_id) else {
            return error("A sessão do jogo já foi encerrada.");
        };
        session.host.keys_down.clear();
        for key in input.keys_down {
            session.host.keys_down.insert(key);
        }
        session.host.mouse_x = input.mouse_x;
        session.host.mouse_y = input.mouse_y;
        session.host.mouse_buttons = input.mouse_buttons;
        session.host.elapsed_ms = session
            .host
            .elapsed_ms
            .saturating_add((input.dt.max(0.0) * 1000.0) as u64);
        session.host.draws.clear();
        session.host.audio.clear();

        let dt = input.dt;
        let current_state = session.game_state.clone();
        let saved_globals = session.globals.clone();
        let mut io = BufferIo::default();
        let host_ref = &mut session.host;
        let module_ref = &session.module;

        let mut native_handler =
            |lib: &str, name: &str, args: &[Value]| handle_native(host_ref, lib, name, args);
        let mut const_handler = |lib: &str, name: &str| resolve_const(lib, name);
        let mut vm = Vm::new(module_ref, &mut io)
            .with_globals(saved_globals)
            .with_native_handler(&mut native_handler)
            .with_const_handler(&mut const_handler);

        let next_state = match vm.call_function(
            "atualizar",
            vec![current_state, Value::Real(dt)],
            DEFAULT_STEP_BUDGET,
        ) {
            Ok(next) => next,
            Err(err) => return error(err.message),
        };
        if let Err(err) =
            vm.call_function("desenhar", vec![next_state.clone()], DEFAULT_STEP_BUDGET)
        {
            return error(err.message);
        }
        session.globals = vm.globals().to_vec();
        session.game_state = next_state;

        let draws = std::mem::take(&mut session.host.draws);
        let audio = std::mem::take(&mut session.host.audio);
        json!({
            "ok": true,
            "width": session.host.width,
            "height": session.host.height,
            "draws": draws,
            "audio": audio,
        })
        .to_string()
    })
}

/// Encerra a sessão de jogo `session_id`.
pub fn close(session_id: u32) -> String {
    STORE.with(|store| {
        store.borrow_mut().sessions.remove(&session_id);
    });
    json!({ "ok": true }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executes_game_cycle_and_emits_draws_and_audio() {
        let source = r#"
            registro Jogo {
                x: inteiro,
                img: inteiro,
                som: inteiro
            }

            funcao inicio() {}

            funcao iniciar() -> Jogo {
                seja mutavel j: Jogo = Jogo { x: 10, img: -1, som: -1 };
                escolha Graficos.carregar_imagem("Sprites/nave.png") {
                    caso Resultado::Ok(id) => { j.img = id; }
                    caso Resultado::Erro(_) => {}
                }
                escolha Sons.carregar_som("Sprites/moeda.wav") {
                    caso Resultado::Ok(id) => { j.som = id; }
                    caso Resultado::Erro(_) => {}
                }
                retorne j;
            }

            funcao atualizar(jogo: Jogo, dt: real) -> Jogo {
                seja mutavel novo: Jogo = jogo;
                se (Teclado.tecla_pressionada(Teclado.TECLA_SETA_DIREITA)) {
                    novo.x = novo.x + 5;
                    Sons.tocar_tom(440, 50);
                }
                retorne novo;
            }

            funcao desenhar(jogo: Jogo) {
                Graficos.definir_cor(Graficos.COR_PRETO);
                Graficos.limpar();
                Graficos.desenhar_retangulo(jogo.x, 20, 30, 30, falso, verdadeiro);
                se (jogo.img >= 0) {
                    Graficos.desenhar_imagem(jogo.x, 50, jogo.img);
                }
            }
        "#;
        let program = ferro_frontend::lower(source).expect("lower válido");
        let module = ferro_bytecode::compile_ferro(&program).expect("compile válido");
        let payload = json!({
            "module": module,
            "width": 320,
            "height": 200,
            "title": "Teste",
            "images": { "Sprites/nave.png": { "width": 32, "height": 32 } },
            "sounds": { "Sprites/moeda.wav": { "durationMs": 120 } },
        })
        .to_string();

        let started: Json = serde_json::from_str(&start(&payload)).unwrap();
        assert_eq!(started["ok"], true, "{started}");
        let session = started["session"].as_u64().unwrap() as u32;

        let step_out: Json = serde_json::from_str(&step(
            session,
            r#"{"dt":0.016,"keysDown":[39],"mouseX":0,"mouseY":0,"mouseButtons":[false,false,false]}"#,
        ))
        .unwrap();
        assert_eq!(step_out["ok"], true, "{step_out}");
        let draws = step_out["draws"].as_array().unwrap();
        assert_eq!(draws[0]["op"], "clear");
        assert_eq!(draws[1]["op"], "rect");
        assert_eq!(draws[1]["x"], 15);
        assert_eq!(draws[2]["op"], "image");
        assert_eq!(draws[2]["path"], "Sprites/nave.png");
        let audio = step_out["audio"].as_array().unwrap();
        assert_eq!(audio[0]["op"], "tone");
        assert_eq!(audio[0]["frequency"], 440);

        let closed: Json = serde_json::from_str(&close(session)).unwrap();
        assert_eq!(closed["ok"], true);
    }

    #[test]
    fn web_export_emite_gif_como_caminho_sem_metadados_de_quadro() {
        let source = r#"
            registro Jogo { imagem: inteiro }
            funcao inicio() {}
            funcao imagem_demo() -> inteiro {
                escolha Graficos.carregar_imagem("Sprites/corrida.gif") {
                    caso Resultado::Ok(id) => { retorne id; }
                    caso Resultado::Erro(_) => { retorne -1; }
                }
            }
            funcao iniciar() -> Jogo {
                seja imagem = imagem_demo();
                retorne Jogo { imagem: imagem };
            }
            funcao atualizar(jogo: Jogo, delta: real) -> Jogo { retorne jogo; }
            funcao desenhar(jogo: Jogo) {
                Graficos.limpar();
                Graficos.desenhar_imagem(20, 30, jogo.imagem);
            }
        "#;
        let program = ferro_frontend::lower(source).expect("lower válido");
        let module = ferro_bytecode::compile_ferro(&program).expect("compile válido");
        let payload = json!({
            "module": module,
            "images": { "Sprites/corrida.gif": { "width": 24, "height": 32 } },
        })
        .to_string();

        let started: Json = serde_json::from_str(&start(&payload)).unwrap();
        assert_eq!(started["ok"], true, "{started}");
        let session = started["session"].as_u64().unwrap() as u32;
        for dt in [0.016, 1.0] {
            let output: Json =
                serde_json::from_str(&step(session, &json!({ "dt": dt }).to_string())).unwrap();
            assert_eq!(output["ok"], true, "{output}");
            let image = output["draws"]
                .as_array()
                .unwrap()
                .iter()
                .find(|draw| draw["op"] == "image")
                .unwrap();
            assert_eq!(image["path"], "Sprites/corrida.gif");
            assert!(image.get("frame").is_none());
            assert!(image.get("durationMs").is_none());
        }
        close(session);
    }
}
