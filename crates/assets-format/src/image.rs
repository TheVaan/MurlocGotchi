//! Pictures and animations (`.mgi`): one or more frames of the same size.
//!
//! Layout (little endian):
//!
//! | bytes | field |
//! |---|---|
//! | 4 | magic `MGIM` |
//! | 1 | version (1) |
//! | 1 | flags: bit 0 = the frames have an alpha channel |
//! | 1 | encoding: 0 = raw, 1 = run-length |
//! | 1 | frames per second for animations, 0 for a still picture |
//! | 2 | width |
//! | 2 | height |
//! | 2 | number of frames |
//! | 2 | reserved, 0 |
//! | 4 x (frames + 1) | offset of every frame from the start of the file, then the end of the data |
//! | | the frames |
//!
//! The offset table lets a player seek to any frame without reading the others (the SD card
//! streams one frame at a time).
//!
//! **Raw frame:** `width * height` RGB565 pixels (two bytes each, big endian), followed by
//! `width * height` alpha bytes if the flag is set.
//!
//! **Run-length frame:** a stream of tokens until `width * height` pixels are covered. The top
//! two bits of a token say what follows, the lower six bits are the count minus one (1 to 64):
//!
//! | top bits | meaning | data after the token |
//! |---|---|---|
//! | `00` | that many fully transparent pixels | none |
//! | `01` | that many opaque pixels, each its own color | 2 bytes per pixel |
//! | `10` | that many opaque pixels of one color | 2 bytes, once |
//! | `11` | that many partly transparent pixels | 3 bytes per pixel: color (2) and alpha (1) |
//!
//! Without the alpha flag only `01` and `10` are allowed.
//!
//! Decoded pixels are native RGB565 values (`u16`) and alpha bytes, the form `hw-drivers::sprite`
//! blits; transparent pixels decode to color 0 and alpha 0.
use crate::FormatError;

pub const MAGIC: [u8; 4] = *b"MGIM";
pub const VERSION: u8 = 1;
pub const HEADER_LEN: usize = 16;

/// One piece of a run-length frame, see [`Image::walk_spans`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span<'a> {
    /// That many fully transparent pixels.
    Clear(usize),
    /// Opaque pixels, each its own color: two bytes per pixel, big endian.
    Pixels(&'a [u8]),
    /// That many opaque pixels of one color.
    Solid(u16, usize),
    /// Partly transparent pixels: three bytes per pixel, color (big endian) and alpha.
    Blended(&'a [u8]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Raw,
    Rle,
}

/// A parsed file; borrows the bytes.
#[derive(Debug, Clone, Copy)]
pub struct Image<'a> {
    data: &'a [u8],
    width: u16,
    height: u16,
    frames: u16,
    fps: u8,
    has_alpha: bool,
    encoding: Encoding,
}

fn u16_at(d: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([d[i], d[i + 1]])
}

fn u32_at(d: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]])
}

