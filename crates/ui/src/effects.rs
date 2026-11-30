//! Small effects drawn over the creature (not part of its pictures, so they work for every
//! creature): the Zzz of a sleeper, the crumbs while it eats, the stars of a level-up, the green
//! bubbles of an unwell one and, in the fight, the shield, the burst and the shake of a hit.
//!
//! Every effect is drawn from the time alone (nothing is remembered between two drawings) with
//! plain rectangles and circles, so it works with the clip rectangle and in both byte orders. The
//! effects over the creature take the box they may draw in (`bounds`) and leave out whatever
//! would stick out of it: the main screen passes the box it redraws while the creature moves
//! (`App::animated_area`), so no effect can leave a trace outside of it.
use crate::app::{App, Pose};
use crate::creature_meta::CreatureMeta;
use crate::fb::{fill_circle, rgb565, Framebuffer};
use crate::layout::{food_flight, Rect, CREATURE, ICON, SCREEN};
use crate::text::draw_label;
use murlocgotchi_core::{Game, Stage};

/// Where the first Z starts for the placeholder creature (the picture sits at [`CREATURE`]).
const SLEEP_Z_START: (i32, i32) = (CREATURE.x + 185, CREATURE.y + 110);

/// Where the Zzz rise for the placeholder creature: above the head (the picture sits at [`CREATURE`]).
pub const SLEEP_Z_AREA: Rect = Rect::new(SLEEP_Z_START.0 - 20, SLEEP_Z_START.1 - 135, 100, 175);

/// Where the first Z starts: beside and a little below the top of the head of a creature whose
/// meta file says where it lies (`head.sleep`, else `head`), or the placeholder's place.
pub fn sleep_z_anchor(meta: &CreatureMeta) -> (i32, i32) {
    meta.head_on_screen(Pose::Sleep).map_or(SLEEP_Z_START, |(x, y)| (x + 25, y + 5))
}

/// The box the Z rise in from `anchor` (cut to the screen: there is nothing to redraw outside it).
pub fn sleep_z_area(anchor: (i32, i32)) -> Rect {
    let r = Rect::new(anchor.0 - 20, anchor.1 - 135, 100, 175);
    let (x0, y0) = (r.x.max(SCREEN.x), r.y.max(SCREEN.y));
    let (x1, y1) = ((r.x + r.w).min(SCREEN.x + SCREEN.w), (r.y + r.h).min(SCREEN.y + SCREEN.h));
    Rect::new(x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
}

/// How long one Z takes to rise, in milliseconds, and how far apart the three are.
const Z_PERIOD_MS: u64 = 2400;
const Z_GAP_MS: u64 = 800;

/// Three Z that rise, drift to the right and grow while they go: `now_ms` is the animation clock.
pub fn sleep_z(fb: &mut Framebuffer, now_ms: u64) {
    sleep_z_from(fb, now_ms, SLEEP_Z_START);
}

/// The same, rising from `start` (see [`sleep_z_anchor`]).
pub fn sleep_z_from(fb: &mut Framebuffer, now_ms: u64, start: (i32, i32)) {
    let color = rgb565(200, 218, 255);
    for k in 0..3u64 {
        let t = ((now_ms + k * Z_GAP_MS) % Z_PERIOD_MS) as f32 / Z_PERIOD_MS as f32;
        let x = start.0 + (t * 34.0) as i32 + 8 * k as i32;
        let y = start.1 - (t * 120.0) as i32;
        let scale = 2 + (t * 2.2) as i32;
        draw_label(fb, x, y, "Z", scale, color);
    }
}

/// Whether the box `x, y, w, h` lies wholly inside `bounds`.
fn inside(bounds: Rect, x: i32, y: i32, w: i32, h: i32) -> bool {
    x >= bounds.x && y >= bounds.y && x + w <= bounds.x + bounds.w && y + h <= bounds.y + bounds.h
}

/// A sine in permille: `phase` is a share of one turn in permille (any number, 1000 = one turn),
/// the result lies between -1000 and 1000. Two parabolas, good enough for something that moves.
fn wave(phase: i64) -> i32 {
    let p = phase.rem_euclid(1000);
    let (q, sign) = if p < 500 { (p, 1) } else { (p - 500, -1) };
    (sign * 4 * q * (500 - q) / 250) as i32
}

/// A scramble of a number: the same number always gives the same result, so an effect that
/// looks random is still a function of the time.
fn scramble(n: u32) -> u32 {
    let mut h = n.wrapping_mul(0x9E37_79B1) ^ 0x85EB_CA6B;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 12)
}

