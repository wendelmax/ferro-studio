// Runtime dos jogos exportados (Graficos, Teclado, Mouse e Sons) pelo
// Macroquad. O programa Ferro traduzido roda numa thread; cada `renderizar`
// entrega a lista de desenho do quadro à thread principal, que tem o laço do
// Macroquad, e espera ela pegar. Os cálculos (centro da rotação, opacidade,
// medida do texto) são os da VM do Ferro Studio, e o desenho é o da janela
// de jogo do executor: o jogo exportado sai igual ao que roda na IDE.
mod __ferro_jogo {
    use std::cell::RefCell;
    use std::collections::{HashMap, HashSet};
    use std::sync::{Arc, Condvar, Mutex, OnceLock, mpsc};
    use std::time::Instant;

    use macroquad::prelude as mq;

    const FONTS: [&[u8]; 4] = [
        include_bytes!("../fontes/LiberationSans-Regular.ttf"),
        include_bytes!("../fontes/LiberationSans-Italic.ttf"),
        include_bytes!("../fontes/LiberationSans-Bold.ttf"),
        include_bytes!("../fontes/LiberationSans-BoldItalic.ttf"),
    ];
    const ITALIC: u8 = 1;
    const BOLD: u8 = 2;
    const UNDERLINE: u8 = 4;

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

    fn fail(message: &str) -> ! {
        eprintln!("Erro de execução: {message}");
        std::process::exit(1);
    }

    // ------------------------------------------------------------ entre threads

    #[derive(Clone, Copy)]
    enum Paint {
        Solid([f32; 4]),
        Gradient {
            from: (f32, f32),
            to: (f32, f32),
            start: [f32; 4],
            end: [f32; 4],
        },
    }

    impl Paint {
        fn at(&self, (x, y): (f32, f32)) -> mq::Color {
            match *self {
                Paint::Solid(c) => mq::Color::new(c[0], c[1], c[2], c[3]),
                Paint::Gradient {
                    from,
                    to,
                    start,
                    end,
                } => {
                    let (ax, ay) = (to.0 - from.0, to.1 - from.1);
                    let length = ax * ax + ay * ay;
                    let t = (((x - from.0) * ax + (y - from.1) * ay) / length).clamp(0.0, 1.0);
                    let mix = |i: usize| start[i] + (end[i] - start[i]) * t;
                    mq::Color::new(mix(0), mix(1), mix(2), mix(3))
                }
            }
        }

        fn first(&self) -> [f32; 4] {
            match *self {
                Paint::Solid(c) => c,
                Paint::Gradient { start, .. } => start,
            }
        }
    }

    enum Draw {
        Fill {
            points: Vec<(f32, f32)>,
            paint: Paint,
        },
        Stroke {
            points: Vec<(f32, f32)>,
            closed: bool,
            color: [f32; 4],
        },
        Text {
            text: String,
            x: f32,
            y: f32,
            angle: f32,
            /// Índice da fonte: 0 a 3 as embutidas (pelo estilo), depois as
            /// carregadas com `carregar_fonte`.
            font: usize,
            size: f32,
            color: [f32; 4],
            underline: Option<((f32, f32), (f32, f32))>,
        },
        Image {
            id: u32,
            dest: (f32, f32, f32, f32),
            source: Option<(f32, f32, f32, f32)>,
            opacity: f32,
            rotation: (f32, f32, f32),
        },
    }

    struct Picture {
        width: u16,
        height: u16,
        rgba: Vec<u8>,
    }

    struct Frame {
        uploads: Vec<(u32, Arc<Picture>)>,
        releases: Vec<u32>,
        draws: Vec<Draw>,
    }

    enum Command {
        Resize(i32, i32),
        /// `renderizar_imagem`: desenha o quadro numa imagem e devolve os pixels.
        Snapshot {
            frame: Frame,
            width: i32,
            height: i32,
            reply: mpsc::Sender<Vec<u8>>,
        },
        LoadFont(usize, Vec<u8>),
        FullScreen(bool),
        Cursor(bool),
        LoadSound(i32, Vec<u8>),
        ReleaseSound(i32),
        Play { sound: i32, looped: bool, volume: f32 },
        /// Toca a partir do meio: `cut` é o WAV recortado; com `looped`, depois
        /// dele o som inteiro repete (`after` segundos depois).
        PlayFrom {
            sound: i32,
            cut: Vec<u8>,
            looped: bool,
            volume: f32,
            after: f64,
        },
        Stop(i32),
        Volume(i32, f32),
        Tone(Vec<u8>),
    }

    #[derive(Default)]
    struct Input {
        keys: HashSet<i32>,
        last_key: i32,
        key_releases: u64,
        mouse: (i32, i32),
        buttons: [bool; 3],
        last_button: i32,
        button_releases: u64,
        closed: bool,
    }

    struct Shared {
        input: Mutex<Input>,
        changed: Condvar,
        size: Mutex<(i32, i32)>,
        commands: Mutex<mpsc::Sender<Command>>,
        frames: mpsc::SyncSender<Frame>,
    }

    static SHARED: OnceLock<Shared> = OnceLock::new();

