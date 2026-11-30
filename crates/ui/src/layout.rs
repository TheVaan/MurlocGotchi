//! Where everything sits on the round 466 x 466 panel. Everything must stay inside the circle
//! (radius 233): the rows near the top and bottom are narrow, so they carry little.
use crate::fb::{H, W};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }

    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    /// Grown by `d` pixels on every side (for touch targets that are bigger than the picture).
    pub fn inflate(&self, d: i32) -> Rect {
        Rect::new(self.x - d, self.y - d, self.w + 2 * d, self.h + 2 * d)
    }

    pub fn center_x(&self) -> i32 {
        self.x + self.w / 2
    }
}

pub const CENTER_X: i32 = W as i32 / 2;
pub const ICON: i32 = 48;

/// The battery indicator, centered at the very top (body 46 px, then the contact of 4 px). The row
/// is narrow up here (about 120 px at its top edge), so it carries nothing else.
pub const BATTERY: Rect = Rect::new(208, 8, 50, 20);

/// What is redrawn while the indicator blinks.
pub const BATTERY_AREA: Rect = Rect::new(204, 4, 58, 28);

/// The four need icons at the top: food, joy, energy, hygiene.
pub fn need_icon(i: usize) -> Rect {
    Rect::new(122 + i as i32 * 58, 34, ICON, ICON)
}

/// The bar under a need icon.
pub fn need_bar(i: usize) -> Rect {
    let r = need_icon(i);
    Rect::new(r.x, r.y + ICON + 4, ICON, 8)
}

/// Stage and level line; touching it opens the menu.
pub const TITLE: Rect = Rect::new(130, 96, 206, 30);

/// The creature's frame (240 x 240); the frame is placed so its feet sit near y = 348.
pub const CREATURE: Rect = Rect::new(113, 128, 240, 240);

/// What is redrawn while the main screen animates: the union of everything the creature, the food
/// flying to its mouth, the hearts and the bubbles can cover (a test measures it on the placeholder
/// animations and checks the effects). A smaller area means less to draw and less to send to the
/// panel. Real creatures with other proportions need their own, checked the same way.
pub const CREATURE_ANIM: Rect = Rect::new(143, 118, 201, 237);

/// Where the food is while the creature eats it: its center, `progress` from 0 (beside the creature)
/// to 1 (at the mouth). The numbers follow the placeholder creature of `gen-assets` (its body, mouth
/// and ground line, in the 240 x 240 frame); a test checks that the end point is on the open mouth.
pub fn food_flight(adult: bool, progress: f32) -> (i32, i32) {
    let s = if adult { 1.0 } else { 0.78 };
    let body_w = 56.0 * s;
    let body_h = if adult { 66.0 } else { 58.0 } * s;
    let mouth_w = body_w * 0.46;
    let from = (120.0 + body_w + 30.0 * s, 218.0 - 30.0 * s);
    let to = (120.0 + mouth_w * 0.4, 218.0 - 12.0 * s - 1.0 - body_h * 0.92);
    let p = progress.clamp(0.0, 1.0);
    ((CREATURE.x as f32 + from.0 + (to.0 - from.0) * p) as i32, (CREATURE.y as f32 + from.1 + (to.1 - from.1) * p) as i32)
}

/// The food on its way to a mouth that the importer measured (`mouth` of the meta file, on the
/// screen): it comes in from the right and below, the way the creatures face. Without a measured
/// mouth [`food_flight`] flies to the placeholder's.
pub fn food_flight_to(mouth: Option<(i32, i32)>, adult: bool, progress: f32) -> (i32, i32) {
    let Some((mx, my)) = mouth else { return food_flight(adult, progress) };
    let from = (mx + 90, my + 45);
    let p = progress.clamp(0.0, 1.0);
    (from.0 + ((mx - from.0) as f32 * p) as i32, from.1 + ((my - from.1) as f32 * p) as i32)
}