impl<'a> Image<'a> {
    /// Check the header and the frame table. Raw frames are also checked for their exact size.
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
        if data[5] & !1 != 0 {
            return Err(FormatError::BadHeader);
        }
        let has_alpha = data[5] & 1 != 0;
        let encoding = match data[6] {
            0 => Encoding::Raw,
            1 => Encoding::Rle,
            _ => return Err(FormatError::BadHeader),
        };
        let (width, height, frames) = (u16_at(data, 8), u16_at(data, 10), u16_at(data, 12));
        if width == 0 || height == 0 || frames == 0 {
            return Err(FormatError::BadHeader);
        }
        let table_end = HEADER_LEN + 4 * (usize::from(frames) + 1);
        if data.len() < table_end {
            return Err(FormatError::TooShort);
        }
        let img = Image { data, width, height, frames, fps: data[7], has_alpha, encoding };
        // (a raw frame that is longer than the 32 bits of an offset can not be in any file)
        let raw_len = match encoding {
            Encoding::Raw => Some(img.raw_frame_len().ok_or(FormatError::BadHeader)?),
            Encoding::Rle => None,
        };
        let mut prev = table_end;
        for i in 0..=usize::from(frames) {
            let off = img.offset(i);
            let ok = if i == 0 { off == table_end } else { off >= prev };
            if !ok || off > data.len() {
                return Err(FormatError::BadOffset);
            }
            if i > 0 && raw_len.is_some_and(|len| off - prev != len) {
                return Err(FormatError::BadData);
            }
            prev = off;
        }
        Ok(img)
    }

    fn offset(&self, i: usize) -> usize {
        u32_at(self.data, HEADER_LEN + 4 * i) as usize
    }

    /// The size of a raw frame in bytes; `None` if that is more than a file can hold (the offsets
    /// are 32 bits). Calculated in 64 bits, so a big header can not wrap around on a 32-bit target.
    fn raw_frame_len(&self) -> Option<usize> {
        let n = u64::from(self.width) * u64::from(self.height);
        let len = n * if self.has_alpha { 3 } else { 2 };
        if len > u64::from(u32::MAX) {
            return None;
        }
        usize::try_from(len).ok()
    }

    pub fn width(&self) -> u16 {
        self.width
    }
    pub fn height(&self) -> u16 {
        self.height
    }
    /// Pixels per frame.
    pub fn pixels(&self) -> usize {
        usize::from(self.width) * usize::from(self.height)
    }
    pub fn frames(&self) -> u16 {
        self.frames
    }
    /// Frames per second; 0 for a still picture.
    pub fn fps(&self) -> u8 {
        self.fps
    }
    pub fn has_alpha(&self) -> bool {
        self.has_alpha
    }
    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// The stored bytes of one frame (what a streaming reader fetches from the card).
    pub fn frame_bytes(&self, frame: u16) -> Result<&'a [u8], FormatError> {
        if frame >= self.frames {
            return Err(FormatError::NoSuchFrame);
        }
        let i = usize::from(frame);
        Ok(&self.data[self.offset(i)..self.offset(i + 1)])
    }

    /// Decode a frame. `pixels` needs `width * height` entries; `alpha` needs as many if the file
    /// has an alpha channel (otherwise it may be empty, or it is filled with 255).
    pub fn decode_frame(&self, frame: u16, pixels: &mut [u16], alpha: &mut [u8]) -> Result<(), FormatError> {
        let n = self.pixels();
        if pixels.len() < n || (self.has_alpha && alpha.len() < n) {
            return Err(FormatError::BufferTooSmall);
        }
        let bytes = self.frame_bytes(frame)?;
        let r = match self.encoding {
            Encoding::Raw => self.decode_raw(bytes, &mut pixels[..n], alpha),
            Encoding::Rle => self.decode_rle(bytes, &mut pixels[..n], alpha),
        };
        if r.is_ok() && !self.has_alpha && alpha.len() >= n {
            alpha[..n].fill(255);
        }
        r
    }

    fn decode_raw(&self, bytes: &[u8], pixels: &mut [u16], alpha: &mut [u8]) -> Result<(), FormatError> {
        let n = pixels.len();
        if Some(bytes.len()) != self.raw_frame_len() {
            return Err(FormatError::BadData);
        }
        for (p, b) in pixels.iter_mut().zip(bytes.chunks_exact(2)) {
            *p = u16::from_be_bytes([b[0], b[1]]);
        }
        if self.has_alpha {
            alpha[..n].copy_from_slice(&bytes[n * 2..n * 3]);
        }
        Ok(())
    }

    /// Walk a run-length frame piece by piece, without decoding it into buffers (for drawing a
    /// sprite straight into a frame buffer, skipping what is transparent or clipped). The pieces
    /// come in reading order; they may run over the end of a row. A damaged frame reports an error
    /// after some pieces were already handed out.
    pub fn walk_spans(&self, frame: u16, mut f: impl FnMut(Span<'a>)) -> Result<(), FormatError> {
        if self.encoding != Encoding::Rle {
            return Err(FormatError::BadData);
        }
        let bytes = self.frame_bytes(frame)?;
        let n = self.pixels();
        let (mut at, mut pos) = (0usize, 0usize);
        while pos < n {
            let token = *bytes.get(at).ok_or(FormatError::BadData)?;
            at += 1;
            let count = usize::from(token & 0x3F) + 1;
            if pos + count > n {
                return Err(FormatError::BadData);
            }
            match token >> 6 {
                0 if self.has_alpha => f(Span::Clear(count)),
                1 => {
                    f(Span::Pixels(bytes.get(at..at + 2 * count).ok_or(FormatError::BadData)?));
                    at += 2 * count;
                }
                2 => {
                    let b = bytes.get(at..at + 2).ok_or(FormatError::BadData)?;
                    f(Span::Solid(u16::from_be_bytes([b[0], b[1]]), count));
                    at += 2;
                }
                3 if self.has_alpha => {
                    f(Span::Blended(bytes.get(at..at + 3 * count).ok_or(FormatError::BadData)?));
                    at += 3 * count;
                }
                _ => return Err(FormatError::BadData),
            }
            pos += count;
        }
        if at != bytes.len() {
            return Err(FormatError::BadData);
        }
        Ok(())
    }

    fn decode_rle(&self, bytes: &[u8], pixels: &mut [u16], alpha: &mut [u8]) -> Result<(), FormatError> {
        let n = pixels.len();
        let (mut at, mut pos) = (0usize, 0usize);
        while pos < n {
            let token = *bytes.get(at).ok_or(FormatError::BadData)?;
            at += 1;
            let count = usize::from(token & 0x3F) + 1;
            if pos + count > n {
                return Err(FormatError::BadData);
            }
            let color = |at: usize| -> Result<u16, FormatError> {
                let b = bytes.get(at..at + 2).ok_or(FormatError::BadData)?;
                Ok(u16::from_be_bytes([b[0], b[1]]))
            };
            match token >> 6 {
                0 if self.has_alpha => {
                    pixels[pos..pos + count].fill(0);
                    alpha[pos..pos + count].fill(0);
                }
                1 => {
                    // (all the bytes of the run are looked up once, not two for every pixel)
                    let chunk = bytes.get(at..at + 2 * count).ok_or(FormatError::BadData)?;
                    for (p, c) in pixels[pos..pos + count].iter_mut().zip(chunk.chunks_exact(2)) {
                        *p = u16::from_be_bytes([c[0], c[1]]);
                    }
                    at += 2 * count;
                    if self.has_alpha {
                        alpha[pos..pos + count].fill(255);
                    }
                }
                2 => {
                    let c = color(at)?;
                    at += 2;
                    pixels[pos..pos + count].fill(c);
                    if self.has_alpha {
                        alpha[pos..pos + count].fill(255);
                    }
                }
                3 if self.has_alpha => {
                    let chunk = bytes.get(at..at + 3 * count).ok_or(FormatError::BadData)?;
                    for (k, px) in chunk.chunks_exact(3).enumerate() {
                        pixels[pos + k] = u16::from_be_bytes([px[0], px[1]]);
                        alpha[pos + k] = px[2];
                    }
                    at += 3 * count;
                }
                _ => return Err(FormatError::BadData),
            }
            pos += count;
        }
        if at != bytes.len() {
            return Err(FormatError::BadData);
        }
        Ok(())
    }
}

