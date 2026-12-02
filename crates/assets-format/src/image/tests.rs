use super::*;

/// Deterministic pseudo-random numbers for test pictures.
struct Lcg(u32);
impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0 >> 8
    }
}

/// A picture with all the cases an encoder must handle: transparent areas, opaque runs of one
/// color, opaque noise, partly transparent edges, long runs over 64 pixels.
fn test_frame(w: usize, h: usize, seed: u32) -> (Vec<u16>, Vec<u8>) {
    let mut rng = Lcg(seed);
    let mut pixels = vec![0u16; w * h];
    let mut alpha = vec![0u8; w * h];
    for i in 0..w * h {
        let band = (i / 37 + seed as usize) % 5;
        match band {
            0 => {} // transparent
            1 => {
                pixels[i] = 0xF800;
                alpha[i] = 255;
            }
            2 => {
                pixels[i] = rng.next() as u16;
                alpha[i] = 255;
            }
            3 => {
                pixels[i] = rng.next() as u16;
                alpha[i] = 1 + (rng.next() % 254) as u8;
            }
            _ => {
                pixels[i] = if i % 2 == 0 { 0x07E0 } else { 0x001F };
                alpha[i] = 255;
            }
        }
    }
    (pixels, alpha)
}

fn frames_of<'a>(f: &'a [(Vec<u16>, Vec<u8>)]) -> Vec<Frame<'a>> {
    f.iter().map(|(p, a)| Frame { pixels: p, alpha: a }).collect()
}

fn decode_all(img: &Image) -> Vec<(Vec<u16>, Vec<u8>)> {
    (0..img.frames())
        .map(|i| {
            let mut p = vec![0u16; img.pixels()];
            let mut a = vec![0u8; img.pixels()];
            img.decode_frame(i, &mut p, &mut a).unwrap();
            (p, a)
        })
        .collect()
}

#[test]
fn raw_and_run_length_files_decode_to_the_same_pixels() {
    let (w, h) = (23, 17);
    let frames: Vec<_> = (0..4).map(|s| test_frame(w, h, s)).collect();
    for enc in [Encoding::Raw, Encoding::Rle] {
        let bytes = encode(w as u16, h as u16, 12, true, enc, &frames_of(&frames)).unwrap();
        let img = Image::parse(&bytes).unwrap();
        assert_eq!((img.width(), img.height(), img.frames(), img.fps()), (23, 17, 4, 12));
        assert!(img.has_alpha());
        assert_eq!(img.encoding(), enc);
        let back = decode_all(&img);
        for (i, (p, a)) in frames.iter().enumerate() {
            // Transparent pixels decode to color 0; the others come back exactly.
            for k in 0..w * h {
                assert_eq!(back[i].1[k], a[k], "alpha frame {i} pixel {k}");
                if a[k] != 0 {
                    assert_eq!(back[i].0[k], p[k], "color frame {i} pixel {k}");
                } else {
                    assert_eq!(back[i].0[k], 0);
                }
            }
        }
    }
}

#[test]
fn a_picture_without_alpha_is_opaque_and_roundtrips() {
    let (w, h) = (40, 30);
    let (p, _) = test_frame(w, h, 3);
    let frames = [Frame { pixels: &p, alpha: &[] }];
    for enc in [Encoding::Raw, Encoding::Rle] {
        let bytes = encode(w as u16, h as u16, 0, false, enc, &frames).unwrap();
        let img = Image::parse(&bytes).unwrap();
        assert!(!img.has_alpha());
        let mut out = vec![0u16; w * h];
        img.decode_frame(0, &mut out, &mut []).unwrap();
        assert_eq!(out, p);
        // With a big enough alpha buffer it is filled with 255.
        let mut a = vec![7u8; w * h];
        img.decode_frame(0, &mut out, &mut a).unwrap();
        assert!(a.iter().all(|&x| x == 255));
    }
}

