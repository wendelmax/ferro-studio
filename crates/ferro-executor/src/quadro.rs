//! Desenha os quadros de `Graficos` (protocolo em `ferro_vm::graphics`) num
//! bitmap, como o canvas da janela gráfica da IDE: mesmas operações, mesmo
//! estado (cor, gradiente, fonte) mantido entre os quadros, e imagens e
//! fontes guardadas até serem liberadas.

use std::collections::HashMap;

use ab_glyph::{Font, FontArc, OutlineCurve};
use ferro_vm::graphics::op;
use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LinearGradient, Paint, Path, PathBuilder,
    Pattern, Pixmap, Point, Rect, Shader, SpreadMode, Stroke, Transform,
};

const BUILTIN_FAMILY: &str = "FerroSans";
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

    /// Ângulo em radianos e centro da rotação.
    fn rotation(&mut self) -> Result<Transform, String> {
        let angle = self.f32()?;
        let (x, y) = (self.i32()?, self.i32()?);
        Ok(if angle == 0.0 {
            Transform::identity()
        } else {
            Transform::from_rotate_at(angle.to_degrees(), x as f32, y as f32)
        })
    }
}

fn color(argb: u32) -> Color {
    Color::from_rgba8(
        (argb >> 16) as u8,
        (argb >> 8) as u8,
        argb as u8,
        (argb >> 24) as u8,
    )
}

#[derive(Clone)]
struct TextFont {
    family: String,
    size: f32,
    style: u8,
}

/// O desenhista de uma janela gráfica.
pub struct Renderer {
    images: HashMap<u32, Pixmap>,
    fonts: Vec<(String, u8, FontArc)>,
    color: Color,
    gradient: Option<(u8, Color, Color)>,
    font: TextFont,
    /// Escala da tela (HiDPI): o programa desenha em pixels lógicos e o
    /// quadro sai na resolução física, nítido.
    base: Transform,
}

impl Default for Renderer {
    fn default() -> Self {
        Self {
            images: HashMap::new(),
            fonts: Vec::new(),
            color: Color::BLACK,
            gradient: None,
            font: TextFont {
                family: BUILTIN_FAMILY.into(),
                size: 12.0,
                style: 0,
            },
            base: Transform::identity(),
        }
    }
}

impl Renderer {
    /// Um quadro da janela de `width` x `height` pixels lógicos: fundo preto
    /// e as operações por cima, desenhadas na escala da tela.
    pub fn present(
        &mut self,
        frame: &[u8],
        width: i32,
        height: i32,
        scale: f32,
    ) -> Result<Pixmap, String> {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        let physical = |n: i32| (n as f32 * scale).round() as i32;
        let mut pixmap = new_pixmap(physical(width), physical(height))?;
        pixmap.fill(Color::BLACK);
        self.base = Transform::from_scale(scale, scale);
        let result = self.draw(&mut pixmap, frame);
        self.base = Transform::identity();
        result.map(|()| pixmap)
    }

    /// `renderizar_imagem`: as operações num quadro transparente, em RGBA.
    pub fn snapshot(&mut self, frame: &[u8], width: i32, height: i32) -> Result<Vec<u8>, String> {
        let mut pixmap = new_pixmap(width, height)?;
        self.draw(&mut pixmap, frame)?;
        Ok(pixmap
            .pixels()
            .iter()
            .flat_map(|pixel| {
                let color = pixel.demultiply();
                [color.red(), color.green(), color.blue(), color.alpha()]
            })
            .collect())
    }