// ---- crumbs while eating ----

pub(crate) const CRUMB_TAN: u16 = rgb565(214, 146, 52);
pub(crate) const CRUMB_BROWN: u16 = rgb565(140, 84, 36);
/// The crumbs begin when the food has reached the mouth.
pub const CRUMBS_AFTER_MS: u64 = 400;
const CRUMB_COUNT: u32 = 8;
const CRUMB_EVERY_MS: u64 = 120;
const CRUMB_CYCLE_MS: u64 = 960;
const CRUMB_LIFE_MS: u64 = 640;

/// Crumbs that hop out of the mouth and fall, while the creature eats: `mouth` is where it is,
/// `eating_ms` how long it has been eating. Eight crumbs take turns, each with its own
/// direction, and a crumb whose box would leave `bounds` is not drawn.
pub fn crumbs(fb: &mut Framebuffer, mouth: (i32, i32), bounds: Rect, eating_ms: u64) {
    crumbs_on(fb, mouth, bounds, None, eating_ms);
}

/// The same, and a crumb that reaches `ground` (the y of the ground under the feet, if the meta
/// file gives it) stays on it instead of falling through, until it is gone.
pub fn crumbs_on(fb: &mut Framebuffer, mouth: (i32, i32), bounds: Rect, ground: Option<i32>, eating_ms: u64) {
    let Some(t) = eating_ms.checked_sub(CRUMBS_AFTER_MS) else { return };
    for k in 0..CRUMB_COUNT {
        let Some(since) = t.checked_sub(u64::from(k) * CRUMB_EVERY_MS) else { continue };
        let (round, age) = ((since / CRUMB_CYCLE_MS) as u32, (since % CRUMB_CYCLE_MS) as i32);
        if age as u64 >= CRUMB_LIFE_MS {
            continue;
        }
        let h = scramble(k * 31 + round * 7 + 5);
        // pixels per second: sideways -60 to 60, upwards 20 to 65, then gravity pulls down
        let vx = (h & 15) as i32 * 8 - 60;
        let vy = -(20 + ((h >> 4) & 15) as i32 * 3);
        let x = mouth.0 + vx * age / 1000;
        let size = if age > 450 { 3 } else { 4 };
        let mut y = mouth.1 + vy * age / 1000 + 220 * age * age / 2_000_000;
        if let Some(floor) = ground.filter(|&g| g > mouth.1) {
            y = y.min(floor - size);
        }
        if inside(bounds, x, y, size, size) {
            fb.fill_rect(x, y, size, size, if k % 2 == 0 { CRUMB_TAN } else { CRUMB_BROWN });
        }
    }
}

// ---- stars for a level-up, an evolution, a specialization ----

pub(crate) const STAR_GOLD: u16 = rgb565(255, 214, 80);
const STAR_WHITE: u16 = rgb565(255, 250, 220);
/// How long the stars shine.
pub const STARS_MS: u64 = 2200;
const STAR_COUNT: i64 = 6;
const STAR_ORBIT_MS: i64 = 2000;

/// One four-pointed star with arms of `arm` pixels.
fn star(fb: &mut Framebuffer, x: i32, y: i32, arm: i32) {
    fb.fill_rect(x - arm, y, 2 * arm + 1, 1, STAR_GOLD);
    fb.fill_rect(x, y - arm, 1, 2 * arm + 1, STAR_GOLD);
    let half = arm / 2;
    fb.fill_rect(x - half, y - 1, 2 * half + 1, 3, STAR_GOLD);
    fb.fill_rect(x - 1, y - half, 3, 2 * half + 1, STAR_GOLD);
    fb.fill_rect(x - 1, y - 1, 3, 3, STAR_WHITE);
}

/// Six stars that circle above the head and twinkle, `since_ms` after they began; they swell
/// at the start and shrink away at the end ([`STARS_MS`]). They circle in the upper part of
/// `bounds` and a star that would leave it is left out.
pub fn stars(fb: &mut Framebuffer, bounds: Rect, since_ms: u64) {
    stars_at(fb, bounds, None, since_ms);
}