#[test]
fn run_length_coding_makes_a_mostly_transparent_sprite_small() {
    let (w, h) = (240usize, 240usize);
    let mut pixels = vec![0u16; w * h];
    let mut alpha = vec![0u8; w * h];
    // A filled disc of one color: big transparent area, big flat area, soft edge.
    for y in 0..h {
        for x in 0..w {
            let d = (((x as f32 - 120.0).powi(2) + (y as f32 - 120.0).powi(2)).sqrt() - 80.0).clamp(-0.5, 0.5);
            let a = ((0.5 - d) * 255.0) as u8;
            if a > 0 {
                pixels[y * w + x] = 0x3D8F;
                alpha[y * w + x] = a;
            }
        }
    }
    let f = [Frame { pixels: &pixels, alpha: &alpha }];
    let raw = encode(w as u16, h as u16, 12, true, Encoding::Raw, &f).unwrap();
    let rle = encode(w as u16, h as u16, 12, true, Encoding::Rle, &f).unwrap();
    assert!(raw.len() > 170_000);
    assert!(rle.len() < raw.len() / 10, "{} vs {}", rle.len(), raw.len());
}

#[test]
fn frames_can_be_fetched_one_by_one_from_the_offset_table() {
    let frames: Vec<_> = (0..3).map(|s| test_frame(8, 8, s)).collect();
    let bytes = encode(8, 8, 0, true, Encoding::Rle, &frames_of(&frames)).unwrap();
    let img = Image::parse(&bytes).unwrap();
    let total: usize = (0..3).map(|i| img.frame_bytes(i).unwrap().len()).sum();
    assert_eq!(HEADER_LEN + 4 * 4 + total, bytes.len());
    assert_eq!(img.frame_bytes(3), Err(FormatError::NoSuchFrame));
    let mut p = vec![0u16; 64];
    let mut a = vec![0u8; 64];
    assert_eq!(img.decode_frame(9, &mut p, &mut a), Err(FormatError::NoSuchFrame));
}

#[test]
fn a_buffer_that_is_too_small_is_refused() {
    let frames = [test_frame(8, 8, 1)];
    let bytes = encode(8, 8, 0, true, Encoding::Raw, &frames_of(&frames)).unwrap();
    let img = Image::parse(&bytes).unwrap();
    assert_eq!(img.decode_frame(0, &mut [0u16; 63], &mut [0u8; 64]), Err(FormatError::BufferTooSmall));
    assert_eq!(img.decode_frame(0, &mut [0u16; 64], &mut [0u8; 63]), Err(FormatError::BufferTooSmall));
}

// ---- damaged files ----

#[test]
fn a_bad_header_is_refused_with_a_reason() {
    let frames = [test_frame(8, 8, 1)];
    let good = encode(8, 8, 0, true, Encoding::Raw, &frames_of(&frames)).unwrap();
    assert!(Image::parse(&good).is_ok());

    assert_eq!(Image::parse(&good[..10]).err(), Some(FormatError::TooShort));
    let mut b = good.clone();
    b[0] = b'X';
    assert_eq!(Image::parse(&b).err(), Some(FormatError::BadMagic));
    let mut b = good.clone();
    b[4] = 9;
    assert_eq!(Image::parse(&b).err(), Some(FormatError::UnsupportedVersion(9)));
    for (offset, value) in [(5, 2u8), (6, 5), (8, 0), (10, 0), (12, 0)] {
        let mut b = good.clone();
        b[offset] = value;
        if offset >= 8 {
            b[offset + 1] = 0;
        }
        assert_eq!(Image::parse(&b).err(), Some(FormatError::BadHeader), "offset {offset}");
    }
    // The table is cut off.
    assert_eq!(Image::parse(&good[..HEADER_LEN + 4]).err(), Some(FormatError::TooShort));
}

#[test]
fn offsets_that_point_outside_or_backwards_are_refused() {
    let frames: Vec<_> = (0..2).map(|s| test_frame(8, 8, s)).collect();
    let good = encode(8, 8, 0, true, Encoding::Rle, &frames_of(&frames)).unwrap();
    let mut b = good.clone();
    b[HEADER_LEN..HEADER_LEN + 4].copy_from_slice(&0u32.to_le_bytes()); // first frame offset
    assert_eq!(Image::parse(&b).err(), Some(FormatError::BadOffset));
    let mut b = good.clone();
    b[HEADER_LEN + 8..HEADER_LEN + 12].copy_from_slice(&(good.len() as u32 + 100).to_le_bytes());
    assert_eq!(Image::parse(&b).err(), Some(FormatError::BadOffset));
    let mut b = good.clone();
    let first = u32::from_le_bytes(b[HEADER_LEN..HEADER_LEN + 4].try_into().unwrap());
    b[HEADER_LEN + 4..HEADER_LEN + 8].copy_from_slice(&(first - 1).to_le_bytes()); // backwards
    assert_eq!(Image::parse(&b).err(), Some(FormatError::BadOffset));
}

