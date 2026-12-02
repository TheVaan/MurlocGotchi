//! Outline fonts rendered to bitmaps (`.mgf` version 2): glyphs of different widths with an 8-bit
//! alpha channel (anti-aliased), one file per pixel size. The importer renders them from a
//! TrueType file in the browser (`docs/planung/09-plan-phase-2.md`, step B7). The monochrome
//! fixed-size format of version 1 stays in [`crate::font`] (the built-in font and the placeholder
//! file use it); both start with the magic `MGFN`, the version byte tells them apart.
//!
//! Layout (little endian):
//!
//! | bytes | field |
//! |---|---|
//! | 4 | magic `MGFN` |
//! | 1 | version (2) |
//! | 1 | size of the font in pixels (the em size it was rendered at) |
//! | 1 | line height: distance from one baseline to the next |
//! | 1 | ascent: rows from the top of a line to the baseline |
//! | 2 | number of glyphs |
//! | 1 | encoding of the bitmaps: 0 = raw, 1 = run-length |
//! | 1 | reserved, 0 |
//! | 4 | length of the bitmap area |
//! | 13 x glyphs | the glyph table, sorted by code point (binary search), see below |
//! | | the bitmaps |
//!
//! **Glyph table entry:** code point (4), advance in pixels (1), bearing x (1, signed), bearing y
//! (1, signed), bitmap width (1), bitmap height (1), offset of the bitmap in the bitmap area (4).
//! The bitmap is `width * height` alpha bytes (0 = nothing, 255 = full color), rows from the top.
//! Its top left corner is `bearing x` pixels right of the pen and `bearing y` pixels above the
//! baseline (a letter has a positive bearing y, a comma a negative one); after the glyph the pen
//! moves on by the advance. A glyph without a picture (the space) has width and height 0 and no
//! bytes. The bitmaps follow each other without gaps, so glyph `i` ends where glyph `i + 1`
//! starts and the last one at the end of the file.
//!
//! **Raw bitmap:** the alpha bytes as they are, so a row can be read straight from the file.
//!
//! **Run-length bitmap:** one stream over all `width * height` pixels in reading order (a run may
//! cross the end of a row). The top bits of a token say what follows:
//!
//! | token | meaning | data after the token |
//! |---|---|---|
//! | `0xxxxxxx` | `x + 1` pixels (1 to 128) each with its own alpha | that many bytes |
//! | `10cccccc` | `c + 1` pixels (1 to 64) with alpha 0 | none |
//! | `11cccccc` | `c + 1` pixels (1 to 64) with alpha 255 | none |
//!
//! Text is mostly empty ground or the solid inside of a stroke, so runs of 0 and 255 make most of
//! it; only the soft edge stays literal. Measured with Friz Quadrata (201 glyphs, the four sizes
//! 16, 24, 32 and 48 px): 176 KiB run-length coded against 314 KiB raw (the 48 px file 75 KiB
//! against 165 KiB), so the importer writes run-length files. Which one a file uses is the choice of the
//! encoder; the decoder reads both and hands out the pixels the same way
//! ([`Glyph::for_each_pixel`], no buffer needed; a raw file also gives its rows, [`Glyph::raw_row`]).
//!
//! Kerning is not stored: the width of a text is the sum of the advances.
use crate::FormatError;

pub const MAGIC: [u8; 4] = *b"MGFN";
pub const VERSION: u8 = 2;
pub const HEADER_LEN: usize = 16;
pub const ENTRY_LEN: usize = 13;
/// The character drawn for a character the font has no glyph for.
pub const FALLBACK: char = '?';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Raw,
    Rle,
}

/// A parsed font file; borrows the bytes.
#[derive(Debug, Clone, Copy)]
pub struct Font2<'a> {
    table: &'a [u8],
    bitmaps: &'a [u8],
    count: usize,
    size: u8,
    line_height: u8,
    ascent: u8,
    encoding: Encoding,
}

/// One glyph of a font: its metrics and its alpha bitmap.
#[derive(Debug, Clone, Copy)]
pub struct Glyph<'a> {
    pub ch: char,
    /// Pixels the pen moves on after this glyph.
    pub advance: u8,
    /// Pixels from the pen to the left side of the bitmap.
    pub bearing_x: i8,
    /// Pixels from the baseline up to the top of the bitmap (negative: below the baseline).
    pub bearing_y: i8,
    pub width: u8,
    pub height: u8,
    data: &'a [u8],
    encoding: Encoding,
}

fn u32_at(d: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]])
}

