//! Bitmap fonts (`.mgf`): every glyph is a small monochrome picture of the same size.
//!
//! Layout (little endian): magic `MGFN` (4), version (1), glyph width in pixels 1 to 8 (1), glyph
//! height 1 to 16 (1), reserved (1), number of glyphs (2), then the glyphs sorted by code point:
//! the code point (4) and one byte per row (the leftmost pixel is the highest bit).
//! The renderer scales the glyphs up as needed.
use crate::FormatError;

pub const MAGIC: [u8; 4] = *b"MGFN";
pub const VERSION: u8 = 1;
pub const HEADER_LEN: usize = 10;

#[derive(Debug, Clone, Copy)]
pub struct Font<'a> {
    width: u8,
    height: u8,
    count: usize,
    glyphs: &'a [u8],
}

impl<'a> Font<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        if data.len() < HEADER_LEN {
            return Err(FormatError::TooShort);
        }
        if data[..4] != MAGIC {
            return Err(FormatError::BadMagic);
        }
        if data[4] != VERSION {
            return Err(FormatError::UnsupportedVersion(data[4]));
        }
        let (width, height) = (data[5], data[6]);
        if !(1..=8).contains(&width) || !(1..=16).contains(&height) {
            return Err(FormatError::BadHeader);
        }
        let count = usize::from(u16::from_le_bytes([data[8], data[9]]));
        let entry = 4 + usize::from(height);
        let want = HEADER_LEN + count * entry;
        if data.len() != want {
            return Err(if data.len() < want { FormatError::TooShort } else { FormatError::BadData });
        }
        let font = Font { width, height, count, glyphs: &data[HEADER_LEN..] };
        // Strictly ascending code points make the binary search valid.
        for i in 1..count {
            if font.code(i) <= font.code(i - 1) {
                return Err(FormatError::BadData);
            }
        }
        Ok(font)
    }

    fn entry(&self) -> usize {
        4 + usize::from(self.height)
    }

    fn code(&self, i: usize) -> u32 {
        let o = i * self.entry();
        u32::from_le_bytes([self.glyphs[o], self.glyphs[o + 1], self.glyphs[o + 2], self.glyphs[o + 3]])
    }

    pub fn width(&self) -> u8 {
        self.width
    }
    pub fn height(&self) -> u8 {
        self.height
    }
    pub fn len(&self) -> usize {
        self.count
    }
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The rows of the glyph for `c`, one byte per row, or `None` if the font has no such glyph.
    pub fn glyph(&self, c: char) -> Option<&'a [u8]> {
        let want = u32::from(c);
        let (mut lo, mut hi) = (0usize, self.count);
        while lo < hi {
            let mid = (lo + hi) / 2;
            match self.code(mid).cmp(&want) {
                core::cmp::Ordering::Equal => {
                    let o = mid * self.entry() + 4;
                    return Some(&self.glyphs[o..o + usize::from(self.height)]);
                }
                core::cmp::Ordering::Less => lo = mid + 1,
                core::cmp::Ordering::Greater => hi = mid,
            }
        }
        None
    }

    /// Whether the pixel (x, y) of a glyph's rows is set.
    pub fn pixel(&self, rows: &[u8], x: u8, y: u8) -> bool {
        x < self.width && rows.get(usize::from(y)).is_some_and(|r| r & (0x80 >> x) != 0)
    }
}

/// Encode a font; glyphs may come in any order (they are sorted), each with `height` rows.
#[cfg(feature = "encode")]
pub fn encode(width: u8, height: u8, glyphs: &[(char, &[u8])]) -> Result<alloc::vec::Vec<u8>, FormatError> {
    if !(1..=8).contains(&width) || !(1..=16).contains(&height) || glyphs.len() > usize::from(u16::MAX) {
        return Err(FormatError::BadHeader);
    }
    if glyphs.iter().any(|(_, rows)| rows.len() != usize::from(height)) {
        return Err(FormatError::BadData);
    }
    let mut sorted: alloc::vec::Vec<&(char, &[u8])> = glyphs.iter().collect();
    sorted.sort_by_key(|g| g.0);
    if sorted.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(FormatError::BadData);
    }
    let mut out = alloc::vec::Vec::new();
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&[VERSION, width, height, 0]);
    out.extend_from_slice(&(sorted.len() as u16).to_le_bytes());
    for (c, rows) in sorted {
        out.extend_from_slice(&u32::from(*c).to_le_bytes());
        out.extend_from_slice(rows);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: [u8; 3] = [0b1000_0000, 0b0100_0000, 0b0010_0000];
    const B: [u8; 3] = [0b1110_0000, 0, 0b0000_0000];

    #[test]
    fn glyphs_are_found_whatever_the_input_order() {
        let bytes = encode(5, 3, &[('b', &B), ('Ä', &A), ('a', &A)]).unwrap();
        let f = Font::parse(&bytes).unwrap();
        assert_eq!((f.width(), f.height(), f.len()), (5, 3, 3));
        assert_eq!(f.glyph('a'), Some(&A[..]));
        assert_eq!(f.glyph('b'), Some(&B[..]));
        assert_eq!(f.glyph('Ä'), Some(&A[..]));
        assert_eq!(f.glyph('c'), None);
    }

    #[test]
    fn pixels_read_from_the_left_bit() {
        let bytes = encode(5, 3, &[('a', &A)]).unwrap();
        let f = Font::parse(&bytes).unwrap();
        let rows = f.glyph('a').unwrap();
        assert!(f.pixel(rows, 0, 0) && !f.pixel(rows, 1, 0));
        assert!(f.pixel(rows, 1, 1) && f.pixel(rows, 2, 2));
        assert!(!f.pixel(rows, 7, 0), "outside the glyph width");
        assert!(!f.pixel(rows, 0, 9), "outside the glyph height");
    }

    #[test]
    fn bad_input_and_damaged_files_are_refused() {
        assert!(encode(0, 3, &[]).is_err());
        assert!(encode(9, 3, &[]).is_err());
        assert!(encode(5, 3, &[('a', &[1, 2])]).is_err());
        assert!(encode(5, 3, &[('a', &A), ('a', &B)]).is_err(), "duplicate");

        let good = encode(5, 3, &[('a', &A), ('b', &B)]).unwrap();
        assert_eq!(Font::parse(&good[..4]).err(), Some(FormatError::TooShort));
        assert_eq!(Font::parse(&good[..good.len() - 1]).err(), Some(FormatError::TooShort));
        let mut b = good.clone();
        b[0] = 0;
        assert_eq!(Font::parse(&b).err(), Some(FormatError::BadMagic));
        let mut b = good.clone();
        b[4] = 3;
        assert_eq!(Font::parse(&b).err(), Some(FormatError::UnsupportedVersion(3)));
        let mut b = good.clone();
        b[5] = 0;
        assert_eq!(Font::parse(&b).err(), Some(FormatError::BadHeader));
        let mut b = good.clone();
        b.push(0);
        assert_eq!(Font::parse(&b).err(), Some(FormatError::BadData));
        // Code points out of order break the binary search, so they are refused.
        let mut b = good;
        b[HEADER_LEN..HEADER_LEN + 4].copy_from_slice(&u32::from('z').to_le_bytes());
        assert_eq!(Font::parse(&b).err(), Some(FormatError::BadData));
    }

    #[test]
    fn an_empty_font_is_valid() {
        let bytes = encode(5, 7, &[]).unwrap();
        let f = Font::parse(&bytes).unwrap();
        assert!(f.is_empty());
        assert_eq!(f.glyph('a'), None);
    }
}