/// The same around `head` (the top of the head on the screen, if the meta file gives it): the
/// orbit stays where it fits into `bounds`, so a head near the edge still has its stars.
pub fn stars_at(fb: &mut Framebuffer, bounds: Rect, head: Option<(i32, i32)>, since_ms: u64) {
    if since_ms >= STARS_MS {
        return;
    }
    let t = since_ms as i64;
    let (rx, ry) = (bounds.w * 2 / 5, bounds.h / 8 + 6);
    let fit = |v: i32, lo: i32, size: i32, margin: i32| v.clamp(lo + margin, (lo + size - margin).max(lo + margin));
    let (cx, cy) = match head {
        Some((hx, hy)) => (fit(hx, bounds.x, bounds.w, rx + 10), fit(hy, bounds.y, bounds.h, ry + 10)),
        None => (bounds.x + bounds.w / 2, bounds.y + bounds.h / 3),
    };
    // 0 to 1000: swelling in the first 300 ms, shrinking in the last 500 ms
    let grown = (t * 1000 / 300).min(1000).min(((STARS_MS as i64 - t) * 1000 / 500).max(0)) as i32;
    for k in 0..STAR_COUNT {
        let phase = k * 1000 / STAR_COUNT + t * 1000 / STAR_ORBIT_MS;
        let (x, y) = (cx + rx * wave(phase + 250) / 1000, cy + ry * wave(phase) / 1000);
        let twinkle = wave(t * 3 + k * 170) / 500; // -2 to 2
        let arm = 1 + 8 * grown / 1000 + twinkle * grown / 1000;
        if arm >= 2 && inside(bounds, x - arm, y - arm, 2 * arm + 1, 2 * arm + 1) {
            star(fb, x, y, arm);
        }
    }
}

// ---- the unwell look ----

const QUEASY_DARK: u16 = rgb565(84, 132, 56);
pub(crate) const QUEASY_LIGHT: u16 = rgb565(150, 206, 96);
const QUEASY_PERIOD_MS: u64 = 2000;
const QUEASY_GAP_MS: u64 = 650;

/// Three green bubbles that rise from the head of a creature that is not well and wobble a
/// little, at the top of `bounds` where the head is (`now_ms` is the animation clock).
pub fn unwell(fb: &mut Framebuffer, bounds: Rect, now_ms: u64) {
    unwell_at(fb, bounds, None, now_ms);
}

/// The same, rising from beside `head` (the top of the head on the screen, if the meta file gives it).
pub fn unwell_at(fb: &mut Framebuffer, bounds: Rect, head: Option<(i32, i32)>, now_ms: u64) {
    let (x0, y0) = match head {
        Some((hx, hy)) => (hx + 6, hy + 16),
        None => (bounds.x + bounds.w * 5 / 8, bounds.y + bounds.h * 2 / 5),
    };
    for k in 0..3u64 {
        let age = ((now_ms + k * QUEASY_GAP_MS) % QUEASY_PERIOD_MS) as i64;
        let x = x0 + 16 * k as i32 + 7 * wave(age * 1000 / 700 + k as i64 * 300) / 1000;
        let y = y0 - (age * 56 / 1000) as i32 - 10 * k as i32;
        let r = if age > 1500 { 4 } else { 6 };
        if inside(bounds, x - r - 1, y - r - 1, 2 * r + 3, 2 * r + 3) {
            fill_circle(fb, x, y, r + 1, QUEASY_DARK);
            fill_circle(fb, x, y, r, QUEASY_LIGHT);
        }
    }
}

// ---- what the main screen shows over the creature ----

/// The effects over the creature on the main screen, for the state `app` is in at `now_ms`:
/// crumbs while it eats, stars after a level-up, bubbles while it is unwell. All of them stay
/// inside the box the main screen redraws while the creature moves.
pub fn over_creature(fb: &mut Framebuffer, app: &App, g: &Game, now_ms: u64) {
    let bounds = app.creature_anim_box();
    let meta = app.creature_meta();
    let (pose, start) = app.pose(now_ms);
    if let (Pose::Eat, Some(eating)) = (pose, app.eating_for(now_ms)) {
        let mouth = meta.mouth_on_screen().unwrap_or_else(|| food_flight(g.stage != Stage::Baby, 1.0));
        crumbs_on(fb, mouth, bounds, meta.feet_on_screen().map(|f| f.1), eating);
    }
    if pose == Pose::Sick {
        unwell_at(fb, bounds, meta.head_on_screen(pose), now_ms);
    }
    if pose == Pose::Evolve {
        let body = meta.body_on_screen(bounds);
        evolve_flash(fb, bounds, (body.center_x(), body.y + body.h / 2), now_ms.saturating_sub(start));
    }
    if let Some(since) = app.stars_active(now_ms) {
        stars_at(fb, bounds, meta.head_on_screen(pose), since);
    }
}

