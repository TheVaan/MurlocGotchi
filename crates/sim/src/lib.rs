//! The simulator: the game logic and the screens on the PC.
//!
//! [`Sim`] holds everything the device holds (game, screens, assets, clock). It is driven either by
//! a script (headless, writes PNG screenshots; see [`script`]) or by the SDL window
//! (feature `window`). Time is virtual: the script can let a day pass in one line.
use murlocgotchi_core::{Rng, Settings, XorShift32};
use murlocgotchi_gen_assets::{generate_all, png};
use murlocgotchi_hw_drivers::cst9217::Point;
use murlocgotchi_hw_drivers::gesture::Gesture;
use murlocgotchi_ui::fb::{H, W};
use murlocgotchi_ui::text::Fonts;
use murlocgotchi_ui::{App, Assets, Bytes, Event, Framebuffer, LoadingScreen, MemAssets, Renderer, TransferScreen, TransferView};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

pub mod script;

/// The clock at the start: 2027-01-15 08:00 UTC.
pub const START_UNIX: u64 = 1_800_000_000;

/// The assets with the meta files a script made up (the `meta` command) laid over them.
struct Overlay {
    inner: Box<dyn Assets>,
    extra: Rc<RefCell<MemAssets>>,
}

impl Assets for Overlay {
    fn get(&self, path: &str) -> Option<Bytes> {
        self.extra.borrow().get(path).or_else(|| self.inner.get(path))
    }

    fn exists(&self, path: &str) -> bool {
        self.extra.borrow().exists(path) || self.inner.exists(path)
    }
}

pub struct Sim {
    pub app: App,
    pub assets: Box<dyn Assets>,
    meta_files: Rc<RefCell<MemAssets>>,
    renderer: Renderer,
    fb: Framebuffer<'static>,
    rng: XorShift32,
    /// Virtual milliseconds since the start; the game clock is `START_UNIX + ms / 1000` (plus any
    /// jump made with `set_unix`).
    ms: u64,
    unix_offset: i64,
    /// What happened, one line per event (sounds, saves, ...).
    pub log: Vec<String>,
}

/// The placeholder assets from the generator, in memory.
pub fn generated_assets() -> MemAssets {
    let mut m = MemAssets::new();
    for a in generate_all() {
        m.insert(&a.path, a.bytes);
    }
    m
}

impl Sim {
    /// A new device with nothing saved.
    pub fn new(assets: Box<dyn Assets>) -> Self {
        let mut app = App::new(Settings::default());
        // like the firmware: only the skins that have pictures can hatch
        app.set_skin_pool(murlocgotchi_ui::installed_skins(assets.as_ref()));
        let meta_files = Rc::new(RefCell::new(MemAssets::new()));
        let assets: Box<dyn Assets> = Box::new(Overlay { inner: assets, extra: meta_files.clone() });
        Self {
            app,
            assets,
            meta_files,
            renderer: Renderer::new(),
            fb: Framebuffer::new(false),
            rng: XorShift32::new(0x4D47),
            ms: 0,
            unix_offset: 0,
            log: Vec::new(),
        }
    }

