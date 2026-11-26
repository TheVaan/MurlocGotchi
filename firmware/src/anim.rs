//! Task 10b: play an animation whose frames come from the SD card and measure whether the frame
//! budget holds.
//!
//! Each tick one animation frame (31 KB, like a compressed creature frame) is fetched, checked
//! against its expected content, and a sprite is drawn and flushed (the existing alpha blit
//! stands in for decoding the frame). Two ways of fetching can be compared:
//! - **stream**: read the frame from the card every tick, in pieces, so audio keeps running;
//! - **preload**: read the whole animation into PSRAM once, then play from memory.
use crate::display::{rgb565, Display, Rect};
use crate::scene::Scene;
use crate::sd::{frame_ok, AnimSource, ANIM_BYTES, ANIM_FRAMES, FRAME_BYTES};
use alloc::vec::Vec;
use core::ptr::addr_of_mut;
use esp_hal::time::Instant;

/// One read call fetches this much; `between` runs after each (audio refill).
const CHUNK: usize = 4096;

/// Working buffer for streaming, in internal RAM.
static mut FRAME_BUF: [u8; FRAME_BYTES] = [0; FRAME_BYTES];

/// Measurements of one logging window, reset after being reported.
#[derive(Default, Clone, Copy)]
pub struct Window {
    pub frames: u32,
    pub fetch_us: u64,
    pub fetch_max_us: u64,
    pub draw_us: u64,
    pub flush_us: u64,
    pub bad: u32,
    pub errors: u32,
}

/// What the CPU does for about 21 ms per tick in one bisection phase (task 10b, audio crackle
/// hunt). Drawing the sprite takes about that long and was the only part that made the audio
/// ticks crackle; these phases separate "CPU busy" from "PSRAM traffic".
#[derive(Clone, Copy, PartialEq, Eq)]
enum Work {
    /// Restore the background and blit the sprite (the real thing).
    Draw,
    /// Spin for 21 ms without touching memory.
    Spin,
    /// Read PSRAM for 21 ms.
    PsramRead,
    /// Write PSRAM for 21 ms.
    PsramWrite,
    /// Nothing.
    Idle,
}

/// The phases; the number is shown as that many white squares at the top of the display.
const PHASES: [Work; 5] = [Work::Draw, Work::Spin, Work::PsramRead, Work::PsramWrite, Work::Idle];
/// Time the stand-in workloads run per tick.
const BURN_US: u64 = 21_000;
/// Run the audio crackle hunt (stand-in workloads per phase) instead of the real animation tick.
const BISECT: bool = false;
/// Length of one phase.
const PHASE_US: u64 = 25_000_000;

pub struct AnimTest {
    src: AnimSource,
    /// The whole animation in PSRAM once preloading has been used.
    cache: Option<Vec<u8>>,
    pub preload_mode: bool,
    tick: u32,
    /// Time and speed of the last preload.
    pub load_ms: u64,
    pub load_kbps: u64,
    pub window: Window,
    /// Current audio bisection phase (0-based) and when it started.
    pub phase: usize,
    phase_started_us: u64,
    /// Scratch memory in PSRAM for the read/write workloads.
    scratch: Vec<u8>,
}

impl AnimTest {
    pub fn new(src: AnimSource) -> Self {
        Self {
            src,
            cache: None,
            preload_mode: false,
            tick: 0,
            load_ms: 0,
            load_kbps: 0,
            window: Window::default(),
            phase: 0,
            phase_started_us: 0,
            scratch: alloc::vec![0u8; 128 * 1024],
        }
    }

    /// Occupy the CPU for [`BURN_US`] in the way `work` says.
    fn burn(&mut self, work: Work) {
        let t = Instant::now();
        let mut acc = 0u32;
        let mut i = 0usize;
        while t.elapsed().as_micros() < BURN_US {
            match work {
                Work::Spin => {
                    // Arithmetic only.
                    for k in 0..64u32 {
                        acc = acc.wrapping_mul(1_664_525).wrapping_add(1_013_904_223 ^ k);
                    }
                }
                Work::PsramRead => {
                    for _ in 0..256 {
                        acc = acc.wrapping_add(self.scratch[i % self.scratch.len()] as u32);
                        i += 33; // stride over cache lines
                    }
                }
                Work::PsramWrite => {
                    for _ in 0..256 {
                        let n = self.scratch.len();
                        self.scratch[i % n] = acc as u8;
                        acc = acc.wrapping_add(1);
                        i += 33;
                    }
                }
                Work::Draw | Work::Idle => break,
            }
        }
        core::hint::black_box(acc);
    }

