//! The screens of the training games: the punching bag, the rune memory and the meditation, and
//! the results screen all of them share (the fishing game's own picture is in `render`).
//!
//! Everything is drawn from the state of the game with the plain primitives (rectangles and
//! circles) and the built-in font, so the same drawing works with a clip rectangle: drawing only
//! the area a game reports as dirty gives the same picture as drawing everything.
use super::{Renderer, WHITE};
use crate::app::App;
use crate::assets::Assets;
use crate::bag::{BagGame, ANCHOR_Y, BAG_RADIUS, ROPE};
use crate::fb::{fill_circle, rgb565, Framebuffer};
use crate::fishing::TIME_BAR;
use crate::i18n::{attribute_name, tr, Key};
use crate::layout::{Rect, CENTER_X};
use crate::meditation::{Feedback, MeditationGame, CENTER_Y, RING_R};
use crate::runes::{tile, RuneGame, Stage, HINT, ROUNDS};
use crate::text::draw_label;
use crate::training::{sine, Session};
use alloc::format;
use murlocgotchi_core::{Game, Language, Trained, Training};

const TRACK: u16 = rgb565(30, 34, 50);
const GOOD: u16 = rgb565(90, 210, 110);
const BAD: u16 = rgb565(230, 80, 70);

/// The colors of the four runes: blue, red, green, amber.
const RUNE_COLORS: [(u8, u8, u8); 4] = [(70, 130, 235), (235, 85, 80), (80, 200, 110), (240, 200, 70)];