    fn paint(&self, x: f32, y: f32, width: f32, height: f32) -> Paint<'static> {
        let mut paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        let Some((direction, start, end)) = self.gradient else {
            paint.set_color(self.color);
            return paint;
        };
        let [x0, y0, x1, y1] = GRADIENT_DIRECTIONS
            .get(direction as usize)
            .copied()
            .unwrap_or(GRADIENT_DIRECTIONS[0]);
        let from = Point::from_xy(x + x0 * width, y + y0 * height);
        let to = Point::from_xy(x + x1 * width, y + y1 * height);
        paint.shader = if from == to {
            Shader::SolidColor(start)
        } else {
            LinearGradient::new(
                from,
                to,
                vec![GradientStop::new(0.0, start), GradientStop::new(1.0, end)],
                SpreadMode::Pad,
                Transform::identity(),
            )
            .unwrap_or(Shader::SolidColor(start))
        };
        paint
    }

    fn shape(
        &self,
        pixmap: &mut Pixmap,
        path: Option<Path>,
        bounds: (f32, f32, f32, f32),
        fill: bool,
        transform: Transform,
    ) {
        let Some(path) = path else { return };
        let paint = self.paint(bounds.0, bounds.1, bounds.2, bounds.3);
        if fill {
            pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
        } else {
            pixmap.stroke_path(&path, &paint, &Stroke::default(), transform, None);
        }
    }

    fn font_for(&self, family: &str, style: u8) -> Option<FontArc> {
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

    fn text(&self, pixmap: &mut Pixmap, x: i32, y: i32, text: &str, transform: Transform) {
        let TextFont {
            family,
            size,
            style,
        } = &self.font;
        let Some(font) = self.font_for(family, *style) else {
            return;
        };
        let unit = size / font.units_per_em().unwrap_or(2048.0);
        let baseline = y as f32;
        let mut pen = x as f32;
        let mut builder = PathBuilder::new();
        for c in text.chars() {
            let glyph = font.glyph_id(c);
            if let Some(outline) = font.outline(glyph) {
                let point = |p: ab_glyph::Point| (pen + p.x * unit, baseline - p.y * unit);
                let mut last: Option<ab_glyph::Point> = None;
                for curve in &outline.curves {
                    let start = match curve {
                        OutlineCurve::Line(a, _)
                        | OutlineCurve::Quad(a, _, _)
                        | OutlineCurve::Cubic(a, _, _, _) => *a,
                    };
                    if last != Some(start) {
                        if last.is_some() {
                            builder.close();
                        }
                        let (sx, sy) = point(start);
                        builder.move_to(sx, sy);
                    }
                    match curve {
                        OutlineCurve::Line(_, b) => {
                            let (bx, by) = point(*b);
                            builder.line_to(bx, by);
                            last = Some(*b);
                        }
                        OutlineCurve::Quad(_, b, c) => {
                            let ((bx, by), (cx, cy)) = (point(*b), point(*c));
                            builder.quad_to(bx, by, cx, cy);
                            last = Some(*c);
                        }
                        OutlineCurve::Cubic(_, b, c, d) => {
                            let ((bx, by), (cx, cy), (dx, dy)) = (point(*b), point(*c), point(*d));
                            builder.cubic_to(bx, by, cx, cy, dx, dy);
                            last = Some(*d);
                        }
                    }
                }
                if last.is_some() {
                    builder.close();
                }
            }
            // Como o `FontMetrics` do Java (e a largura medida pela VM): avanços
            // arredondados.
            pen += (font.h_advance_unscaled(glyph) * unit).round();
        }
        let width = pen - x as f32;
        let paint = self.paint(x as f32, baseline - size, width, *size);
        if let Some(path) = builder.finish() {
            pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
        }
        if style & UNDERLINE != 0
            && let Some(line) =
                Rect::from_xywh(x as f32, baseline + 1.0, width, (size / 16.0).max(1.0))
        {
            pixmap.fill_rect(line, &paint, transform, None);
        }
    }

    fn image(&self, pixmap: &mut Pixmap, frame: &mut Reader, cropped: bool) -> Result<(), String> {
        let id = frame.u32()?;
        let (x, y) = (frame.i32()?, frame.i32()?);
        let crop = if cropped {
            Some((frame.i32()?, frame.i32()?, frame.i32()?, frame.i32()?))
        } else {
            None
        };
        let opacity = f32::from(frame.u8()?) / 255.0;
        let transform = self.base.pre_concat(frame.rotation()?);
        let image = self
            .images
            .get(&id)
            .ok_or("Quadro gráfico referencia uma imagem indisponível.")?;
        let (sx, sy, width, height) =
            crop.unwrap_or((0, 0, image.width() as i32, image.height() as i32));
        let Some(rect) = Rect::from_xywh(x as f32, y as f32, width as f32, height as f32) else {
            return Ok(());
        };
        let paint = Paint {
            shader: Pattern::new(
                image.as_ref(),
                SpreadMode::Pad,
                FilterQuality::Nearest,
                opacity,
                Transform::from_translate((x - sx) as f32, (y - sy) as f32),
            ),
            ..Paint::default()
        };
        pixmap.fill_rect(rect, &paint, transform, None);
        Ok(())
    }

    fn draw(&mut self, pixmap: &mut Pixmap, bytes: &[u8]) -> Result<(), String> {
        let mut frame = Reader { bytes, offset: 0 };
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
                    if let Some(image) = image_pixmap(width, height, rgba) {
                        self.images.insert(id, image);
                    }
                }
                op::RELEASE_IMAGE => {
                    self.images.remove(&frame.u32()?);
                }
                op::LOAD_FONT => {
                    let family = frame.text()?;
                    let style = frame.u8()?;
                    let len = frame.u32()? as usize;
                    let bytes = frame.bytes(len)?.to_vec();
                    if let Ok(font) = FontArc::try_from_vec(bytes) {
                        self.fonts
                            .retain(|(f, s, _)| !(f == &family && *s == style));
                        self.fonts.push((family, style, font));
                    }
                }
                op::CLEAR => {
                    let (width, height) = (frame.i32()?, frame.i32()?);
                    if let Some(rect) = Rect::from_xywh(0.0, 0.0, width as f32, height as f32) {
                        let paint = self.paint(0.0, 0.0, width as f32, height as f32);
                        pixmap.fill_rect(rect, &paint, self.base, None);
                    }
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
                    let transform = self.base.pre_concat(frame.rotation()?);
                    if w < 0 || h < 0 {
                        continue;
                    }
                    let (x, y, w, h) = (x as f32, y as f32, w as f32, h as f32);
                    let path = Rect::from_xywh(x, y, w, h).and_then(|rect| {
                        if code == op::ELLIPSE {
                            PathBuilder::from_oval(rect)
                        } else if rounded {
                            rounded_rect(rect, (w.min(h) * 0.2).floor() / 2.0)
                        } else {
                            Some(PathBuilder::from_rect(rect))
                        }
                    });
                    self.shape(pixmap, path, (x, y, w, h), fill, transform);
                }
                op::LINE => {
                    let (x, y) = (frame.i32()? as f32, frame.i32()? as f32);
                    let (ex, ey) = (frame.i32()? as f32, frame.i32()? as f32);
                    let transform = self.base.pre_concat(frame.rotation()?);
                    let mut builder = PathBuilder::new();
                    builder.move_to(x, y);
                    builder.line_to(ex, ey);
                    self.shape(
                        pixmap,
                        builder.finish(),
                        (x, y, ex - x, ey - y),
                        false,
                        transform,
                    );
                }
                op::POINT => {
                    let (x, y) = (frame.i32()? as f32, frame.i32()? as f32);
                    if let Some(rect) = Rect::from_xywh(x, y, 1.0, 1.0) {
                        let paint = self.paint(x, y, 1.0, 1.0);
                        pixmap.fill_rect(rect, &paint, self.base, None);
                    }
                }
                op::POLYGON => {
                    let count = frame.u32()? as usize;
                    let mut points = Vec::with_capacity(count.min(1 << 16));
                    for _ in 0..count {
                        points.push((frame.i32()? as f32, frame.i32()? as f32));
                    }
                    let fill = frame.u8()? != 0;
                    let transform = self.base.pre_concat(frame.rotation()?);
                    let Some(&(first_x, first_y)) = points.first() else {
                        continue;
                    };
                    let mut builder = PathBuilder::new();
                    builder.move_to(first_x, first_y);
                    let (mut left, mut top, mut right, mut bottom) =
                        (first_x, first_y, first_x, first_y);
                    for &(x, y) in &points[1..] {
                        builder.line_to(x, y);
                        left = left.min(x);
                        right = right.max(x);
                        top = top.min(y);
                        bottom = bottom.max(y);
                    }
                    builder.close();
                    let bounds = (left, top, right - left, bottom - top);
                    self.shape(pixmap, builder.finish(), bounds, fill, transform);
                }
                op::TEXT => {
                    let (x, y) = (frame.i32()?, frame.i32()?);
                    let text = frame.text()?;
                    let transform = self.base.pre_concat(frame.rotation()?);
                    self.text(pixmap, x, y, &text, transform);
                }
                op::IMAGE | op::IMAGE_PART => {
                    self.image(pixmap, &mut frame, code == op::IMAGE_PART)?;
                }
                other => return Err(format!("Operação gráfica desconhecida: {other}.")),
            }
        }
        Ok(())
    }
}