/// One frame for the encoder: native RGB565 pixels and, for a file with alpha, the alpha bytes.
#[cfg(feature = "encode")]
#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    pub pixels: &'a [u16],
    pub alpha: &'a [u8],
}

/// Encode a picture or an animation. All frames must have `width * height` pixels (and alpha
/// bytes when `has_alpha`).
#[cfg(feature = "encode")]
pub fn encode(
    width: u16,
    height: u16,
    fps: u8,
    has_alpha: bool,
    encoding: Encoding,
    frames: &[Frame],
) -> Result<alloc::vec::Vec<u8>, FormatError> {
    use alloc::vec::Vec;
    let n = usize::from(width) * usize::from(height);
    if width == 0 || height == 0 || frames.is_empty() || frames.len() > usize::from(u16::MAX) {
        return Err(FormatError::BadHeader);
    }
    if frames.iter().any(|f| f.pixels.len() != n || (has_alpha && f.alpha.len() != n)) {
        return Err(FormatError::BadData);
    }
    let table_end = HEADER_LEN + 4 * (frames.len() + 1);
    // The frames are written straight behind the table (its place is kept, the offsets are put in
    // when they are known): no second buffer that holds the whole file once more.
    let mut out: Vec<u8> = Vec::with_capacity(table_end);
    out.extend_from_slice(&MAGIC);
    out.push(VERSION);
    out.push(u8::from(has_alpha));
    out.push(match encoding {
        Encoding::Raw => 0,
        Encoding::Rle => 1,
    });
    out.push(fps);
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&(frames.len() as u16).to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out.resize(table_end, 0);
    for (i, f) in frames.iter().enumerate() {
        let at = HEADER_LEN + 4 * i;
        let here = (out.len() as u32).to_le_bytes();
        out[at..at + 4].copy_from_slice(&here);
        match encoding {
            Encoding::Raw => encode_raw(f, n, has_alpha, &mut out),
            Encoding::Rle => encode_rle(f, n, has_alpha, &mut out),
        }
    }
    let end = HEADER_LEN + 4 * frames.len();
    let last = (out.len() as u32).to_le_bytes();
    out[end..end + 4].copy_from_slice(&last);
    Ok(out)
}

