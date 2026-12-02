// Runtime de jogos Web: estado local à única thread e avanço cooperativo de
// quadros. Este módulo não usa threads, locks nem canais síncronos.
#[allow(dead_code)]
mod __ferro_jogo {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::future::Future;

    use macroquad::audio::{self, PlaySoundParams, Sound};
    use macroquad::prelude as mq;

    const FONTS: [&[u8]; 4] = [
        include_bytes!("../fontes/LiberationSans-Regular.ttf"),
        include_bytes!("../fontes/LiberationSans-Italic.ttf"),
        include_bytes!("../fontes/LiberationSans-Bold.ttf"),
        include_bytes!("../fontes/LiberationSans-BoldItalic.ttf"),
    ];
    const RATE: u32 = 22_050;
    const ITALIC: u8 = 1;
    const BOLD: u8 = 2;
    const UNDERLINE: u8 = 4;

    #[derive(Clone, Copy)]
    enum Paint {
        Solid(mq::Color),
        Gradient { direction: i32, start: mq::Color, end: mq::Color },
    }

    #[derive(Clone)]
    enum Draw {
        Clear(mq::Color),
        Rectangle { x: f32, y: f32, w: f32, h: f32, filled: bool, rounded: bool, rotation: f32, paint: Paint },
        Ellipse { x: f32, y: f32, w: f32, h: f32, filled: bool, rotation: f32, paint: Paint },
        Line { x1: f32, y1: f32, x2: f32, y2: f32, paint: Paint },
        Polygon { points: Vec<(f32, f32)>, filled: bool, rotation: f32, paint: Paint },
        Text { x: f32, y: f32, text: String, size: f32, rotation: f32, style: u8, paint: Paint },
        Image { id: i32, x: f32, y: f32, rotation: f32, opacity: f32 },
    }

    struct State {
        width: i32,
        height: i32,
        color: u32,
        opacity: f32,
        current: mq::Color,
        gradient: Option<(i32, mq::Color, mq::Color)>,
        rotation: f32,
        text_size: f32,
        text_style: u8,
        draws: Vec<Draw>,
        last_frame: Vec<Draw>,
        fonts: Vec<mq::Font>,
        images: HashMap<i32, mq::Texture2D>,
        sounds: HashMap<i32, Sound>,
        next_image: i32,
        next_sound: i32,
        volume: f32,
        started: f64,
        random: u64,
    }

    thread_local! {
        static STATE: RefCell<State> = RefCell::new(State {
            width: 800, height: 600, color: 0, opacity: 1.0,
            current: mq::BLACK, gradient: None, rotation: 0.0,
            text_size: 16.0, text_style: 0, draws: Vec::new(),
            last_frame: Vec::new(), fonts: Vec::new(), images: HashMap::new(),
            sounds: HashMap::new(), next_image: 0, next_sound: 0,
            volume: 1.0, started: 0.0, random: 0x9E37_79B9_7F4A_7C15,
        });
    }

    fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
        STATE.with(|state| f(&mut state.borrow_mut()))
    }

    fn color(rgb: u32, alpha: f32) -> mq::Color {
        mq::Color::new(
            ((rgb >> 16) & 255) as f32 / 255.0,
            ((rgb >> 8) & 255) as f32 / 255.0,
            (rgb & 255) as f32 / 255.0,
            alpha.clamp(0.0, 1.0),
        )
    }

    fn paint(state: &State) -> Paint {
        state.gradient.map_or(Paint::Solid(state.current), |(direction, start, end)| {
            Paint::Gradient { direction, start, end }
        })
    }

    fn rotate(x: f32, y: f32, cx: f32, cy: f32, angle: f32) -> (f32, f32) {
        if angle == 0.0 { return (x, y); }
        let (sin, cos) = angle.sin_cos();
        let (dx, dy) = (x - cx, y - cy);
        (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
    }

    fn gradient_color(paint: Paint, t: f32) -> mq::Color {
        match paint {
            Paint::Solid(color) => color,
            Paint::Gradient { start, end, .. } => mq::Color::new(
                start.r + (end.r - start.r) * t,
                start.g + (end.g - start.g) * t,
                start.b + (end.b - start.b) * t,
                start.a + (end.a - start.a) * t,
            ),
        }
    }

    fn draw_gradient_rect(x: f32, y: f32, w: f32, h: f32, paint: Paint) {
        let (horizontal, reverse) = match paint {
            Paint::Gradient { direction: 0 | 4 | 6, .. } => (true, false),
            Paint::Gradient { direction: 1 | 5, .. } => (true, true),
            Paint::Gradient { direction: 2, .. } => (false, false),
            Paint::Gradient { direction: 3 | 7, .. } => (false, true),
            _ => (false, false),
        };
        let steps = 64;
        for index in 0..steps {
            let t = if reverse { 1.0 - index as f32 / (steps - 1) as f32 } else { index as f32 / (steps - 1) as f32 };
            if horizontal {
                mq::draw_rectangle(x + w * index as f32 / steps as f32, y, w / steps as f32 + 1.0, h, gradient_color(paint, t));
            } else {
                mq::draw_rectangle(x, y + h * index as f32 / steps as f32, w, h / steps as f32 + 1.0, gradient_color(paint, t));
            }
        }
    }

    fn draw_last_frame() {
        let frame = with(|state| state.last_frame.clone());
        mq::clear_background(mq::BLACK);
        STATE.with(|cell| {
            let state = cell.borrow();
            for command in &frame {
                match command {
                    Draw::Clear(color) => mq::clear_background(*color),
                    Draw::Rectangle { x, y, w, h, filled, rounded: _, rotation, paint } => {
                        if *filled {
                            match paint {
                                Paint::Solid(color) => mq::draw_rectangle_ex(*x, *y, *w, *h, mq::DrawRectangleParams { rotation: *rotation, offset: mq::vec2(0.5, 0.5), color: *color }),
                                _ => draw_gradient_rect(*x, *y, *w, *h, *paint),
                            }
                        } else {
                            mq::draw_rectangle_lines(*x, *y, *w, *h, 1.0, gradient_color(*paint, 0.0));
                        }
                    }
                    Draw::Ellipse { x, y, w, h, filled, rotation, paint } => {
                        let c = gradient_color(*paint, 0.0);
                        if *filled { mq::draw_ellipse(*x + *w / 2.0, *y + *h / 2.0, *w / 2.0, *h / 2.0, *rotation, c); }
                        else { mq::draw_ellipse_lines(*x + *w / 2.0, *y + *h / 2.0, *w / 2.0, *h / 2.0, rotation.to_degrees(), 1.0, c); }
                    }
                    Draw::Line { x1, y1, x2, y2, paint } => mq::draw_line(*x1, *y1, *x2, *y2, 1.0, gradient_color(*paint, 0.0)),
                    Draw::Polygon { points, filled, rotation, paint } => {
                        if points.len() < 2 { continue; }
                        let cx = points.iter().map(|p| p.0).sum::<f32>() / points.len() as f32;
                        let cy = points.iter().map(|p| p.1).sum::<f32>() / points.len() as f32;
                        let points = points.iter().map(|&(x, y)| rotate(x, y, cx, cy, *rotation)).collect::<Vec<_>>();
                        let color = gradient_color(*paint, 0.0);
                        if *filled {
                            for i in 1..points.len() - 1 {
                                mq::draw_triangle(mq::vec2(points[0].0, points[0].1), mq::vec2(points[i].0, points[i].1), mq::vec2(points[i + 1].0, points[i + 1].1), color);
                            }
                        } else {
                            for i in 0..points.len() {
                                let a = points[i]; let b = points[(i + 1) % points.len()];
                                mq::draw_line(a.0, a.1, b.0, b.1, 1.0, color);
                            }
                        }
                    }
                    Draw::Text { x, y, text, size, rotation, style, paint } => {
                        let font_index = usize::from(*style & ITALIC != 0) + 2 * usize::from(*style & BOLD != 0);
                        let font = state.fonts.get(font_index);
                        let color = gradient_color(*paint, 0.0);
                        mq::draw_text_ex(text, *x, *y, mq::TextParams { font, font_size: (*size).max(1.0) as u16, rotation: *rotation, color, ..Default::default() });
                        if style & UNDERLINE != 0 {
                            let width = mq::measure_text(text, font, (*size).max(1.0) as u16, 1.0).width;
                            mq::draw_line(*x, *y + 2.0, *x + width, *y + 2.0, 1.0, color);
                        }
                    }
                    Draw::Image { id, x, y, rotation: _, opacity } => {
                        if let Some(texture) = state.images.get(id) {
                            mq::draw_texture(texture, *x, *y, mq::Color::new(1.0, 1.0, 1.0, *opacity));
                        }
                    }
                }
            }
        });
    }

    pub async fn executar<S, I, U, D, IF, UF, DF>(largura: i32, altura: i32, iniciar: I, mut atualizar: U, mut desenhar: D)
    where
        S: Clone,
        I: FnOnce() -> IF,
        IF: Future<Output = S>,
        U: FnMut(S, f64) -> UF,
        UF: Future<Output = S>,
        D: FnMut(S) -> DF,
        DF: Future<Output = ()>,
    {
        mq::prevent_quit();
        mq::request_new_screen_size(largura as f32, altura as f32);
        let fonts = FONTS.iter().filter_map(|bytes| mq::load_ttf_font_from_bytes(bytes).ok()).collect();
        with(|state| {
            state.width = largura; state.height = altura; state.fonts = fonts; state.started = mq::get_time();
        });
        let mut state = iniciar().await;
        loop {
            if tecla_pressionada(27) || mq::is_quit_requested() { break; }
            let delta = mq::get_frame_time().clamp(0.0, 0.05) as f64;
            state = atualizar(state, delta).await;
            desenhar(state.clone()).await;
            draw_last_frame();
            mq::next_frame().await;
        }
    }

    pub fn iniciar_modo_grafico(_redimensionavel: bool) {}
    pub fn encerrar_modo_grafico() {}
    pub fn largura_janela() -> i32 { with(|state| state.width) }
    pub fn altura_janela() -> i32 { with(|state| state.height) }
    pub fn definir_titulo_janela(_titulo: &str) {}
    pub fn definir_dimensoes_janela(largura: i32, altura: i32) { with(|state| { state.width = largura; state.height = altura; }); mq::request_new_screen_size(largura as f32, altura as f32); }
    pub fn definir_cor(cor: i32) { with(|state| { state.color = cor as u32; state.current = color(state.color, state.opacity); state.gradient = None; }); }
    pub fn criar_cor(r: i32, g: i32, b: i32) -> Result<i32, String> {
        if [r, g, b].iter().any(|value| !(0..=255).contains(value)) { return Err("Cada componente de cor deve estar entre 0 e 255.".into()); }
        Ok((0xFF00_0000u32 | ((r as u32) << 16) | ((g as u32) << 8) | b as u32) as i32)
    }
    pub fn definir_gradiente(tipo: i32, cor_inicio: i32, cor_fim: i32) { with(|state| { state.gradient = Some((tipo, color(cor_inicio as u32, state.opacity), color(cor_fim as u32, state.opacity))); }); }
    pub fn definir_opacidade(opacidade: i32) { with(|state| { state.opacity = opacidade.clamp(0, 255) as f32 / 255.0; state.current = color(state.color, state.opacity); }); }
    pub fn definir_rotacao(graus: i32) { with(|state| state.rotation = (graus as f32).to_radians()); }
    pub fn definir_tamanho_texto(tamanho: f64) { with(|state| state.text_size = tamanho as f32); }
    pub fn definir_estilo_texto(italico: bool, negrito: bool, sublinhado: bool) { with(|state| state.text_style = (italico as u8) * ITALIC | (negrito as u8) * BOLD | (sublinhado as u8) * UNDERLINE); }

    pub fn limpar() { with(|state| { state.draws.push(Draw::Clear(state.current)); }); }
    pub fn renderizar() { with(|state| { state.last_frame = std::mem::take(&mut state.draws); }); }
    pub fn desenhar_retangulo(x: i32, y: i32, w: i32, h: i32, arredondado: bool, preencher: bool) {
        with(|state| state.draws.push(Draw::Rectangle { x: x as f32, y: y as f32, w: w as f32, h: h as f32, filled: preencher, rounded: arredondado, rotation: state.rotation, paint: paint(state) }));
    }
    pub fn desenhar_elipse(x: i32, y: i32, w: i32, h: i32, preencher: bool) {
        with(|state| state.draws.push(Draw::Ellipse { x: x as f32, y: y as f32, w: w as f32, h: h as f32, filled: preencher, rotation: state.rotation, paint: paint(state) }));
    }
    pub fn desenhar_linha(x1: i32, y1: i32, x2: i32, y2: i32) {
        with(|state| state.draws.push(Draw::Line { x1: x1 as f32, y1: y1 as f32, x2: x2 as f32, y2: y2 as f32, paint: paint(state) }));
    }
    pub fn desenhar_poligono(xs: Vec<i32>, ys: Vec<i32>, preencher: bool) -> Result<bool, String> {
        if xs.len() != ys.len() { return Err("As listas de coordenadas do polígono precisam ter o mesmo tamanho.".into()); }
        with(|state| state.draws.push(Draw::Polygon { points: xs.into_iter().zip(ys).map(|(x,y)| (x as f32,y as f32)).collect(), filled: preencher, rotation: state.rotation, paint: paint(state) }));
        Ok(true)
    }
    pub fn desenhar_texto(x: i32, y: i32, texto: &str) {
        with(|state| state.draws.push(Draw::Text { x: x as f32, y: y as f32 + state.text_size, text: texto.to_owned(), size: state.text_size, rotation: state.rotation, style: state.text_style, paint: paint(state) }));
    }
    pub fn largura_texto(texto: &str) -> i32 {
        with(|state| mq::measure_text(texto, state.fonts.first(), state.text_size.max(1.0) as u16, 1.0).width.round() as i32)
    }

    pub fn carregar_imagem(caminho: &str) -> Result<i32, String> {
        let bytes = super::__ferro_resources::get(caminho).ok_or_else(|| format!("O recurso de imagem `{caminho}` não foi incorporado à exportação."))?;
        let image = image::load_from_memory(bytes).map_err(|error| format!("Não foi possível carregar a imagem `{caminho}`: {error}"))?.to_rgba8();
        let (width, height) = image.dimensions();
        let texture = mq::Texture2D::from_rgba8(width as u16, height as u16, image.as_raw());
        texture.set_filter(mq::FilterMode::Nearest);
        Ok(with(|state| { let id = state.next_image; state.next_image += 1; state.images.insert(id, texture); id }))
    }
    pub fn desenhar_imagem(x: i32, y: i32, imagem: i32) { with(|state| state.draws.push(Draw::Image { id: imagem, x: x as f32, y: y as f32, rotation: state.rotation, opacity: state.opacity })); }

    pub fn tecla_pressionada(tecla: i32) -> bool { key_code(tecla).is_some_and(mq::is_key_down) }
    pub fn alguma_tecla_pressionada() -> bool { !mq::get_keys_down().is_empty() }
    pub async fn ler_tecla() -> Result<i32, String> {
        loop {
            if let Some(key) = mq::get_keys_released().into_iter().find_map(ferro_key) { return Ok(key); }
            draw_last_frame(); mq::next_frame().await;
        }
    }
    pub fn caracter_tecla(tecla: i32) -> char { char::from_u32(tecla as u32).unwrap_or('\0') }
    pub fn botao_pressionado(botao: i32) -> bool { mq::is_mouse_button_down(mouse_button(botao)) }
    pub fn algum_botao_pressionado() -> bool { mq::is_mouse_button_down(mq::MouseButton::Left) || mq::is_mouse_button_down(mq::MouseButton::Right) || mq::is_mouse_button_down(mq::MouseButton::Middle) }
    pub async fn ler_botao() -> Result<i32, String> {
        loop {
            for (button, code) in [(mq::MouseButton::Left, 0), (mq::MouseButton::Right, 1), (mq::MouseButton::Middle, 2)] {
                if mq::is_mouse_button_released(button) { return Ok(code); }
            }
            draw_last_frame(); mq::next_frame().await;
        }
    }
    pub fn posicao_x() -> i32 { mq::mouse_position().0.round() as i32 }
    pub fn posicao_y() -> i32 { mq::mouse_position().1.round() as i32 }

    fn key_code(key: i32) -> Option<mq::KeyCode> {
        Some(match key {
            10 | 13 => mq::KeyCode::Enter, 27 => mq::KeyCode::Escape,
            32 => mq::KeyCode::Space, 37 => mq::KeyCode::Left, 38 => mq::KeyCode::Up,
            39 => mq::KeyCode::Right, 40 => mq::KeyCode::Down, 8 => mq::KeyCode::Backspace,
            65 => mq::KeyCode::A, 66 => mq::KeyCode::B, 67 => mq::KeyCode::C,
            68 => mq::KeyCode::D, 69 => mq::KeyCode::E, 70 => mq::KeyCode::F,
            71 => mq::KeyCode::G, 72 => mq::KeyCode::H, 73 => mq::KeyCode::I,
            74 => mq::KeyCode::J, 75 => mq::KeyCode::K, 76 => mq::KeyCode::L,
            77 => mq::KeyCode::M, 78 => mq::KeyCode::N, 79 => mq::KeyCode::O,
            80 => mq::KeyCode::P, 81 => mq::KeyCode::Q, 82 => mq::KeyCode::R,
            83 => mq::KeyCode::S, 84 => mq::KeyCode::T, 85 => mq::KeyCode::U,
            86 => mq::KeyCode::V, 87 => mq::KeyCode::W, 88 => mq::KeyCode::X,
            89 => mq::KeyCode::Y, 90 => mq::KeyCode::Z,
            _ => return None,
        })
    }
    fn ferro_key(key: mq::KeyCode) -> Option<i32> {
        Some(match key {
            mq::KeyCode::Enter => 10, mq::KeyCode::Escape => 27, mq::KeyCode::Space => 32,
            mq::KeyCode::Left => 37, mq::KeyCode::Up => 38, mq::KeyCode::Right => 39,
            mq::KeyCode::Down => 40, mq::KeyCode::Backspace => 8,
            mq::KeyCode::A => 65, mq::KeyCode::B => 66, mq::KeyCode::C => 67,
            mq::KeyCode::D => 68, mq::KeyCode::E => 69, mq::KeyCode::F => 70,
            mq::KeyCode::G => 71, mq::KeyCode::H => 72, mq::KeyCode::I => 73,
            mq::KeyCode::J => 74, mq::KeyCode::K => 75, mq::KeyCode::L => 76,
            mq::KeyCode::M => 77, mq::KeyCode::N => 78, mq::KeyCode::O => 79,
            mq::KeyCode::P => 80, mq::KeyCode::Q => 81, mq::KeyCode::R => 82,
            mq::KeyCode::S => 83, mq::KeyCode::T => 84, mq::KeyCode::U => 85,
            mq::KeyCode::V => 86, mq::KeyCode::W => 87, mq::KeyCode::X => 88,
            mq::KeyCode::Y => 89, mq::KeyCode::Z => 90,
            _ => return None,
        })
    }
    fn mouse_button(button: i32) -> mq::MouseButton { match button { 1 => mq::MouseButton::Right, 2 => mq::MouseButton::Middle, _ => mq::MouseButton::Left } }

    pub async fn carregar_som(caminho: &str) -> Result<i32, String> {
        let bytes = super::__ferro_resources::get(caminho).ok_or_else(|| format!("O recurso de som `{caminho}` não foi incorporado à exportação."))?;
        let sound = audio::load_sound_from_bytes(bytes).await.map_err(|error| format!("Não foi possível carregar o som `{caminho}`: {error}"))?;
        Ok(with(|state| { let id = state.next_sound; state.next_sound += 1; state.sounds.insert(id, sound); id }))
    }
    pub fn reproduzir_som(som: i32, repetir: bool) -> Result<i32, String> {
        with(|state| {
            let sound = state.sounds.get(&som).ok_or_else(|| "O identificador do som não foi encontrado.".to_owned())?;
            audio::play_sound(sound, PlaySoundParams { looped: repetir, volume: state.volume });
            Ok(som)
        })
    }

    fn wav(samples: &[f32]) -> Vec<u8> {
        let data_len = samples.len() * 2;
        let mut bytes = Vec::with_capacity(44 + data_len);
        bytes.extend_from_slice(b"RIFF"); bytes.extend_from_slice(&(36u32 + data_len as u32).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt "); bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&RATE.to_le_bytes()); bytes.extend_from_slice(&(RATE * 2).to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes()); bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data"); bytes.extend_from_slice(&(data_len as u32).to_le_bytes());
        for sample in samples { bytes.extend_from_slice(&((*sample * i16::MAX as f32).clamp(i16::MIN as f32, i16::MAX as f32) as i16).to_le_bytes()); }
        bytes
    }
    pub async fn tocar_tom(frequencia: i32, duracao: i32) {
        if frequencia <= 0 || duracao <= 0 { return; }
        let count = (RATE as u64 * duracao.min(10_000) as u64 / 1000) as usize;
        let step = std::f32::consts::TAU * frequencia as f32 / RATE as f32;
        let samples = (0..count).map(|i| (i as f32 * step).sin() * 0.2).collect::<Vec<_>>();
        if let Ok(sound) = audio::load_sound_from_bytes(&wav(&samples)).await {
            audio::play_sound_once(&sound);
            with(|state| { state.sounds.insert(-1 - state.sounds.len() as i32, sound); });
        }
    }
    pub async fn tocar_chiado(duracao: i32, brilho: i32, volume: i32) {
        if duracao <= 0 { return; }
        let count = (RATE as u64 * duracao.min(10_000) as u64 / 1000) as usize;
        let cutoff = 150.0 * 60f32.powf(brilho.clamp(0,100) as f32 / 100.0);
        let alpha = 1.0 - (-std::f32::consts::TAU * cutoff / RATE as f32).exp();
        let (mut seed, mut low, mut filtered) = (duracao as u32 ^ 0x9E37_79B9, 0.0f32, 0.0f32);
        let samples = (0..count).map(|_| {
            seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5;
            let white = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
            low += alpha * (white - low); filtered += alpha * (low - filtered);
            filtered * volume.clamp(0,100) as f32 / 100.0 * 0.2
        }).collect::<Vec<_>>();
        if let Ok(sound) = audio::load_sound_from_bytes(&wav(&samples)).await {
            audio::play_sound_once(&sound);
            with(|state| { state.sounds.insert(-1 - state.sounds.len() as i32, sound); });
        }
    }

    pub fn tempo_decorrido() -> i32 { with(|state| ((mq::get_time() - state.started) * 1000.0).clamp(0.0, i32::MAX as f64) as i32) }
    pub async fn aguarde(ms: i32) {
        if ms <= 0 { return; }
        let until = mq::get_time() + ms.min(60_000) as f64 / 1000.0;
        while mq::get_time() < until { draw_last_frame(); mq::next_frame().await; }
    }
    pub fn sorteia(minimo: i32, maximo: i32) -> Result<i32, String> {
        if minimo > maximo { return Err(format!("O valor mínimo ({minimo}) não pode ser maior que o máximo ({maximo})")); }
        with(|state| {
            let mut x = state.random; x ^= x << 13; x ^= x >> 7; x ^= x << 17; state.random = x;
            let span = (maximo as i64 - minimo as i64 + 1) as u64;
            Ok((minimo as i64 + (x % span) as i64) as i32)
        })
    }
}

#[allow(dead_code)]
mod __ferro_web {
    use macroquad::prelude as mq;

    const MAX_SLEEP_MS: i32 = 60_000;
    pub fn tempo_decorrido() -> i32 { super::__ferro_jogo::tempo_decorrido() }
    pub fn sorteia(minimo: i32, maximo: i32) -> Result<i32, String> { super::__ferro_jogo::sorteia(minimo, maximo) }
    pub fn definir_semente(_semente: i32) {}
    pub async fn aguarde(ms: i32) {
        if ms < 0 { panic!("O intervalo de espera em `Util.aguarde` não pode ser negativo."); }
        if ms > MAX_SLEEP_MS { panic!("O intervalo de espera excede o limite de {MAX_SLEEP_MS} ms por chamada."); }
        super::__ferro_jogo::aguarde(ms).await;
    }
    #[allow(unused)]
    fn _frame_time() -> f64 { mq::get_time() }
}
