use std::io::Read;
use std::sync::OnceLock;

use super::data::Run;
use super::layout::Layout;
use crate::hud::sprite;

static FONT: OnceLock<Font> = OnceLock::new();

/// 文字行基线，由 ASCII 字形 top = 7 - ascent 推出
const BASELINE: f32 = 7.0;

/// 斜体每行水平剪切，行顶相对行底右移
fn italic_offset(row: f32) -> f32 {
    1.0 - 0.25 * (row - BASELINE)
}

pub fn get() -> Option<&'static Font> {
    FONT.get().filter(|font| !font.glyphs.is_empty())
}

struct BitmapGlyph {
    advance: f32,
    top: f32,
    page: u16,
    sx: u16,
    sy: u16,
    sw: u16,
    sh: u16,
    oversample: f32,
}

struct UniGlyph {
    width: u32,
    bits: u32,
}

enum GlyphKind {
    Advance(f32),
    Bitmap(BitmapGlyph),
    Uni(UniGlyph),
}

struct Glyph {
    cp: u32,
    kind: GlyphKind,
}

pub struct FontPage {
    width: u32,
    height: u32,
    pixels: Vec<u32>,
}

pub struct Font {
    pages: Vec<FontPage>,
    glyphs: Vec<Glyph>,
    uni_bits: Vec<u8>,
}

impl Font {
    const fn empty() -> Font {
        Font { pages: Vec::new(), glyphs: Vec::new(), uni_bits: Vec::new() }
    }

    fn load() -> Option<Font> {
        let bytes = include_bytes!("data/font.bin.gz");
        let mut decoder = flate2::read::GzDecoder::new(&bytes[..]);
        let mut data = Vec::new();
        decoder.read_to_end(&mut data).ok()?;
        let mut cursor = 0usize;
        let mut take = |len: usize| -> Option<&[u8]> {
            if cursor + len > data.len() {
                return None;
            }
            let slice = &data[cursor..cursor + len];
            cursor += len;
            Some(slice)
        };
        if take(4)? != b"CSFT" {
            return None;
        }
        take(1)?; // version
        let page_count = take(1)?[0] as usize;
        let glyph_count = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
        let uni_count = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
        let mut pages = Vec::with_capacity(page_count);
        for _ in 0..page_count {
            let name_len = take(1)?[0] as usize;
            let name = String::from_utf8(take(name_len)?.to_vec()).ok()?;
            let _width = u32::from_le_bytes(take(4)?.try_into().ok()?);
            let _height = u32::from_le_bytes(take(4)?.try_into().ok()?);
            let page = sprite::load(&name)?;
            pages.push(FontPage { width: page.width, height: page.height, pixels: page.pixels.clone() });
        }
        let mut glyphs = Vec::with_capacity(glyph_count);
        for _ in 0..glyph_count {
            let cp = u32::from_le_bytes(take(4)?.try_into().ok()?);
            let kind = take(1)?[0];
            let kind = match kind {
                0 => GlyphKind::Advance(f32::from_le_bytes(take(4)?.try_into().ok()?)),
                1 => {
                    let advance = f32::from_le_bytes(take(4)?.try_into().ok()?);
                    let top = f32::from_le_bytes(take(4)?.try_into().ok()?);
                    let page = u16::from_le_bytes(take(2)?.try_into().ok()?);
                    let sx = u16::from_le_bytes(take(2)?.try_into().ok()?);
                    let sy = u16::from_le_bytes(take(2)?.try_into().ok()?);
                    let sw = u16::from_le_bytes(take(2)?.try_into().ok()?);
                    let sh = u16::from_le_bytes(take(2)?.try_into().ok()?);
                    let oversample = f32::from_le_bytes(take(4)?.try_into().ok()?);
                    GlyphKind::Bitmap(BitmapGlyph { advance, top, page, sx, sy, sw, sh, oversample })
                }
                _ => return None,
            };
            glyphs.push(Glyph { cp, kind });
        }
        let mut uni = Vec::with_capacity(uni_count);
        for _ in 0..uni_count {
            let cp = u32::from_le_bytes(take(4)?.try_into().ok()?);
            let width = take(1)?[0] as u32;
            let bits = u32::from_le_bytes(take(4)?.try_into().ok()?);
            uni.push((cp, UniGlyph { width, bits }));
        }
        let bits_len = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
        let uni_bits = take(bits_len)?.to_vec();
        // 合并两张表，按 codepoint 排序供二分查找。
        let mut all: Vec<Glyph> = glyphs;
        for (cp, glyph) in uni {
            all.push(Glyph { cp, kind: GlyphKind::Uni(glyph) });
        }
        all.sort_by_key(|glyph| glyph.cp);
        all.dedup_by_key(|glyph| glyph.cp);
        Some(Font { pages, glyphs: all, uni_bits })
    }