    /// Put a meta file for the creature `id` (stage letter and skin, like `b0`) over the assets,
    /// with these lines (without the `MGM1` header), or take it away again (`None`).
    pub fn set_meta(&mut self, id: &str, lines: Option<&[&str]>) {
        let path = format!("spr/{id}meta.mgm");
        match lines {
            Some(lines) => self.meta_files.borrow_mut().insert(&path, format!("MGM1
{}
", lines.join("
")).into_bytes()),
            None => self.meta_files.borrow_mut().remove(&path),
        }
    }

    /// Draw text with the font made of these files (the bytes of `.mgf` version 2 files, one per
    /// size), instead of what the assets hold. Returns false, and keeps the built-in font, when
    /// none of them is valid.
    pub fn use_font(&mut self, files: Vec<Bytes>) -> bool {
        let fonts = Fonts::from_files(files);
        let ok = fonts.is_some();
        self.renderer.use_fonts(fonts);
        ok
    }

    /// Draw text with the test font of the generator (proportional, made from the built-in glyphs).
    pub fn use_test_font(&mut self) {
        let files = murlocgotchi_gen_assets::testfont::font_files().into_iter().map(|(_, b)| Bytes::new(b)).collect();
        assert!(self.use_font(files), "the test font is valid");
    }

    /// Draw text with the built-in font again.
    pub fn use_builtin_font(&mut self) {
        self.renderer.use_fonts(None);
    }

    pub fn now_ms(&self) -> u64 {
        self.ms
    }

    pub fn now_unix(&self) -> u64 {
        (START_UNIX as i64 + self.unix_offset + (self.ms / 1000) as i64) as u64
    }

    fn note(&mut self, events: Vec<Event>) {
        for e in events {
            self.log.push(format!("{:>9} ms  {e:?}", self.ms));
            // the clock dialog sets the clock of the device, like the firmware sets the RTC
            if let Event::ClockSet(t) = e {
                self.unix_offset += t as i64 - self.now_unix() as i64;
            }
        }
    }

    /// Let `ms` milliseconds pass (game and animations) and bring the game up to date.
    pub fn wait_ms(&mut self, ms: u64) {
        // in pieces of at most 250 ms, so a mini game that needs steady ticks plays through the wait
        let end = self.ms + ms;
        while self.ms < end {
            self.ms = (self.ms + 250).min(end);
            let ev = self.app.tick(self.ms, &mut self.rng);
            self.note(ev);
        }
        let ev = self.app.update(self.now_unix(), self.ms, &mut self.rng);
        self.note(ev);
    }

    /// Let a long time pass at once, like a clock jump: `offline` uses the rules for a device that
    /// was off or asleep, otherwise the game runs through the time live.
    pub fn skip_secs(&mut self, secs: u64, offline: bool) {
        self.ms += secs * 1000;
        let ev = if offline {
            self.app.resume(self.now_unix(), self.ms, &mut self.rng)
        } else {
            self.app.update(self.now_unix(), self.ms, &mut self.rng)
        };
        self.note(ev);
    }

    /// Move the clock to the unix time `t` (like setting the RTC), then bring the game up to date.
    pub fn set_unix(&mut self, t: u64) {
        let now = self.now_unix();
        self.unix_offset += t as i64 - now as i64;
        let ev = self.app.update(self.now_unix(), self.ms, &mut self.rng);
        self.note(ev);
    }

    /// Like the firmware: look up what is known about the creature on the screen.
    fn sync_meta(&mut self) {
        self.app.refresh_creature_meta(self.assets.as_ref());
    }

    pub fn gesture(&mut self, g: Gesture) {
        self.sync_meta();
        let ev = self.app.handle(g, self.now_unix(), self.ms, &mut self.rng);
        self.note(ev);
    }

    pub fn tap(&mut self, x: u16, y: u16) {
        self.gesture(Gesture::Tap(Point { x, y }));
    }

    /// Tap the fish that is in the air now (the middle of it); false if there is none.
    pub fn tap_fish(&mut self) -> bool {
        let Some(f) = self.app.fishing().and_then(|f| f.fish()) else { return false };
        let r = f.icon_rect();
        self.tap((r.x + r.w / 2) as u16, (r.y + r.h / 2) as u16);
        true
    }

    /// Tap the middle of the punching bag as it hangs now; false if that game does not run.
    pub fn tap_bag(&mut self) -> bool {
        let Some(b) = self.app.bag().filter(|b| !b.is_over()) else { return false };
        let (x, y) = b.position();
        self.tap(x as u16, y as u16);
        true
    }

    /// Tap the rune the rune game wants next (`right`), or another one; false if it is not the
    /// player's turn.
    pub fn tap_rune(&mut self, right: bool) -> bool {
        let Some(next) = self.app.runes().and_then(|r| r.expected()) else { return false };
        let k = if right { next } else { (next + 1) % 4 };
        let r = murlocgotchi_ui::runes::tile(usize::from(k));
        self.tap((r.x + r.w / 2) as u16, (r.y + r.h / 2) as u16);
        true
    }

    pub fn set_screen_off(&mut self, off: bool) {
        self.app.set_screen_off(off);
        let ev = self.app.update(self.now_unix(), self.ms, &mut self.rng);
        self.note(ev);
    }

    pub fn rng(&mut self) -> &mut dyn Rng {
        &mut self.rng
    }

    /// Draw the current screen and return the buffer.
    pub fn render(&mut self) -> &Framebuffer<'static> {
        self.sync_meta();
        let (unix, ms) = (self.now_unix(), self.ms);
        self.renderer.render(&self.app, &mut self.fb, self.assets.as_ref(), unix, ms);
        &self.fb
    }

    /// Draw the screen and write it as a PNG file.
    pub fn screenshot(&mut self, path: &Path) -> std::io::Result<()> {
        let rgb = self.render().to_rgb();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, png::encode_rgb(W, H, &rgb))
    }

    /// Write the USB transfer screen with the given state as a PNG file.
    pub fn screenshot_transfer(&mut self, path: &Path, view: &TransferView, at_ms: u64) -> std::io::Result<()> {
        let mut fb = Framebuffer::new(false);
        TransferScreen::new().draw(&mut fb, self.app.language(), view, at_ms);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, png::encode_rgb(W, H, &fb.to_rgb()))
    }

    /// Write the question about formatting the SD card (or its progress) as a PNG file.
    pub fn screenshot_format(&mut self, path: &Path, state: murlocgotchi_ui::FormatState, card_mb: u32) -> std::io::Result<()> {
        let mut fb = Framebuffer::new(false);
        murlocgotchi_ui::format::draw(&mut fb, state, card_mb);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, png::encode_rgb(W, H, &fb.to_rgb()))
    }

    /// Write the loading screen as it looks `at_ms` milliseconds into its pulse as a PNG file.
    pub fn screenshot_loading(&mut self, path: &Path, at_ms: u64) -> std::io::Result<()> {
        let mut fb = Framebuffer::new(false);
        let mut screen = LoadingScreen::new();
        screen.draw_background(&mut fb);
        screen.draw_rune(&mut fb, at_ms);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, png::encode_rgb(W, H, &fb.to_rgb()))
    }
}

#[cfg(test)]
mod tests;