// ---- where hearts and bubbles go ----

/// `r` moved the least that puts it wholly inside `bounds` (`bounds` itself corner if it is smaller).
pub fn keep_inside(r: Rect, bounds: Rect) -> Rect {
    let fit = |v: i32, lo: i32, room: i32, size: i32| if room >= size { v.clamp(lo, lo + room - size) } else { lo };
    Rect::new(fit(r.x, bounds.x, bounds.w, r.w), fit(r.y, bounds.y, bounds.h, r.h), r.w, r.h)
}

/// The heart that rises after a caress, `rise` pixels up: above the head if the meta file says
/// where it is, else where the placeholder creature wants it; always inside `bounds`, the box
/// that is redrawn while the creature moves.
pub fn heart_spot(meta: &CreatureMeta, pose: Pose, bounds: Rect, rise: i32) -> Rect {
    let (x, y) = meta.head_on_screen(pose).map_or((CREATURE.x + 160, CREATURE.y + 40), |(hx, hy)| (hx + 12, hy + 8 - ICON));
    keep_inside(Rect::new(x, y - rise, ICON, ICON), bounds)
}

/// The three places (top-left of the 48 px bubble) where the bubbles of the bath start: around the
/// body, from the ground up, as the meta file measured it; the placeholder's places without.
pub fn bubble_spots(meta: &CreatureMeta) -> [(i32, i32); 3] {
    if meta.body.is_none() && meta.feet.is_none() {
        return [(40, 120), (150, 90), (95, 40)].map(|(dx, dy)| (CREATURE.x + dx, CREATURE.y + dy));
    }
    let body = meta.body_on_screen(Rect::new(CREATURE.x + 60, CREATURE.y + 60, 120, 150));
    let ground = meta.feet_on_screen().map_or(body.y + body.h, |f| f.1);
    let height = (ground - body.y).max(ICON);
    // (share of the width, share of the height above the ground) of the middle of each bubble
    [(10, 25), (75, 55), (40, 90)].map(|(across, up)| (body.x + body.w * across / 100 - ICON / 2, ground - height * up / 100 - ICON / 2))
}

// ---- the flash of an evolution ----

/// When the second burst of the flash goes off.
pub const EVOLVE_SECOND_FLASH_MS: u64 = 600;

/// The flash of an evolution: two bursts of rays from `center`, the second 600 ms after the first,
/// as big as the room in `bounds` allows (none if there is hardly any). It is drawn over the
/// creature that dances in the slot `evolve` or, without it, `play`; the pictures need not hold a
/// flash of their own.
pub fn evolve_flash(fb: &mut Framebuffer, bounds: Rect, center: (i32, i32), since_ms: u64) {
    let (cx, cy) = center;
    let room = (cx - bounds.x).min(bounds.x + bounds.w - cx).min(cy - bounds.y).min(bounds.y + bounds.h - cy) - 4;
    if room < 20 {
        return;
    }
    for delay in [0, EVOLVE_SECOND_FLASH_MS] {
        if let Some(into) = since_ms.checked_sub(delay) {
            burst_within(fb, cx, cy, into, room - 3);
        }
    }
}

/// What the app remembers for the effects of the main screen.
#[derive(Debug, Clone, Copy, Default)]
pub struct Cheers {
    /// The stars shine until this time on the millisecond counter.
    pub stars_until: u64,
    /// The training game that runs gave a level; the stars wait for the murloc to come back.
    pub level_from_training: bool,
}

impl Cheers {
    /// The stars begin at `now_ms`.
    pub fn start_stars(&mut self, now_ms: u64) {
        self.stars_until = now_ms + STARS_MS;
    }

    /// How long the stars have been shining, while they do.
    pub fn stars_since(&self, now_ms: u64) -> Option<u64> {
        (now_ms < self.stars_until).then(|| STARS_MS - (self.stars_until - now_ms))
    }
}

// ---- the fight: shield, burst and shake ----