    fn glyph(&self, cp: u32) -> Option<&Glyph> {
        self.glyphs
            .binary_search_by_key(&cp, |glyph| glyph.cp)
            .ok()
            .map(|index| &self.glyphs[index])
    }

    fn advance(&self, cp: u32) -> f32 {
        match self.glyph(cp).map(|glyph| &glyph.kind) {
            Some(GlyphKind::Advance(advance)) => *advance,
            Some(GlyphKind::Bitmap(glyph)) => glyph.advance,
            Some(GlyphKind::Uni(glyph)) => glyph.width as f32 * 0.5 + 1.0,
            None => 6.0,
        }
    }

    pub fn width(&self, text: &str) -> f32 {
        text.chars().map(|ch| self.advance(ch as u32)).sum()
    }

    /// 斜体宽度：advance 不变，剪切让行顶右移，右侧最多多出 2 GUI 像素
    pub fn width_italic(&self, text: &str) -> f32 {
        self.width(text) + 2.0
    }

    /// 在帧上绘制一行文字；坐标为窗口 GUI 坐标（含面板偏移），unit 为每 GUI 像素的物理像素数。
    pub fn draw(
        &self,
        frame: &mut crate::hud::sprite::Frame,
        layout: &Layout,
        x: f32,
        y: f32,
        text: &str,
        color: u32,
        shadow: bool,
    ) {
        self.draw_at(frame, x, y, text, layout.unit(), color, shadow);
    }

    pub fn draw_at(
        &self,
        frame: &mut crate::hud::sprite::Frame,
        x: f32,
        y: f32,
        text: &str,
        unit: f32,
        color: u32,
        shadow: bool,
    ) {
        let mut pen = x;
        for ch in text.chars() {
            let cp = ch as u32;
            let advance = self.advance(cp);
            if let Some(glyph) = self.glyph(cp) {
                match &glyph.kind {
                    GlyphKind::Advance(_) => {}
                    GlyphKind::Bitmap(bitmap) => {
                        let shadow_offset = 1.0;
                        if shadow {
                            self.draw_bitmap(frame, bitmap, pen + shadow_offset, y + shadow_offset, unit, shadow_color(color), 255, false);
                        }
                        self.draw_bitmap(frame, bitmap, pen, y, unit, color, 255, false);
                    }
                    GlyphKind::Uni(uni) => {
                        if shadow {
                            self.draw_uni(frame, uni, pen + 0.5, y + 0.5, unit, shadow_color(color), 255, false);
                        }
                        self.draw_uni(frame, uni, pen, y, unit, color, 255, false);
                    }
                }
            }
            pen += advance;
        }
    }

