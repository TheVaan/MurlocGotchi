//! Task 6 demo scene: a pre-rendered background and a 240x240 alpha sprite (8 generated
//! frames) bouncing over it. Each step restores the background under the old and new sprite
//! position, blits the sprite and returns the dirty rectangle, so only that part of the
//! frame has to be sent to the panel.
use crate::display::{rgb565, Display, Rect, PIXELS};
use alloc::{vec, vec::Vec};
use esp_hal::time::Instant;
use murlocgotchi_hw_drivers::co5300::{HEIGHT, WIDTH};
use murlocgotchi_hw_drivers::sprite::{blit_be, generate_test_frame, Sprite};

pub const SPRITE_SIZE: usize = 240;
pub const FRAMES: usize = 8;
const W: usize = WIDTH as usize;
const H: usize = HEIGHT as usize;

pub struct Scene {
    /// Background in framebuffer format (big-endian RGB565).
    bg: Vec<u16>,
    /// Sprite frames in native RGB565 plus alpha.
    pixels: Vec<Vec<u16>>,
    alpha: Vec<Vec<u8>>,
    x: i32,
    y: i32,
    dx: i32,
    dy: i32,
    tick: u32,
    last: Rect,
    /// Accumulated timings (µs) of the two drawing phases, read and reset by the caller.
    pub restore_us: u64,
    pub blit_us: u64,
}

impl Scene {
    /// Draws the background and the first sprite position into the display framebuffer; the
    /// caller does the first full flush.
    pub fn new(disp: &mut Display) -> Self {
        // Background: vertical gradient, 40 px grid (shows ghosting and tearing), edge circle.
        for y in 0..H as i32 {
            let t = y * 255 / (H as i32 - 1);
            disp.fill_rect(0, y, W as i32, 1, rgb565(10, (20 + t / 6) as u8, (60 + t / 3) as u8));
        }
        let grid = rgb565(70, 110, 150);
        for i in (0..W as i32).step_by(40) {
            disp.fill_rect(i, 0, 1, H as i32, grid);
            disp.fill_rect(0, i, W as i32, 1, grid);
        }
        disp.circle_outline(W as i32 / 2, H as i32 / 2, W as i32 / 2 - 1, 3, rgb565(255, 255, 255));
        let mut bg = vec![0u16; PIXELS];
        bg.copy_from_slice(disp.fb());

        let mut pixels = Vec::with_capacity(FRAMES);
        let mut alpha = Vec::with_capacity(FRAMES);
        for f in 0..FRAMES {
            let mut p = vec![0u16; SPRITE_SIZE * SPRITE_SIZE];
            let mut a = vec![0u8; SPRITE_SIZE * SPRITE_SIZE];
            generate_test_frame(SPRITE_SIZE, f, &mut p, &mut a);
            pixels.push(p);
            alpha.push(a);
        }

        let (x, y) = (113, 113);
        let scene = Self {
            bg,
            pixels,
            alpha,
            x,
            y,
            dx: 3,
            dy: 2,
            tick: 0,
            last: Rect::new(x, y, SPRITE_SIZE as i32, SPRITE_SIZE as i32),
            restore_us: 0,
            blit_us: 0,
        };
        scene.blit(disp, 0);
        scene
    }

    fn blit(&self, disp: &mut Display, frame: usize) {
        let sprite = Sprite {
            width: SPRITE_SIZE as u16,
            height: SPRITE_SIZE as u16,
            pixels: &self.pixels[frame],
            alpha: &self.alpha[frame],
        };
        blit_be(disp.fb(), W, H, &sprite, self.x, self.y);
    }

    /// The rectangle the sprite occupies at its current position.
    pub fn sprite_rect(&self) -> Rect {
        Rect::new(self.x, self.y, SPRITE_SIZE as i32, SPRITE_SIZE as i32)
    }

    /// Show sprite frame `frame` at the current position without moving it (task 10b: the
    /// animation data comes from the SD card, this stands in for decoding and blitting it).
    /// Returns the rectangle that changed.
    pub fn show_frame(&mut self, disp: &mut Display, frame: usize) -> Rect {
        let rect = Rect::new(self.x, self.y, SPRITE_SIZE as i32, SPRITE_SIZE as i32);
        let t0 = Instant::now();
        if let Some(d) = rect.clipped() {
            let fb = disp.fb();
            for yy in d.y0 as usize..d.y1 as usize {
                let (a, b) = (yy * W + d.x0 as usize, yy * W + d.x1 as usize);
                fb[a..b].copy_from_slice(&self.bg[a..b]);
            }
        }
        let t1 = Instant::now();
        self.blit(disp, frame % FRAMES);
        self.restore_us += (t1 - t0).as_micros();
        self.blit_us += t1.elapsed().as_micros();
        rect
    }

    /// Advance the animation by one frame; returns the rectangle that changed.
    pub fn step(&mut self, disp: &mut Display) -> Rect {
        let max_x = (W - SPRITE_SIZE) as i32;
        let max_y = (H - SPRITE_SIZE) as i32;
        self.x += self.dx;
        self.y += self.dy;
        if self.x < 0 || self.x > max_x {
            self.dx = -self.dx;
            self.x = self.x.clamp(0, max_x);
        }
        if self.y < 0 || self.y > max_y {
            self.dy = -self.dy;
            self.y = self.y.clamp(0, max_y);
        }
        let frame = (self.tick / 2) as usize % FRAMES;
        self.tick = self.tick.wrapping_add(1);

        let new = Rect::new(self.x, self.y, SPRITE_SIZE as i32, SPRITE_SIZE as i32);
        let dirty = self.last.union(new);
        let t0 = Instant::now();
        if let Some(d) = dirty.clipped() {
            let fb = disp.fb();
            for yy in d.y0 as usize..d.y1 as usize {
                let (a, b) = (yy * W + d.x0 as usize, yy * W + d.x1 as usize);
                fb[a..b].copy_from_slice(&self.bg[a..b]);
            }
        }
        let t1 = Instant::now();
        self.blit(disp, frame);
        self.restore_us += (t1 - t0).as_micros();
        self.blit_us += t1.elapsed().as_micros();
        self.last = new;
        dirty
    }
}