pub(crate) const SHIELD_EDGE: u16 = rgb565(150, 205, 255);
const SHIELD_RIM: u16 = rgb565(34, 62, 140);
const SHIELD_SIGN: u16 = rgb565(210, 232, 255);
pub(crate) const FLASH: u16 = rgb565(255, 255, 255);
pub(crate) const BURST_YELLOW: u16 = rgb565(255, 238, 150);
/// The shield grows in 180 ms, is struck at 250 ms (a flash of 200 ms) and shrinks away from
/// 1100 ms to the end of the blow at 1300 ms.
const SHIELD_GROW_MS: u64 = 180;
const SHIELD_STRUCK_MS: u64 = 250;
const SHIELD_FLASH_MS: u64 = 200;
const SHIELD_LEAVES_MS: u64 = 1100;
const SHIELD_END_MS: u64 = 1300;
const SHIELD_W: i32 = 72;
const SHIELD_H: i32 = 92;
/// The smallest shield worth drawing.
const SHIELD_MIN: i32 = 12;

/// Where the shield is for a fighter whose picture sits at `frame`: in front of the body, on the
/// side the enemy comes from.
pub fn shield_center(frame: Rect) -> (i32, i32) {
    (frame.x + frame.w * 69 / 100, frame.y + frame.h * 3 / 5)
}

/// A shield held up in front of the fighter, `into_ms` after the blow it takes began. It is only
/// an outline, so the fighter shows through; it flashes white, with a burst at its corner, when the blow lands.
pub fn shield(fb: &mut Framebuffer, frame: Rect, into_ms: u64) {
    shield_at(fb, shield_center(frame), (SHIELD_W, SHIELD_H), into_ms);
}

/// The same for a shield of the size `size` (width, height) around `center`, as the meta file of
/// the creature gives them (`shield`).
pub fn shield_at(fb: &mut Framebuffer, center: (i32, i32), size: (i32, i32), into_ms: u64) {
    if into_ms >= SHIELD_END_MS {
        return;
    }
    let grow = (into_ms.min(SHIELD_GROW_MS) * 1000 / SHIELD_GROW_MS) as i32;
    let leave = if into_ms > SHIELD_LEAVES_MS { ((SHIELD_END_MS - into_ms) * 1000 / (SHIELD_END_MS - SHIELD_LEAVES_MS)) as i32 } else { 1000 };
    let scale = grow.min(leave);
    let (w, h) = (size.0 * scale / 1000, size.1 * scale / 1000);
    if w < SHIELD_MIN || h < SHIELD_MIN {
        return;
    }
    let (cx, cy) = center;
    let top = cy - h / 2;
    let flashing = (SHIELD_STRUCK_MS..SHIELD_STRUCK_MS + SHIELD_FLASH_MS).contains(&into_ms);
    let edge = if flashing { FLASH } else { SHIELD_EDGE };
    // the straight sides for the upper 55 %, then a point at the bottom
    let straight = h * 55 / 100;
    let half = |row: i32| if row < straight { w / 2 } else { w / 2 * (h - row) / (h - straight) };
    fb.fill_rect(cx - w / 2 - 2, top - 1, w + 5, 1, SHIELD_RIM);
    for row in 0..h {
        let (hw, below) = (half(row), half(row + 1));
        let thick = (hw - below).max(1) + 3;
        let y = top + row;
        if row < 4 {
            fb.fill_rect(cx - hw - 1, y, 2 * hw + 3, 1, if row < 3 { edge } else { SHIELD_RIM });
        } else {
            // the dark rim outside, the light edge inside it, on both sides
            fb.fill_rect(cx - hw - 2, y, thick + 2, 1, SHIELD_RIM);
            fb.fill_rect(cx + hw - thick + 1, y, thick + 2, 1, SHIELD_RIM);
            fb.fill_rect(cx - hw - 1, y, thick, 1, edge);
            fb.fill_rect(cx + hw - thick + 2, y, thick, 1, edge);
        }
    }
    // a cross on it
    if scale > 700 {
        fb.fill_rect(cx - 1, top + h / 5, 3, h / 2, SHIELD_SIGN);
        fb.fill_rect(cx - w / 4, top + h / 4, w / 2, 3, SHIELD_SIGN);
    }
    if flashing {
        burst(fb, cx + w / 2, top + h / 5, into_ms - SHIELD_STRUCK_MS);
    }
}

/// How long the burst of a critical hit shows.
pub const BURST_MS: u64 = 300;

/// Rays that fly out from (`cx`, `cy`) in eight directions, `into_ms` after the hit: they grow for
/// 200 ms, then vanish.
pub fn burst(fb: &mut Framebuffer, cx: i32, cy: i32, into_ms: u64) {
    burst_within(fb, cx, cy, into_ms, i32::MAX);
}

