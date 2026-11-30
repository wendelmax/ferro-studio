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
            style: u8,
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
        FullScreen(bool),
        Cursor(bool),
        LoadSound(i32, Vec<u8>),
        ReleaseSound(i32),
        Play { sound: i32, looped: bool, volume: f32 },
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
        images: HashMap<i32, Arc<Picture>>,
        uploaded: HashSet<i32>,
        uploads: Vec<(u32, Arc<Picture>)>,
        releases: Vec<u32>,
        next_image: i32,
        sounds: HashMap<i32, String>,
        next_sound: i32,
        next_playback: i32,
        playbacks: HashMap<i32, i32>,
        volume: i32,
        fonts: Vec<fontdue::Font>,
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
            sounds: HashMap::new(),
            next_sound: 0,
            next_playback: 0,
            playbacks: HashMap::new(),
            volume: 100,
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

        fn font(&self) -> &fontdue::Font {
            &self.fonts[(self.style & (BOLD | ITALIC)) as usize]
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
                style: g.style & (BOLD | ITALIC),
                size: g.size,
                color: paint.first(),
                underline,
            };
            g.draws.push(draw);
        });
    }

    pub fn definir_fonte_texto(_fonte: &str) {}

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

    pub fn carregar_imagem(caminho: &str) -> Result<i32, String> {
        let bytes = read_asset(caminho).ok_or_else(|| format!("Não encontrei a imagem `{caminho}`"))?;
        let image = mq::Image::from_file_with_format(&bytes, None)
            .map_err(|_| format!("Não foi possível ler a imagem `{caminho}`"))?;
        let picture = Arc::new(Picture {
            width: image.width,
            height: image.height,
            rgba: image.bytes,
        });
        Ok(with(|g| {
            let id = g.next_image;
            g.next_image += 1;
            g.images.insert(id, picture);
            id
        }))
    }

    pub fn liberar_imagem(imagem: i32) {
        with(|g| {
            g.images.remove(&imagem);
            if g.uploaded.remove(&imagem) {
                g.releases.push(imagem as u32);
            }
        });
    }

    fn picture(g: &State, imagem: i32) -> Result<Arc<Picture>, String> {
        g.images
            .get(&imagem)
            .cloned()
            .ok_or_else(|| "A imagem não existe".to_string())
    }

    pub fn largura_imagem(imagem: i32) -> Result<i32, String> {
        with(|g| picture(g, imagem).map(|p| p.width as i32))
    }

    pub fn altura_imagem(imagem: i32) -> Result<i32, String> {
        with(|g| picture(g, imagem).map(|p| p.height as i32))
    }

    fn draw_image(imagem: i32, x: i32, y: i32, crop: Option<(i32, i32, i32, i32)>) {
        with(|g| {
            require_window(g);
            let Ok(picture) = picture(g, imagem) else {
                fail("A imagem não existe");
            };
            if g.uploaded.insert(imagem) {
                g.uploads.push((imagem as u32, Arc::clone(&picture)));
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
                id: imagem as u32,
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

    pub fn carregar_som(caminho: &str) -> Result<i32, String> {
        if let Some(id) = with(|g| {
            g.sounds
                .iter()
                .find(|(_, path)| path.as_str() == caminho)
                .map(|(id, _)| *id)
        }) {
            return Ok(id);
        }
        let bytes = read_asset(caminho).ok_or_else(|| format!("Não encontrei o som `{caminho}`"))?;
        let id = with(|g| {
            let id = g.next_sound;
            g.next_sound += 1;
            g.sounds.insert(id, caminho.to_owned());
            id
        });
        command(Command::LoadSound(id, bytes));
        Ok(id)
    }

    pub fn liberar_som(som: i32) {
        with(|g| g.sounds.remove(&som));
        command(Command::ReleaseSound(som));
    }

    fn gain(master: i32) -> f32 {
        (master.clamp(0, 100) as f32 / 100.0).powi(3)
    }

    pub fn reproduzir_som(som: i32, repetir: bool) -> Result<i32, String> {
        let (playback, volume) = with(|g| {
            if !g.sounds.contains_key(&som) {
                return Err("O som não existe".to_string());
            }
            let playback = g.next_playback;
            g.next_playback += 1;
            g.playbacks.insert(playback, som);
            Ok((playback, gain(g.volume)))
        })?;
        command(Command::Play {
            sound: som,
            looped: repetir,
            volume,
        });
        Ok(playback)
    }

    pub fn interromper_som(reproducao: i32) {
        if let Some(som) = with(|g| g.playbacks.remove(&reproducao)) {
            command(Command::Stop(som));
        }
    }

    pub fn definir_volume(volume: i32) {
        with(|g| g.volume = volume.clamp(0, 100));
    }

    pub fn obter_volume() -> i32 {
        with(|g| g.volume)
    }

    pub fn definir_volume_reproducao(reproducao: i32, volume: i32) {
        if let Some(som) = with(|g| g.playbacks.get(&reproducao).copied()) {
            command(Command::Volume(som, gain(volume)));
        }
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
        let gain = with(|g| gain(g.volume)) * 0.25;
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
        let gain = with(|g| gain(g.volume)) * (volume.clamp(0, 100) as f32 / 100.0) * 0.5;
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
        let fonts: Vec<mq::Font> = FONTS
            .iter()
            .map(|bytes| mq::load_ttf_font_from_bytes(bytes).expect("fonte embutida"))
            .collect();
        let mut textures: HashMap<u32, mq::Texture2D> = HashMap::new();
        let mut sounds: HashMap<i32, macroquad::audio::Sound> = HashMap::new();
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
                    Command::LoadSound(id, bytes) => {
                        if let Ok(sound) = macroquad::audio::load_sound_from_bytes(&bytes).await {
                            sounds.insert(id, sound);
                        }
                    }
                    Command::ReleaseSound(id) => {
                        sounds.remove(&id);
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
                    }
                    Command::Volume(id, volume) => {
                        if let Some(sound) = sounds.get(&id) {
                            macroquad::audio::set_sound_volume(sound, volume);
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
            // Um quadro por volta: o programa anda no ritmo da tela.
            if let Ok(frame) = received.try_recv() {
                for id in frame.releases {
                    textures.remove(&id);
                }
                for (id, picture) in frame.uploads {
                    let texture =
                        mq::Texture2D::from_rgba8(picture.width, picture.height, &picture.rgba);
                    texture.set_filter(mq::FilterMode::Nearest);
                    textures.insert(id, texture);
                }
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
                    style,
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
                            font: fonts.get(*style as usize),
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