    /// Move to the next phase when the current one has run its time, and show its number.
    fn update_phase(&mut self, disp: &mut Display, now_us: u64) {
        let first = self.phase_started_us == 0;
        if first {
            self.phase_started_us = now_us;
        } else if now_us.saturating_sub(self.phase_started_us) >= PHASE_US {
            self.phase = (self.phase + 1) % PHASES.len();
            self.phase_started_us = now_us;
        } else {
            return;
        }
        // Erase the old squares (background colour), then draw one per phase number.
        disp.fill_rect(120, 50, 230, 20, rgb565(10, 22, 62));
        for i in 0..=self.phase as i32 {
            disp.fill_rect(120 + i * 36, 50, 20, 20, rgb565(255, 255, 255));
        }
        let _ = disp.flush_rect(Rect::new(120, 50, 230, 20));
    }

    pub fn mode_name(&self) -> &'static str {
        if self.preload_mode { "preload" } else { "stream" }
    }

    /// Switch between streaming and playing from RAM. The first switch to preload reads the
    /// whole animation (about a second).
    pub fn toggle(&mut self, between: &mut dyn FnMut()) {
        if !self.preload_mode && self.cache.is_none() {
            let mut data = alloc::vec![0u8; ANIM_BYTES];
            let t = Instant::now();
            match self.src.read_all(&mut data, CHUNK, between) {
                Ok(()) => {
                    let us = t.elapsed().as_micros().max(1);
                    self.load_ms = us / 1000;
                    self.load_kbps = ANIM_BYTES as u64 * 1000 / us;
                    self.cache = Some(data);
                }
                Err(_) => {
                    self.window.errors += 1;
                    return;
                }
            }
        }
        self.preload_mode = !self.preload_mode;
    }

    /// One tick of the audio crackle hunt: only the stand-in workload of the current phase runs
    /// (nothing is fetched or flushed).
    fn step_bisect(&mut self, disp: &mut Display, scene: &mut Scene, now_us: u64) {
        self.update_phase(disp, now_us);
        let work = PHASES[self.phase];
        let t = Instant::now();
        match work {
            Work::Draw => {
                scene.show_frame(disp, (self.tick % 8) as usize);
            }
            Work::Idle => {}
            other => self.burn(other),
        }
        self.window.frames += 1;
        self.window.draw_us += t.elapsed().as_micros();
        self.tick = self.tick.wrapping_add(1);
    }

    /// One tick: fetch the frame, verify it, draw and flush the sprite.
    pub fn step(&mut self, disp: &mut Display, scene: &mut Scene, now_us: u64, between: &mut dyn FnMut()) {
        if BISECT {
            return self.step_bisect(disp, scene, now_us);
        }
        let (do_fetch, do_draw, do_flush) = (true, true, true);
        let frame = self.tick % ANIM_FRAMES;

        let t0 = Instant::now();
        let ok = match (&self.cache, self.preload_mode) {
            _ if !do_fetch => true,
            (Some(cache), true) => {
                let start = frame as usize * FRAME_BYTES;
                frame_ok(frame, &cache[start..start + FRAME_BYTES])
            }
            _ => {
                // SAFETY: only this function touches the buffer, and not re-entrantly.
                let buf = unsafe { &mut *addr_of_mut!(FRAME_BUF) };
                match self.src.read_frame(frame, buf, CHUNK, between) {
                    Ok(()) => frame_ok(frame, buf),
                    Err(_) => {
                        self.window.errors += 1;
                        true // counted as an error, not as a data mismatch
                    }
                }
            }
        };
        let fetch = t0.elapsed().as_micros();

        let t1 = Instant::now();
        let rect = if do_draw {
            scene.show_frame(disp, (self.tick % 8) as usize)
        } else {
            scene.sprite_rect()
        };
        let draw = t1.elapsed().as_micros();

        let t2 = Instant::now();
        if do_flush {
            let _ = disp.flush_rect(rect);
        }
        let flush = t2.elapsed().as_micros();

        let w = &mut self.window;
        w.frames += 1;
        w.fetch_us += fetch;
        w.fetch_max_us = w.fetch_max_us.max(fetch);
        w.draw_us += draw;
        w.flush_us += flush;
        if !ok {
            w.bad += 1;
        }
        self.tick = self.tick.wrapping_add(1);
    }
}
