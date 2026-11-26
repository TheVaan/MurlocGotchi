//! Square-wave tone sequencer: turns a list of notes into mono 16-bit samples.
//!
//! Game Boy style effects without a full synth: each note is a square wave of `freq_hz` for
//! `ms` milliseconds (`freq_hz == 0` is a rest). Short attack and decay ramps avoid clicks at
//! note edges.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    pub freq_hz: u16,
    pub ms: u16,
}

pub const fn note(freq_hz: u16, ms: u16) -> Note {
    Note { freq_hz, ms }
}

/// Samples over which a note fades in / out.
const ATTACK: u32 = 64;
const DECAY: u32 = 96;

pub struct ToneSynth {
    rate: u32,
    amp: i16,
    notes: &'static [Note],
    /// Current note index; `notes.len()` = finished.
    idx: usize,
    /// Samples already produced for the current note.
    pos: u32,
    /// Samples in the current note.
    total: u32,
    /// Samples since the last edge of the square wave.
    phase: u32,
    high: bool,
}

impl ToneSynth {
    pub const fn new(rate: u32, amp: i16) -> Self {
        Self { rate, amp, notes: &[], idx: 0, pos: 0, total: 0, phase: 0, high: true }
    }

    /// Start playing `notes` from the beginning (replaces whatever is playing).
    pub fn start(&mut self, notes: &'static [Note]) {
        self.notes = notes;
        self.idx = 0;
        self.load_note();
    }

    pub fn busy(&self) -> bool {
        self.idx < self.notes.len()
    }

    /// Prepare the note at `idx`, skipping notes too short to produce a single sample.
    fn load_note(&mut self) {
        loop {
            self.pos = 0;
            self.phase = 0;
            self.high = true;
            self.total = match self.notes.get(self.idx) {
                Some(n) => (self.rate as u64 * n.ms as u64 / 1000) as u32,
                None => return,
            };
            if self.total > 0 {
                return;
            }
            self.idx += 1;
        }
    }

    /// Fill `out` with mono samples; silence once the notes are finished.
    pub fn render(&mut self, out: &mut [i16]) {
        for s in out.iter_mut() {
            let Some(n) = self.notes.get(self.idx) else {
                *s = 0;
                continue;
            };
            *s = if n.freq_hz == 0 {
                0
            } else {
                let half = (self.rate / (2 * n.freq_hz as u32)).max(1);
                let level = if self.high { self.amp as i32 } else { -(self.amp as i32) };
                let left = self.total - self.pos;
                let scaled = if self.pos < ATTACK {
                    level * self.pos as i32 / ATTACK as i32
                } else if left < DECAY {
                    level * left as i32 / DECAY as i32
                } else {
                    level
                };
                self.phase += 1;
                if self.phase >= half {
                    self.phase = 0;
                    self.high = !self.high;
                }
                scaled as i16
            };
            self.pos += 1;
            if self.pos >= self.total {
                // Move on right away so `busy()` is false as soon as the last sample is out.
                self.idx += 1;
                self.load_note();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 16_000;

    fn render_all(s: &mut ToneSynth, samples: usize) -> Vec<i16> {
        let mut v = vec![0i16; samples];
        s.render(&mut v);
        v
    }

    #[test]
    fn silent_until_started_and_after_the_end() {
        static N: [Note; 1] = [note(1000, 20)];
        let mut s = ToneSynth::new(RATE, 3000);
        assert!(!s.busy());
        assert!(render_all(&mut s, 64).iter().all(|&x| x == 0));
        s.start(&N);
        assert!(s.busy());
        let v = render_all(&mut s, 16_000 * 20 / 1000 + 100);
        assert!(!s.busy());
        assert!(v.iter().any(|&x| x != 0));
        assert!(v[v.len() - 50..].iter().all(|&x| x == 0));
    }

    #[test]
    fn frequency_and_amplitude_are_right() {
        static N: [Note; 1] = [note(1000, 100)];
        let mut s = ToneSynth::new(RATE, 3000);
        s.start(&N);
        let v = render_all(&mut s, 1600);
        assert_eq!(v.iter().map(|&x| x.abs()).max(), Some(3000));
        // 1 kHz over 100 ms = 100 periods = about 200 sign changes.
        let edges = v.windows(2).filter(|w| (w[0] < 0) != (w[1] < 0) && w[0] != 0 && w[1] != 0).count();
        assert!((190..=210).contains(&edges), "edges = {edges}");
    }

    #[test]
    fn note_edges_are_ramped() {
        static N: [Note; 1] = [note(500, 50)];
        let mut s = ToneSynth::new(RATE, 4000);
        s.start(&N);
        let v = render_all(&mut s, 800);
        assert_eq!(v[0], 0);
        assert!(v[10].abs() < 4000 / 2, "attack too abrupt: {}", v[10]);
        assert!(v[799].abs() < 100, "decay too abrupt: {}", v[799]);
    }

    #[test]
    fn rests_are_silent_and_take_time() {
        static N: [Note; 3] = [note(800, 20), note(0, 30), note(800, 20)];
        let mut s = ToneSynth::new(RATE, 2000);
        s.start(&N);
        let v = render_all(&mut s, 16 * 70);
        // Samples 320..800 are the rest.
        assert!(v[330..790].iter().all(|&x| x == 0));
        assert!(v[800..1100].iter().any(|&x| x != 0));
        assert!(!s.busy());
    }

    #[test]
    fn rendering_in_small_chunks_equals_one_big_chunk() {
        static N: [Note; 3] = [note(700, 17), note(0, 5), note(1200, 23)];
        let mut a = ToneSynth::new(RATE, 2500);
        a.start(&N);
        let whole = render_all(&mut a, 900);
        let mut b = ToneSynth::new(RATE, 2500);
        b.start(&N);
        let mut parts = Vec::new();
        for chunk in [7usize, 100, 1, 300, 492] {
            parts.extend(render_all(&mut b, chunk));
        }
        assert_eq!(whole, parts);
    }

    #[test]
    fn start_replaces_the_current_tone() {
        static A: [Note; 1] = [note(500, 500)];
        static B: [Note; 1] = [note(900, 10)];
        let mut s = ToneSynth::new(RATE, 2000);
        s.start(&A);
        render_all(&mut s, 100);
        s.start(&B);
        render_all(&mut s, 200);
        assert!(!s.busy());
    }
}
