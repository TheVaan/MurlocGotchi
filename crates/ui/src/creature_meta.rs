//! What the game knows about a creature besides its pictures: the small text file
//! `spr/<stage><skin>meta.mgm` that the importer writes next to them.
//!
//! ```text
//! MGM1
//! mouth 176 134          where the mouth is (the food flies there)
//! body 64 46 127 176     the box of the standing creature (what a stroke touches): x y w h
//! anim 2 2 236 224       the box of everything its animations draw (what the screen redraws)
//! ```
//!
//! All numbers are pixels in the 240 x 240 picture of the creature (its top-left corner is
//! [`CREATURE`](crate::layout::CREATURE)). Every line is optional: without the file, or without a
//! line, the game uses the numbers that fit its own placeholder creature (`layout.rs`).
use crate::assets::Assets;
use crate::layout::{Rect, CREATURE};
use alloc::format;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CreatureMeta {
    pub mouth: Option<(i32, i32)>,
    pub body: Option<Rect>,
    pub anim: Option<Rect>,
}

/// The numbers of a line, if there are exactly `n` of them and they are sane (0 to 240).
fn numbers(words: &mut core::str::SplitWhitespace<'_>, n: usize) -> Option<[i32; 4]> {
    let mut out = [0i32; 4];
    for slot in out.iter_mut().take(n) {
        *slot = words.next()?.parse::<i32>().ok().filter(|v| (0..=240).contains(v))?;
    }
    words.next().is_none().then_some(out)
}

impl CreatureMeta {
    /// Read the text of a meta file; lines it does not understand are ignored.
    pub fn parse(text: &str) -> Self {
        let mut meta = Self::default();
        let mut lines = text.lines();
        if lines.next().map(str::trim) != Some("MGM1") {
            return meta;
        }
        for line in lines {
            let mut words = line.split_whitespace();
            match words.next() {
                Some("mouth") => {
                    if let Some([x, y, ..]) = numbers(&mut words, 2) {
                        meta.mouth = Some((x, y));
                    }
                }
                Some(kind @ ("body" | "anim")) => {
                    if let Some([x, y, w, h]) = numbers(&mut words, 4).filter(|r| r[2] > 0 && r[3] > 0) {
                        let r = Rect::new(x, y, w, h);
                        if kind == "body" {
                            meta.body = Some(r);
                        } else {
                            meta.anim = Some(r);
                        }
                    }
                }
                _ => {}
            }
        }
        meta
    }

    /// The meta file of the creature of this stage letter (`'b'`, `'a'`) and skin, or nothing.
    pub fn load(assets: &dyn Assets, stage: char, skin: u8) -> Self {
        assets.get(&format!("spr/{stage}{skin}meta.mgm")).and_then(|bytes| core::str::from_utf8(bytes.as_slice()).ok().map(Self::parse)).unwrap_or_default()
    }

    /// The mouth on the screen.
    pub fn mouth_on_screen(&self) -> Option<(i32, i32)> {
        self.mouth.map(|(x, y)| (CREATURE.x + x, CREATURE.y + y))
    }

    /// The box a stroke touches, on the screen (the placeholder's `fallback` without a line).
    pub fn body_on_screen(&self, fallback: Rect) -> Rect {
        self.body.map_or(fallback, |r| Rect::new(CREATURE.x + r.x, CREATURE.y + r.y, r.w, r.h))
    }

    /// The box the animation of the creature redraws, on the screen.
    pub fn anim_on_screen(&self, fallback: Rect) -> Rect {
        self.anim.map_or(fallback, |r| Rect::new(CREATURE.x + r.x, CREATURE.y + r.y, r.w, r.h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::MemAssets;

    #[test]
    fn a_meta_file_gives_the_mouth_and_the_two_boxes() {
        let m = CreatureMeta::parse("MGM1\nmouth 176 134\nbody 64 46 127 176\nanim 2 2 236 224\n");
        assert_eq!(m.mouth, Some((176, 134)));
        assert_eq!(m.body, Some(Rect::new(64, 46, 127, 176)));
        assert_eq!(m.anim, Some(Rect::new(2, 2, 236, 224)));
        // on the screen: the picture sits at CREATURE
        assert_eq!(m.mouth_on_screen(), Some((CREATURE.x + 176, CREATURE.y + 134)));
        assert_eq!(m.body_on_screen(Rect::new(0, 0, 1, 1)), Rect::new(CREATURE.x + 64, CREATURE.y + 46, 127, 176));
    }

    #[test]
    fn lines_that_are_wrong_are_ignored_and_the_rest_still_counts() {
        let m = CreatureMeta::parse("MGM1\nmouth 300 10\nmouth 5\nbody 1 2 3\nanim 0 0 0 10\nbody 10 20 30 40\nunknown 1 2\nmouth 7 8 9\n");
        assert_eq!(m.mouth, None, "out of range, too few and too many numbers");
        assert_eq!(m.anim, None, "an empty box");
        assert_eq!(m.body, Some(Rect::new(10, 20, 30, 40)));
        // not a meta file at all
        assert_eq!(CreatureMeta::parse("hello\nmouth 1 2\n"), CreatureMeta::default());
        assert_eq!(CreatureMeta::parse(""), CreatureMeta::default());
    }

    #[test]
    fn without_a_line_the_placeholder_numbers_stay() {
        let none = CreatureMeta::default();
        let fallback = Rect::new(150, 170, 166, 170);
        assert_eq!(none.body_on_screen(fallback), fallback);
        assert_eq!(none.anim_on_screen(fallback), fallback);
        assert_eq!(none.mouth_on_screen(), None);
    }

    #[test]
    fn the_file_is_found_by_stage_and_skin() {
        let mut a = MemAssets::new();
        a.insert("spr/b3meta.mgm", b"MGM1\nmouth 10 20\n".to_vec());
        assert_eq!(CreatureMeta::load(&a, 'b', 3).mouth, Some((10, 20)));
        assert_eq!(CreatureMeta::load(&a, 'b', 4), CreatureMeta::default());
        assert_eq!(CreatureMeta::load(&a, 'a', 3), CreatureMeta::default());
    }
}
