//! What the game knows about a creature besides its pictures: the small text file
//! `spr/<stage><skin>meta.mgm` that the importer writes next to them.
//!
//! ```text
//! MGM1
//! mouth 176 134          where the mouth is (the food flies there, the crumbs come out)
//! body 64 46 127 176     the box of the standing creature (what a stroke touches): x y w h
//! anim 2 2 236 224       the box of everything its animations draw (what the screen redraws)
//! feet 120 218           the ground between the feet (the bubbles of the bath rise from there,
//!                        the crumbs land on it)
//! head 118 40            the top of the head, standing (hearts, stars and bubbles start there)
//! head.sleep 70 150      the same while it lies, in the sleep slot (the Zzz rise from there)
//! head.sick 126 70       the same in the stun slot
//! shield 150 100 70 90   the box of the shield it holds up in a fight: x y w h
//! slots idle eat play sleep sad stun evolve     the slots that have a file (see SLOTS)
//! ```
//!
//! All numbers are pixels in the 240 x 240 picture of the creature (its top-left corner is
//! [`CREATURE`](crate::layout::CREATURE), or the frame of the fight). Every line is optional: without
//! the file, or without a line, the game uses the numbers that fit its own placeholder creature
//! (`layout.rs`, `effects.rs`). A line the game does not know, or one with wrong numbers, is
//! ignored, so a file of a newer importer still reads and an old one still works. The header
//! `MGM1` stays: lines are only ever added, never changed.
use crate::app::Pose;
use crate::assets::Assets;
use crate::layout::{Rect, CREATURE};
use alloc::format;