fn new_pixmap(width: i32, height: i32) -> Result<Pixmap, String> {
    u32::try_from(width)
        .ok()
        .zip(u32::try_from(height).ok())
        .and_then(|(width, height)| Pixmap::new(width, height))
        .ok_or_else(|| "As dimensões da janela precisam ser positivas.".to_string())
}

/// RGBA comum para o formato pré-multiplicado do tiny-skia.
fn image_pixmap(width: u32, height: u32, rgba: &[u8]) -> Option<Pixmap> {
    let mut pixmap = Pixmap::new(width, height)?;
    let (target, _) = pixmap.data_mut().as_chunks_mut::<4>();
    let (source, _) = rgba.as_chunks::<4>();
    for (target, &[r, g, b, a]) in target.iter_mut().zip(source) {
        let premultiply = |channel: u8| ((u16::from(channel) * u16::from(a) + 127) / 255) as u8;
        *target = [premultiply(r), premultiply(g), premultiply(b), a];
    }
    Some(pixmap)
}

/// Retângulo com cantos arredondados de raio `radius` (o `roundRect` do canvas).
fn rounded_rect(rect: Rect, radius: f32) -> Option<Path> {
    if radius <= 0.0 {
        return Some(PathBuilder::from_rect(rect));
    }
    // Curvas de Bézier cúbicas aproximam um quarto de círculo com este fator.
    const K: f32 = 0.552_284_8;
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let k = radius * K;
    let mut p = PathBuilder::new();
    p.move_to(l + radius, t);
    p.line_to(r - radius, t);
    p.cubic_to(r - radius + k, t, r, t + radius - k, r, t + radius);
    p.line_to(r, b - radius);
    p.cubic_to(r, b - radius + k, r - radius + k, b, r - radius, b);
    p.line_to(l + radius, b);
    p.cubic_to(l + radius - k, b, l, b - radius + k, l, b - radius);
    p.line_to(l, t + radius);
    p.cubic_to(l, t + radius - k, l + radius - k, t, l + radius, t);
    p.close();
    p.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Frame(Vec<u8>);

    impl Frame {
        fn new() -> Self {
            Self(Vec::new())
        }
        fn u8(mut self, v: u8) -> Self {
            self.0.push(v);
            self
        }
        fn i32(mut self, v: i32) -> Self {
            self.0.extend_from_slice(&v.to_le_bytes());
            self
        }
        fn u32(mut self, v: u32) -> Self {
            self.0.extend_from_slice(&v.to_le_bytes());
            self
        }
        fn str(mut self, s: &str) -> Self {
            self = self.u32(s.len() as u32);
            self.0.extend_from_slice(s.as_bytes());
            self
        }
        fn no_rotation(self) -> Self {
            self.u32(0).i32(0).i32(0)
        }
    }

    fn pixel(pixmap: &Pixmap, x: u32, y: u32) -> [u8; 4] {
        let p = pixmap.pixel(x, y).expect("dentro do quadro").demultiply();
        [p.red(), p.green(), p.blue(), p.alpha()]
    }

    #[test]
    fn desenha_retangulo_preenchido_com_a_cor_atual() {
        let frame = Frame::new()
            .u8(op::COLOR)
            .u32(0xFFFF_0000)
            .u8(op::RECT)
            .i32(10)
            .i32(10)
            .i32(20)
            .i32(20)
            .u8(0)
            .u8(1)
            .no_rotation();
        let pixmap = Renderer::default().present(&frame.0, 64, 48, 1.0).unwrap();
        assert_eq!(pixel(&pixmap, 15, 15), [255, 0, 0, 255]);
        assert_eq!(pixel(&pixmap, 5, 5), [0, 0, 0, 255], "fundo preto");
        assert_eq!(pixel(&pixmap, 31, 31), [0, 0, 0, 255]);
    }

    #[test]
    fn a_cor_continua_valendo_no_quadro_seguinte() {
        let mut renderer = Renderer::default();
        let color = Frame::new().u8(op::COLOR).u32(0xFF00_FF00);
        renderer.present(&color.0, 8, 8, 1.0).unwrap();
        let clear = Frame::new().u8(op::CLEAR).i32(8).i32(8);
        let pixmap = renderer.present(&clear.0, 8, 8, 1.0).unwrap();
        assert_eq!(pixel(&pixmap, 4, 4), [0, 255, 0, 255]);
    }

    #[test]
    fn imagem_e_porcao_de_imagem() {
        // 2×1: vermelho e azul.
        let mut frame = Frame::new().u8(op::UPLOAD_IMAGE).u32(7).u32(2).u32(1);
        frame.0.extend_from_slice(&[255, 0, 0, 255, 0, 0, 255, 255]);
        let frame = frame
            .u8(op::IMAGE)
            .u32(7)
            .i32(1)
            .i32(1)
            .u8(255)
            .no_rotation()
            .u8(op::IMAGE_PART)
            .u32(7)
            .i32(5)
            .i32(5)
            .i32(1)
            .i32(0)
            .i32(1)
            .i32(1)
            .u8(255)
            .no_rotation();
        let pixmap = Renderer::default().present(&frame.0, 8, 8, 1.0).unwrap();
        assert_eq!(pixel(&pixmap, 1, 1), [255, 0, 0, 255]);
        assert_eq!(pixel(&pixmap, 2, 1), [0, 0, 255, 255]);
        assert_eq!(pixel(&pixmap, 5, 5), [0, 0, 255, 255], "só a parte azul");
        assert_eq!(pixel(&pixmap, 6, 5), [0, 0, 0, 255]);
    }

    #[test]
    fn quadro_sai_na_escala_da_tela() {
        let frame = Frame::new()
            .u8(op::COLOR)
            .u32(0xFFFF_0000)
            .u8(op::RECT)
            .i32(2)
            .i32(2)
            .i32(4)
            .i32(4)
            .u8(0)
            .u8(1)
            .no_rotation();
        let pixmap = Renderer::default().present(&frame.0, 10, 8, 2.0).unwrap();
        assert_eq!((pixmap.width(), pixmap.height()), (20, 16));
        assert_eq!(
            pixel(&pixmap, 4, 4),
            [255, 0, 0, 255],
            "canto do retângulo dobrado"
        );
        assert_eq!(pixel(&pixmap, 11, 11), [255, 0, 0, 255]);
        assert_eq!(pixel(&pixmap, 12, 12), [0, 0, 0, 255]);
    }

    #[test]
    fn imagem_desconhecida_e_erro() {
        let frame = Frame::new()
            .u8(op::IMAGE)
            .u32(99)
            .i32(0)
            .i32(0)
            .u8(255)
            .no_rotation();
        let error = Renderer::default()
            .present(&frame.0, 4, 4, 1.0)
            .unwrap_err();
        assert!(error.contains("imagem indisponível"), "{error}");
    }

    #[test]
    fn texto_usa_a_fonte_carregada() {
        let regular: &[u8] =
            include_bytes!("../../ferro-vm/assets/fontes/LiberationSans-Regular.ttf");
        let mut frame = Frame::new()
            .u8(op::LOAD_FONT)
            .str(BUILTIN_FAMILY)
            .u8(0)
            .u32(regular.len() as u32);
        frame.0.extend_from_slice(regular);
        let mut frame = frame
            .u8(op::COLOR)
            .u32(0xFFFF_FFFF)
            .u8(op::FONT)
            .str("Dialog")
            .u32(40f32.to_bits())
            .u8(0)
            .u8(op::TEXT)
            .i32(2)
            .i32(36)
            .str("I")
            .no_rotation();
        frame.0.shrink_to_fit();
        let pixmap = Renderer::default().present(&frame.0, 40, 40, 1.0).unwrap();
        let lit = (0..40)
            .flat_map(|y| (0..40).map(move |x| (x, y)))
            .filter(|&(x, y)| pixel(&pixmap, x, y)[0] > 200)
            .count();
        assert!(lit > 40, "a letra aparece ({lit} pixels acesos)");
    }

    #[test]
    fn snapshot_e_transparente_fora_do_desenho() {
        let frame = Frame::new()
            .u8(op::COLOR)
            .u32(0x80FF_FFFF)
            .u8(op::POINT)
            .i32(1)
            .i32(1);
        let rgba = Renderer::default().snapshot(&frame.0, 3, 3).unwrap();
        assert_eq!(&rgba[0..4], &[0, 0, 0, 0]);
        let center = &rgba[(3 + 1) * 4..(3 + 1) * 4 + 4];
        assert_eq!(center[3], 128);
        assert!(center[0] >= 254, "{center:?}");
    }

    #[test]
    fn quadro_cortado_e_erro_sem_panico() {
        let frame = Frame::new().u8(op::RECT).i32(1);
        assert!(Renderer::default().present(&frame.0, 4, 4, 1.0).is_err());
    }
}