impl<'a> Font2<'a> {
    /// Check the header, the glyph table and every bitmap (a run-length stream must cover its
    /// glyph exactly). That is one pass over the file; afterwards the glyphs can be drawn without
    /// further checks.
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let font = Self::open(data)?;
        let (count, encoding, bitmap_len) = (font.count, font.encoding, font.bitmaps.len());
        let mut next = 0usize;
        for i in 0..count {
            if i > 0 && font.code(i) <= font.code(i - 1) {
                return Err(FormatError::BadData);
            }
            // The bitmaps follow each other: this one starts where the last one ended.
            if font.offset(i) != next {
                return Err(FormatError::BadOffset);
            }
            let end = if i + 1 < count { font.offset(i + 1) } else { bitmap_len };
            if end < next || end > bitmap_len {
                return Err(FormatError::BadOffset);
            }
            // (a code point that is no character gives None)
            let g = font.glyph_at(i).ok_or(FormatError::BadData)?;
            if (g.width == 0) != (g.height == 0) {
                return Err(FormatError::BadHeader);
            }
            let bytes = &font.bitmaps[next..end];
            let pixels = usize::from(g.width) * usize::from(g.height);
            let ok = match encoding {
                Encoding::Raw => bytes.len() == pixels,
                Encoding::Rle => rle_covers(bytes, pixels),
            };
            if !ok {
                return Err(FormatError::BadData);
            }
            next = end;
        }
        if next != bitmap_len {
            return Err(FormatError::BadData);
        }
        Ok(font)
    }

    /// Read only the header and check that the glyph table and the bitmap area fit the length of
    /// the file: no pass over the glyphs. For bytes that [`Font2::parse`] has accepted before (a
    /// program that keeps its font in memory and draws from it every frame); on bytes nobody has
    /// checked the glyphs may be out of order or cut short, which gives wrong or missing glyphs but
    /// never a panic (every access is bounds-checked).
    pub fn open(data: &'a [u8]) -> Result<Self, FormatError> {
        if data.len() < HEADER_LEN {
            return Err(FormatError::TooShort);
        }
        if data[..4] != MAGIC {
            return Err(FormatError::BadMagic);
        }
        if data[4] != VERSION {
            return Err(FormatError::UnsupportedVersion(data[4]));
        }
        let (size, line_height, ascent) = (data[5], data[6], data[7]);
        let count = usize::from(u16::from_le_bytes([data[8], data[9]]));
        let encoding = match data[10] {
            0 => Encoding::Raw,
            1 => Encoding::Rle,
            _ => return Err(FormatError::BadHeader),
        };
        if size == 0 || line_height == 0 || data[11] != 0 {
            return Err(FormatError::BadHeader);
        }
        let bitmap_len = u32_at(data, 12) as usize;
        let table_end = HEADER_LEN + count * ENTRY_LEN;
        let want = table_end.checked_add(bitmap_len).ok_or(FormatError::BadHeader)?;
        if data.len() != want {
            return Err(if data.len() < want { FormatError::TooShort } else { FormatError::BadData });
        }
        Ok(Font2 { table: &data[HEADER_LEN..table_end], bitmaps: &data[table_end..], count, size, line_height, ascent, encoding })
    }

    fn code(&self, i: usize) -> u32 {
        u32_at(self.table, i * ENTRY_LEN)
    }

    fn offset(&self, i: usize) -> usize {
        u32_at(self.table, i * ENTRY_LEN + 9) as usize
    }

    /// The i-th glyph in code point order. The bitmap is cut out by the offsets of this glyph and
    /// the next; `None` for a table that is out of order (only seen while parsing).
    fn glyph_at(&self, i: usize) -> Option<Glyph<'a>> {
        if i >= self.count {
            return None;
        }
        let e = &self.table[i * ENTRY_LEN..(i + 1) * ENTRY_LEN];
        let start = self.offset(i);
        let end = if i + 1 < self.count { self.offset(i + 1) } else { self.bitmaps.len() };
        Some(Glyph {
            ch: char::from_u32(self.code(i))?,
            advance: e[4],
            bearing_x: e[5] as i8,
            bearing_y: e[6] as i8,
            width: e[7],
            height: e[8],
            data: self.bitmaps.get(start..end)?,
            encoding: self.encoding,
        })
    }

    /// The size the font was rendered at, in pixels.
    pub fn size(&self) -> u8 {
        self.size
    }
    /// Distance from one baseline to the next.
    pub fn line_height(&self) -> u8 {
        self.line_height
    }
    /// Rows from the top of a line to its baseline.
    pub fn ascent(&self) -> u8 {
        self.ascent
    }
    pub fn encoding(&self) -> Encoding {
        self.encoding
    }
    pub fn len(&self) -> usize {
        self.count
    }
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The glyph for `c`, or `None` if the font has none.
    pub fn glyph(&self, c: char) -> Option<Glyph<'a>> {
        let want = u32::from(c);
        let (mut lo, mut hi) = (0usize, self.count);
        while lo < hi {
            let mid = (lo + hi) / 2;
            match self.code(mid).cmp(&want) {
                core::cmp::Ordering::Equal => return self.glyph_at(mid),
                core::cmp::Ordering::Less => lo = mid + 1,
                core::cmp::Ordering::Greater => hi = mid,
            }
        }
        None
    }

    /// The glyph for `c`, or the one for [`FALLBACK`] when the font lacks it (`None` only if the
    /// font has neither).
    pub fn glyph_or_fallback(&self, c: char) -> Option<Glyph<'a>> {
        self.glyph(c).or_else(|| self.glyph(FALLBACK))
    }

    /// How far the pen moves for `c`; a character the font lacks counts as the fallback glyph, and
    /// as half the size when the font has not even that.
    pub fn advance(&self, c: char) -> u8 {
        self.glyph_or_fallback(c).map_or(self.size / 2, |g| g.advance)
    }

    /// The width of `text` on one line: the sum of the advances (no kerning).
    pub fn text_width(&self, text: &str) -> u32 {
        text.chars().map(|c| u32::from(self.advance(c))).sum()
    }

    /// All glyphs in code point order.
    pub fn iter(&self) -> impl Iterator<Item = Glyph<'a>> + '_ {
        (0..self.count).filter_map(move |i| self.glyph_at(i))
    }
}

