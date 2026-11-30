//! Text. Two fonts draw it, and the callers do not care which:
//!
//! - the **built-in font** (5 x 9 glyphs, capitals only, scaled up by `scale`): always there, the
//!   fallback when the card has no font files;
//! - a **proportional font from the card** (`font/f16.mgf` to `font/f48.mgf`, made by the importer
//!   from a TrueType file, format `.mgf` version 2): real upper and lower case, umlauts, anti-aliased.
//!
//! Which one is used is a property of the [`Framebuffer`] (`set_fonts`): the [`crate::Renderer`]
//! loads the files once and sets them on every picture it draws. All functions below keep the
//! meaning of their arguments from the built-in font: `scale` is the size of a pixel of the 5 x 7
//! capitals (a capital is `7 * scale` high) and `y` is the top of a line box of `9 * scale` rows,
//! so a layout made for the built-in font stays where it is.
//!
//! **Mapping `scale` to the font.** The glyphs of a file have a fixed pixel size, and a built-in
//! capital of `scale` is as high as a capital of a font with an em of `10 * scale` pixels. So
//! `scale` asks for an em of `10 * scale` and the file nearest to it (by ratio) is taken; when the
//! wish is at least 1.5 times as big as that file, its pixels are drawn `k` times as big (`k` =
//! wish / size rounded, so the 48 px file is drawn at 96 px for scale 10). With the four sizes of
//! the importer that is: scale 2 -> 24, 3 -> 32, 4 and 5 -> 48, 7 -> 48, 8 and 10 -> 48 x 2. The
//! capitals are centered on the middle of the capitals of the built-in font, so a line of text
//! sits where the built-in one sat; the descenders hang below the line box (up to `2 * scale`).
//!
//! **Case.** The font has the real glyphs, so the texts are drawn as they are written in
//! [`crate::i18n`] (`Füttern`, not `FÜTTERN`). The built-in font cannot, and draws capitals (and
//! `ß` as `SS`); that path is unchanged. A character the font lacks is drawn as its `?`.
//!
//! **Width.** The width of a text is the sum of the advances (no kerning). A centered text is
//! also kept inside the round panel (see [`draw_text_centered`]).
use crate::assets::{Assets, Bytes};
use crate::fb::{rgb565, Framebuffer, Logged, TextBox, H, W};
use alloc::string::String;
use alloc::vec::Vec;
use murlocgotchi_assets_format::builtin_font::{glyph_rows, to_font_char, HEIGHT, WIDTH};
use murlocgotchi_assets_format::font2::Font2;

/// Distance from one character to the next, in glyph pixels (the glyph and one pixel of gap).
const ADVANCE: i32 = WIDTH as i32 + 1;

/// The files of the proportional font on the card, one per pixel size (the importer's names).
pub const FONT_PATHS: [&str; 4] = ["font/f16.mgf", "font/f24.mgf", "font/f32.mgf", "font/f48.mgf"];

/// Distance of centered text from the edge of the round panel, in pixels.
const EDGE_MARGIN: i32 = 6;

// ---- the proportional font ----

struct Face {
    bytes: Bytes,
    size: u8,
    /// Height of a capital (`H`) in pixels, to center the capitals on the line.
    cap: u8,
}

/// The font files read from the card, checked once. Holds the bytes of each file (shared with the
/// asset cache) and nothing decoded: a glyph is read from its file when it is drawn, so the cost
/// in memory is the size of the files (about 180 KiB for the four of a real font).
pub struct Fonts {
    faces: Vec<Face>,
}

/// One face at one magnification, ready to draw a line.
struct Style<'a> {
    font: Font2<'a>,
    k: i32,
    cap: i32,
}

impl Fonts {
    /// Read the font files of the card. `None` when there is none, or none that is valid (a
    /// damaged file is left out like a missing one): the built-in font stays then.
    pub fn load(assets: &dyn Assets) -> Option<Self> {
        Self::from_files(FONT_PATHS.iter().filter_map(|p| assets.get(p)))
    }

    /// The same from the bytes of some files (any number of sizes, one file per size).
    pub fn from_files(files: impl IntoIterator<Item = Bytes>) -> Option<Self> {
        let mut faces: Vec<Face> = Vec::new();
        for bytes in files {
            // the one full check: afterwards the file is only opened (header only) to draw
            let Ok(font) = Font2::parse(bytes.as_slice()) else { continue };
            let size = font.size();
            if faces.iter().any(|f| f.size == size) {
                continue;
            }
            let cap = font.glyph('H').map_or((u32::from(size) * 7 / 10) as u8, |g| g.bearing_y.clamp(1, 127) as u8);
            faces.push(Face { bytes, size, cap });
        }
        faces.sort_by_key(|f| f.size);
        (!faces.is_empty()).then_some(Self { faces })
    }