/// The slots a `slots` line can name, in the order of its bits: the file of a slot is
/// `spr/<stage><skin><slot>.mgi`. A name that is not in this list is ignored (a later importer may
/// know more).
pub const SLOTS: [&str; 12] = ["idle", "eat", "play", "sleep", "sad", "stun", "evolve", "attack", "hurt", "defend", "cast", "defeat"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CreatureMeta {
    pub mouth: Option<(i32, i32)>,
    pub body: Option<Rect>,
    pub anim: Option<Rect>,
    pub feet: Option<(i32, i32)>,
    pub head: Option<(i32, i32)>,
    pub head_sleep: Option<(i32, i32)>,
    pub head_sick: Option<(i32, i32)>,
    pub shield: Option<Rect>,
    /// The slots that have a file, one bit each (see [`SLOTS`]); `None`: the file does not say,
    /// look at the card.
    pub slots: Option<u16>,
}

/// The numbers of a line, if there are exactly `n` of them and they are sane (0 to 240).
fn numbers(words: &mut core::str::SplitWhitespace<'_>, n: usize) -> Option<[i32; 4]> {
    let mut out = [0i32; 4];
    for slot in out.iter_mut().take(n) {
        *slot = words.next()?.parse::<i32>().ok().filter(|v| (0..=240).contains(v))?;
    }
    words.next().is_none().then_some(out)
}

fn point(words: &mut core::str::SplitWhitespace<'_>) -> Option<(i32, i32)> {
    numbers(words, 2).map(|[x, y, ..]| (x, y))
}

fn rect(words: &mut core::str::SplitWhitespace<'_>) -> Option<Rect> {
    numbers(words, 4).filter(|r| r[2] > 0 && r[3] > 0).map(|[x, y, w, h]| Rect::new(x, y, w, h))
}

/// The bit of a slot name, if it is a known one.
fn slot_bit(name: &str) -> Option<u16> {
    SLOTS.iter().position(|s| *s == name).map(|i| 1 << i)
}

/// A measured box on the screen: it is relative to the picture at `origin`.
fn on_screen(r: Rect, origin: (i32, i32)) -> Rect {
    Rect::new(origin.0 + r.x, origin.1 + r.y, r.w, r.h)
}

impl CreatureMeta {
    /// Read the text of a meta file; lines it does not understand are ignored (of two lines for
    /// the same thing the later one counts, if its numbers are good).
    pub fn parse(text: &str) -> Self {
        let mut meta = Self::default();
        let mut lines = text.lines();
        if lines.next().map(str::trim) != Some("MGM1") {
            return meta;
        }
        for line in lines {
            let mut words = line.split_whitespace();
            match words.next() {
                Some("mouth") => meta.mouth = point(&mut words).or(meta.mouth),
                Some("feet") => meta.feet = point(&mut words).or(meta.feet),
                Some("head") => meta.head = point(&mut words).or(meta.head),
                Some("head.sleep") => meta.head_sleep = point(&mut words).or(meta.head_sleep),
                Some("head.sick") => meta.head_sick = point(&mut words).or(meta.head_sick),
                Some("body") => meta.body = rect(&mut words).or(meta.body),
                Some("anim") => meta.anim = rect(&mut words).or(meta.anim),
                Some("shield") => meta.shield = rect(&mut words).or(meta.shield),
                Some("slots") => {
                    // names the game does not know are skipped; a line without one known name says nothing
                    let bits = words.filter_map(slot_bit).fold(0, |all, bit| all | bit);
                    if bits != 0 {
                        meta.slots = Some(bits);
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
        self.body.map_or(fallback, |r| on_screen(r, (CREATURE.x, CREATURE.y)))
    }

    /// The box the animation of the creature redraws, on the screen.
    pub fn anim_on_screen(&self, fallback: Rect) -> Rect {
        self.anim.map_or(fallback, |r| on_screen(r, (CREATURE.x, CREATURE.y)))
    }

    /// The ground between the feet on the screen.
    pub fn feet_on_screen(&self) -> Option<(i32, i32)> {
        self.feet.map(|(x, y)| (CREATURE.x + x, CREATURE.y + y))
    }

    /// The top of the head on the screen in this pose: the line of the pose (lying, stunned), or
    /// else the one of the standing creature.
    pub fn head_on_screen(&self, pose: Pose) -> Option<(i32, i32)> {
        let own = match pose {
            Pose::Sleep => self.head_sleep,
            Pose::Sick => self.head_sick,
            _ => None,
        };
        own.or(self.head).map(|(x, y)| (CREATURE.x + x, CREATURE.y + y))
    }

    /// The shield of a fighter whose picture is drawn at `frame`: its center and its size.
    pub fn shield_in(&self, frame: Rect) -> Option<((i32, i32), (i32, i32))> {
        self.shield.map(|r| {
            let b = on_screen(r, (frame.x, frame.y));
            ((b.x + b.w / 2, b.y + b.h / 2), (b.w, b.h))
        })
    }

    /// What the file says about a slot: `Some(true)` it has a file, `Some(false)` it has none,
    /// `None` the file does not say (no `slots` line, or not a name of [`SLOTS`]): look at the card.
    pub fn has_slot(&self, slot: &str) -> Option<bool> {
        let bit = slot_bit(slot)?;
        self.slots.map(|all| all & bit != 0)
    }

    /// Whether the file says that this picture of the creature (`spr/<stage><skin><slot>.mgi`)
    /// does not exist: then the card need not be asked for it, nor is it loaded in advance.
    pub fn says_missing(&self, path: &str) -> bool {
        let slot = path.strip_prefix("spr/").and_then(|p| p.strip_suffix(".mgi")).and_then(|p| p.get(2..));
        slot.is_some_and(|s| self.has_slot(s) == Some(false))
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
        assert_eq!((none.feet_on_screen(), none.head_on_screen(Pose::Idle), none.shield_in(fallback)), (None, None, None));
        assert_eq!((none.has_slot("stun"), none.says_missing("spr/b0stun.mgi")), (None, false));
    }

    #[test]
    fn the_file_is_found_by_stage_and_skin() {
        let mut a = MemAssets::new();
        a.insert("spr/b3meta.mgm", b"MGM1\nmouth 10 20\n".to_vec());
        assert_eq!(CreatureMeta::load(&a, 'b', 3).mouth, Some((10, 20)));
        assert_eq!(CreatureMeta::load(&a, 'b', 4), CreatureMeta::default());
        assert_eq!(CreatureMeta::load(&a, 'a', 3), CreatureMeta::default());
    }

    /// The file the first version of the importer wrote (before the feet, the heads, the shield and
    /// the slots were added): it must read the same as ever.
    #[test]
    fn a_file_of_the_first_version_reads_as_before_and_the_new_lines_are_empty() {
        let old = "MGM1\nmouth 176 134\nbody 64 46 127 176\nanim 2 2 236 224\n";
        let m = CreatureMeta::parse(old);
        assert_eq!((m.mouth, m.body, m.anim), (Some((176, 134)), Some(Rect::new(64, 46, 127, 176)), Some(Rect::new(2, 2, 236, 224))));
        assert_eq!((m.feet, m.head, m.head_sleep, m.head_sick, m.shield, m.slots), (None, None, None, None, None, None));
    }

    #[test]
    fn a_file_of_a_later_version_with_lines_this_one_does_not_know_still_reads() {
        let m = CreatureMeta::parse("MGM1\nmouth 1 2\nwings 5 5 9 9\nhead.dead 3 4\nslots idle fly stun\nhead 7 8 extra\nfeet 120 218\n");
        assert_eq!(m.mouth, Some((1, 2)));
        assert_eq!(m.feet, Some((120, 218)));
        assert_eq!(m.head, None, "a line with too many numbers is dropped, not half read");
        // the unknown slot name is skipped, the known ones count
        assert_eq!((m.has_slot("idle"), m.has_slot("stun"), m.has_slot("eat")), (Some(true), Some(true), Some(false)));
        assert_eq!(m.has_slot("fly"), None, "a name of this version's list only");
        // a slots line without one known name says nothing
        assert_eq!(CreatureMeta::parse("MGM1\nslots fly swim\n").slots, None);
    }

    #[test]
    fn feet_heads_and_shield_are_read_and_put_on_the_screen() {
        let m = CreatureMeta::parse("MGM1\nfeet 120 218\nhead 118 40\nhead.sleep 70 150\nhead.sick 126 70\nshield 150 100 70 90\n");
        assert_eq!(m.feet_on_screen(), Some((CREATURE.x + 120, CREATURE.y + 218)));
        let at = |x, y| Some((CREATURE.x + x, CREATURE.y + y));
        assert_eq!(m.head_on_screen(Pose::Idle), at(118, 40));
        assert_eq!(m.head_on_screen(Pose::Sad), at(118, 40), "a pose without a line of its own: the standing head");
        assert_eq!(m.head_on_screen(Pose::Sleep), at(70, 150));
        assert_eq!(m.head_on_screen(Pose::Sick), at(126, 70));
        // the shield is relative to the picture of the fight, whose frame is where it is
        let frame = Rect::new(40, 108, 240, 240);
        assert_eq!(m.shield_in(frame), Some(((40 + 150 + 35, 108 + 100 + 45), (70, 90))));
        // only a head of the standing creature: every pose uses it
        let only = CreatureMeta::parse("MGM1\nhead 1 2\n");
        assert_eq!(only.head_on_screen(Pose::Sleep), only.head_on_screen(Pose::Idle));
        // only a head of the lying one: the standing creature has none
        let lying = CreatureMeta::parse("MGM1\nhead.sleep 1 2\n");
        assert_eq!((lying.head_on_screen(Pose::Idle), lying.head_on_screen(Pose::Sleep).is_some()), (None, true));
    }

    #[test]
    fn the_slot_line_tells_which_pictures_exist_and_which_paths_need_no_asking() {
        let m = CreatureMeta::parse("MGM1\nslots idle eat play sleep sad\n");
        assert_eq!((m.has_slot("sad"), m.has_slot("stun"), m.has_slot("evolve")), (Some(true), Some(false), Some(false)));
        assert!(m.says_missing("spr/b0stun.mgi") && m.says_missing("spr/a7evolve.mgi"));
        assert!(!m.says_missing("spr/b0idle.mgi") && !m.says_missing("spr/b0meta.mgm"), "what exists, and what is no slot");
        assert!(!m.says_missing("spr/egg.mgi") && !m.says_missing("icons/stun.mgi") && !m.says_missing("bg/a0d.mgi"));
    }
}