impl Renderer {
    /// The screen of the training game that runs (or shows its results).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn training(&mut self, app: &App, s: &Session, g: &Game, fb: &mut Framebuffer, assets: &dyn Assets, lang: Language, now_unix: u64) {
        let trained = app.trained();
        match s {
            Session::Fishing(f) => self.fishing(f, g, fb, assets, lang, now_unix, trained),
            Session::Bag(b) => {
                self.background(fb, assets, g, now_unix);
                fb.dim(2, 3);
                if b.is_over() {
                    self.result(fb, lang, Key::Hits, b.score(), Training::Bag, trained);
                } else {
                    self.bag(b, fb, lang);
                }
            }
            Session::Runes(r) => {
                self.background(fb, assets, g, now_unix);
                fb.dim(1, 3);
                if r.is_over() {
                    self.result(fb, lang, Key::Rounds, r.score(), Training::Runes, trained);
                } else {
                    self.runes(r, fb, lang);
                }
            }
            Session::Meditation(m) => {
                self.background(fb, assets, g, now_unix);
                fb.dim(1, 2);
                if m.is_over() {
                    self.result(fb, lang, Key::OnBeat, m.score(), Training::Meditation, trained);
                } else {
                    self.meditation(m, fb, lang);
                }
            }
        }
    }

    /// The results: what was reached, and what the murloc got for it.
    pub(super) fn result(&mut self, fb: &mut Framebuffer, lang: Language, title: Key, score: u32, kind: Training, trained: Option<Trained>) {
        fb.dim(2, 5);
        draw_label(fb, CENTER_X, 120, tr(lang, title), 4, WHITE);
        draw_label(fb, CENTER_X, 170, &format!("{score}"), 10, WHITE);
        let Some(t) = trained else { return };
        let attribute = attribute_name(lang, kind.attribute());
        let line = if t.trained == 0 && t.gain > 0 { format!("{attribute} {}", tr(lang, Key::AtMax)) } else { format!("+{} {attribute}", t.trained) };
        draw_label(fb, CENTER_X, 286, &line, 3, GOOD);
        draw_label(fb, CENTER_X, 330, &format!("{} +{}", tr(lang, Key::Experience), t.gain), 2, WHITE);
    }

    /// The score on top and, if the game has a clock, the time bar under it.
    fn game_hud(&mut self, fb: &mut Framebuffer, score: u32, time_left_permille: Option<u32>) {
        draw_label(fb, CENTER_X, 34, &format!("{score}"), 5, WHITE);
        let Some(left) = time_left_permille else { return };
        let left = left as i32;
        fb.fill_rect(TIME_BAR.x, TIME_BAR.y, TIME_BAR.w, TIME_BAR.h, TRACK);
        let color = if left < 250 { BAD } else { GOOD };
        fb.fill_rect(TIME_BAR.x, TIME_BAR.y, TIME_BAR.w * left / 1000, TIME_BAR.h, color);
        fb.rect_outline(TIME_BAR.x - 1, TIME_BAR.y - 1, TIME_BAR.w + 2, TIME_BAR.h + 2, 1, rgb565(10, 12, 24));
    }

    /// The punching bag: a bracket, the rope and the bag with a target on it.
    fn bag(&mut self, b: &BagGame, fb: &mut Framebuffer, lang: Language) {
        self.game_hud(fb, b.score(), Some(b.time_left_permille()));
        draw_label(fb, CENTER_X, 400, tr(lang, Key::HintBag), 2, WHITE);
        let (x, y) = b.position();
        fb.fill_rect(CENTER_X - 22, ANCHOR_Y - 12, 44, 12, rgb565(90, 90, 100));
        // the rope: little squares from the bracket to the top of the bag
        let (top_x, top_y) = (x, y - BAG_RADIUS + 6);
        let steps = ROPE / 10;
        for i in 0..=steps {
            let (px, py) = (CENTER_X + (top_x - CENTER_X) * i / steps, ANCHOR_Y + (top_y - ANCHOR_Y) * i / steps);
            fb.fill_rect(px - 3, py - 3, 6, 6, rgb565(205, 175, 115));
        }
        let hit = b.flashing();
        fill_circle(fb, x, y, BAG_RADIUS + 3, rgb565(60, 35, 20));
        fill_circle(fb, x, y, BAG_RADIUS, if hit { rgb565(190, 125, 75) } else { rgb565(150, 95, 55) });
        fill_circle(fb, x, y, BAG_RADIUS * 3 / 4, if hit { rgb565(225, 160, 100) } else { rgb565(190, 125, 70) });
        fill_circle(fb, x, y, 22, if hit { rgb565(255, 220, 70) } else { rgb565(200, 50, 45) });
        fill_circle(fb, x, y, 10, rgb565(245, 235, 225));
    }

    /// The meditation: a circle that breathes inside a ring of dots; the ring shows whether the
    /// last tap was on the beat.
    fn meditation(&mut self, m: &MeditationGame, fb: &mut Framebuffer, lang: Language) {
        self.game_hud(fb, m.score(), Some(m.time_left_permille()));
        draw_label(fb, CENTER_X, 404, tr(lang, Key::HintBeat), 2, WHITE);
        let (ring, circle) = match m.feedback() {
            Feedback::None => (rgb565(200, 210, 235), (rgb565(60, 110, 200), rgb565(100, 160, 235), rgb565(170, 210, 250))),
            Feedback::Good => (GOOD, (rgb565(50, 150, 90), rgb565(90, 200, 120), rgb565(170, 240, 190))),
            Feedback::Stray => (BAD, (rgb565(170, 60, 60), rgb565(220, 100, 90), rgb565(245, 180, 170))),
        };
        const DOTS: u32 = 28;
        for i in 0..DOTS {
            let a = i * 1000 / DOTS;
            let (dx, dy) = ((RING_R as f32 * sine(a)) as i32, (RING_R as f32 * sine(a + 250)) as i32);
            fill_circle(fb, CENTER_X + dx, CENTER_Y + dy, 4, ring);
        }
        let r = m.radius();
        fill_circle(fb, CENTER_X, CENTER_Y, r, circle.0);
        fill_circle(fb, CENTER_X, CENTER_Y, r * 3 / 4, circle.1);
        fill_circle(fb, CENTER_X, CENTER_Y, r / 2, circle.2);
    }

    /// The rune memory: the rounds done, what to do, and the four runes.
    fn runes(&mut self, r: &RuneGame, fb: &mut Framebuffer, lang: Language) {
        self.game_hud(fb, r.score(), None);
        for i in 0..ROUNDS {
            let c = if (i as u32) < r.score() { GOOD } else { TRACK };
            fill_circle(fb, CENTER_X - (ROUNDS as i32 - 1) * 9 + i as i32 * 18, 104, 6, c);
        }
        let hint = match r.stage() {
            Stage::Intro | Stage::Show { .. } => Key::RuneWatch,
            Stage::Input { .. } => Key::RuneRepeat,
            Stage::Pause => Key::RuneRight,
            Stage::Failed { .. } => Key::RuneWrong,
        };
        draw_label(fb, CENTER_X, HINT.y + 3, tr(lang, hint), 2, WHITE);
        let (wrong, right) = match r.stage() {
            Stage::Failed { wrong, right } => (wrong, Some(right)),
            _ => (None, None),
        };
        for i in 0..4u8 {
            let lit = r.lit() == Some(i) || right == Some(i);
            rune_tile(fb, i, lit, wrong == Some(i));
        }
    }
}