    /// 带透明度与斜体的单行绘制，阴影各通道 /4 且偏移 1 GUI 像素
    pub fn draw_styled(
        &self,
        frame: &mut crate::hud::sprite::Frame,
        x: f32,
        y: f32,
        text: &str,
        unit: f32,
        color: u32,
        alpha: u8,
        italic: bool,
    ) {
        let alpha = alpha as u32;
        if alpha == 0 {
            return;
        }
        let mut pen = x;
        for ch in text.chars() {
            let cp = ch as u32;
            let advance = self.advance(cp);
            if let Some(glyph) = self.glyph(cp) {
                match &glyph.kind {
                    GlyphKind::Advance(_) => {}
                    GlyphKind::Bitmap(bitmap) => {
                        self.draw_bitmap(frame, bitmap, pen + 1.0, y + 1.0, unit, shadow_color(color), alpha, italic);
                        self.draw_bitmap(frame, bitmap, pen, y, unit, color, alpha, italic);
                    }
                    GlyphKind::Uni(uni) => {
                        self.draw_uni(frame, uni, pen + 0.5, y + 0.5, unit, shadow_color(color), alpha, italic);
                        self.draw_uni(frame, uni, pen, y, unit, color, alpha, italic);
                    }
                }
            }
            pen += advance;
        }
    }

    fn draw_bitmap(
        &self,
        frame: &mut crate::hud::sprite::Frame,
        glyph: &BitmapGlyph,
        x: f32,
        y: f32,
        unit: f32,
        color: u32,
        alpha: u32,
        italic: bool,
    ) {
        let Some(page) = self.pages.get(glyph.page as usize) else { return };
        let width = glyph.sw as f32 / glyph.oversample;
        let height = glyph.sh as f32 / glyph.oversample;
        let left = (x * unit).round() as i32;
        let top = ((y + glyph.top) * unit).round() as i32;
        let dest_w = (width * unit).round().max(1.0) as i32;
        let dest_h = (height * unit).round().max(1.0) as i32;
        for dy in 0..dest_h {
            let shift = row_shift(glyph.top + (dy as f32 + 0.5) / unit, unit, italic);
            let ty = glyph.sy as i32 + ((dy as f32 + 0.5) * glyph.sh as f32 / dest_h as f32) as i32;
            if ty < 0 || ty >= page.height as i32 {
                continue;
            }
            for dx in 0..dest_w {
                let tx = glyph.sx as i32 + ((dx as f32 + 0.5) * glyph.sw as f32 / dest_w as f32) as i32;
                if tx < 0 || tx >= page.width as i32 {
                    continue;
                }
                let texel = page.pixels[(ty as u32 * page.width + tx as u32) as usize];
                let coverage = (texel >> 24) * alpha / 255;
                if coverage == 0 {
                    continue;
                }
                blend(frame, left + shift + dx, top + dy, color, coverage);
            }
        }
    }

    fn draw_uni(
        &self,
        frame: &mut crate::hud::sprite::Frame,
        glyph: &UniGlyph,
        x: f32,
        y: f32,
        unit: f32,
        color: u32,
        alpha: u32,
        italic: bool,
    ) {
        let width = glyph.width as f32 * 0.5;
        let height = 8.0;
        let left = (x * unit).round() as i32;
        let top = (y * unit).round() as i32;
        let dest_w = (width * unit).round().max(1.0) as i32;
        let dest_h = (height * unit).round().max(1.0) as i32;
        for dy in 0..dest_h {
            let shift = row_shift((dy as f32 + 0.5) / unit, unit, italic);
            let sy = ((dy as f32 + 0.5) * 16.0 / dest_h as f32) as u32;
            for dx in 0..dest_w {
                let sx = ((dx as f32 + 0.5) * glyph.width as f32 / dest_w as f32) as u32;
                let bit = glyph.bits + sy * glyph.width + sx;
                let byte = (bit / 8) as usize;
                if byte >= self.uni_bits.len() {
                    continue;
                }
                if (self.uni_bits[byte] >> (7 - (bit % 8))) & 1 == 0 {
                    continue;
                }
                blend(frame, left + shift + dx, top + dy, color, alpha);
            }
        }
    }
}

/// 斜体行偏移，按 GUI 像素取整；row 是该行在文字行内的 GUI 坐标
fn row_shift(row: f32, unit: f32, italic: bool) -> i32 {
    if italic {
        (italic_offset(row) * unit).round() as i32
    } else {
        0
    }
}

