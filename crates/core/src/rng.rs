//! Source of randomness, passed into the game so tests can script it.

/// Anything that can roll a number below a limit.
pub trait Rng {
    /// A number in `0..n`. `n` is at least 1.
    fn below(&mut self, n: u32) -> u32;
}

/// Small deterministic generator (xorshift32) for the firmware and the simulator.
#[derive(Debug, Clone)]
pub struct XorShift32 {
    state: u32,
}

impl XorShift32 {
    /// A zero seed would stay zero forever, so it is replaced.
    pub fn new(seed: u32) -> Self {
        Self { state: if seed == 0 { 0x9E37_79B9 } else { seed } }
    }

    fn next(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }
}

impl Rng for XorShift32 {
    fn below(&mut self, n: u32) -> u32 {
        // Modulo bias is irrelevant for game dice (n is tiny against 2^32).
        self.next() % n.max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_rolls() {
        let (mut a, mut b) = (XorShift32::new(42), XorShift32::new(42));
        for _ in 0..100 {
            assert_eq!(a.below(1000), b.below(1000));
        }
    }

    #[test]
    fn rolls_stay_below_the_limit_and_cover_the_range() {
        let mut r = XorShift32::new(7);
        let mut seen = [false; 6];
        for _ in 0..1000 {
            let v = r.below(6);
            assert!(v < 6);
            seen[v as usize] = true;
        }
        assert!(seen.iter().all(|s| *s));
    }

    #[test]
    fn a_zero_seed_still_produces_different_numbers() {
        let mut r = XorShift32::new(0);
        assert_ne!(r.below(u32::MAX), r.below(u32::MAX));
    }
}
