//! Short sounds (`.mgs`): 16 bit signed samples, mono.
//!
//! Layout (little endian): magic `MGSN` (4), version (1), reserved (1), sample rate in Hz (2),
//! number of samples (4), then the samples (2 bytes each). The game uses 16 kHz.
use crate::FormatError;

pub const MAGIC: [u8; 4] = *b"MGSN";
pub const VERSION: u8 = 1;
pub const HEADER_LEN: usize = 12;
/// The rate every game sound is made for.
pub const GAME_RATE: u16 = 16_000;

#[derive(Debug, Clone, Copy)]
pub struct Sound<'a> {
    rate: u16,
    samples: &'a [u8],
}

impl<'a> Sound<'a> {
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
        let rate = u16::from_le_bytes([data[6], data[7]]);
        if !(4_000..=48_000).contains(&rate) {
            return Err(FormatError::BadHeader);
        }
        let count = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
        let end = count.checked_mul(2).and_then(|n| n.checked_add(HEADER_LEN)).ok_or(FormatError::BadHeader)?;
        if data.len() != end {
            return Err(if data.len() < end { FormatError::TooShort } else { FormatError::BadData });
        }
        Ok(Sound { rate, samples: &data[HEADER_LEN..] })
    }

    pub fn rate(&self) -> u16 {
        self.rate
    }

    /// Number of samples.
    pub fn len(&self) -> usize {
        self.samples.len() / 2
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn duration_ms(&self) -> u32 {
        (self.len() as u64 * 1000 / u64::from(self.rate)) as u32
    }

    pub fn sample(&self, i: usize) -> Option<i16> {
        let b = self.samples.get(2 * i..2 * i + 2)?;
        Some(i16::from_le_bytes([b[0], b[1]]))
    }

    /// Copy samples from `start` into `out`; returns how many were copied (fewer at the end).
    pub fn read(&self, start: usize, out: &mut [i16]) -> usize {
        let n = self.len().saturating_sub(start).min(out.len());
        for (k, o) in out[..n].iter_mut().enumerate() {
            let b = &self.samples[2 * (start + k)..2 * (start + k) + 2];
            *o = i16::from_le_bytes([b[0], b[1]]);
        }
        n
    }
}

/// Plays a sound file for a mixer that asks for blocks of samples: each call to
/// [`Player::render`] gives the next samples, scaled by a gain, and silence after the end. `T` is
/// whatever holds the file bytes (a slice, a shared buffer from the cache).
pub struct Player<T: AsRef<[u8]>> {
    data: T,
    pos: usize,
    count: usize,
    gain: i32,
}

impl<T: AsRef<[u8]>> Player<T> {
    /// `data` must be a valid sound file made for `rate`; `gain` scales the samples (256 = as
    /// they are, 128 = half, 0 = silence; above 256 the result is limited to the 16 bit range).
    pub fn new(data: T, rate: u16, gain: u16) -> Result<Self, FormatError> {
        let sound = Sound::parse(data.as_ref())?;
        if sound.rate() != rate {
            return Err(FormatError::BadHeader);
        }
        let count = sound.len();
        Ok(Self { data, pos: 0, count, gain: i32::from(gain) })
    }

    /// Fill `out` with the next samples (zeros once the sound is over).
    pub fn render(&mut self, out: &mut [i16]) {
        // `new` checked that the file is exactly the header plus `count` samples
        let samples = &self.data.as_ref()[HEADER_LEN..];
        for o in out.iter_mut() {
            *o = if self.pos < self.count {
                let s = i16::from_le_bytes([samples[2 * self.pos], samples[2 * self.pos + 1]]);
                self.pos += 1;
                ((i32::from(s) * self.gain) >> 8).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
            } else {
                0
            };
        }
    }

    /// True when all samples have been given out.
    pub fn finished(&self) -> bool {
        self.pos >= self.count
    }
}