    /// The pixel sizes of the files that were loaded, smallest first.
    pub fn sizes(&self) -> Vec<u8> {
        self.faces.iter().map(|f| f.size).collect()
    }

    /// The face and magnification for `scale`, see the module description.
    fn style(&self, scale: i32) -> Option<Style<'_>> {
        let wish = 10 * scale.max(1) as u32;
        // nearest by ratio: compare max/min of each size against the wish by cross-multiplying
        let ratio = |size: u8| {
            let s = u32::from(size);
            (s.max(wish), s.min(wish))
        };
        let face = self.faces.iter().min_by(|a, b| {
            let ((an, ad), (bn, bd)) = (ratio(a.size), ratio(b.size));
            (an * bd).cmp(&(bn * ad))
        })?;
        let size = u32::from(face.size);
        let k = ((2 * wish + size) / (2 * size)).max(1) as i32;
        Some(Style { font: Font2::open(face.bytes.as_slice()).ok()?, k, cap: i32::from(face.cap) })
    }
}

impl Style<'_> {
    fn width(&self, text: &str) -> i32 {
        self.font.text_width(text) as i32 * self.k
    }
}

/// Draw one line with a proportional face; returns its ink box `(x0, y0, x1, y1)` when the
/// framebuffer keeps a log (else a dummy).
fn draw_styled(fb: &mut Framebuffer, st: &Style, x: i32, y: i32, text: &str, scale: i32, color: u16) -> Option<(i32, i32, i32, i32)> {
    // the middle of the capitals on the middle of the built-in capitals (rows 2 to 9 of 9 * scale)
    let baseline = y + (11 * scale + st.cap * st.k) / 2;
    let logging = fb.is_logging();
    let mut ink: Option<(i32, i32, i32, i32)> = None;
    let mut pen = x;
    for c in text.chars() {
        let Some(g) = st.font.glyph_or_fallback(c) else {
            pen += i32::from(st.font.advance(c)) * st.k;
            continue;
        };
        let (gx, gy) = (pen + i32::from(g.bearing_x) * st.k, baseline - i32::from(g.bearing_y) * st.k);
        if g.width > 0 {
            fb.blend_glyph(&g, gx, gy, st.k, color);
            if logging {
                let (x1, y1) = (gx + i32::from(g.width) * st.k, gy + i32::from(g.height) * st.k);
                ink = Some(ink.map_or((gx, gy, x1, y1), |(a, b, c, d)| (a.min(gx), b.min(gy), c.max(x1), d.max(y1))));
            }
        }
        pen += i32::from(g.advance) * st.k;
    }
    ink
}

// ---- the built-in font ----

/// Characters to draw for `text`: capitals, and ß as two S.
fn chars_of(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().flat_map(|c| {
        let (ch, n) = if c == 'ß' { ('S', 2) } else { (to_font_char(c), 1) };
        core::iter::repeat(ch).take(n)
    })
}

/// Width in pixels of `text` at `scale` with the **built-in** font (without the gap after the
/// last character). [`measure`] is the width with the font a framebuffer draws with.
pub fn text_width(text: &str, scale: i32) -> i32 {
    let n = chars_of(text).count() as i32;
    if n == 0 {
        0
    } else {
        (n * ADVANCE - 1) * scale
    }
}

/// Height of a line box at `scale`, from the top of the dots of Ä to the baseline row (the
/// built-in font; a proportional font hangs its descenders below it).
pub fn text_height(scale: i32) -> i32 {
    i32::from(HEIGHT) * scale
}

fn draw_builtin(fb: &mut Framebuffer, x: i32, y: i32, text: &str, scale: i32, color: u16) {
    let mut cx = x;
    for ch in chars_of(text) {
        if let Some(rows) = glyph_rows(ch) {
            for (ry, bits) in rows.iter().enumerate() {
                for rx in 0..WIDTH {
                    if bits & (0x80 >> rx) != 0 {
                        fb.fill_rect(cx + i32::from(rx) * scale, y + ry as i32 * scale, scale, scale, color);
                    }
                }
            }
        }
        cx += ADVANCE * scale;
    }
}

