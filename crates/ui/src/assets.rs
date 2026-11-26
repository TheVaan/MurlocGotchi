//! Where the pictures come from, and drawing them.
use crate::fb::{Framebuffer, H, W};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use murlocgotchi_assets_format::image::Image;

/// A store of asset files. The firmware answers from the SD card (or from what it has built in),
/// the simulator from a folder or from memory. `None` means the file is missing, and the caller
/// draws a simple stand-in so the game keeps running.
pub trait Assets {
    fn get(&self, path: &str) -> Option<&[u8]>;
}

/// Assets held in memory, by path like `bg/a0d.mgi`.
#[derive(Default)]
pub struct MemAssets {
    files: BTreeMap<String, Vec<u8>>,
}

impl MemAssets {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, path: &str, bytes: Vec<u8>) {
        self.files.insert(String::from(path), bytes);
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
    fn get(&self, path: &str) -> Option<&[u8]> {
        self.files.get(path).map(Vec::as_slice)
    }
}

/// Frames and speed of an animation file, if it exists and is valid.
pub fn anim_info(assets: &dyn Assets, path: &str) -> Option<(u16, u8)> {
    let img = Image::parse(assets.get(path)?).ok()?;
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
        let Ok(img) = Image::parse(bytes) else { return false };
        let (w, h) = (usize::from(img.width()), usize::from(img.height()));
        if w * h > self.pixels.len() || frame >= img.frames() {
            return false;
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