#[cfg(feature = "encode")]
pub fn encode(rate: u16, samples: &[i16]) -> alloc::vec::Vec<u8> {
    let mut out = alloc::vec::Vec::with_capacity(HEADER_LEN + 2 * samples.len());
    out.extend_from_slice(&MAGIC);
    out.push(VERSION);
    out.push(0);
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_roundtrip_and_the_duration_is_right() {
        let samples: Vec<i16> = (0..16_000).map(|i| (i % 200 - 100) as i16 * 100).collect();
        let bytes = encode(GAME_RATE, &samples);
        let s = Sound::parse(&bytes).unwrap();
        assert_eq!((s.rate(), s.len(), s.duration_ms()), (16_000, 16_000, 1000));
        assert_eq!(s.sample(0), Some(samples[0]));
        assert_eq!(s.sample(15_999), Some(samples[15_999]));
        assert_eq!(s.sample(16_000), None);
    }

    #[test]
    fn read_streams_in_pieces_and_stops_at_the_end() {
        let samples: Vec<i16> = (0..10).collect();
        let bytes = encode(GAME_RATE, &samples);
        let s = Sound::parse(&bytes).unwrap();
        let mut buf = [0i16; 4];
        assert_eq!(s.read(0, &mut buf), 4);
        assert_eq!(buf, [0, 1, 2, 3]);
        assert_eq!(s.read(8, &mut buf), 2);
        assert_eq!(&buf[..2], &[8, 9]);
        assert_eq!(s.read(10, &mut buf), 0);
        assert_eq!(s.read(99, &mut buf), 0);
    }

    #[test]
    fn damaged_files_are_refused() {
        let bytes = encode(GAME_RATE, &[1, 2, 3]);
        assert_eq!(Sound::parse(&bytes[..5]).err(), Some(FormatError::TooShort));
        let mut b = bytes.clone();
        b[0] = 0;
        assert_eq!(Sound::parse(&b).err(), Some(FormatError::BadMagic));
        let mut b = bytes.clone();
        b[4] = 2;
        assert_eq!(Sound::parse(&b).err(), Some(FormatError::UnsupportedVersion(2)));
        let mut b = bytes.clone();
        b[6..8].copy_from_slice(&100u16.to_le_bytes());
        assert_eq!(Sound::parse(&b).err(), Some(FormatError::BadHeader));
        assert_eq!(Sound::parse(&bytes[..bytes.len() - 1]).err(), Some(FormatError::TooShort));
        let mut b = bytes.clone();
        b.push(0);
        assert_eq!(Sound::parse(&b).err(), Some(FormatError::BadData));
        let mut b = bytes;
        b[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Sound::parse(&b).is_err());
    }

    #[test]
    fn the_player_gives_the_samples_scaled_and_then_silence() {
        let samples: Vec<i16> = vec![0, 1000, -1000, 20000, -20000, 32767];
        let bytes = encode(GAME_RATE, &samples);
        let mut p = Player::new(bytes.as_slice(), GAME_RATE, 256).unwrap();
        let mut out = [7i16; 4];
        p.render(&mut out);
        assert_eq!(out, [0, 1000, -1000, 20000]);
        assert!(!p.finished());
        p.render(&mut out); // two samples left, the rest is silence
        assert_eq!(out, [-20000, 32767, 0, 0]);
        assert!(p.finished());
        p.render(&mut out);
        assert_eq!(out, [0; 4]);
    }

    #[test]
    fn the_gain_scales_halves_mutes_and_never_overflows() {
        let bytes = encode(GAME_RATE, &[1000, -1000, 30000, -30000]);
        let play = |gain| {
            let mut p = Player::new(bytes.as_slice(), GAME_RATE, gain).unwrap();
            let mut out = [0i16; 4];
            p.render(&mut out);
            out
        };
        assert_eq!(play(256), [1000, -1000, 30000, -30000]);
        assert_eq!(play(128), [500, -500, 15000, -15000]);
        assert_eq!(play(0), [0; 4]);
        assert_eq!(play(1024), [4000, -4000, 32767, -32768]);
    }

    #[test]
    fn the_player_refuses_a_wrong_rate_and_damaged_files_and_works_with_shared_buffers() {
        let bytes = encode(8000, &[1, 2, 3]);
        assert!(Player::new(bytes.as_slice(), GAME_RATE, 256).is_err());
        assert!(Player::new(&[1u8, 2, 3][..], GAME_RATE, 256).is_err());
        let owned: Vec<u8> = encode(GAME_RATE, &[5, 6]);
        let mut p = Player::new(owned, GAME_RATE, 256).unwrap(); // any `AsRef<[u8]>`, also an owned Vec
        let mut out = [0i16; 2];
        p.render(&mut out);
        assert_eq!(out, [5, 6]);
    }
}