/// Darker by `num / den`.
fn shade((r, g, b): (u8, u8, u8), num: u32, den: u32) -> u16 {
    let f = |v: u8| (u32::from(v) * num / den) as u8;
    rgb565(f(r), f(g), f(b))
}

/// One tile of the rune game: dark with a dim rune, lit up, or marked as the wrong one.
fn rune_tile(fb: &mut Framebuffer, i: u8, lit: bool, wrong: bool) {
    let rect: Rect = tile(usize::from(i));
    let color = RUNE_COLORS[usize::from(i)];
    let (fill, edge, glyph, inner) = if wrong {
        (rgb565(150, 30, 30), rgb565(255, 130, 130), WHITE, rgb565(150, 30, 30))
    } else if lit {
        (shade(color, 1, 1), WHITE, WHITE, shade(color, 1, 1))
    } else {
        (rgb565(28, 32, 52), shade(color, 1, 2), shade(color, 2, 5), rgb565(28, 32, 52))
    };
    fb.fill_rect(rect.x, rect.y, rect.w, rect.h, fill);
    fb.rect_outline(rect.x, rect.y, rect.w, rect.h, if lit || wrong { 4 } else { 2 }, edge);
    let (cx, cy) = (rect.x + rect.w / 2, rect.y + rect.h / 2);
    if wrong {
        crate::text::draw_text_centered(fb, cx, cy - 36, "X", 8, glyph);
        return;
    }
    match i {
        0 => {
            fill_circle(fb, cx, cy, 30, glyph);
            fill_circle(fb, cx, cy, 16, inner);
        }
        1 => {
            fb.fill_rect(cx - 28, cy - 28, 56, 56, glyph);
            fb.fill_rect(cx - 14, cy - 14, 28, 28, inner);
        }
        2 => {
            triangle(fb, cx, cy - 30, 58, 60, glyph);
            triangle(fb, cx, cy - 4, 26, 30, inner);
        }
        _ => {
            diamond(fb, cx, cy, 30, glyph);
            diamond(fb, cx, cy, 14, inner);
        }
    }
}

/// A triangle with its point up: the apex at `top`, `h` rows high, `w` wide at the bottom.
fn triangle(fb: &mut Framebuffer, cx: i32, top: i32, h: i32, w: i32, c: u16) {
    for row in 0..h {
        let rw = (w * (row + 1) / h).max(1);
        fb.fill_rect(cx - rw / 2, top + row, rw, 1, c);
    }
}

/// A diamond `r` from its middle to each point.
fn diamond(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, c: u16) {
    for dy in -r..=r {
        let w = 2 * (r - dy.abs()) + 1;
        fb.fill_rect(cx - w / 2, cy + dy, w, 1, c);
    }
}
