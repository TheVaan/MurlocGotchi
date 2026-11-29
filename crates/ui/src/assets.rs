//! Where the pictures come from, and drawing them.
use crate::fb::{Framebuffer, H, W};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;
use murlocgotchi_assets_format::image::{Encoding, Image};

/// The bytes of one asset file. Shared: the cache may drop its own copy (to make room) while a
/// drawing that asked for the file a moment ago is still reading it.
pub type Bytes = Arc<Vec<u8>>;

/// A store of asset files. The firmware answers from the SD card (or from what it has built in),
/// the simulator from a folder or from memory. `None` means the file is missing, and the caller
/// draws a simple stand-in so the game keeps running.
pub trait Assets {
    fn get(&self, path: &str) -> Option<Bytes>;

    /// Whether the file exists. A source that can look without reading the whole file should say
    /// so here (the default reads it).
    fn exists(&self, path: &str) -> bool {
        self.get(path).is_some()
    }
}

/// Assets held in memory, by path like `bg/a0d.mgi`.
#[derive(Default)]
pub struct MemAssets {
    files: BTreeMap<String, Bytes>,
}

impl MemAssets {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, path: &str, bytes: Vec<u8>) {
        self.files.insert(String::from(path), Arc::new(bytes));
    }

    pub fn remove(&mut self, path: &str) {
        self.files.remove(path);
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
}

impl Assets for MemAssets {
    fn get(&self, path: &str) -> Option<Bytes> {
        self.files.get(path).cloned()
    }
}

/// Where the files really live (the SD card). Only the firmware implements this.
pub trait FileSource {
    /// Read a whole file; `None` if it is missing or cannot be read.
    fn load(&mut self, path: &str) -> Option<Vec<u8>>;

    /// The same, calling `progress` every now and then during a long read (so the caller can keep
    /// an animation going). A source that reads in one go just never calls it.
    fn load_with(&mut self, path: &str, progress: &mut dyn FnMut()) -> Option<Vec<u8>> {
        let _ = progress;
        self.load(path)
    }

    /// Whether the file exists. A source that can look at the directory without reading the
    /// file should override this (the default reads it).
    fn exists(&mut self, path: &str) -> bool {
        self.load(path).is_some()
    }
}

/// No card: nothing is ever found, so the UI draws its stand-ins.
impl<S: FileSource> FileSource for Option<S> {
    fn load(&mut self, path: &str) -> Option<Vec<u8>> {
        self.as_mut()?.load(path)
    }

    fn load_with(&mut self, path: &str, progress: &mut dyn FnMut()) -> Option<Vec<u8>> {
        self.as_mut()?.load_with(path, progress)
    }

    fn exists(&mut self, path: &str) -> bool {
        self.as_mut().is_some_and(|s| s.exists(path))
    }
}

/// What the cache did so far (for the status log).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CacheStats {
    /// Answered from memory.
    pub hits: u32,
    /// Files read from the source.
    pub loads: u32,
    /// Lookups of files that do not exist (each such file is asked for only once).
    pub missing: u32,
    /// Files thrown out to make room.
    pub evictions: u32,
}

struct Slot {
    data: Bytes,
    used_at: u64,
}

struct Cache<S> {
    source: S,
    budget: usize,
    used: usize,
    tick: u64,
    files: BTreeMap<String, Slot>,
    absent: BTreeSet<String>,
    stats: CacheStats,
}

/// Files read from a slow source on first use and kept in memory, up to `budget` bytes. When the
/// room runs out the file that was used longest ago goes first. A file that does not exist is
/// remembered as missing, so the card is not asked again on every frame.
pub struct CachedAssets<S: FileSource> {
    cache: RefCell<Cache<S>>,
}

impl<S: FileSource> CachedAssets<S> {
    pub fn new(source: S, budget: usize) -> Self {
        let cache = Cache { source, budget, used: 0, tick: 0, files: BTreeMap::new(), absent: BTreeSet::new(), stats: CacheStats::default() };
        Self { cache: RefCell::new(cache) }
    }