    fn shared() -> &'static Shared {
        SHARED.get().expect("janela do jogo iniciada")
    }

    fn command(command: Command) {
        let _ = shared()
            .commands
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .send(command);
    }

    // ------------------------------------------------- a thread do programa

    struct State {
        open: bool,
        width: i32,
        height: i32,
        color: u32,
        opacity: u8,
        current: [f32; 4],
        gradient: Option<(u8, [f32; 4], [f32; 4])>,
        rotation: f32,
        size: f32,
        style: u8,
        draws: Vec<Draw>,
        images: HashMap<i32, Animation>,
        uploaded: HashSet<u32>,
        uploads: Vec<(u32, Arc<Picture>)>,
        releases: Vec<u32>,
        next_image: i32,
        next_uid: u32,
        sounds: HashMap<i32, Clip>,
        next_sound: i32,
        volume: i32,
        fonts: Vec<fontdue::Font>,
        /// Fontes do aluno (`carregar_fonte`): família e fonte; a de índice
        /// `i` é a fonte `4 + i` na janela.
        loaded_fonts: Vec<(String, fontdue::Font)>,
        family: String,
    }

    /// Uma imagem: um quadro, ou os quadros de um GIF animado (com o
    /// intervalo de cada um em centésimos de segundo).
    struct Animation {
        frames: Vec<(u32, Arc<Picture>, i32)>,
        gif: bool,
        current: usize,
        last_draw_ms: u64,
    }

    /// Um som carregado: como na VM, o endereço do som é o da reprodução.
    struct Clip {
        path: String,
        wav: Option<Arc<Wav>>,
        duration_ms: u64,
        volume: i32,
        start_ms: u64,
        playing: Option<Instant>,
        looping: bool,
        resume: bool,
    }

    /// O cabeçalho e as amostras de um WAV PCM, para recortar.
    struct Wav {
        format: Vec<u8>,
        data: Vec<u8>,
        byte_rate: u64,
        block: u64,
    }

    thread_local! {
        static G: RefCell<State> = RefCell::new(State {
            open: false,
            width: 640,
            height: 480,
            color: 0,
            opacity: 255,
            current: [0.0, 0.0, 0.0, 1.0],
            gradient: None,
            rotation: 0.0,
            size: 12.0,
            style: 0,
            draws: Vec::new(),
            images: HashMap::new(),
            uploaded: HashSet::new(),
            uploads: Vec::new(),
            releases: Vec::new(),
            next_image: 0,
            next_uid: 0,
            sounds: HashMap::new(),
            next_sound: 0,
            volume: 100,
            loaded_fonts: Vec::new(),
            family: String::new(),
            fonts: FONTS
                .iter()
                .map(|bytes| {
                    fontdue::Font::from_bytes(*bytes, fontdue::FontSettings::default())
                        .expect("fonte embutida")
                })
                .collect(),
        });
    }

    fn rgba(argb: u32) -> [f32; 4] {
        [
            ((argb >> 16) & 0xFF) as f32 / 255.0,
            ((argb >> 8) & 0xFF) as f32 / 255.0,
            (argb & 0xFF) as f32 / 255.0,
            ((argb >> 24) & 0xFF) as f32 / 255.0,
        ]
    }

    impl State {
        fn argb(&self, rgb: u32) -> [f32; 4] {
            rgba(((self.opacity as u32) << 24) | (rgb & 0x00FF_FFFF))
        }

        fn paint(&self, x: f32, y: f32, w: f32, h: f32) -> Paint {
            let Some((direction, start, end)) = self.gradient else {
                return Paint::Solid(self.current);
            };
            let [x0, y0, x1, y1] = GRADIENT_DIRECTIONS
                .get(direction as usize)
                .copied()
                .unwrap_or(GRADIENT_DIRECTIONS[0]);
            let from = (x + x0 * w, y + y0 * h);
            let to = (x + x1 * w, y + y1 * h);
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

        fn rotate(&self, points: Vec<(f32, f32)>, cx: i32, cy: i32) -> Vec<(f32, f32)> {
            if self.rotation == 0.0 {
                return points;
            }
            let (sin, cos) = self.rotation.sin_cos();
            let (cx, cy) = (cx as f32, cy as f32);
            points
                .into_iter()
                .map(|(x, y)| {
                    let (dx, dy) = (x - cx, y - cy);
                    (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
                })
                .collect()
        }

        fn shape(&mut self, points: Vec<(f32, f32)>, fill: bool, bounds: (f32, f32, f32, f32)) {
            let paint = self.paint(bounds.0, bounds.1, bounds.2, bounds.3);
            if fill {
                self.draws.push(Draw::Fill { points, paint });
            } else {
                self.draws.push(Draw::Stroke {
                    points,
                    closed: true,
                    color: paint.first(),
                });
            }
        }

        /// A fonte do texto: a carregada com a família escolhida, ou a
        /// embutida do estilo.
        fn font_index(&self) -> usize {
            self.loaded_fonts
                .iter()
                .position(|(family, _)| family.eq_ignore_ascii_case(&self.family))
                .map_or((self.style & (BOLD | ITALIC)) as usize, |i| FONTS.len() + i)
        }

        fn font(&self) -> &fontdue::Font {
            match self.font_index().checked_sub(FONTS.len()) {
                Some(i) => &self.loaded_fonts[i].1,
                None => &self.fonts[self.font_index()],
            }
        }

        fn text_width(&self, text: &str) -> i32 {
            let font = self.font();
            text.chars()
                .map(|c| font.metrics(c, self.size).advance_width.round() as i32)
                .sum()
        }

        fn text_height(&self) -> i32 {
            match self.font().horizontal_line_metrics(self.size) {
                Some(m) => {
                    m.ascent.round() as i32 - (-m.descent).round() as i32 + m.line_gap.round() as i32 + 1
                }
                None => self.size.round() as i32,
            }
        }
    }

    fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
        G.with(|g| f(&mut g.borrow_mut()))
    }

    fn require_window(state: &State) {
        if !state.open {
            fail("O modo gráfico não foi iniciado.");
        }
    }

    fn rect_points(x: f32, y: f32, w: f32, h: f32) -> Vec<(f32, f32)> {
        vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
    }

    fn ellipse_points(x: f32, y: f32, w: f32, h: f32) -> Vec<(f32, f32)> {
        let (rx, ry) = (w / 2.0, h / 2.0);
        let (cx, cy) = (x + rx, y + ry);
        let steps = ((rx + ry) * 1.5).clamp(16.0, 160.0) as usize;
        (0..steps)
            .map(|i| {
                let a = i as f32 / steps as f32 * std::f32::consts::TAU;
                (cx + a.cos() * rx, cy + a.sin() * ry)
            })
            .collect()
    }

    fn rounded_points(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Vec<(f32, f32)> {
        if radius <= 0.0 {
            return rect_points(x, y, w, h);
        }
        let corners = [
            ((x + w - radius, y + radius), -90.0f32),
            ((x + w - radius, y + h - radius), 0.0),
            ((x + radius, y + h - radius), 90.0),
            ((x + radius, y + radius), 180.0),
        ];
        let mut points = Vec::new();
        for ((cx, cy), start) in corners {
            for step in 0..=6 {
                let a = (start + step as f32 * 15.0).to_radians();
                points.push((cx + a.cos() * radius, cy + a.sin() * radius));
            }
        }
        points
    }

    // ----------------------------------------------------------- Graficos

    pub fn iniciar_modo_grafico(_manter_visivel: bool) {
        with(|g| g.open = true);
    }

    pub fn encerrar_modo_grafico() {
        with(|g| g.open = false);
    }

    pub fn fechar_janela() {
        std::process::exit(0);
    }

    pub fn minimizar_janela() {}
    pub fn restaurar_janela() {}
    pub fn ocultar_borda_janela() {}
    pub fn exibir_borda_janela() {}
    pub fn definir_titulo_janela(_titulo: &str) {}
    pub fn definir_icone_janela(_imagem: i32) {}

    pub fn definir_dimensoes_janela(largura: i32, altura: i32) {
        if largura <= 0 || altura <= 0 {
            fail("As dimensões da janela precisam ser positivas.");
        }
        with(|g| {
            g.width = largura;
            g.height = altura;
        });
        *shared().size.lock().unwrap_or_else(|e| e.into_inner()) = (largura, altura);
        command(Command::Resize(largura, altura));
    }

    pub fn entrar_modo_tela_cheia() {
        command(Command::FullScreen(true));
    }

    pub fn sair_modo_tela_cheia() {
        command(Command::FullScreen(false));
    }

    pub fn largura_janela() -> i32 {
        with(|g| g.width)
    }

    pub fn altura_janela() -> i32 {
        with(|g| g.height)
    }

    pub fn largura_tela() -> i32 {
        1920
    }

    pub fn altura_tela() -> i32 {
        1080
    }

    pub fn limpar() {
        with(|g| {
            require_window(g);
            let (w, h) = (g.width as f32, g.height as f32);
            g.shape(rect_points(0.0, 0.0, w, h), true, (0.0, 0.0, w, h));
        });
    }

    pub fn renderizar() {
        let frame = with(|g| {
            require_window(g);
            Frame {
                uploads: std::mem::take(&mut g.uploads),
                releases: std::mem::take(&mut g.releases),
                draws: std::mem::take(&mut g.draws),
            }
        });
        if shared().frames.send(frame).is_err() {
            std::process::exit(0);
        }
    }

    pub fn definir_cor(cor: i32) {
        with(|g| {
            g.color = cor as u32 & 0x00FF_FFFF;
            g.current = g.argb(g.color);
            g.gradient = None;
        });
    }

    pub fn definir_gradiente(tipo: i32, cor1: i32, cor2: i32) {
        with(|g| {
            let (c1, c2) = (g.argb(cor1 as u32), g.argb(cor2 as u32));
            g.gradient = Some((tipo as u8, c1, c2));
        });
    }

    pub fn definir_opacidade(opacidade: i32) {
        if !(0..=255).contains(&opacidade) {
            fail("O valor da opacidade deve esta entre 0 e 255");
        }
        with(|g| {
            g.opacity = opacidade as u8;
            g.current = g.argb(g.color);
            g.gradient = None;
        });
    }

    pub fn definir_rotacao(graus: i32) {
        with(|g| g.rotation = ((graus % 360) as f32).to_radians());
    }

    pub fn criar_cor(r: i32, g: i32, b: i32) -> Result<i32, String> {
        if [r, g, b].iter().any(|c| !(0..=255).contains(c)) {
            return Err("Erro ao criar a cor, os valor dos tons deve estar entre 0 e 255".into());
        }
        Ok((0xFF00_0000_u32 | ((r as u32) << 16) | ((g as u32) << 8) | b as u32) as i32)
    }

    pub fn obter_rgb(cor: i32, canal: i32) -> i32 {
        match canal {
            0 => (cor & 0xff0000) >> 16,
            1 => (cor & 0x00ff00) >> 8,
            2 => cor & 0x0000ff,
            _ => 0,
        }
    }

    pub fn desenhar_retangulo(x: i32, y: i32, w: i32, h: i32, arredondado: bool, preencher: bool) {
        with(|g| {
            require_window(g);
            if w < 0 || h < 0 {
                return;
            }
            let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
            let points = if arredondado {
                rounded_points(fx, fy, fw, fh, (fw.min(fh) * 0.2).floor() / 2.0)
            } else {
                rect_points(fx, fy, fw, fh)
            };
            let points = g.rotate(points, x + (w >> 1), y + (h >> 1));
            g.shape(points, preencher, (fx, fy, fw, fh));
        });
    }

    pub fn desenhar_elipse(x: i32, y: i32, w: i32, h: i32, preencher: bool) {
        with(|g| {
            require_window(g);
            if w < 0 || h < 0 {
                return;
            }
            let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
            let points = g.rotate(ellipse_points(fx, fy, fw, fh), x + (w >> 1), y + (h >> 1));
            g.shape(points, preencher, (fx, fy, fw, fh));
        });
    }

    pub fn desenhar_linha(x1: i32, y1: i32, x2: i32, y2: i32) {
        with(|g| {
            require_window(g);
            let points = vec![(x1 as f32, y1 as f32), (x2 as f32, y2 as f32)];
            let points = g.rotate(
                points,
                x1 + ((x1 - x2).abs() >> 1),
                y1 + ((y1 - y2).abs() >> 1),
            );
            let paint = g.paint(x1 as f32, y1 as f32, (x2 - x1) as f32, (y2 - y1) as f32);
            g.draws.push(Draw::Stroke {
                points,
                closed: false,
                color: paint.first(),
            });
        });
    }

    pub fn desenhar_ponto(x: i32, y: i32) {
        with(|g| {
            require_window(g);
            let (fx, fy) = (x as f32, y as f32);
            g.shape(rect_points(fx, fy, 1.0, 1.0), true, (fx, fy, 1.0, 1.0));
        });
    }

    pub fn desenhar_poligono(xs: Vec<i32>, ys: Vec<i32>, preencher: bool) -> Result<bool, String> {
        with(|g| {
            require_window(g);
            let points: Vec<(i32, i32)> = xs.iter().copied().zip(ys.iter().copied()).collect();
            if points.is_empty() {
                return Ok(true);
            }
            let n = points.len() as i64;
            let cx = (points.iter().map(|p| p.0 as i64).sum::<i64>() / n) as i32;
            let cy = (points.iter().map(|p| p.1 as i64).sum::<i64>() / n) as i32;
            let (mut left, mut top, mut right, mut bottom) =
                (points[0].0, points[0].1, points[0].0, points[0].1);
            for &(x, y) in &points {
                left = left.min(x);
                right = right.max(x);
                top = top.min(y);
                bottom = bottom.max(y);
            }
            let floats = points.iter().map(|&(x, y)| (x as f32, y as f32)).collect();
            let rotated = g.rotate(floats, cx, cy);
            g.shape(
                rotated,
                preencher,
                (left as f32, top as f32, (right - left) as f32, (bottom - top) as f32),
            );
            Ok(true)
        })
    }

    pub fn desenhar_texto(x: i32, y: i32, texto: &str) {
        with(|g| {
            require_window(g);
            let width = g.text_width(texto);
            let height = g.text_height();
            let baseline = (y + height) as f32;
            let (cx, cy) = (x + (width >> 1), y + (height >> 1));
            let origin = g.rotate(vec![(x as f32, baseline)], cx, cy)[0];
            let paint = g.paint(x as f32, baseline - g.size, width as f32, g.size);
            let underline = (g.style & UNDERLINE != 0).then(|| {
                let line = g.rotate(
                    vec![
                        (x as f32, baseline + 1.0),
                        ((x + width) as f32, baseline + 1.0),
                    ],
                    cx,
                    cy,
                );
                (line[0], line[1])
            });
            let draw = Draw::Text {
                text: texto.to_owned(),
                x: origin.0,
                y: origin.1,
                angle: g.rotation,
                font: g.font_index(),
                size: g.size,
                color: paint.first(),
                underline,
            };
            g.draws.push(draw);
        });
    }

    pub fn definir_fonte_texto(fonte: &str) {
        with(|g| g.family = fonte.to_owned());
    }

    /// Nome da família de uma fonte TrueType (tabela `name`: família
    /// tipográfica, ou a família).
    fn family_name(bytes: &[u8]) -> Option<String> {
        let u16_at = |at: usize| Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
        let u32_at = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
        let tables = u16_at(4)? as usize;
        let name = (0..tables).find_map(|i| {
            let entry = 12 + i * 16;
            (bytes.get(entry..entry + 4)? == b"name").then(|| u32_at(entry + 8))?
        })? as usize;
        let count = u16_at(name + 2)? as usize;
        let strings = name + u16_at(name + 4)? as usize;
        let mut found: [Option<String>; 2] = [None, None];
        for i in 0..count {
            let record = name + 6 + i * 12;
            let (platform, id) = (u16_at(record)?, u16_at(record + 6)?);
            let slot = match id {
                16 => 0,
                1 => 1,
                _ => continue,
            };
            let (length, offset) = (u16_at(record + 8)? as usize, u16_at(record + 10)? as usize);
            let raw = bytes.get(strings + offset..strings + offset + length)?;
            let text = if platform == 0 || platform == 3 {
                let units: Vec<u16> = raw
                    .chunks_exact(2)
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect();
                String::from_utf16_lossy(&units)
            } else {
                raw.iter().map(|&b| b as char).collect()
            };
            if found[slot].is_none() && !text.is_empty() {
                found[slot] = Some(text);
            }
        }
        let [typographic, family] = found;
        typographic.or(family)
    }

    pub fn carregar_fonte(caminho: &str) -> Result<bool, String> {
        let bytes = read_asset(caminho).ok_or_else(|| format!("A fonte '{caminho}' não foi encontrada"))?;
        let failure = || format!("Não foi possível carregar a fonte '{caminho}'");
        let family = family_name(&bytes).ok_or_else(failure)?;
        let font = fontdue::Font::from_bytes(bytes.as_slice(), fontdue::FontSettings::default())
            .map_err(|_| failure())?;
        let index = with(|g| {
            match g.loaded_fonts.iter().position(|(name, _)| *name == family) {
                Some(i) => {
                    g.loaded_fonts[i].1 = font;
                    i
                }
                None => {
                    g.loaded_fonts.push((family, font));
                    g.loaded_fonts.len() - 1
                }
            }
        });
        command(Command::LoadFont(FONTS.len() + index, bytes));
        Ok(true)
    }

    pub fn definir_tamanho_texto(tamanho: f64) {
        with(|g| g.size = tamanho as f32);
    }

    pub fn definir_estilo_texto(italico: bool, negrito: bool, sublinhado: bool) {
        with(|g| {
            g.style = (italico as u8) * ITALIC | (negrito as u8) * BOLD | (sublinhado as u8) * UNDERLINE;
        });
    }

    pub fn largura_texto(texto: &str) -> i32 {
        with(|g| g.text_width(texto))
    }

    pub fn altura_texto(_texto: &str) -> i32 {
        with(|g| g.text_height())
    }

    /// Caminho relativo à pasta do projeto exportado (onde roda o `cargo run`)
    /// ou à pasta do executável.
    fn read_asset(path: &str) -> Option<Vec<u8>> {
        std::fs::read(path).ok().or_else(|| {
            let exe = std::env::current_exe().ok()?;
            std::fs::read(exe.parent()?.join(path)).ok()
        })
    }

    /// Milissegundos desde o começo do jogo (o avanço dos GIFs).
    fn elapsed_ms() -> u64 {
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_millis() as u64
    }

    fn to_picture(pixels: image::RgbaImage) -> Arc<Picture> {
        Arc::new(Picture {
            width: pixels.width().min(u16::MAX as u32) as u16,
            height: pixels.height().min(u16::MAX as u32) as u16,
            rgba: pixels.into_raw(),
        })
    }

    fn to_rgba(picture: &Picture) -> image::RgbaImage {
        image::RgbaImage::from_raw(picture.width as u32, picture.height as u32, picture.rgba.clone())
            .expect("pixels da imagem")
    }

    /// Guarda a imagem (os quadros e o intervalo de cada um) e devolve o endereço.
    fn add_image(frames: Vec<(image::RgbaImage, i32)>, gif: bool) -> i32 {
        with(|g| {
            let frames = frames
                .into_iter()
                .map(|(pixels, delay)| {
                    let uid = g.next_uid;
                    g.next_uid += 1;
                    (uid, to_picture(pixels), delay)
                })
                .collect();
            let id = g.next_image;
            g.next_image += 1;
            g.images.insert(
                id,
                Animation {
                    frames,
                    gif,
                    current: 0,
                    last_draw_ms: 0,
                },
            );
            id
        })
    }

    /// Quadros e intervalos (centésimos de segundo). GIFs com um só quadro
    /// são imagens comuns.
    fn decode(bytes: &[u8]) -> Option<Vec<(image::RgbaImage, i32)>> {
        if image::guess_format(bytes).ok()? == image::ImageFormat::Gif {
            use image::AnimationDecoder;
            let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes)).ok()?;
            let frames = decoder.into_frames().collect_frames().ok()?;
            if !frames.is_empty() {
                return Some(
                    frames
                        .into_iter()
                        .map(|frame| {
                            let (num, den) = frame.delay().numer_denom_ms();
                            let ms = num.checked_div(den).unwrap_or(0);
                            (frame.into_buffer(), (ms / 10) as i32)
                        })
                        .collect(),
                );
            }
        }
        Some(vec![(image::load_from_memory(bytes).ok()?.to_rgba8(), 0)])
    }

    pub fn carregar_imagem(caminho: &str) -> Result<i32, String> {
        let bytes = read_asset(caminho).ok_or_else(|| format!("A imagem '{caminho}' não foi encontrada"))?;
        let frames =
            decode(&bytes).ok_or_else(|| format!("Ocorreu um erro ao carregar a imagem '{caminho}'"))?;
        let gif = frames.len() > 1;
        Ok(add_image(frames, gif))
    }

    pub fn liberar_imagem(imagem: i32) {
        with(|g| {
            if let Some(animation) = g.images.remove(&imagem) {
                for (uid, _, _) in animation.frames {
                    if g.uploaded.remove(&uid) {
                        g.releases.push(uid);
                    }
                }
            }
        });
    }

    const NO_IMAGE: &str = "O endereço de memória especificado não aponta para uma imagem";

    /// Os pixels do quadro atual.
    fn picture(g: &State, imagem: i32) -> Result<Arc<Picture>, String> {
        g.images
            .get(&imagem)
            .map(|a| Arc::clone(&a.frames[a.current].1))
            .ok_or_else(|| NO_IMAGE.to_string())
    }

    fn gif(g: &mut State, imagem: i32) -> Result<&mut Animation, String> {
        let animation = g.images.get_mut(&imagem).ok_or_else(|| NO_IMAGE.to_string())?;
        if animation.gif {
            Ok(animation)
        } else {
            Err("O endereço de memória especificado aponta para uma imagem, mas esta imagem não é um GIF animado".into())
        }
    }

    pub fn largura_imagem(imagem: i32) -> Result<i32, String> {
        with(|g| picture(g, imagem).map(|p| p.width as i32))
    }

    pub fn altura_imagem(imagem: i32) -> Result<i32, String> {
        with(|g| picture(g, imagem).map(|p| p.height as i32))
    }

    fn draw_image(imagem: i32, x: i32, y: i32, crop: Option<(i32, i32, i32, i32)>) {
        let now = elapsed_ms() + 1;
        with(|g| {
            require_window(g);
            // GIFs avançam sozinhos conforme o intervalo do quadro.
            let Some(animation) = g.images.get_mut(&imagem) else {
                fail(NO_IMAGE);
            };
            if animation.gif {
                let interval = animation.frames[animation.current].2 as u64 * 10;
                if now.saturating_sub(animation.last_draw_ms) >= interval {
                    animation.current = (animation.current + 1) % animation.frames.len();
                    animation.last_draw_ms = now;
                }
            }
            let (uid, picture, _) = &animation.frames[animation.current];
            let (uid, picture) = (*uid, Arc::clone(picture));
            if g.uploaded.insert(uid) {
                g.uploads.push((uid, Arc::clone(&picture)));
            }
            let (source, w, h) = match crop {
                Some((sx, sy, w, h)) => (
                    Some((sx as f32, sy as f32, w as f32, h as f32)),
                    w,
                    h,
                ),
                None => (None, picture.width as i32, picture.height as i32),
            };
            let draw = Draw::Image {
                id: uid,
                dest: (x as f32, y as f32, w as f32, h as f32),
                source,
                opacity: g.opacity as f32 / 255.0,
                rotation: (g.rotation, (x + (w >> 1)) as f32, (y + (h >> 1)) as f32),
            };
            g.draws.push(draw);
        });
    }

    pub fn desenhar_imagem(x: i32, y: i32, imagem: i32) {
        draw_image(imagem, x, y, None);
    }

    pub fn desenhar_porcao_imagem(x: i32, y: i32, sx: i32, sy: i32, largura: i32, altura: i32, imagem: i32) {
        draw_image(imagem, x, y, Some((sx, sy, largura, altura)));
    }

    /// `Graficos.renderizar_imagem`: o que foi desenhado desde o último
    /// `renderizar` vira uma imagem, em vez de ir para a tela.
    pub fn renderizar_imagem(largura: i32, altura: i32) -> Result<i32, String> {
        if largura <= 0 || altura <= 0 {
            return Err(format!("Width ({largura}) and height ({altura}) cannot be <= 0"));
        }
        let frame = with(|g| Frame {
            uploads: std::mem::take(&mut g.uploads),
            releases: std::mem::take(&mut g.releases),
            draws: std::mem::take(&mut g.draws),
        });
        let (reply, answer) = mpsc::channel();
        command(Command::Snapshot {
            frame,
            width: largura,
            height: altura,
            reply,
        });
        let rgba = answer
            .recv()
            .map_err(|_| "A janela gráfica não devolveu a imagem".to_string())?;
        let pixels = image::RgbaImage::from_raw(largura as u32, altura as u32, rgba)
            .ok_or_else(|| "A janela gráfica devolveu uma imagem inválida".to_string())?;
        Ok(add_image(vec![(pixels, 0)], false))
    }

    pub fn obter_cor_pixel(imagem: i32, x: i32, y: i32) -> Result<i32, String> {
        let picture = with(|g| picture(g, imagem))?;
        if x < 0 || y < 0 || x >= picture.width as i32 || y >= picture.height as i32 {
            return Err("Você tentou acessar um índice de vetor ou matriz inválido.".into());
        }
        let at = (y as usize * picture.width as usize + x as usize) * 4;
        let [r, g, b, a] = [0, 1, 2, 3].map(|i| picture.rgba[at + i] as u32);
        Ok(((a << 24) | (r << 16) | (g << 8) | b) as i32)
    }

    pub fn transformar_imagem(
        imagem: i32,
        espelhar_h: bool,
        espelhar_v: bool,
        rotacao: i32,
        cor_ignorada: i32,
    ) -> Result<i32, String> {
        let current = with(|g| picture(g, imagem))?;
        let pixels = to_rgba(&current);
        let transformed = transform(pixels, espelhar_h, espelhar_v, rotacao, cor_ignorada);
        Ok(add_image(vec![(transformed, 0)], false))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn transformar_porcao_imagem(
        imagem: i32,
        x: i32,
        y: i32,
        largura: i32,
        altura: i32,
        espelhar_h: bool,
        espelhar_v: bool,
        rotacao: i32,
        cor_ignorada: i32,
    ) -> Result<i32, String> {
        let source = with(|g| picture(g, imagem))?;
        if largura <= 0 || altura <= 0 {
            return Err(format!("Width ({largura}) and height ({altura}) cannot be <= 0"));
        }
        let source = to_rgba(&source);
        let mut part = image::RgbaImage::new(largura as u32, altura as u32);
        for (px, py, pixel) in part.enumerate_pixels_mut() {
            let (sx, sy) = (x + px as i32, y + py as i32);
            if sx >= 0 && sy >= 0 && (sx as u32) < source.width() && (sy as u32) < source.height() {
                *pixel = *source.get_pixel(sx as u32, sy as u32);
            }
        }
        let transformed = transform(part, espelhar_h, espelhar_v, rotacao, cor_ignorada);
        Ok(add_image(vec![(transformed, 0)], false))
    }

    /// Cor ignorada (fica transparente), espelhamento e rotação, nessa ordem,
    /// como na VM.
    fn transform(
        mut pixels: image::RgbaImage,
        flip_h: bool,
        flip_v: bool,
        degrees: i32,
        ignored: i32,
    ) -> image::RgbaImage {
        if ignored != 0 {
            let key = (ignored as u32 & 0x00FF_FFFF).to_be_bytes();
            for pixel in pixels.pixels_mut() {
                if pixel.0[..3] == key[1..] {
                    *pixel = image::Rgba([0, 0, 0, 0]);
                }
            }
        }
        if flip_h {
            image::imageops::flip_horizontal_in_place(&mut pixels);
        }
        if flip_v {
            image::imageops::flip_vertical_in_place(&mut pixels);
        }
        if degrees % 360 != 0 {
            pixels = rotate(&pixels, ((degrees % 360) as f64).to_radians());
        }
        pixels
    }

    /// Rotação com a imagem resultante do tamanho da caixa que contém a
    /// imagem girada.
    fn rotate(source: &image::RgbaImage, angle: f64) -> image::RgbaImage {
        let (w, h) = (source.width() as f64, source.height() as f64);
        let (sin, cos) = angle.sin_cos();
        let corners = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
            .map(|(x, y)| (x * cos - y * sin, x * sin + y * cos));
        let min_x = corners.iter().map(|c| c.0).fold(0.0, f64::min);
        let min_y = corners.iter().map(|c| c.1).fold(0.0, f64::min);
        let max_x = corners.iter().map(|c| c.0).fold(f64::MIN, f64::max);
        let max_y = corners.iter().map(|c| c.1).fold(f64::MIN, f64::max);
        let (out_w, out_h) = (
            (max_x - min_x).round().max(1.0) as u32,
            (max_y - min_y).round().max(1.0) as u32,
        );
        let mut out = image::RgbaImage::new(out_w, out_h);
        for (px, py, pixel) in out.enumerate_pixels_mut() {
            let (dx, dy) = (px as f64 + 0.5 + min_x, py as f64 + 0.5 + min_y);
            let (sx, sy) = (dx * cos + dy * sin, -dx * sin + dy * cos);
            *pixel = sample(source, sx - 0.5, sy - 0.5);
        }
        out
    }

    /// Amostragem bilinear; fora da imagem é transparente.
    fn sample(source: &image::RgbaImage, x: f64, y: f64) -> image::Rgba<u8> {
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let get = |ix: f64, iy: f64| -> [f64; 4] {
            if ix < 0.0 || iy < 0.0 || ix >= source.width() as f64 || iy >= source.height() as f64 {
                [0.0; 4]
            } else {
                source.get_pixel(ix as u32, iy as u32).0.map(f64::from)
            }
        };
        let (a, b, c, d) = (
            get(x0, y0),
            get(x0 + 1.0, y0),
            get(x0, y0 + 1.0),
            get(x0 + 1.0, y0 + 1.0),
        );
        let mut out = [0u8; 4];
        for i in 0..4 {
            let top = a[i] * (1.0 - fx) + b[i] * fx;
            let bottom = c[i] * (1.0 - fx) + d[i] * fx;
            out[i] = (top * (1.0 - fy) + bottom * fy).round().clamp(0.0, 255.0) as u8;
        }
        image::Rgba(out)
    }

    pub fn redimensionar_imagem(imagem: i32, largura: i32, altura: i32, qualidade: bool) -> Result<i32, String> {
        let (mut w, mut h) = (largura, altura);
        let impossible = || "Impossível transformar imagem para estas dimensões".to_string();
        if w <= 0 && h <= 0 {
            return Err(impossible());
        }
        let (frames, gif) = with(|g| {
            g.images
                .get(&imagem)
                .map(|a| (a.frames.clone(), a.gif))
                .ok_or_else(|| NO_IMAGE.to_string())
        })?;
        let (ow, oh) = (frames[0].1.width as f64, frames[0].1.height as f64);
        if h == 0 && w != 0 {
            h = (oh * (w as f64 / ow)) as i32;
        } else if h != 0 && w == 0 {
            w = (ow * (h as f64 / oh)) as i32;
        }
        if w <= 0 || h <= 0 {
            return Err(impossible());
        }
        // Catmull-Rom: o filtro cúbico, o mesmo da VM.
        let filter = if qualidade {
            image::imageops::FilterType::CatmullRom
        } else {
            image::imageops::FilterType::Nearest
        };
        let resized = frames
            .iter()
            .map(|(_, picture, delay)| {
                (
                    image::imageops::resize(&to_rgba(picture), w as u32, h as u32, filter),
                    *delay,
                )
            })
            .collect();
        Ok(add_image(resized, gif))
    }

    pub fn salvar_imagem(imagem: i32, caminho: &str) -> Result<bool, String> {
        let current = with(|g| picture(g, imagem))?;
        let pixels = to_rgba(&current);
        let path = std::path::Path::new(caminho);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        pixels
            .save_with_format(path, image::ImageFormat::Png)
            .map(|_| true)
            .map_err(|e| format!("Erro ao salvar a imagem: {e}"))
    }

    pub fn proximo_frame_gif(imagem: i32) {
        with(|g| match gif(g, imagem) {
            Ok(animation) => animation.current = (animation.current + 1) % animation.frames.len(),
            Err(error) => fail(&error),
        });
    }

    pub fn obter_intervalo_gif(imagem: i32) -> Result<i32, String> {
        with(|g| gif(g, imagem).map(|a| a.frames[a.current].2))
    }

    pub fn obter_numero_quadros_gif(imagem: i32) -> Result<i32, String> {
        with(|g| gif(g, imagem).map(|a| a.frames.len() as i32))
    }

    pub fn obter_numero_quadro_atual_gif(imagem: i32) -> Result<i32, String> {
        with(|g| gif(g, imagem).map(|a| a.current as i32))
    }

    fn bad_frame(count: usize) -> String {
        format!("O índice do quadro é invalido. Esta imagem GIF possui apenas {count} quadros")
    }

    pub fn obter_quadro_gif(imagem: i32, quadro: i32) -> Result<i32, String> {
        let picture = with(|g| {
            let animation = gif(g, imagem)?;
            usize::try_from(quadro)
                .ok()
                .and_then(|i| animation.frames.get(i))
                .map(|frame| Arc::clone(&frame.1))
                .ok_or_else(|| bad_frame(animation.frames.len()))
        })?;
        Ok(add_image(vec![(to_rgba(&picture), 0)], false))
    }

    pub fn definir_quadro_gif(imagem: i32, quadro: i32) -> Result<bool, String> {
        with(|g| {
            let animation = gif(g, imagem)?;
            let count = animation.frames.len();
            if quadro < 0 || quadro as usize >= count {
                return Err(bad_frame(count));
            }
            animation.current = quadro as usize;
            Ok(true)
        })
    }

    // ------------------------------------------------------------ Teclado

    pub fn tecla_pressionada(tecla: i32) -> bool {
        shared()
            .input
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keys
            .contains(&tecla)
    }

    pub fn alguma_tecla_pressionada() -> bool {
        !shared()
            .input
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keys
            .is_empty()
    }

    pub fn ler_tecla() -> Result<i32, String> {
        let shared = shared();
        let mut input = shared.input.lock().unwrap_or_else(|e| e.into_inner());
        let start = input.key_releases;
        while input.key_releases == start {
            if input.closed {
                std::process::exit(0);
            }
            input = shared.changed.wait(input).unwrap_or_else(|e| e.into_inner());
        }
        Ok(input.last_key)
    }

    pub fn caracter_tecla(tecla: i32) -> char {
        char::from_u32(tecla as u32).unwrap_or('\0')
    }

    // -------------------------------------------------------------- Mouse

    pub fn botao_pressionado(botao: i32) -> bool {
        let input = shared().input.lock().unwrap_or_else(|e| e.into_inner());
        usize::try_from(botao)
            .ok()
            .and_then(|i| input.buttons.get(i).copied())
            .unwrap_or(false)
    }

    pub fn algum_botao_pressionado() -> bool {
        let input = shared().input.lock().unwrap_or_else(|e| e.into_inner());
        input.buttons.iter().any(|down| *down)
    }

    pub fn ler_botao() -> Result<i32, String> {
        let shared = shared();
        let mut input = shared.input.lock().unwrap_or_else(|e| e.into_inner());
        let start = input.button_releases;
        while input.button_releases == start {
            if input.closed {
                std::process::exit(0);
            }
            input = shared.changed.wait(input).unwrap_or_else(|e| e.into_inner());
        }
        Ok(input.last_button)
    }

    pub fn posicao_x() -> i32 {
        shared().input.lock().unwrap_or_else(|e| e.into_inner()).mouse.0
    }

    pub fn posicao_y() -> i32 {
        shared().input.lock().unwrap_or_else(|e| e.into_inner()).mouse.1
    }

    pub fn ocultar_cursor() {
        command(Command::Cursor(false));
    }

    pub fn exibir_cursor() {
        command(Command::Cursor(true));
    }

    // --------------------------------------------------------------- Sons

    /// Lê um WAV PCM: o bloco `fmt ` e as amostras.
    fn parse_wav(bytes: &[u8]) -> Option<Wav> {
        if bytes.get(0..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
            return None;
        }
        let (mut at, mut format, mut data) = (12, None, None);
        while at + 8 <= bytes.len() {
            let id = &bytes[at..at + 4];
            let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().ok()?) as usize;
            let body = bytes.get(at + 8..(at + 8 + size).min(bytes.len()))?;
            match id {
                b"fmt " => format = Some(body.to_vec()),
                b"data" => data = Some(body.to_vec()),
                _ => {}
            }
            at += 8 + size + (size & 1);
        }
        let format = format?;
        let byte_rate = u32::from_le_bytes(format.get(8..12)?.try_into().ok()?) as u64;
        let block = u16::from_le_bytes(format.get(12..14)?.try_into().ok()?).max(1) as u64;
        (byte_rate > 0).then(|| Wav {
            format,
            data: data.unwrap_or_default(),
            byte_rate,
            block,
        })
    }

    impl Wav {
        fn duration_ms(&self) -> u64 {
            self.data.len() as u64 * 1000 / self.byte_rate
        }

        /// O WAV a partir de `start_ms`.
        fn cut(&self, start_ms: u64) -> Vec<u8> {
            let from = ((start_ms * self.byte_rate / 1000) / self.block * self.block)
                .min(self.data.len() as u64) as usize;
            let data = &self.data[from..];
            let mut out = Vec::with_capacity(28 + self.format.len() + data.len());
            out.extend_from_slice(b"RIFF");
            out.extend_from_slice(&((20 + self.format.len() + data.len()) as u32).to_le_bytes());
            out.extend_from_slice(b"WAVEfmt ");
            out.extend_from_slice(&(self.format.len() as u32).to_le_bytes());
            out.extend_from_slice(&self.format);
            out.extend_from_slice(b"data");
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(data);
            out
        }
    }

    /// Duração de um Ogg Vorbis: a posição (em amostras) da última página
    /// sobre a taxa do cabeçalho de identificação.
    fn ogg_duration_ms(bytes: &[u8]) -> Option<u64> {
        if bytes.get(0..4)? != b"OggS" {
            return None;
        }
        let header = bytes.windows(7).position(|w| w == b"\x01vorbis")?;
        let rate = u32::from_le_bytes(bytes.get(header + 12..header + 16)?.try_into().ok()?) as u64;
        let last = bytes.windows(4).rposition(|w| w == b"OggS")?;
        let granule = u64::from_le_bytes(bytes.get(last + 6..last + 14)?.try_into().ok()?);
        (rate > 0 && granule != u64::MAX).then(|| granule * 1000 / rate)
    }

    pub fn carregar_som(caminho: &str) -> Result<i32, String> {
        if let Some(id) = with(|g| {
            g.sounds
                .iter()
                .find(|(_, clip)| clip.path == caminho)
                .map(|(id, _)| *id)
        }) {
            return Ok(id);
        }
        let bytes = read_asset(caminho).ok_or_else(|| {
            format!("Não foi possível criar ou abrir uma linha de execução de áudio para {caminho}")
        })?;
        let wav = parse_wav(&bytes).map(Arc::new);
        let duration_ms = match &wav {
            Some(wav) => wav.duration_ms(),
            None => ogg_duration_ms(&bytes).unwrap_or(0),
        };
        let id = with(|g| {
            let id = g.next_sound;
            g.next_sound += 1;
            g.sounds.insert(
                id,
                Clip {
                    path: caminho.to_owned(),
                    wav,
                    duration_ms,
                    volume: 100,
                    start_ms: 0,
                    playing: None,
                    looping: false,
                    resume: false,
                },
            );
            id
        });
        command(Command::LoadSound(id, bytes));
        Ok(id)
    }

    pub fn liberar_som(som: i32) {
        with(|g| g.sounds.remove(&som));
        command(Command::ReleaseSound(som));
    }

    /// Volume geral e do som, com a curva da VM (terceira potência).
    fn gain(master: i32, clip: i32) -> f32 {
        (master.clamp(0, 100) as f32 * clip.clamp(0, 100) as f32 / 10_000.0).powi(3)
    }

    impl Clip {
        /// A posição como na VM: no fim quando acabou, a volta atual quando repete.
        fn position_ms(&self) -> u64 {
            let Some(started) = self.playing else {
                return self.start_ms;
            };
            let elapsed = self.start_ms + started.elapsed().as_millis() as u64;
            if self.duration_ms == 0 {
                elapsed
            } else if self.looping {
                elapsed % self.duration_ms
            } else {
                elapsed.min(self.duration_ms)
            }
        }

        fn start_at(&mut self, id: i32, start_ms: u64, looping: bool, master: i32) {
            let volume = gain(master, self.volume);
            command(Command::Stop(id));
            match &self.wav {
                Some(wav) if start_ms > 0 => command(Command::PlayFrom {
                    sound: id,
                    cut: wav.cut(start_ms),
                    looped: looping,
                    volume,
                    after: self.duration_ms.saturating_sub(start_ms) as f64 / 1000.0,
                }),
                // Só os WAV podem começar do meio; os outros recomeçam.
                _ => command(Command::Play {
                    sound: id,
                    looped: looping,
                    volume,
                }),
            }
            self.start_ms = if self.wav.is_some() { start_ms } else { 0 };
            self.playing = Some(Instant::now());
            self.looping = looping;
            self.resume = false;
        }
    }

    pub fn reproduzir_som(som: i32, repetir: bool) -> Result<i32, String> {
        with(|g| {
            let master = g.volume;
            let clip = g
                .sounds
                .get_mut(&som)
                .ok_or_else(|| format!("Endereço de som inválido ({som})!"))?;
            let start = if clip.resume { clip.position_ms() } else { 0 };
            clip.start_at(som, start, repetir, master);
            Ok(som)
        })
    }

    pub fn pausar_som(som: i32) {
        with(|g| {
            if let Some(clip) = g.sounds.get_mut(&som) {
                if clip.playing.is_some() {
                    clip.start_ms = clip.position_ms();
                    clip.playing = None;
                    command(Command::Stop(som));
                }
                clip.resume = true;
            }
        });
    }

    pub fn interromper_som(som: i32) {
        with(|g| {
            if let Some(clip) = g.sounds.get_mut(&som) {
                clip.start_ms = clip.position_ms();
                clip.playing = None;
                clip.resume = false;
                command(Command::Stop(som));
            }
        });
    }

    pub fn obter_tamanho_musica(som: i32) -> i32 {
        with(|g| g.sounds.get(&som).map_or(0, |clip| clip.duration_ms.min(i32::MAX as u64) as i32))
    }

    pub fn obter_posicao_atual_musica(som: i32) -> i32 {
        with(|g| g.sounds.get(&som).map_or(0, |clip| clip.position_ms().min(i32::MAX as u64) as i32))
    }

    pub fn definir_posicao_atual_musica(som: i32, posicao: i32) -> Result<bool, String> {
        with(|g| {
            let master = g.volume;
            if let Some(clip) = g.sounds.get_mut(&som) {
                let mut start = posicao.max(0) as u64;
                if clip.duration_ms > 0 {
                    start = start.min(clip.duration_ms);
                }
                if clip.playing.is_some() {
                    let looping = clip.looping;
                    clip.start_at(som, start, looping, master);
                } else {
                    clip.start_ms = start;
                    clip.resume = true;
                }
            }
        });
        Ok(true)
    }

    pub fn definir_volume(volume: i32) {
        with(|g| {
            g.volume = volume;
            for (id, clip) in &g.sounds {
                command(Command::Volume(*id, gain(volume, clip.volume)));
            }
        });
    }

    pub fn obter_volume() -> i32 {
        with(|g| g.volume)
    }

    pub fn definir_volume_reproducao(som: i32, volume: i32) {
        with(|g| {
            let master = g.volume;
            if let Some(clip) = g.sounds.get_mut(&som) {
                clip.volume = volume.clamp(0, 100);
                command(Command::Volume(som, gain(master, clip.volume)));
            }
        });
    }

    pub fn obter_volume_reproducao(som: i32) -> i32 {
        with(|g| g.sounds.get(&som).map_or(-1, |clip| clip.volume))
    }

    const RATE: u32 = 44_100;

    fn wav(samples: &[f32]) -> Vec<u8> {
        let data = samples.len() as u32 * 2;
        let mut out = Vec::with_capacity(44 + data as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&RATE.to_le_bytes());
        out.extend_from_slice(&(RATE * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data.to_le_bytes());
        for sample in samples {
            out.extend_from_slice(&((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
        out
    }

    /// Envelope de entrada e saída: sem estalo no começo nem no fim.
    fn fade(samples: &mut [f32], share: f32) {
        let len = samples.len();
        let edge = ((len as f32 * share) as usize).max(1).min(len / 2).max(1);
        for i in 0..edge.min(len) {
            let k = i as f32 / edge as f32;
            samples[i] *= k;
            samples[len - 1 - i] *= k;
        }
    }

    /// `Sons.tocar_tom`: um tom de `frequencia` Hz por `duracao` ms.
    pub fn tocar_tom(frequencia: i32, duracao: i32) {
        if frequencia <= 0 || duracao <= 0 {
            return;
        }
        let gain = with(|g| gain(g.volume, 100)) * 0.25;
        let count = (RATE as u64 * duracao.min(10_000) as u64 / 1000) as usize;
        let step = std::f32::consts::TAU * frequencia as f32 / RATE as f32;
        let mut samples: Vec<f32> = (0..count).map(|i| (i as f32 * step).sin() * gain).collect();
        fade(&mut samples, 0.05);
        command(Command::Tone(wav(&samples)));
    }

    /// `Sons.tocar_chiado`: ruído filtrado de `duracao` ms; `brilho` (0 a
    /// 100) abre o filtro, `volume` (0 a 100) dá a força.
    pub fn tocar_chiado(duracao: i32, brilho: i32, volume: i32) {
        if duracao <= 0 {
            return;
        }
        let gain = with(|g| gain(g.volume, 100)) * (volume.clamp(0, 100) as f32 / 100.0) * 0.5;
        let count = (RATE as u64 * duracao.min(10_000) as u64 / 1000) as usize;
        let brightness = brilho.clamp(0, 100) as f32 / 100.0;
        let cutoff = 150.0 * 60f32.powf(brightness);
        let alpha = 1.0 - (-std::f32::consts::TAU * cutoff / RATE as f32).exp();
        let mut seed: u32 = 0x9E37_79B9 ^ (duracao as u32).wrapping_mul(2654435761);
        let (mut a, mut b) = (0.0f32, 0.0f32);
        let mut samples: Vec<f32> = (0..count)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let white = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
                a += alpha * (white - a);
                b += alpha * (a - b);
                b * gain * 2.0
            })
            .collect();
        fade(&mut samples, 0.3);
        command(Command::Tone(wav(&samples)));
    }

    // ------------------------------------------------- a thread da janela

    /// Roda `programa` numa thread e o laço do Macroquad nesta.
    pub async fn executar(largura: i32, altura: i32, programa: fn()) {
        let (frames, received) = mpsc::sync_channel::<Frame>(0);
        let (commands, orders) = mpsc::channel::<Command>();
        let _ = SHARED.set(Shared {
            input: Mutex::new(Input::default()),
            changed: Condvar::new(),
            size: Mutex::new((largura, altura)),
            commands: Mutex::new(commands),
            frames,
        });
        std::thread::Builder::new()
            .name("ferro".into())
            .stack_size(64 << 20)
            .spawn(move || {
                with(|g| {
                    g.width = largura;
                    g.height = altura;
                });
                programa();
                std::process::exit(0);
            })
            .expect("thread do programa");

        mq::prevent_quit();
        let mut fonts: Vec<mq::Font> = FONTS
            .iter()
            .map(|bytes| mq::load_ttf_font_from_bytes(bytes).expect("fonte embutida"))
            .collect();
        let mut textures: HashMap<u32, mq::Texture2D> = HashMap::new();
        let mut sounds: HashMap<i32, macroquad::audio::Sound> = HashMap::new();
        // O pedaço que toca depois de um `definir_posicao_atual_musica` ou de
        // voltar da pausa, e quando o som inteiro volta a repetir.
        let mut cuts: HashMap<i32, macroquad::audio::Sound> = HashMap::new();
        let mut loops: Vec<(f64, i32, f32)> = Vec::new();
        let mut snapshots: Vec<(mq::RenderTarget, mpsc::Sender<Vec<u8>>)> = Vec::new();
        let mut tones: Vec<macroquad::audio::Sound> = Vec::new();
        let mut scene: Vec<Draw> = Vec::new();
        let mut mouse = (i32::MIN, i32::MIN);
        let mut buttons = [false; 3];
        loop {
            poll_input(&mut mouse, &mut buttons);
            if mq::is_quit_requested() {
                let shared = shared();
                shared.input.lock().unwrap_or_else(|e| e.into_inner()).closed = true;
                shared.changed.notify_all();
                std::process::exit(0);
            }
            while let Ok(order) = orders.try_recv() {
                match order {
                    Command::Resize(w, h) => mq::request_new_screen_size(w as f32, h as f32),
                    Command::FullScreen(on) => mq::set_fullscreen(on),
                    Command::Cursor(on) => mq::show_mouse(on),
                    Command::LoadFont(index, bytes) => {
                        if let Ok(font) = mq::load_ttf_font_from_bytes(&bytes) {
                            if index < fonts.len() {
                                fonts[index] = font;
                            } else {
                                fonts.push(font);
                            }
                        }
                    }
                    Command::Snapshot {
                        frame,
                        width,
                        height,
                        reply,
                    } => {
                        apply_frame(&mut textures, frame.releases, frame.uploads);
                        // Com MSAA 4x, como a janela: as bordas saem suavizadas
                        // como na VM.
                        let target = mq::render_target_msaa(width as u32, height as u32);
                        target.texture.set_filter(mq::FilterMode::Nearest);
                        let mut camera = mq::Camera2D::from_display_rect(mq::Rect::new(
                            0.0,
                            0.0,
                            width as f32,
                            height as f32,
                        ));
                        camera.render_target = Some(target.clone());
                        mq::set_camera(&camera);
                        // O que não foi desenhado fica transparente, como na VM.
                        mq::clear_background(mq::Color::new(0.0, 0.0, 0.0, 0.0));
                        draw(&frame.draws, &fonts, &textures);
                        mq::set_default_camera();
                        // Os pixels só existem depois que o quadro é desenhado.
                        snapshots.push((target, reply));
                    }
                    Command::LoadSound(id, bytes) => {
                        if let Ok(sound) = macroquad::audio::load_sound_from_bytes(&bytes).await {
                            sounds.insert(id, sound);
                        }
                    }
                    Command::ReleaseSound(id) => {
                        sounds.remove(&id);
                    }
                    Command::PlayFrom {
                        sound,
                        cut,
                        looped,
                        volume,
                        after,
                    } => {
                        if let Ok(piece) = macroquad::audio::load_sound_from_bytes(&cut).await {
                            macroquad::audio::play_sound(
                                &piece,
                                macroquad::audio::PlaySoundParams { looped: false, volume },
                            );
                            cuts.insert(sound, piece);
                            if looped {
                                loops.push((mq::get_time() + after, sound, volume));
                            }
                        }
                    }
                    Command::Play { sound, looped, volume } => {
                        if let Some(sound) = sounds.get(&sound) {
                            macroquad::audio::play_sound(
                                sound,
                                macroquad::audio::PlaySoundParams { looped, volume },
                            );
                        }
                    }
                    Command::Stop(id) => {
                        if let Some(sound) = sounds.get(&id) {
                            macroquad::audio::stop_sound(sound);
                        }
                        if let Some(piece) = cuts.remove(&id) {
                            macroquad::audio::stop_sound(&piece);
                        }
                        loops.retain(|(_, sound, _)| *sound != id);
                    }
                    Command::Volume(id, volume) => {
                        if let Some(sound) = sounds.get(&id) {
                            macroquad::audio::set_sound_volume(sound, volume);
                        }
                        if let Some(piece) = cuts.get(&id) {
                            macroquad::audio::set_sound_volume(piece, volume);
                        }
                        for item in loops.iter_mut().filter(|(_, sound, _)| *sound == id) {
                            item.2 = volume;
                        }
                    }
                    Command::Tone(bytes) => {
                        if let Ok(sound) = macroquad::audio::load_sound_from_bytes(&bytes).await {
                            macroquad::audio::play_sound_once(&sound);
                            tones.push(sound);
                            // Os tons já tocados saem da lista aos poucos.
                            if tones.len() > 64 {
                                tones.drain(..32);
                            }
                        }
                    }
                }
            }
            // Depois do pedaço tocado, o som inteiro volta a repetir.
            let now = mq::get_time();
            loops.retain(|&(when, id, volume)| {
                if when > now {
                    return true;
                }
                cuts.remove(&id);
                if let Some(sound) = sounds.get(&id) {
                    macroquad::audio::play_sound(
                        sound,
                        macroquad::audio::PlaySoundParams { looped: true, volume },
                    );
                }
                false
            });
            // Um quadro por volta: o programa anda no ritmo da tela.
            if let Ok(frame) = received.try_recv() {
                apply_frame(&mut textures, frame.releases, frame.uploads);
                scene = frame.draws;
            }
            mq::clear_background(mq::BLACK);
            let (width, height) = *shared().size.lock().unwrap_or_else(|e| e.into_inner());
            let (sx, sy) = (mq::screen_width() / width as f32, mq::screen_height() / height as f32);
            if (sx - 1.0).abs() > 0.001 || (sy - 1.0).abs() > 0.001 {
                mq::set_camera(&mq::Camera2D::from_display_rect(mq::Rect::new(
                    0.0,
                    height as f32,
                    width as f32,
                    -(height as f32),
                )));
            } else {
                mq::set_default_camera();
            }
            draw(&scene, &fonts, &textures);
            mq::next_frame().await;
            for (target, reply) in snapshots.drain(..) {
                let mut image = target.texture.get_texture_data();
                // A textura de um alvo de desenho vem de baixo para cima.
                let row = image.width as usize * 4;
                let rows: Vec<Vec<u8>> = image.bytes.chunks(row).rev().map(<[u8]>::to_vec).collect();
                image.bytes = rows.concat();
                let _ = reply.send(image.bytes);
            }
        }
    }

    fn apply_frame(
        textures: &mut HashMap<u32, mq::Texture2D>,
        releases: Vec<u32>,
        uploads: Vec<(u32, Arc<Picture>)>,
    ) {
        for id in releases {
            textures.remove(&id);
        }
        for (id, picture) in uploads {
            let texture = mq::Texture2D::from_rgba8(picture.width, picture.height, &picture.rgba);
            texture.set_filter(mq::FilterMode::Nearest);
            textures.insert(id, texture);
        }
    }

    fn poll_input(mouse: &mut (i32, i32), buttons: &mut [bool; 3]) {
        let shared = shared();
        let (width, height) = *shared.size.lock().unwrap_or_else(|e| e.into_inner());
        let mut input = shared.input.lock().unwrap_or_else(|e| e.into_inner());
        let mut changed = false;
        for key in mq::get_keys_pressed() {
            if let Some(code) = java_key(key) {
                input.keys.insert(code);
                changed = true;
            }
        }
        for key in mq::get_keys_released() {
            if let Some(code) = java_key(key) {
                input.keys.remove(&code);
                input.last_key = code;
                input.key_releases += 1;
                changed = true;
            }
        }
        let (mx, my) = mq::mouse_position();
        let x = (mx * width as f32 / mq::screen_width().max(1.0)).floor() as i32;
        let y = (my * height as f32 / mq::screen_height().max(1.0)).floor() as i32;
        if (x, y) != *mouse {
            *mouse = (x, y);
            input.mouse = (x, y);
        }
        for (index, button) in [mq::MouseButton::Left, mq::MouseButton::Right, mq::MouseButton::Middle]
            .into_iter()
            .enumerate()
        {
            // Pelos eventos: um clique rápido aperta e solta no mesmo quadro.
            if mq::is_mouse_button_pressed(button) && !buttons[index] {
                buttons[index] = true;
                input.buttons[index] = true;
                changed = true;
            }
            if mq::is_mouse_button_released(button) && buttons[index] {
                buttons[index] = false;
                input.buttons[index] = false;
                input.last_button = index as i32;
                input.button_releases += 1;
                changed = true;
            }
        }
        drop(input);
        if changed {
            shared.changed.notify_all();
        }
    }

    /// Tecla do Macroquad para o código `KeyEvent.VK_*` do Java, o que o
    /// Ferro usa nas constantes `Teclado.TECLA_*`.
    fn java_key(key: mq::KeyCode) -> Option<i32> {
        use mq::KeyCode as K;
        let code = key as i32;
        Some(match key {
            K::A | K::B | K::C | K::D | K::E | K::F | K::G | K::H | K::I | K::J | K::K
            | K::L | K::M | K::N | K::O | K::P | K::Q | K::R | K::S | K::T | K::U | K::V
            | K::W | K::X | K::Y | K::Z => code,
            K::Key0 | K::Key1 | K::Key2 | K::Key3 | K::Key4 | K::Key5 | K::Key6 | K::Key7
            | K::Key8 | K::Key9 => code,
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

    fn draw(scene: &[Draw], fonts: &[mq::Font], textures: &HashMap<u32, mq::Texture2D>) {
        let dpi = mq::screen_dpi_scale().max(1.0);
        let color = |c: [f32; 4]| mq::Color::new(c[0], c[1], c[2], c[3]);
        for item in scene {
            match item {
                Draw::Fill { points, paint } => fill(points, paint),
                Draw::Stroke {
                    points,
                    closed,
                    color: c,
                } => {
                    for pair in points.windows(2) {
                        mq::draw_line(pair[0].0, pair[0].1, pair[1].0, pair[1].1, 1.0, color(*c));
                    }
                    if *closed && points.len() > 2 {
                        let (last, first) = (points[points.len() - 1], points[0]);
                        mq::draw_line(last.0, last.1, first.0, first.1, 1.0, color(*c));
                    }
                }
                Draw::Text {
                    text,
                    x,
                    y,
                    angle,
                    font,
                    size,
                    color: c,
                    underline,
                } => {
                    // Rasteriza na resolução da tela e reduz: nítido em HiDPI.
                    mq::draw_text_ex(
                        text,
                        *x,
                        *y,
                        mq::TextParams {
                            font: fonts.get(*font),
                            font_size: (size * dpi).round().max(1.0) as u16,
                            font_scale: 1.0 / dpi,
                            rotation: *angle,
                            color: color(*c),
                            ..Default::default()
                        },
                    );
                    if let Some((from, to)) = underline {
                        mq::draw_line(from.0, from.1, to.0, to.1, (size / 16.0).max(1.0), color(*c));
                    }
                }
                Draw::Image {
                    id,
                    dest,
                    source,
                    opacity,
                    rotation,
                } => {
                    if let Some(texture) = textures.get(id) {
                        mq::draw_texture_ex(
                            texture,
                            dest.0,
                            dest.1,
                            mq::Color::new(1.0, 1.0, 1.0, *opacity),
                            mq::DrawTextureParams {
                                dest_size: Some(mq::vec2(dest.2, dest.3)),
                                source: source.map(|(x, y, w, h)| mq::Rect::new(x, y, w, h)),
                                rotation: rotation.0,
                                pivot: Some(mq::vec2(rotation.1, rotation.2)),
                                ..Default::default()
                            },
                        );
                    }
                }
            }
        }
    }

    /// Preenche o polígono (convexo ou não) com triângulos coloridos por
    /// vértice: o gradiente linear sai exato da interpolação.
    fn fill(points: &[(f32, f32)], paint: &Paint) {
        if points.len() < 3 || points.len() > u16::MAX as usize {
            return;
        }
        let indices = triangulate(points);
        if indices.is_empty() {
            return;
        }
        let vertices = points
            .iter()
            .map(|p| mq::Vertex::new(p.0, p.1, 0.0, 0.0, 0.0, paint.at(*p)))
            .collect();
        mq::draw_mesh(&mq::Mesh {
            vertices,
            indices,
            texture: None,
        });
    }

    fn signed_area(points: &[(f32, f32)]) -> f32 {
        let mut area = 0.0;
        for i in 0..points.len() {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            area += a.0 * b.1 - b.0 * a.1;
        }
        area / 2.0
    }

    /// Triangulação por orelhas: polígonos simples, convexos ou côncavos.
    fn triangulate(points: &[(f32, f32)]) -> Vec<u16> {
        let n = points.len();
        let mut remaining: Vec<usize> = (0..n).collect();
        if signed_area(points) < 0.0 {
            remaining.reverse();
        }
        let cross = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
            (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
        };
        let mut indices = Vec::with_capacity((n - 2) * 3);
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
}
