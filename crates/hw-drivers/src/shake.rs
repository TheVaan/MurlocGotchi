//! Shake detection from accelerometer samples.
//!
//! Only the magnitude of the acceleration is used, so it does not matter how the device is held
//! or tilted: at rest the magnitude is 1 g (1000 mg) whatever the orientation. A shake is
//! several strong deviations from 1 g within a short time; a single knock or a slow tilt is not.

/// A deviation from 1 g of at least this many mg counts as a hit...
const HIT_MG: u32 = 500;
/// ...and the magnitude must come back within this many mg of 1 g before the next hit counts.
const RELEASE_MG: u32 = 250;
/// Hits needed within [`WINDOW_MS`] to call it a shake.
const HITS_NEEDED: usize = 4;
const WINDOW_MS: u32 = 1000;
/// After a shake is reported, further ones are ignored for this long.
const REFRACTORY_MS: u32 = 1500;

/// Integer square root (no floating point in the firmware).
pub fn isqrt(n: u64) -> u32 {
    if n < 2 {
        return n as u32;
    }
    let mut x = n;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x as u32
}

/// Magnitude of an acceleration vector in mg.
pub fn magnitude_mg(a: [i32; 3]) -> u32 {
    let sq: u64 = a.iter().map(|&v| (v as i64 * v as i64) as u64).sum();
    isqrt(sq)
}

#[derive(Default)]
pub struct ShakeDetector {
    /// Times (ms) of the most recent hits, oldest first.
    hits: [u32; HITS_NEEDED],
    count: usize,
    /// True while the magnitude is far from 1 g (waiting to settle before the next hit).
    above: bool,
    last_shake_ms: Option<u32>,
    /// Largest deviation from 1 g seen since the last [`ShakeDetector::take_peak`] (mg).
    peak_mg: u32,
}

impl ShakeDetector {
    pub const fn new() -> Self {
        Self { hits: [0; HITS_NEEDED], count: 0, above: false, last_shake_ms: None, peak_mg: 0 }
    }

    /// Feed one sample (acceleration in mg, time in ms). Returns true when a shake is detected.
    pub fn update(&mut self, t_ms: u32, a_mg: [i32; 3]) -> bool {
        let dev = magnitude_mg(a_mg).abs_diff(1000);
        self.peak_mg = self.peak_mg.max(dev);

        if dev <= RELEASE_MG {
            self.above = false;
            return false;
        }
        if dev < HIT_MG || self.above {
            return false;
        }
        // A new hit.
        self.above = true;
        if self.count == HITS_NEEDED {
            self.hits.copy_within(1.., 0);
            self.count -= 1;
        }
        self.hits[self.count] = t_ms;
        self.count += 1;

        if self.count == HITS_NEEDED && t_ms.wrapping_sub(self.hits[0]) <= WINDOW_MS {
            self.count = 0;
            let in_refractory = self.last_shake_ms.is_some_and(|l| t_ms.wrapping_sub(l) < REFRACTORY_MS);
            if !in_refractory {
                self.last_shake_ms = Some(t_ms);
                return true;
            }
        }
        false
    }

    /// Largest deviation from 1 g since the last call (mg); resets it. Useful to see how hard a
    /// shake or a knock was.
    pub fn take_peak(&mut self) -> u32 {
        core::mem::take(&mut self.peak_mg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feed `seconds` of a 100 Hz signal; returns how many shakes were reported.
    fn run(d: &mut ShakeDetector, start_ms: u32, seconds: f64, f: impl Fn(f64) -> [i32; 3]) -> usize {
        let n = (seconds * 100.0) as u32;
        (0..n)
            .filter(|i| d.update(start_ms + i * 10, f(*i as f64 / 100.0)))
            .count()
    }

    fn rest(_: f64) -> [i32; 3] {
        [0, 0, 1000]
    }

    fn shake(t: f64) -> [i32; 3] {
        // 5 Hz, amplitude 1.5 g along x on top of gravity.
        [(1500.0 * (2.0 * core::f64::consts::PI * 5.0 * t).sin()) as i32, 0, 1000]
    }

    #[test]
    fn magnitude_is_one_g_in_any_orientation() {
        assert_eq!(magnitude_mg([0, 0, 1000]), 1000);
        assert_eq!(magnitude_mg([1000, 0, 0]), 1000);
        assert_eq!(magnitude_mg([-577, 577, 577]), 999); // tilted 54.7 degrees
        assert_eq!(magnitude_mg([300, 400, 0]), 500);
    }

    #[test]
    fn isqrt_matches_floats() {
        for n in [0u64, 1, 2, 3, 4, 15, 16, 17, 999_999, 1_000_000, 48_000_000] {
            assert_eq!(isqrt(n) as f64, (n as f64).sqrt().floor(), "n = {n}");
        }
    }

    #[test]
    fn rest_and_slow_tilt_are_not_shakes() {
        let mut d = ShakeDetector::new();
        assert_eq!(run(&mut d, 0, 5.0, rest), 0);
        // Tilting slowly keeps the magnitude at 1 g.
        let tilt = |t: f64| {
            let a = t * 0.5;
            [(1000.0 * a.sin()) as i32, 0, (1000.0 * a.cos()) as i32]
        };
        assert_eq!(run(&mut d, 5000, 8.0, tilt), 0);
    }

    #[test]
    fn a_shake_is_reported_once() {
        let mut d = ShakeDetector::new();
        run(&mut d, 0, 1.0, rest);
        assert_eq!(run(&mut d, 1000, 1.2, shake), 1);
        // The detector keeps quiet while the shaking goes on (refractory time).
        assert_eq!(run(&mut d, 2200, 0.2, shake), 0);
    }

    #[test]
    fn a_single_knock_is_not_a_shake() {
        let mut d = ShakeDetector::new();
        let knock = |t: f64| if (0.5..0.6).contains(&t) { [0, 0, 3000] } else { [0, 0, 1000] };
        assert_eq!(run(&mut d, 0, 3.0, knock), 0);
    }

    #[test]
    fn a_second_shake_later_is_reported_again() {
        let mut d = ShakeDetector::new();
        assert_eq!(run(&mut d, 0, 1.2, shake), 1);
        run(&mut d, 1200, 3.0, rest);
        assert_eq!(run(&mut d, 4200, 1.2, shake), 1);
    }

    #[test]
    fn hits_spread_over_too_long_are_not_a_shake() {
        // Four knocks, one every 400 ms: slower than the window allows.
        let mut d = ShakeDetector::new();
        let knocks = |t: f64| {
            let k = (t * 1000.0) as u32 % 400;
            if k < 30 { [0, 0, 2500] } else { [0, 0, 1000] }
        };
        assert_eq!(run(&mut d, 0, 3.0, knocks), 0);
    }

    #[test]
    fn peak_reports_the_hardest_deviation_and_resets() {
        let mut d = ShakeDetector::new();
        d.update(0, [0, 0, 1000]);
        d.update(10, [0, 0, 2800]);
        d.update(20, [0, 0, 300]);
        assert_eq!(d.take_peak(), 1800);
        assert_eq!(d.take_peak(), 0);
    }
}