    /// Load these files now (to have them ready before the first drawing).
    pub fn prefetch<'a>(&self, paths: impl IntoIterator<Item = &'a str>) {
        self.prefetch_with(paths, &mut || {});
    }

    /// The same, calling `progress` before each file and during the reading of long ones.
    /// `progress` must not ask this cache for files.
    pub fn prefetch_with<'a>(&self, paths: impl IntoIterator<Item = &'a str>, progress: &mut dyn FnMut()) {
        for p in paths {
            progress();
            let _ = self.get_with(p, progress);
        }
    }

    fn get_with(&self, path: &str, progress: &mut dyn FnMut()) -> Option<Bytes> {
        let mut c = self.cache.borrow_mut();
        c.tick += 1;
        let tick = c.tick;
        if let Some(slot) = c.files.get_mut(path) {
            slot.used_at = tick;
            let data = slot.data.clone();
            c.stats.hits += 1;
            return Some(data);
        }
        if c.absent.contains(path) {
            return None;
        }
        let Some(bytes) = c.source.load_with(path, progress) else {
            c.stats.missing += 1;
            c.absent.insert(String::from(path));
            return None;
        };
        c.stats.loads += 1;
        let data: Bytes = Arc::new(bytes);
        let len = data.len();
        if len > c.budget {
            return Some(data); // too big to keep: hand it out, but do not cache it
        }
        while c.used + len > c.budget {
            let oldest = c.files.iter().min_by_key(|(_, s)| s.used_at).map(|(k, _)| k.clone());
            let Some(k) = oldest else { break };
            if let Some(slot) = c.files.remove(&k) {
                c.used -= slot.data.len();
                c.stats.evictions += 1;
            }
        }
        c.used += len;
        c.files.insert(String::from(path), Slot { data: data.clone(), used_at: tick });
        Some(data)
    }

    pub fn stats(&self) -> CacheStats {
        self.cache.borrow().stats
    }

    /// Bytes held in memory right now.
    pub fn used(&self) -> usize {
        self.cache.borrow().used
    }

    /// Look at or change the source (for its own statistics).
    pub fn with_source<R>(&self, f: impl FnOnce(&mut S) -> R) -> R {
        f(&mut self.cache.borrow_mut().source)
    }
}

impl<S: FileSource> Assets for CachedAssets<S> {
    fn get(&self, path: &str) -> Option<Bytes> {
        self.get_with(path, &mut || {})
    }

    /// Looks in memory and at what is known to be missing first, then asks the source to look
    /// without reading the file; a file that is not there is remembered as missing.
    fn exists(&self, path: &str) -> bool {
        let mut c = self.cache.borrow_mut();
        if c.files.contains_key(path) {
            return true;
        }
        if c.absent.contains(path) {
            return false;
        }
        let there = c.source.exists(path);
        if !there {
            c.absent.insert(String::from(path));
        }
        there
    }
}

/// Frames and speed of an animation file, if it exists and is valid.
pub fn anim_info(assets: &dyn Assets, path: &str) -> Option<(u16, u8)> {
    let bytes = assets.get(path)?;
    let img = Image::parse(bytes.as_slice()).ok()?;
    Some((img.frames(), img.fps()))
}

/// Decodes frames into scratch buffers and draws them.
pub struct ImageDrawer {
    pixels: Vec<u16>,
    alpha: Vec<u8>,
}

impl Default for ImageDrawer {
    fn default() -> Self {
        Self { pixels: vec![0; W * H], alpha: vec![0; W * H] }
    }
}