#[cfg(feature = "encode")]
fn encode_raw(f: &Frame, n: usize, has_alpha: bool, out: &mut alloc::vec::Vec<u8>) {
    for p in f.pixels {
        out.extend_from_slice(&p.to_be_bytes());
    }
    if has_alpha {
        out.extend_from_slice(&f.alpha[..n]);
    }
}

#[cfg(feature = "encode")]
fn encode_rle(f: &Frame, n: usize, has_alpha: bool, out: &mut alloc::vec::Vec<u8>) {
    // Without an alpha channel every pixel is opaque.
    let alpha = |i: usize| if has_alpha { f.alpha[i] } else { 255 };
    // Length (up to 64) of the run of equal opaque pixels starting at `i`.
    let repeat = |i: usize| {
        let mut k = 1;
        while i + k < n && k < 64 && alpha(i + k) == 255 && f.pixels[i + k] == f.pixels[i] {
            k += 1;
        }
        k
    };
    let mut i = 0;
    while i < n {
        let a = alpha(i);
        if a == 0 {
            let mut k = 1;
            while i + k < n && k < 64 && alpha(i + k) == 0 {
                k += 1;
            }
            out.push((k - 1) as u8);
            i += k;
        } else if a == 255 {
            let r = repeat(i);
            if r >= 3 {
                out.push(0x80 | (r - 1) as u8);
                out.extend_from_slice(&f.pixels[i].to_be_bytes());
                i += r;
            } else {
                // Literal opaque pixels until a transparent or partly transparent one or a run
                // worth coding on its own.
                let mut k = 1;
                while i + k < n && k < 64 && alpha(i + k) == 255 && repeat(i + k) < 3 {
                    k += 1;
                }
                out.push(0x40 | (k - 1) as u8);
                for p in &f.pixels[i..i + k] {
                    out.extend_from_slice(&p.to_be_bytes());
                }
                i += k;
            }
        } else {
            let mut k = 1;
            while i + k < n && k < 64 && alpha(i + k) != 0 && alpha(i + k) != 255 {
                k += 1;
            }
            out.push(0xC0 | (k - 1) as u8);
            for j in i..i + k {
                out.extend_from_slice(&f.pixels[j].to_be_bytes());
                out.push(f.alpha[j]);
            }
            i += k;
        }
    }
}

#[cfg(test)]
mod tests;