/// Everything the flying food can cover, from beside the creature to the mouth, icon included.
pub fn food_flight_area(mouth: Option<(i32, i32)>, adult: bool) -> Rect {
    let (a, b) = (food_flight_to(mouth, adult, 0.0), food_flight_to(mouth, adult, 1.0));
    let (x0, y0) = (a.0.min(b.0) - ICON / 2, a.1.min(b.1) - ICON / 2);
    let (x1, y1) = (a.0.max(b.0) + ICON / 2, a.1.max(b.1) + ICON / 2);
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

/// Touch target for stroking: the body, not the whole frame.
pub const CREATURE_BODY: Rect = Rect::new(150, 170, 166, 170);

/// Poops lie on the ground, up to three.
pub const POOPS: [(i32, i32); 3] = [(58, 300), (344, 304), (204, 326)];
pub const POOP_SIZE: i32 = 64;

pub const EVOLVE_BUTTON: Rect = Rect::new(372, 186, ICON, ICON);

/// The sword that starts a fight, mirrored to the evolve button (left of the creature); it shows
/// while the murloc is up to a fight.
pub const FIGHT_BUTTON: Rect = Rect::new(46, 186, ICON, ICON);

/// The fight: the enemy at the top right and the murloc at the bottom left, each with a bar of hit
/// points, and the three choices (attack, defend, flee) in a row at the bottom. The frames are the
/// size of the pictures (160 x 160 for an enemy, 240 x 240 for the murloc); the corners of a frame
/// may lie outside the round panel, since pictures are transparent there.
pub const ENEMY_FRAME: Rect = Rect::new(232, 66, 160, 160);
pub const ENEMY_BAR: Rect = Rect::new(240, 232, 140, 10);
pub const PLAYER_FRAME: Rect = Rect::new(40, 108, 240, 240);
pub const PLAYER_BAR: Rect = Rect::new(60, 340, 140, 10);

/// The choices of the fight: attack, defend, flee. The row ends at y = 424, where the panel is
/// still 266 px wide.
pub fn fight_choice(i: usize) -> Rect {
    Rect::new(102 + i as i32 * 90, 380, 82, 44)
}

/// The hint about a refused action (too tired, asleep): a pill between the feet of the creature
/// and the four actions, so it does not cover the face.
pub const HINT: Rect = Rect::new(113, 350, 240, 30);

/// The four actions at the bottom: feed, play, bath, light.
pub fn action_icon(i: usize) -> Rect {
    Rect::new(116 + i as i32 * 62, 386, ICON, ICON)
}

/// The food picker: three foods and the treat.
pub fn food_icon(i: usize) -> Rect {
    Rect::new(107 + i as i32 * 68, 200, ICON, ICON)
}

/// Rows of the menu.
pub fn menu_row(i: usize) -> Rect {
    Rect::new(108, 140 + i as i32 * 66, 250, 54)
}

/// How many games the list of games has room for, besides its "back" row at the end.
pub const GAME_SLOTS: usize = 4;

/// Rows of the list of games: the games from the top, then "back". The title sits above them,
/// below the stage line of the main screen that shows dimmed behind the list. The rows are 44 px
/// high with 8 px between them, so four games and "back" fit; the last one ends at y = 424, where
/// the panel is still 266 px wide.
pub fn games_row(i: usize) -> Rect {
    Rect::new(108, 172 + i as i32 * 52, 250, 44)
}

/// Rows of the choice of a specialization: up to three, then "later" (so four at most).
pub fn specialize_row(i: usize) -> Rect {
    Rect::new(108, 150 + i as i32 * 58, 250, 50)
}

/// Rows of the settings: few and big, so they are easy to hit.
pub fn settings_row(i: usize) -> Rect {
    Rect::new(98, 78 + i as i32 * 80, 270, 72)
}

/// The left end of a settings row (a step down) and the right end (a step up).
pub fn row_left(r: Rect) -> Rect {
    Rect::new(r.x, r.y, 80, r.h)
}

pub fn row_right(r: Rect) -> Rect {
    Rect::new(r.x + r.w - 80, r.y, 80, r.h)
}

/// The two big buttons of the language choice at the first start.
pub const LANG_DE: Rect = Rect::new(103, 150, 260, 80);
pub const LANG_EN: Rect = Rect::new(103, 250, 260, 80);

/// The two big buttons of the "newer save" notice (and of its question), one above the other.
pub const NOTICE_TOP: Rect = Rect::new(83, 222, 300, 70);
pub const NOTICE_BOTTOM: Rect = Rect::new(83, 310, 300, 70);

/// The clock dialog: five fields (year, month, day, hour, minute), each with an arrow above and
/// below, a time zone line on top and the OK button.
pub const CLOCK_FIELDS: usize = 5;

pub fn clock_up(i: usize) -> Rect {
    Rect::new(58 + i as i32 * 70, 138, 64, 40)
}

pub fn clock_value(i: usize) -> Rect {
    Rect::new(58 + i as i32 * 70, 184, 64, 34)
}

pub fn clock_down(i: usize) -> Rect {
    Rect::new(58 + i as i32 * 70, 224, 64, 40)
}

pub const CLOCK_TZ_MINUS: Rect = Rect::new(116, 78, 64, 38);
pub const CLOCK_TZ_PLUS: Rect = Rect::new(286, 78, 64, 38);
pub const CLOCK_OK: Rect = Rect::new(173, 316, 120, 44);

/// Area selection.
pub const AREA_OK: Rect = Rect::new(173, 394, 120, 44);
pub const AREA_PREV: Rect = Rect::new(8, 170, 80, 120);
pub const AREA_NEXT: Rect = Rect::new(378, 170, 80, 120);

/// The whole panel.
pub const SCREEN: Rect = Rect::new(0, 0, W as i32, H as i32);

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the point lies inside the circular panel.
    fn on_panel(x: i32, y: i32) -> bool {
        let (dx, dy) = (x - 233, y - 233);
        dx * dx + dy * dy <= 233 * 233
    }

    fn corners(r: Rect) -> [(i32, i32); 4] {
        [(r.x, r.y), (r.x + r.w - 1, r.y), (r.x, r.y + r.h - 1), (r.x + r.w - 1, r.y + r.h - 1)]
    }

    #[test]
    fn everything_stays_inside_the_round_panel() {
        let mut rects = vec![BATTERY, BATTERY_AREA, TITLE, EVOLVE_BUTTON, AREA_OK, CLOCK_TZ_MINUS, CLOCK_TZ_PLUS, CLOCK_OK, LANG_DE, LANG_EN, NOTICE_TOP, NOTICE_BOTTOM];
        for i in 0..CLOCK_FIELDS {
            rects.extend([clock_up(i), clock_value(i), clock_down(i)]);
        }
        for i in 0..4 {
            rects.extend([need_icon(i), need_bar(i), action_icon(i), food_icon(i)]);
        }
        for i in 0..4 {
            rects.push(menu_row(i));
            rects.push(specialize_row(i));
        }
        for i in 0..=GAME_SLOTS {
            rects.push(games_row(i));
        }
        rects.extend([HINT, FIGHT_BUTTON, ENEMY_BAR, PLAYER_BAR, fight_choice(0), fight_choice(1), fight_choice(2)]);
        for i in 0..crate::app::SETTINGS_ROWS {
            rects.push(settings_row(i));
        }
        for r in rects {
            for (x, y) in corners(r) {
                assert!(on_panel(x, y), "{r:?} sticks out at ({x}, {y})");
            }
        }
        for (x, y) in POOPS {
            for (cx, cy) in [(x, y + POOP_SIZE), (x + POOP_SIZE, y + POOP_SIZE)] {
                assert!(on_panel(cx, cy), "poop at ({x}, {y})");
            }
        }
    }

    #[test]
    fn touch_targets_of_one_kind_do_not_overlap() {
        for i in 0..4 {
            for j in i + 1..4 {
                // (the need icons are only shown, not touched)
                for set in [action_icon, food_icon] {
                    let (a, b) = (set(i).inflate(6), set(j).inflate(6));
                    assert!(!a.contains(b.x, b.y) && !b.contains(a.x, a.y), "{i} and {j}");
                }
            }
        }
    }

    #[test]
    fn rows_do_not_overlap_and_have_end_zones() {
        for i in 0..crate::app::SETTINGS_ROWS - 1 {
            assert!(settings_row(i).y + settings_row(i).h <= settings_row(i + 1).y);
        }
        // big enough for a finger: every row at least 70 px high, the end zones 80 px wide
        assert!(settings_row(0).h >= 70 && row_left(settings_row(0)).w >= 80);
        const { assert!(LANG_DE.y + LANG_DE.h <= LANG_EN.y) };
        let r = settings_row(2);
        assert!(row_left(r).contains(r.x + 5, r.y + 5));
        assert!(row_right(r).contains(r.x + r.w - 5, r.y + 5));
        assert!(!row_left(r).contains(r.center_x(), r.y + 5));
    }

    #[test]
    fn the_list_of_games_has_four_rows_and_back_that_do_not_overlap_and_end_on_the_panel() {
        assert_eq!(GAME_SLOTS, 4);
        for i in 0..GAME_SLOTS {
            assert!(games_row(i).y + games_row(i).h <= games_row(i + 1).y, "row {i} touches the next");
        }
        let last = games_row(GAME_SLOTS);
        assert_eq!(last.y + last.h, 424);
        assert!(games_row(0).h >= 44, "big enough for a finger");
        // the title (scale 4, from y = 130) ends above the first row
        assert!(130 + 9 * 4 < games_row(0).y);
        // at its lower edge the panel is wide enough with some room to spare
        let half_width = (233.0f32 * 233.0 - ((last.y + last.h - 233) as f32).powi(2)).sqrt();
        assert!(half_width > (last.w / 2) as f32 + 5.0, "{half_width}");
    }

    #[test]
    fn rect_contains_and_inflate() {
        let r = Rect::new(10, 10, 20, 20);
        assert!(r.contains(10, 10) && r.contains(29, 29));
        assert!(!r.contains(30, 10) && !r.contains(9, 10));
        assert!(r.inflate(5).contains(5, 5));
    }
}