fn shadow_color(color: u32) -> u32 {
    let r = (color >> 16 & 0xff) / 4;
    let g = (color >> 8 & 0xff) / 4;
    let b = (color & 0xff) / 4;
    (r << 16) | (g << 8) | b
}

fn blend(frame: &mut crate::hud::sprite::Frame, x: i32, y: i32, color: u32, alpha: u32) {
    if alpha == 0 || !frame.contains(x, y) {
        return;
    }
    let index = (y as u32 * frame.width + x as u32) as usize;
    let dst = frame.pixels[index];
    if alpha >= 255 {
        frame.pixels[index] = 0xff00_0000 | color & 0x00ff_ffff;
        return;
    }
    let sa = alpha;
    let inv = 255 - sa;
    let sr = ((color >> 16 & 0xff) * sa / 255) as u32;
    let sg = ((color >> 8 & 0xff) * sa / 255) as u32;
    let sb = ((color & 0xff) * sa / 255) as u32;
    let da = dst >> 24;
    let dr = (dst >> 16 & 0xff) * inv / 255;
    let dg = (dst >> 8 & 0xff) * inv / 255;
    let db = (dst & 0xff) * inv / 255;
    let out_a = sa + da * inv / 255;
    frame.pixels[index] = (out_a << 24)
        | ((sr + dr).min(255) << 16)
        | ((sg + dg).min(255) << 8)
        | (sb + db).min(255);
}

pub fn width(text: &str, _lang: usize) -> f32 {
    get().map(|font| font.width(text)).unwrap_or(0.0)
}

/// 斜体宽度，标签居中用
pub fn width_italic(text: &str, _lang: usize) -> f32 {
    get().map(|font| font.width_italic(text)).unwrap_or(0.0)
}

/// 带阴影、透明度与斜体的单行绘制，坐标为 GUI 像素
pub fn draw_styled(
    frame: &mut crate::hud::sprite::Frame,
    x: f32,
    y: f32,
    text: &str,
    unit: f32,
    color: u32,
    alpha: u8,
    italic: bool,
) {
    if let Some(font) = get() {
        font.draw_styled(frame, x, y, text, unit, color, alpha, italic);
    }
}

pub fn draw_line(
    frame: &mut crate::hud::sprite::Frame,
    layout: &Layout,
    x: f32,
    y: f32,
    text: &str,
    color: u32,
    shadow: bool,
) {
    draw_at(frame, x, y, text, layout.unit(), color, shadow);
}

/// 不依赖创造布局的文字绘制，数值与数量文字用。
pub fn draw_at(
    frame: &mut crate::hud::sprite::Frame,
    x: f32,
    y: f32,
    text: &str,
    unit: f32,
    color: u32,
    shadow: bool,
) {
    if let Some(font) = get() {
        font.draw_at(frame, x, y, text, unit, color, shadow);
    }
}

/// 绘制一行带样式的 tooltip 文本。
pub fn draw_runs(
    frame: &mut crate::hud::sprite::Frame,
    layout: &Layout,
    x: f32,
    y: f32,
    runs: &[Run],
    shadow: bool,
) {
    let Some(font) = get() else { return };
    let unit = layout.unit();
    let mut pen = x;
    for run in runs {
        font.draw(frame, layout, pen, y, &run.text, run.color, shadow);
        if run.flags & Run::UNDERLINE != 0 {
            frame.fill(pen * unit, (y + 8.0) * unit, font.width(&run.text) * unit, unit, 0xff00_0000 | run.color);
        }
        if run.flags & Run::STRIKE != 0 {
            frame.fill(pen * unit, (y + 4.0) * unit, font.width(&run.text) * unit, unit, 0xff00_0000 | run.color);
        }
        pen += font.width(&run.text);
    }
}

pub fn load() {
    let _ = FONT.set(Font::load().unwrap_or_else(Font::empty));
}