#[test]
fn a_raw_file_with_the_wrong_frame_size_is_refused() {
    let frames = [test_frame(8, 8, 1)];
    let mut b = encode(8, 8, 0, true, Encoding::Raw, &frames_of(&frames)).unwrap();
    b.truncate(b.len() - 1);
    let end = b.len() as u32;
    b[HEADER_LEN + 4..HEADER_LEN + 8].copy_from_slice(&end.to_le_bytes());
    assert_eq!(Image::parse(&b).err(), Some(FormatError::BadData));
}

#[test]
fn broken_run_length_data_is_refused() {
    let w = 8usize;
    let (p, a) = test_frame(w, w, 2);
    let f = [Frame { pixels: &p, alpha: &a }];
    let good = encode(8, 8, 0, true, Encoding::Rle, &f).unwrap();
    let img_ok = Image::parse(&good).unwrap();
    let mut px = vec![0u16; 64];
    let mut al = vec![0u8; 64];
    assert!(img_ok.decode_frame(0, &mut px, &mut al).is_ok());

    // A run that overshoots the end of the frame.
    let table_end = HEADER_LEN + 8;
    let mut b = good[..table_end].to_vec();
    b.extend_from_slice(&[0x3F, 0x3F]); // 64 + 64 transparent pixels in an 8x8 frame
    let end = b.len() as u32;
    b[HEADER_LEN + 4..HEADER_LEN + 8].copy_from_slice(&end.to_le_bytes());
    let img = Image::parse(&b).unwrap();
    assert_eq!(img.decode_frame(0, &mut px, &mut al), Err(FormatError::BadData));

    // Data missing at the end (an opaque literal without its colors).
    let mut b = good[..table_end].to_vec();
    b.extend_from_slice(&[0x00, 0x7F]);
    let end = b.len() as u32;
    b[HEADER_LEN + 4..HEADER_LEN + 8].copy_from_slice(&end.to_le_bytes());
    let img = Image::parse(&b).unwrap();
    assert_eq!(img.decode_frame(0, &mut px, &mut al), Err(FormatError::BadData));

    // Fewer pixels than the frame holds.
    let mut b = good[..table_end].to_vec();
    b.push(0x03); // 4 transparent pixels, 60 missing
    let end = b.len() as u32;
    b[HEADER_LEN + 4..HEADER_LEN + 8].copy_from_slice(&end.to_le_bytes());
    let img = Image::parse(&b).unwrap();
    assert_eq!(img.decode_frame(0, &mut px, &mut al), Err(FormatError::BadData));

    // Extra bytes after the last pixel.
    let mut b = good[..table_end].to_vec();
    b.extend_from_slice(&[0x3F, 0xAA]); // exactly 64 transparent pixels + one stray byte
    let end = b.len() as u32;
    b[HEADER_LEN + 4..HEADER_LEN + 8].copy_from_slice(&end.to_le_bytes());
    let img = Image::parse(&b).unwrap();
    assert_eq!(img.decode_frame(0, &mut px, &mut al), Err(FormatError::BadData));
}

#[test]
fn transparent_and_semi_tokens_are_not_allowed_without_alpha() {
    let frames = [Frame { pixels: &[0u16; 4], alpha: &[] }];
    let good = encode(2, 2, 0, false, Encoding::Rle, &frames).unwrap();
    let table_end = HEADER_LEN + 8;
    for token in [0x03u8, 0xC3] {
        let mut b = good[..table_end].to_vec();
        b.push(token);
        b.extend_from_slice(&[0; 12]);
        let end = b.len() as u32;
        b[HEADER_LEN + 4..HEADER_LEN + 8].copy_from_slice(&end.to_le_bytes());
        let img = Image::parse(&b).unwrap();
        assert_eq!(img.decode_frame(0, &mut [0u16; 4], &mut []), Err(FormatError::BadData));
    }
}