/// Whether a run-length stream covers exactly `pixels` pixels and uses all its bytes.
fn rle_covers(bytes: &[u8], pixels: usize) -> bool {
    let (mut at, mut pos) = (0usize, 0usize);
    while pos < pixels {
        let Some(&token) = bytes.get(at) else { return false };
        at += 1;
        let (count, data) = if token & 0x80 == 0 {
            let n = usize::from(token & 0x7F) + 1;
            (n, n)
        } else {
            (usize::from(token & 0x3F) + 1, 0)
        };
        pos += count;
        at += data;
    }
    pos == pixels && at == bytes.len()
}

impl<'a> Glyph<'a> {
    /// Number of pixels of the bitmap.
    pub fn pixels(&self) -> usize {
        usize::from(self.width) * usize::from(self.height)
    }

    /// One row of a raw bitmap straight from the file; `None` for a run-length file or a row
    /// outside the glyph (use [`Glyph::decode`] or [`Glyph::for_each_pixel`] there).
    pub fn raw_row(&self, y: u8) -> Option<&'a [u8]> {
        if self.encoding != Encoding::Raw || y >= self.height {
            return None;
        }
        let w = usize::from(self.width);
        self.data.get(usize::from(y) * w..(usize::from(y) + 1) * w)
    }

    /// Call `f(x, y, alpha)` for every pixel with an alpha above 0, in reading order. Empty parts
    /// of a run-length bitmap are skipped without looking at them. The walk stops after the last
    /// pixel of the glyph (`width * height`): a bitmap that covers more (bytes that were never
    /// through [`Font2::parse`]) is cut off there, so `x` is always below `width` and `y` below `height`.
    pub fn for_each_pixel(&self, mut f: impl FnMut(u8, u8, u8)) {
        let mut at = Cursor::new(self.width, self.height);
        match self.encoding {
            Encoding::Raw => {
                for &a in self.data.iter().take(at.left) {
                    at.put(a, &mut f);
                }
            }
            Encoding::Rle => {
                let mut i = 0usize;
                while at.left > 0 {
                    let Some(&token) = self.data.get(i) else { return };
                    i += 1;
                    if token & 0x80 == 0 {
                        let n = usize::from(token & 0x7F) + 1;
                        let Some(run) = self.data.get(i..i + n) else { return };
                        for &a in run {
                            at.put(a, &mut f);
                        }
                        i += n;
                    } else {
                        let n = usize::from(token & 0x3F) + 1;
                        if token & 0x40 != 0 {
                            for _ in 0..n {
                                at.put(255, &mut f);
                            }
                        } else {
                            at.skip(n);
                        }
                    }
                }
            }
        }
    }

    /// Write the `width * height` alpha bytes into `out` (which must be at least that long).
    pub fn decode(&self, out: &mut [u8]) -> Result<(), FormatError> {
        let n = self.pixels();
        if out.len() < n {
            return Err(FormatError::BufferTooSmall);
        }
        out[..n].fill(0);
        let w = usize::from(self.width);
        self.for_each_pixel(|x, y, a| out[usize::from(y) * w + usize::from(x)] = a);
        Ok(())
    }
}

/// The position of the next pixel of a glyph while its bitmap is walked: x and y run along (one
/// compare per pixel instead of a `%` and a `/`, this is the inner loop of every text).
struct Cursor {
    x: u8,
    y: u8,
    width: u8,
    /// Pixels still to come.
    left: usize,
}

impl Cursor {
    fn new(width: u8, height: u8) -> Self {
        Cursor { x: 0, y: 0, width, left: usize::from(width) * usize::from(height) }
    }