/// The same, never reaching further than `limit` pixels from the center (at least 10).
pub fn burst_within(fb: &mut Framebuffer, cx: i32, cy: i32, into_ms: u64, limit: i32) {
    if into_ms >= BURST_MS {
        return;
    }
    let reach = (10 + (into_ms.min(200) * 58 / 200) as i32).min(limit.max(10));
    let thick = if into_ms < 200 { 5 } else { 3 };
    const DIRECTIONS: [(i32, i32); 8] = [(10, 0), (7, 7), (0, 10), (-7, 7), (-10, 0), (-7, -7), (0, -10), (7, -7)];
    for (dx, dy) in DIRECTIONS {
        // dots along the ray, from a third of the reach to all of it
        let mut d = reach / 3;
        while d <= reach {
            let (x, y) = (cx + dx * d / 10, cy + dy * d / 10);
            fb.fill_rect(x - thick / 2, y - thick / 2, thick, thick, BURST_YELLOW);
            d += 4;
        }
    }
    fill_circle(fb, cx, cy, 3 + reach / 6, FLASH);
}

/// How long a fighter shakes after a critical hit.
pub const SHAKE_MS: u64 = 400;

/// The sideways shift in pixels of a fighter hit critically, `into_ms` after the hit: left and
/// right, a little less each time (0 after [`SHAKE_MS`]).
pub fn shake(into_ms: u64) -> i32 {
    const STEPS: [i32; 10] = [6, -6, 5, -5, 4, -4, 3, -3, 1, -1];
    STEPS.get((into_ms / 40) as usize).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fb::{H, W};

    fn lit(now_ms: u64) -> usize {
        let mut fb = Framebuffer::new(false);
        sleep_z(&mut fb, now_ms);
        fb.pixels().iter().filter(|&&p| p != 0).count()
    }

    #[test]
    fn the_z_are_drawn_move_with_time_and_stay_in_their_area() {
        assert!(lit(0) > 100 && lit(1200) > 100);
        let (mut a, mut b) = (Framebuffer::new(false), Framebuffer::new(false));
        sleep_z(&mut a, 0);
        sleep_z(&mut b, 1200);
        assert!(a.pixels() != b.pixels(), "they move");
        // every lit pixel of every moment lies inside the area the host redraws
        for now in (0..Z_PERIOD_MS).step_by(100) {
            let mut fb = Framebuffer::new(false);
            sleep_z(&mut fb, now);
            for y in 0..H as i32 {
                for x in 0..W as i32 {
                    if fb.get(x, y) != 0 {
                        assert!(SLEEP_Z_AREA.contains(x, y), "({x}, {y}) at {now} ms");
                    }
                }
            }
        }
    }

    // ---- the effects added for the eating, the level-up, the unwell and the fight ----

    use crate::layout::PLAYER_FRAME;

    /// What the effect draws on a black picture, in the byte order asked for.
    fn drawn(swap: bool, effect: &dyn Fn(&mut Framebuffer)) -> Framebuffer<'static> {
        let mut fb = Framebuffer::new(swap);
        effect(&mut fb);
        fb
    }

    /// The lit pixels (native colors, see `Framebuffer::get`).
    fn points(fb: &Framebuffer) -> Vec<(i32, i32)> {
        fb.pixels().iter().enumerate().filter(|(_, &p)| p != 0).map(|(i, _)| ((i % W) as i32, (i / W) as i32)).collect()
    }

    fn count_of(fb: &Framebuffer, color: u16) -> usize {
        (0..H as i32).map(|y| (0..W as i32).filter(|&x| fb.get(x, y) == color).count()).sum()
    }

    fn lit_count(effect: &dyn Fn(&mut Framebuffer)) -> usize {
        points(&drawn(false, effect)).len()
    }

    /// Every pixel of every moment `0..until` (in steps of `step`) lies inside `area`.
    fn stays_inside(area: Rect, until: u64, step: u64, effect: &dyn Fn(&mut Framebuffer, u64)) {
        for t in (0..until).step_by(step as usize) {
            for (x, y) in points(&drawn(false, &|fb| effect(fb, t))) {
                assert!(area.contains(x, y), "({x}, {y}) at {t} ms lies outside {area:?}");
            }
        }
    }

    /// Both byte orders give the same pixels, and the same time gives the same picture twice.
    fn is_a_function_of_time_in_both_orders(until: u64, step: u64, effect: &dyn Fn(&mut Framebuffer, u64)) {
        for t in (0..until).step_by(step as usize) {
            let (a, b, c) = (drawn(false, &|fb| effect(fb, t)), drawn(true, &|fb| effect(fb, t)), drawn(false, &|fb| effect(fb, t)));
            assert!(a.pixels() == c.pixels(), "{t} ms: not the same twice");
            let same = points(&a).iter().all(|&(x, y)| a.get(x, y) == b.get(x, y)) && points(&b).len() == points(&a).len();
            assert!(same, "{t} ms: the byte orders differ");
        }
    }

    const BOX: Rect = Rect::new(143, 118, 201, 237);

    #[test]
    fn crumbs_wait_for_the_food_then_fall_from_the_mouth_and_move_with_time() {
        let mouth = (250, 270);
        let at = |eating: u64| lit_count(&|fb| crumbs(fb, mouth, BOX, eating));
        assert_eq!(at(0), 0);
        assert_eq!(at(CRUMBS_AFTER_MS - 1), 0, "nothing before the food has reached the mouth");
        assert!(at(CRUMBS_AFTER_MS + 100) > 0 && at(900) > 8 && at(1400) > 8, "crumbs while it eats");
        let (a, b) = (drawn(false, &|fb| crumbs(fb, mouth, BOX, 800)), drawn(false, &|fb| crumbs(fb, mouth, BOX, 1000)));
        assert!(a.pixels() != b.pixels(), "they fall");
        // they come out of the mouth and fall below it: the first crumbs are near it, later ones lower
        let early = points(&drawn(false, &|fb| crumbs(fb, mouth, BOX, CRUMBS_AFTER_MS + 40)));
        assert!(early.iter().all(|&(x, y)| (x - mouth.0).abs() < 12 && (y - mouth.1).abs() < 12), "{early:?}");
        let late = points(&drawn(false, &|fb| crumbs(fb, mouth, BOX, CRUMBS_AFTER_MS + 600)));
        assert!(late.iter().any(|&(_, y)| y > mouth.1 + 8), "they fall");
        is_a_function_of_time_in_both_orders(2400, 80, &|fb, t| crumbs(fb, mouth, BOX, t));
    }

    #[test]
    fn crumbs_stay_inside_their_box_wherever_the_mouth_is() {
        for mouth in [(250, 270), (150, 130), (340, 350), (10, 10), (460, 460), (250, 300)] {
            for bounds in [BOX, Rect::new(200, 240, 60, 50), Rect::new(0, 0, 40, 40)] {
                stays_inside(bounds, 3000, 40, &|fb, t| crumbs(fb, mouth, bounds, t));
            }
        }
    }

    #[test]
    fn stars_circle_swell_and_shrink_away_and_end() {
        let at = |t: u64| lit_count(&|fb| stars(fb, BOX, t));
        assert_eq!(at(STARS_MS), 0);
        assert_eq!(at(STARS_MS + 5000), 0, "over");
        assert!(at(700) > 60 && at(1400) > 60, "stars while they shine");
        assert!(at(60) < at(1000), "they swell at the start ({} then {})", at(60), at(1000));
        assert!(at(STARS_MS - 50) < at(1000), "and shrink away at the end");
        let (a, b) = (drawn(false, &|fb| stars(fb, BOX, 800)), drawn(false, &|fb| stars(fb, BOX, 1000)));
        assert!(a.pixels() != b.pixels(), "they circle");
        // gold in the picture, around the upper part of the box (the head)
        assert!(count_of(&a, STAR_GOLD) > 20);
        assert!(points(&a).iter().all(|&(_, y)| y < BOX.y + BOX.h * 2 / 3), "in the upper part of the creature");
        is_a_function_of_time_in_both_orders(STARS_MS + 200, 100, &|fb, t| stars(fb, BOX, t));
    }

    #[test]
    fn stars_stay_inside_their_box_whatever_its_size() {
        for bounds in [BOX, Rect::new(160, 150, 120, 150), Rect::new(0, 0, 50, 50), Rect::new(400, 400, 66, 66)] {
            stays_inside(bounds, STARS_MS, 40, &|fb, t| stars(fb, bounds, t));
        }
    }

    #[test]
    fn the_bubbles_of_an_unwell_one_rise_wobble_and_stay_inside_their_box() {
        assert!(lit_count(&|fb| unwell(fb, BOX, 0)) > 40);
        let (a, b) = (drawn(false, &|fb| unwell(fb, BOX, 0)), drawn(false, &|fb| unwell(fb, BOX, 500)));
        assert!(a.pixels() != b.pixels(), "they rise");
        assert!(count_of(&a, QUEASY_LIGHT) > 20, "green");
        is_a_function_of_time_in_both_orders(2400, 100, &|fb, t| unwell(fb, BOX, t));
        for bounds in [BOX, Rect::new(180, 160, 90, 90), Rect::new(0, 0, 30, 30)] {
            stays_inside(bounds, 4000, 50, &|fb, t| unwell(fb, bounds, t));
        }
    }

    #[test]
    fn the_stars_clock_runs_from_the_start_and_stops_at_the_end() {
        let mut c = Cheers::default();
        assert_eq!(c.stars_since(0), None, "never started");
        c.start_stars(5000);
        assert_eq!(c.stars_since(5000), Some(0));
        assert_eq!(c.stars_since(5700), Some(700));
        assert_eq!(c.stars_since(5000 + STARS_MS - 1), Some(STARS_MS - 1));
        assert_eq!(c.stars_since(5000 + STARS_MS), None);
    }

    #[test]
    fn the_shield_grows_flashes_when_struck_shrinks_away_and_stays_in_the_frame() {
        let at = |t: u64| lit_count(&|fb| shield(fb, PLAYER_FRAME, t));
        assert_eq!(at(SHIELD_END_MS), 0);
        assert!(at(0) < at(SHIELD_GROW_MS) && at(100) > 0, "it grows from the start ({} then {})", at(0), at(SHIELD_GROW_MS));
        assert!(at(600) > 300 && at(SHIELD_END_MS - 20) < at(600), "it shrinks away at the end");
        // the flash of the blow: white in the picture at 300 ms and not at 600 ms
        let (struck, calm) = (drawn(false, &|fb| shield(fb, PLAYER_FRAME, 300)), drawn(false, &|fb| shield(fb, PLAYER_FRAME, 600)));
        assert!(count_of(&struck, FLASH) > 30 && count_of(&calm, FLASH) == 0);
        assert!(count_of(&calm, SHIELD_EDGE) > 100, "the light edge of the shield");
        // it is only an outline: the middle is open, so the murloc shows through
        let (cx, cy) = shield_center(PLAYER_FRAME);
        assert_eq!(calm.get(cx + 12, cy), 0);
        stays_inside(PLAYER_FRAME.inflate(40), SHIELD_END_MS, 20, &|fb, t| shield(fb, PLAYER_FRAME, t));
        is_a_function_of_time_in_both_orders(SHIELD_END_MS, 100, &|fb, t| shield(fb, PLAYER_FRAME, t));
    }

    #[test]
    fn the_burst_flies_out_and_vanishes_and_the_shake_dies_down() {
        let at = |t: u64| lit_count(&|fb| burst(fb, 300, 150, t));
        assert!(at(0) > 20 && at(100) > at(0), "it grows ({} then {})", at(0), at(100));
        assert_eq!(at(BURST_MS), 0);
        let area = Rect::new(300 - 80, 150 - 80, 160, 160);
        stays_inside(area, BURST_MS, 10, &|fb, t| burst(fb, 300, 150, t));
        is_a_function_of_time_in_both_orders(BURST_MS, 50, &|fb, t| burst(fb, 300, 150, t));
        assert!(count_of(&drawn(false, &|fb| burst(fb, 300, 150, 100)), BURST_YELLOW) > 20);
        // the shake: sideways, never more than 6 pixels, changing the direction, over after SHAKE_MS
        assert!((0..SHAKE_MS).all(|t| shake(t).abs() <= 6 && shake(t) != 0));
        assert!(shake(0) > 0 && shake(40) < 0, "to and fro");
        assert!((SHAKE_MS..SHAKE_MS + 500).all(|t| shake(t) == 0));
    }

    #[test]
    fn the_wave_is_a_sine_in_permille() {
        assert_eq!(wave(0), 0);
        assert_eq!(wave(250), 1000);
        assert_eq!(wave(500), 0);
        assert_eq!(wave(750), -1000);
        assert_eq!(wave(1250), wave(250), "it repeats");
        assert_eq!(wave(-250), -1000, "and goes backwards");
    }
}