impl ImageDrawer {
    /// Draw `frame` of the file `path` with its top-left corner at (x, y). Returns false if the
    /// file is missing or damaged (nothing is drawn then).
    pub fn draw(&mut self, fb: &mut Framebuffer, assets: &dyn Assets, path: &str, frame: u16, x: i32, y: i32) -> bool {
        let Some(bytes) = assets.get(path) else { return false };
        let Ok(img) = Image::parse(bytes.as_slice()) else { return false };
        let (w, h) = (usize::from(img.width()), usize::from(img.height()));
        if w * h > self.pixels.len() || frame >= img.frames() {
            return false;
        }
        // Entirely outside the clip rectangle (a partial redraw): nothing to draw, nothing to decode.
        if !fb.touches_clip(x, y, w as i32, h as i32) {
            return true;
        }
        // A raw picture without transparency (a background) is copied straight from the file's
        // bytes: decoding all of it into the scratch buffer would cost far more than the part
        // inside the clip rectangle that is actually drawn.
        if !img.has_alpha() && img.encoding() == Encoding::Raw {
            return match img.frame_bytes(frame) {
                Ok(bytes) if bytes.len() == w * h * 2 => {
                    fb.copy_opaque_be(bytes, w, h, x, y);
                    true
                }
                _ => false,
            };
        }
        // A run-length sprite is drawn straight from the file's bytes as well: transparent runs
        // and everything outside the clip cost almost nothing, and nothing is decoded first.
        if img.has_alpha() && img.encoding() == Encoding::Rle {
            return fb.draw_rle(&img, frame, x, y).is_ok();
        }
        if img.decode_frame(frame, &mut self.pixels, &mut self.alpha).is_err() {
            return false;
        }
        if img.has_alpha() {
            fb.draw_sprite(&self.pixels, &self.alpha, w, h, x, y);
        } else {
            fb.copy_opaque(&self.pixels, w, h, x, y);
        }
        true
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    /// A source with a few files of given sizes (filled with the size's low byte).
    struct Fake(BTreeMap<String, usize>);

    impl Fake {
        fn new(files: &[(&str, usize)]) -> Self {
            Self(files.iter().map(|(p, n)| (String::from(*p), *n)).collect())
        }
    }

    impl FileSource for Fake {
        fn load(&mut self, path: &str) -> Option<Vec<u8>> {
            self.0.get(path).map(|n| vec![*n as u8; *n])
        }
    }

    #[test]
    fn a_file_is_read_once_and_then_answered_from_memory() {
        let a = CachedAssets::new(Fake::new(&[("x", 10)]), 100);
        assert_eq!(a.get("x").unwrap().len(), 10);
        assert_eq!(a.get("x").unwrap().len(), 10);
        assert_eq!(a.stats(), CacheStats { hits: 1, loads: 1, missing: 0, evictions: 0 });
        assert_eq!(a.used(), 10);
    }

    #[test]
    fn a_missing_file_is_asked_for_only_once() {
        let a = CachedAssets::new(Fake::new(&[]), 100);
        assert!(a.get("nope").is_none());
        assert!(a.get("nope").is_none());
        assert_eq!(a.stats().missing, 1);
    }

    #[test]
    fn without_a_source_nothing_is_found() {
        let a = CachedAssets::new(None::<Fake>, 100);
        assert!(a.get("x").is_none());
    }

    #[test]
    fn the_file_used_longest_ago_makes_room() {
        let a = CachedAssets::new(Fake::new(&[("a", 40), ("b", 40), ("c", 40)]), 100);
        a.get("a");
        a.get("b");
        a.get("a"); // b is now the oldest
        a.get("c"); // 120 > 100: b goes
        assert_eq!(a.stats().evictions, 1);
        assert_eq!(a.used(), 80);
        let before = a.stats().loads;
        a.get("a");
        assert_eq!(a.stats().loads, before, "a is still in memory");
        a.get("b");
        assert_eq!(a.stats().loads, before + 1, "b has to be read again");
    }

    #[test]
    fn a_file_in_use_survives_being_thrown_out() {
        let a = CachedAssets::new(Fake::new(&[("a", 60), ("b", 60)]), 100);
        let held = a.get("a").unwrap();
        a.get("b"); // a is evicted
        assert_eq!(a.stats().evictions, 1);
        assert!(held.iter().all(|&v| v == 60) && held.len() == 60);
    }

    #[test]
    fn a_file_bigger_than_the_whole_budget_is_handed_out_but_not_kept() {
        let a = CachedAssets::new(Fake::new(&[("big", 200)]), 100);
        assert_eq!(a.get("big").unwrap().len(), 200);
        assert_eq!(a.used(), 0);
        a.get("big");
        assert_eq!(a.stats().loads, 2);
    }

    #[test]
    fn prefetch_reports_progress_before_each_file_and_while_a_source_reads() {
        struct Slow(u32);
        impl FileSource for Slow {
            fn load(&mut self, _: &str) -> Option<Vec<u8>> {
                Some(vec![0; 4])
            }
            fn load_with(&mut self, path: &str, progress: &mut dyn FnMut()) -> Option<Vec<u8>> {
                for _ in 0..3 {
                    progress(); // one call per piece read
                }
                self.0 += 1;
                self.load(path)
            }
        }
        let a = CachedAssets::new(Slow(0), 100);
        let mut calls = 0;
        a.prefetch_with(["a", "b"], &mut || calls += 1);
        assert_eq!(calls, 2 + 2 * 3, "once before each file and three times while reading each");
        calls = 0;
        a.prefetch_with(["a", "b"], &mut || calls += 1);
        assert_eq!(calls, 2, "cached files are only announced");
        assert_eq!(a.with_source(|s| s.0), 2);
    }

    #[test]
    fn prefetch_loads_the_files_ahead() {
        let a = CachedAssets::new(Fake::new(&[("a", 10), ("b", 10)]), 100);
        a.prefetch(["a", "b", "zzz"]);
        assert_eq!(a.stats(), CacheStats { hits: 0, loads: 2, missing: 1, evictions: 0 });
    }
}