    /// The pixel at the cursor has `alpha`: report it if it is not clear, and move on. Does nothing
    /// after the last pixel.
    #[inline]
    fn put(&mut self, alpha: u8, f: &mut impl FnMut(u8, u8, u8)) {
        if self.left == 0 {
            return;
        }
        if alpha != 0 {
            f(self.x, self.y, alpha);
        }
        self.left -= 1;
        self.x += 1;
        if self.x == self.width {
            self.x = 0;
            self.y = self.y.wrapping_add(1);
        }
    }

    /// Move over `n` clear pixels (as many as are left at most).
    fn skip(&mut self, n: usize) {
        let n = n.min(self.left);
        self.left -= n;
        let at = usize::from(self.x) + n;
        let w = usize::from(self.width);
        // (n is at most 64, so a few rows at the most; and no `%` or `/` in the loop for a row)
        let (mut x, mut rows) = (at, 0usize);
        while x >= w {
            x -= w;
            rows += 1;
        }
        self.x = x as u8;
        self.y = self.y.wrapping_add(rows as u8);
    }
}

/// One glyph for the encoder: the metrics and `width * height` alpha bytes.
#[cfg(feature = "encode")]
#[derive(Debug, Clone, Copy)]
pub struct GlyphInput<'a> {
    pub ch: char,
    pub advance: u8,
    pub bearing_x: i8,
    pub bearing_y: i8,
    pub width: u8,
    pub height: u8,
    pub alpha: &'a [u8],
}

/// Encode a font. The glyphs may come in any order (they are sorted); a code point may appear
/// once. A glyph without a picture has width and height 0 and no alpha bytes.
#[cfg(feature = "encode")]
pub fn encode(size: u8, line_height: u8, ascent: u8, encoding: Encoding, glyphs: &[GlyphInput]) -> Result<alloc::vec::Vec<u8>, FormatError> {
    use alloc::vec::Vec;
    if size == 0 || line_height == 0 || glyphs.len() > usize::from(u16::MAX) {
        return Err(FormatError::BadHeader);
    }
    if glyphs.iter().any(|g| (g.width == 0) != (g.height == 0)) {
        return Err(FormatError::BadHeader);
    }
    if glyphs.iter().any(|g| g.alpha.len() != usize::from(g.width) * usize::from(g.height)) {
        return Err(FormatError::BadData);
    }
    let mut sorted: Vec<&GlyphInput> = glyphs.iter().collect();
    sorted.sort_by_key(|g| g.ch);
    if sorted.windows(2).any(|w| w[0].ch == w[1].ch) {
        return Err(FormatError::BadData);
    }
    let mut table: Vec<u8> = Vec::with_capacity(sorted.len() * ENTRY_LEN);
    let mut bitmaps: Vec<u8> = Vec::new();
    for g in sorted {
        table.extend_from_slice(&u32::from(g.ch).to_le_bytes());
        table.extend_from_slice(&[g.advance, g.bearing_x as u8, g.bearing_y as u8, g.width, g.height]);
        table.extend_from_slice(&(bitmaps.len() as u32).to_le_bytes());
        match encoding {
            Encoding::Raw => bitmaps.extend_from_slice(g.alpha),
            Encoding::Rle => encode_rle(g.alpha, &mut bitmaps),
        }
    }
    let mut out = Vec::with_capacity(HEADER_LEN + table.len() + bitmaps.len());
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&[VERSION, size, line_height, ascent]);
    out.extend_from_slice(&(glyphs.len() as u16).to_le_bytes());
    out.push(match encoding {
        Encoding::Raw => 0,
        Encoding::Rle => 1,
    });
    out.push(0);
    out.extend_from_slice(&(bitmaps.len() as u32).to_le_bytes());
    out.extend_from_slice(&table);
    out.extend_from_slice(&bitmaps);
    Ok(out)
}

#[cfg(feature = "encode")]
fn encode_rle(alpha: &[u8], out: &mut alloc::vec::Vec<u8>) {
    let n = alpha.len();
    let mut i = 0;
    while i < n {
        let a = alpha[i];
        if a == 0 || a == 255 {
            let mut k = 1;
            while i + k < n && k < 64 && alpha[i + k] == a {
                k += 1;
            }
            out.push(0x80 | if a == 255 { 0x40 } else { 0 } | (k - 1) as u8);
            i += k;
        } else {
            // Literal pixels until a run of at least two clear or solid ones (a single one is
            // cheaper inside the literal run than as a token of its own).
            let start = i;
            while i < n && i - start < 128 {
                let b = alpha[i];
                if (b == 0 || b == 255) && i + 1 < n && alpha[i + 1] == b {
                    break;
                }
                i += 1;
            }
            out.push((i - start - 1) as u8);
            out.extend_from_slice(&alpha[start..i]);
        }
    }
}

#[cfg(test)]
mod tests;