#[test]
fn random_damage_never_panics() {
    let frames: Vec<_> = (0..3).map(|s| test_frame(12, 9, s)).collect();
    let mut rng = Lcg(99);
    for enc in [Encoding::Raw, Encoding::Rle] {
        let good = encode(12, 9, 12, true, enc, &frames_of(&frames)).unwrap();
        for _ in 0..3000 {
            let mut b = good.clone();
            for _ in 0..1 + rng.next() % 4 {
                let i = rng.next() as usize % b.len();
                b[i] = rng.next() as u8;
            }
            if rng.next() % 4 == 0 {
                b.truncate(rng.next() as usize % b.len());
            }
            if let Ok(img) = Image::parse(&b) {
                let mut p = vec![0u16; img.pixels()];
                let mut a = vec![0u8; img.pixels()];
                for f in 0..img.frames() {
                    let _ = img.decode_frame(f, &mut p, &mut a);
                }
            }
        }
    }
}

#[test]
fn the_encoder_refuses_bad_input() {
    let p = [0u16; 4];
    let f = [Frame { pixels: &p, alpha: &[0; 4] }];
    assert_eq!(encode(0, 2, 0, true, Encoding::Raw, &f).err(), Some(FormatError::BadHeader));
    assert_eq!(encode(2, 2, 0, true, Encoding::Raw, &[]).err(), Some(FormatError::BadHeader));
    assert_eq!(encode(3, 3, 0, true, Encoding::Raw, &f).err(), Some(FormatError::BadData));
    let no_alpha = [Frame { pixels: &p, alpha: &[] }];
    assert_eq!(encode(2, 2, 0, true, Encoding::Raw, &no_alpha).err(), Some(FormatError::BadData));
}

/// The header of a file with one frame and no frame data at all (the offset table points at the end of the table).
fn tiny_file(w: u16, h: u16, has_alpha: bool, encoding: Encoding) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&MAGIC);
    b.extend_from_slice(&[VERSION, u8::from(has_alpha), if encoding == Encoding::Raw { 0 } else { 1 }, 0]);
    b.extend_from_slice(&w.to_le_bytes());
    b.extend_from_slice(&h.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&[0, 0]);
    let table_end = (HEADER_LEN + 8) as u32;
    b.extend_from_slice(&table_end.to_le_bytes());
    b.extend_from_slice(&table_end.to_le_bytes());
    b
}

#[test]
fn a_raw_frame_that_no_file_can_hold_is_a_bad_header_on_every_target() {
    // 46341 * 46341 pixels are 2^31 and a bit: two bytes each do not fit the 32 bits of an offset, and on a 32-bit
    // target the product of the old check overflowed (a panic in debug, a small wrong number in release, which a
    // tiny file could satisfy). Calculated in 64 bits, the answer is the same on every target.
    for has_alpha in [false, true] {
        let b = tiny_file(46341, 46341, has_alpha, Encoding::Raw);
        assert_eq!(Image::parse(&b).err(), Some(FormatError::BadHeader), "alpha {has_alpha}");
    }
    let b = tiny_file(u16::MAX, u16::MAX, true, Encoding::Raw);
    assert_eq!(Image::parse(&b).err(), Some(FormatError::BadHeader));
    // just below the limit it is the wrong size of the frame, as before (65535 * 32768 pixels of 2 bytes are 4294901760)
    let b = tiny_file(u16::MAX, 32768, false, Encoding::Raw);
    assert_eq!(Image::parse(&b).err(), Some(FormatError::BadData));
    // a run-length file of that size is still read (its frames are not as long as their pixels say)
    let b = tiny_file(46341, 46341, true, Encoding::Rle);
    assert!(Image::parse(&b).is_ok());
}

/// FNV-1a over the bytes of a file.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

#[test]
fn the_encoder_writes_the_same_bytes_as_always() {
    // the files of every kind, as made before the encoder stopped building the frames in a second buffer: (length, hash)
    let frames: Vec<_> = (0..3).map(|s| test_frame(37, 23, s)).collect();
    let mut got = Vec::new();
    for (has_alpha, encoding) in [(true, Encoding::Raw), (false, Encoding::Raw), (true, Encoding::Rle), (false, Encoding::Rle)] {
        let b = encode(37, 23, 6, has_alpha, encoding, &frames_of(&frames)).unwrap();
        got.push((b.len(), fnv(&b)));
    }
    let one = encode(37, 23, 0, true, Encoding::Rle, &frames_of(&frames[..1])).unwrap();
    got.push((one.len(), fnv(&one)));
    assert_eq!(got, GOLDEN, "{got:?}");
}

const GOLDEN: [(usize, u64); 5] = [(7691, 5016301092024762879), (5138, 3125411493376704299), (3755, 7476310371554794758), (3250, 1844439571550619755), (1167, 8852620535538399025)];