// ---- what the callers use ----

/// Width in pixels of `text` at `scale` with the font `fb` draws with.
pub fn measure(fb: &Framebuffer, text: &str, scale: i32) -> i32 {
    if let Some(fonts) = fb.fonts() {
        if let Some(st) = fonts.style(scale) {
            return st.width(text);
        }
    }
    text_width(text, scale)
}

/// Draw `text` with its top-left corner at (x, y): the top of the line box of `9 * scale` rows.
pub fn draw_text(fb: &mut Framebuffer, x: i32, y: i32, text: &str, scale: i32, color: u16) {
    if text.is_empty() {
        return;
    }
    let fonts = fb.fonts();
    let styled = fonts.as_deref().and_then(|f| f.style(scale));
    let ink = match &styled {
        Some(st) => draw_styled(fb, st, x, y, text, scale, color),
        None => {
            draw_builtin(fb, x, y, text, scale, color);
            Some((x, y, x + text_width(text, scale), y + text_height(scale)))
        }
    };
    if let (true, Some((x0, y0, x1, y1))) = (fb.is_logging(), ink) {
        fb.log_entry(Logged::Text(TextBox { text: String::from(text), x0, y0, x1, y1, scale, styled: styled.is_some() }));
    }
}

/// The largest scale up to `scale` at which `text` is at most `max_w` pixels wide (1 at the least).
pub fn fit_scale(fb: &Framebuffer, text: &str, scale: i32, max_w: i32) -> i32 {
    let mut s = scale;
    while s > 1 && measure(fb, text, s) > max_w {
        s -= 1;
    }
    s
}

/// The width the round panel leaves for a text centered on `cx` whose line box spans the rows
/// `top` to `bottom` (end exclusive): the narrower of the two chords at its top and bottom edge.
fn room_on_panel(cx: i32, top: i32, bottom: i32) -> i32 {
    let (mid_x, mid_y) = (W as i32 / 2, H as i32 / 2);
    let r = W as i32 / 2 - EDGE_MARGIN;
    let dy = (top - mid_y).abs().max((bottom - 1 - mid_y).abs());
    let half_sq = r * r - dy * dy;
    if half_sq <= 0 {
        return 0;
    }
    let mut half = 0;
    while (half + 1) * (half + 1) <= half_sq {
        half += 1;
    }
    2 * (cx - (mid_x - half)).min(mid_x + half - cx).max(0)
}

/// Draw `text` centered on `cx`. A text that would stick out of the round panel is drawn at the
/// next smaller scale that fits (about the same middle line), so no text is ever cut off by the
/// edge of the panel.
pub fn draw_text_centered(fb: &mut Framebuffer, cx: i32, y: i32, text: &str, scale: i32, color: u16) {
    let s = fitted(fb, cx, y, text, scale);
    put_centered(fb, cx, y, text, scale, s, color);
}

/// The scale `text` is drawn at when centered on `cx` with the line box at `y` (see [`draw_text_centered`]).
fn fitted(fb: &Framebuffer, cx: i32, y: i32, text: &str, scale: i32) -> i32 {
    let styled = fb.fonts().is_some();
    let mut s = scale;
    while s > 1 {
        let top = y + (9 * scale - 9 * s) / 2;
        if measure(fb, text, s) <= room_on_panel(cx, top, top + if styled { 11 * s } else { 9 * s }) {
            break;
        }
        s -= 1;
    }
    s
}

/// Draw `text` at scale `s` (at most `scale`) centered on `cx`, in the middle of the line box
/// of a text of `scale` at `y`.
fn put_centered(fb: &mut Framebuffer, cx: i32, y: i32, text: &str, scale: i32, s: i32, color: u16) {
    let top = y + (9 * scale - 9 * s) / 2;
    draw_text(fb, cx - measure(fb, text, s) / 2, top, text, s, color);
}

/// Text with a dark shadow, readable on any background.
pub fn draw_label(fb: &mut Framebuffer, cx: i32, y: i32, text: &str, scale: i32, color: u16) {
    let shadow = rgb565(20, 20, 40);
    // one scale for both, so the shadow never differs from the text
    let s = fitted(fb, cx, y, text, scale);
    put_centered(fb, cx + scale.max(2) / 2 + 1, y + scale.max(2) / 2 + 1, text, scale, s, shadow);
    put_centered(fb, cx, y, text, scale, s, color);
}

#[cfg(test)]
mod tests;
