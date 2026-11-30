use super::*;
use crate::app::{ClockEdit, HATCH_MS, SETTINGS_ROWS};
use crate::fb::{rgb565, H, W};
use crate::app::HINT_MS;
use crate::i18n::{area_name, tr, Key};
use crate::layout::*;
use murlocgotchi_core::values::{SKIN_COUNT, SKIN_POOL_ALL};
use murlocgotchi_core::{Area, Attribute, Game, Language, Needs, Settings, Specialization, Stage, Training, XorShift32};
use murlocgotchi_gen_assets::generate_all;
use murlocgotchi_hw_drivers::cst9217::Point;
use murlocgotchi_hw_drivers::gesture::Gesture;
use std::sync::OnceLock;

/// 2027-01-15 12:00 UTC, a day with room on both sides.
const T0: u64 = 1_800_000_000;

fn assets() -> &'static MemAssets {
    static A: OnceLock<MemAssets> = OnceLock::new();
    A.get_or_init(|| {
        let mut m = MemAssets::new();
        for a in generate_all() {
            m.insert(&a.path, a.bytes);
        }
        m
    })
}

fn tap_at(x: i32, y: i32) -> Gesture {
    Gesture::Tap(Point { x: x as u16, y: y as u16 })
}

fn tap_rect(r: Rect) -> Gesture {
    tap_at(r.x + r.w / 2, r.y + r.h / 2)
}

/// An app with a game that has been played in the first minutes, so the scene is `Main`.
struct Rig {
    app: App,
    rng: XorShift32,
    now_unix: u64,
    now_ms: u64,
}

impl Rig {
    fn new() -> Self {
        Rig { app: App::new(Settings::default()), rng: XorShift32::new(5), now_unix: T0, now_ms: 0 }
    }

    fn tap(&mut self, r: Rect) -> Vec<Event> {
        self.gesture(tap_rect(r))
    }

    fn gesture(&mut self, g: Gesture) -> Vec<Event> {
        self.app.handle(g, self.now_unix, self.now_ms, &mut self.rng)
    }

    /// Let `secs` of the clock and of the millisecond counter pass in one step.
    fn pass(&mut self, secs: u64) -> Vec<Event> {
        self.now_unix += secs;
        self.now_ms += secs * 1000;
        self.app.update(self.now_unix, self.now_ms, &mut self.rng)
    }

    fn game(&self) -> &Game {
        self.app.game.as_ref().unwrap()
    }

    fn game_mut(&mut self) -> &mut Game {
        self.app.game.as_mut().unwrap()
    }

    /// Let `ms` milliseconds pass in steps of 33 ms like the main loop of the firmware, moving the
    /// mini game on; `tap_fish` taps every fish the moment it shows. Returns what was asked of the host.
    fn run_fishing(&mut self, ms: u64, tap_fish: bool) -> Vec<Event> {
        let mut events = Vec::new();
        let end = self.now_ms + ms;
        while self.now_ms < end {
            self.now_ms += 33;
            events.extend(self.app.tick(self.now_ms, &mut self.rng));
            if tap_fish {
                if let Some(f) = self.app.fishing().and_then(|f| f.fish()).map(|f| f.icon_rect()) {
                    events.extend(self.tap(f));
                }
            }
        }
        events
    }

    /// The controller icon, then the fishing game in the list that opens.
    fn start_fishing(&mut self) {
        self.tap(action_icon(1));
        assert_eq!(self.app.scene(), Scene::Games);
        self.tap(games_row(MiniGame::Fishing.index()));
        assert_eq!(self.app.scene(), Scene::Fishing);
    }

    /// Play the mini game from the main screen: catch `fish` fish, then leave with a swipe down.
    fn play_fish(&mut self, fish: u32) {
        self.start_fishing();
        for _ in 0..600 {
            if self.app.fishing().is_none_or(|f| f.score() >= fish) {
                break;
            }
            self.run_fishing(33, true);
        }
        if self.app.scene() == Scene::Fishing {
            self.gesture(Gesture::SwipeDown);
        }
        assert_eq!(self.app.scene(), Scene::Main);
    }

    /// Choose the area `choice` and hatch the egg by tapping, then wait for the animation.
    fn start_hatched(choice: u8) -> Rig {
        let mut r = Rig::new();
        // Always skin 0, the one the tests' picture names (`spr/b0...`) and meta files are for.
        r.app.set_skin_pool(0b1);
        for _ in 0..choice {
            r.gesture(Gesture::SwipeLeft);
        }
        r.tap(AREA_OK);
        r.tap(CLOCK_OK);
        for _ in 0..3 {
            r.tap(SCREEN);
        }
        r.pass(2);
        assert_eq!(r.app.scene(), Scene::Main);
        r
    }

    fn render(&self, swap: bool) -> Framebuffer<'static> {
        let mut fb = Framebuffer::new(swap);
        Renderer::new().render(&self.app, &mut fb, assets(), self.now_unix, self.now_ms);
        fb
    }
}

fn has_sound(ev: &[Event], name: &str) -> bool {
    ev.iter().any(|e| matches!(e, Event::Sound(s) if *s == name))
}

// ---- the first start ----

#[test]
fn the_first_start_asks_for_the_area_and_swipes_move_through_the_six() {
    let mut r = Rig::new();
    assert_eq!(r.app.scene(), Scene::AreaSelect { choice: 0 });
    assert!(r.app.game.is_none());
    r.gesture(Gesture::SwipeLeft);
    assert_eq!(r.app.scene(), Scene::AreaSelect { choice: 1 });
    r.gesture(Gesture::SwipeRight);
    r.gesture(Gesture::SwipeRight);
    assert_eq!(r.app.scene(), Scene::AreaSelect { choice: 5 }, "wraps around");
    r.tap(AREA_NEXT);
    assert_eq!(r.app.scene(), Scene::AreaSelect { choice: 0 });
    r.tap(AREA_PREV);
    assert_eq!(r.app.scene(), Scene::AreaSelect { choice: 5 });
}

#[test]
fn confirming_the_area_starts_the_game_with_an_egg_in_that_area() {
    let mut r = Rig::new();
    r.gesture(Gesture::SwipeLeft);
    r.gesture(Gesture::SwipeLeft);
    r.gesture(Gesture::SwipeLeft);
    r.tap_at(10, 10); // outside the button: nothing happens
    assert!(r.app.game.is_none());
    let ev = r.tap(AREA_OK);
    // the game starts with a dialog to set the clock, then the egg shows
    assert_eq!(r.app.scene(), Scene::SetClock { first: true });
    assert_eq!(r.game().area, Area::Durotar);
    assert_eq!(r.game().last_unix, T0);
    assert!(ev.contains(&Event::Save));
    r.tap(CLOCK_OK);
    assert_eq!(r.app.scene(), Scene::Egg);
}

impl Rig {
    fn tap_at(&mut self, x: i32, y: i32) -> Vec<Event> {
        self.gesture(tap_at(x, y))
    }
}

#[test]
fn three_taps_hatch_the_egg_and_the_animation_ends_in_the_main_screen() {
    let mut r = Rig::new();
    r.tap(AREA_OK);
    r.tap(CLOCK_OK);
    assert!(has_sound(&r.tap(SCREEN), "tap"));
    assert!(has_sound(&r.tap(SCREEN), "tap"));
    assert_eq!(r.game().egg_taps, 2);
    let ev = r.tap(SCREEN);
    assert!(has_sound(&ev, "hatch") && ev.contains(&Event::Save));
    assert!(matches!(r.app.scene(), Scene::Hatch { .. }));
    assert_eq!(r.game().stage, Stage::Baby);
    // Touches are ignored while it hatches.
    r.tap(SCREEN);
    assert!(matches!(r.app.scene(), Scene::Hatch { .. }));
    r.now_ms += HATCH_MS + 1;
    r.app.update(r.now_unix, r.now_ms, &mut r.rng);
    assert_eq!(r.app.scene(), Scene::Main);
}

#[test]
fn an_egg_left_alone_hatches_by_itself_after_three_minutes() {
    let mut r = Rig::new();
    r.tap(AREA_OK);
    r.tap(CLOCK_OK);
    r.pass(120);
    assert_eq!(r.app.scene(), Scene::Egg);
    let ev = r.pass(60);
    assert!(matches!(r.app.scene(), Scene::Hatch { .. }));
    assert!(has_sound(&ev, "hatch"));
}

// ---- the main screen ----

#[test]
fn a_day_without_care_leaves_a_hungry_dirty_unwell_murloc() {
    let mut r = Rig::start_hatched(0);
    for _ in 0..24 * 12 {
        r.pass(300);
    }
    let g = r.game();
    assert!(g.needs.lowest() < 30, "{:?}", g.needs);
    assert!(g.poops > 0);
    // a whole day of neglect: care mistakes by the hour, so it is not only sad but unwell
    assert!(g.is_sick(), "{} mistakes", g.care_mistakes);
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Sick);
}

#[test]
fn feeding_through_the_picker_raises_food_and_shows_the_eating_animation() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs.food = 30;
    r.game_mut().favorite_food = 1;
    r.tap(action_icon(0));
    assert_eq!(r.app.scene(), Scene::Feed);
    let ev = r.tap(food_icon(0)); // not the favourite
    assert_eq!(r.app.scene(), Scene::Main);
    assert_eq!(r.game().needs.food, 55);
    assert!(has_sound(&ev, "feed"));
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Eat);
    assert_eq!(r.app.pose(r.now_ms + 5000).0, Pose::Idle);

    r.game_mut().needs.food = 30;
    r.tap(action_icon(0));
    let ev = r.tap(food_icon(1)); // the favourite
    assert_eq!(r.game().needs.food, 65);
    assert!(has_sound(&ev, "favorite"));
    assert!(r.app.heart_active(r.now_ms).is_some());

    r.game_mut().needs.food = 30;
    r.tap(action_icon(0));
    let ev = r.tap(food_icon(3)); // the treat
    assert!(has_sound(&ev, "candy"));
    assert_eq!(r.game().weight, 12);
}

#[test]
fn a_full_murloc_refuses_food_and_the_picker_closes() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs.food = 100;
    r.tap(action_icon(0));
    let ev = r.tap(food_icon(0));
    assert!(has_sound(&ev, "error"));
    assert_eq!(r.app.scene(), Scene::Main);
    assert_eq!(r.game().needs.food, 100);
}

#[test]
fn tapping_beside_the_foods_or_swiping_closes_the_picker_without_feeding() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs.food = 30;
    r.tap(action_icon(0));
    r.tap_at(30, 300);
    assert_eq!(r.app.scene(), Scene::Main);
    r.tap(action_icon(0));
    r.gesture(Gesture::SwipeDown);
    assert_eq!(r.app.scene(), Scene::Main);
    assert_eq!(r.game().needs.food, 30);
}

#[test]
fn the_bath_clears_the_poops_and_shows_bubbles() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().poops = 3;
    r.game_mut().needs.hygiene = 20;
    let ev = r.tap(action_icon(2));
    assert!(has_sound(&ev, "clean"));
    assert_eq!((r.game().poops, r.game().needs.hygiene), (0, 100));
    assert!(r.app.bubbles_active(r.now_ms));
}

#[test]
fn the_controller_opens_the_list_of_games_and_the_fishing_game_in_it_starts_and_gives_nothing_before_it_ends() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 80, joy: 40, energy: 80, hygiene: 80 };
    let ev = r.tap(action_icon(1));
    assert!(has_sound(&ev, "menu"));
    assert_eq!(r.app.scene(), Scene::Games);
    assert!(r.app.fishing().is_none(), "choosing the game comes first");
    let ev = r.tap(games_row(MiniGame::Fishing.index()));
    assert!(has_sound(&ev, "menu"));
    assert_eq!(r.app.scene(), Scene::Fishing);
    assert_eq!(r.game().needs, Needs { food: 80, joy: 40, energy: 80, hygiene: 80 });
    assert!(r.app.fishing().is_some_and(|f| f.score() == 0));
}

#[test]
fn a_tap_that_catches_a_fish_scores_and_a_tap_beside_it_does_nothing() {
    let mut r = Rig::start_hatched(0);
    r.start_fishing();
    r.run_fishing(1500, false);
    let f = r.app.fishing().and_then(|f| f.fish()).map(|f| f.icon_rect()).expect("a fish should be in the air");
    let ev = r.gesture(tap_at(f.x + f.w / 2 + 150, f.y + f.h / 2));
    assert!(ev.is_empty() && r.app.fishing().unwrap().score() == 0);
    let ev = r.tap(f);
    assert!(has_sound(&ev, "play"));
    assert_eq!(r.app.fishing().unwrap().score(), 1);
}

#[test]
fn swiping_down_leaves_the_game_and_what_was_caught_counts() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 80, joy: 40, energy: 80, hygiene: 80 };
    r.start_fishing();
    while r.app.fishing().is_some_and(|f| f.score() < 5) {
        r.run_fishing(33, true);
    }
    let ev = r.gesture(Gesture::SwipeDown);
    assert_eq!(r.app.scene(), Scene::Main);
    assert!(has_sound(&ev, "favorite") && ev.contains(&Event::Save));
    // 5 fish: joy +4, energy -10, food -4; agility trains by 5
    assert_eq!(r.game().needs, Needs { food: 76, joy: 44, energy: 55, hygiene: 80 });
    assert_eq!(r.game().training[Attribute::Agility.index()], 5);
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Play);
    assert!(r.app.heart_active(r.now_ms).is_some(), "5 fish earn a heart");
}

#[test]
fn leaving_at_once_still_gives_the_costs_of_the_game_and_no_training() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 80, joy: 40, energy: 80, hygiene: 80 };
    r.start_fishing();
    r.gesture(Gesture::SwipeDown);
    assert_eq!(r.game().needs, Needs { food: 76, joy: 44, energy: 55, hygiene: 80 });
    assert_eq!(r.game().training, [0; 5]);
    assert!(r.app.heart_active(r.now_ms).is_none());
}

#[test]
fn a_game_that_runs_to_its_end_pays_once_and_shows_the_results_first() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 100, joy: 0, energy: 100, hygiene: 100 };
    r.start_fishing();
    let events = r.run_fishing(20_100, true);
    assert!(r.app.fishing().is_some_and(|f| f.is_over()), "the clock should have ended it");
    assert_eq!(r.app.scene(), Scene::Fishing, "the results show");
    let saves = events.iter().filter(|e| **e == Event::Save).count();
    assert_eq!(saves, 1, "the result is given once");
    let score = r.app.fishing().unwrap().score();
    assert!(score >= 16, "tapping every fish should reach the cap: {score}");
    assert_eq!(r.game().needs.joy, 4, "a game gives 4 joy");
    assert_eq!(r.game().training[Attribute::Agility.index()], 18, "the most one game trains");
    let after = r.game().needs;
    // a tap right away is the one that caught the last fish: it does not skip the results
    r.tap(SCREEN);
    assert_eq!(r.app.scene(), Scene::Fishing);
    r.run_fishing(1000, false);
    r.tap(SCREEN);
    assert_eq!(r.app.scene(), Scene::Main);
    assert_eq!(r.game().needs, after, "nothing more is given when leaving");
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Play);
}

#[test]
fn the_results_go_away_by_themselves() {
    let mut r = Rig::start_hatched(0);
    r.start_fishing();
    r.run_fishing(40_000, false);
    assert_eq!(r.app.scene(), Scene::Main);
}

#[test]
fn three_fish_that_get_away_end_the_game_with_a_sad_sound_each() {
    let mut r = Rig::start_hatched(0);
    r.start_fishing();
    let ev = r.run_fishing(8_000, false);
    assert_eq!(ev.iter().filter(|e| matches!(e, Event::Sound("sad"))).count(), 3);
    let f = r.app.fishing().unwrap();
    assert!(f.is_over() && f.score() == 0 && f.misses() == 3);
}

#[test]
fn the_fishing_game_ends_when_the_murloc_is_put_to_bed_by_the_night() {
    let mut r = Rig::start_hatched(0);
    r.start_fishing();
    r.game_mut().sleeping = true;
    r.pass(1);
    assert_eq!(r.app.scene(), Scene::Main);
    assert!(r.app.fishing().is_none());
}

/// The firmware draws only the small area around the fish while the game runs. What is on the
/// "panel" must be exactly what a full drawing gives, through a whole game.
#[test]
fn drawing_only_the_fishing_area_gives_the_same_picture_as_drawing_everything() {
    let mut r = Rig::start_hatched(1);
    r.start_fishing();
    let mut panel = Framebuffer::new(true);
    let mut renderer = Renderer::new();
    let mut last_sig = None;
    let (mut partial, mut full, mut catches) = (0, 0, 0);
    for step in 0..900u64 {
        r.now_ms += 33;
        r.app.tick(r.now_ms, &mut r.rng);
        // catch every third fish
        if step % 3 == 0 {
            if let Some(f) = r.app.fishing().and_then(|f| f.fish()).map(|f| f.icon_rect()) {
                r.tap(f);
                catches += 1;
            }
        }
        if r.app.scene() != Scene::Fishing {
            break;
        }
        let sig = r.app.visual_signature(r.now_unix);
        if last_sig != Some(sig) {
            panel.set_clip(None);
            renderer.render(&r.app, &mut panel, assets(), r.now_unix, r.now_ms);
            last_sig = Some(sig);
            full += 1;
            r.app.mark_drawn();
        } else if let Some(a) = r.app.animated_area(r.now_ms) {
            panel.set_clip(Some((a.x, a.y, a.w, a.h)));
            renderer.render(&r.app, &mut panel, assets(), r.now_unix, r.now_ms);
            panel.set_clip(None);
            r.app.mark_drawn();
            partial += 1;
        }
        let mut reference = Framebuffer::new(true);
        Renderer::new().render(&r.app, &mut reference, assets(), r.now_unix, r.now_ms);
        assert!(panel.pixels() == reference.pixels(), "step {step}: the panel differs from a full drawing");
    }
    assert!(partial > 300 && full >= 2 && catches > 3, "{partial} partial, {full} full, {catches} catches");
}

#[test]
fn the_fishing_area_stays_small_and_the_game_asks_for_a_fast_redraw() {
    let mut r = Rig::start_hatched(0);
    assert_eq!(r.app.animation_interval_ms(), 100);
    r.start_fishing();
    assert_eq!(r.app.animation_interval_ms(), 33);
    r.app.mark_drawn();
    let (mut total, mut frames, mut drawn) = (0, 0, 0);
    for _ in 0..300 {
        r.run_fishing(33, false);
        frames += 1;
        if let Some(a) = r.app.animated_area(r.now_ms) {
            total += a.w * a.h;
            drawn += 1;
        }
        r.app.mark_drawn();
    }
    // on average a small part of the panel (the fish, now and then the score and the bar):
    // that is what lets the board draw and send it thirty times a second
    let average = total / frames;
    assert!(drawn > 100 && average < 466 * 466 / 6, "{drawn} of {frames} frames drawn, {average} px on average");
    r.run_fishing(20_000, false);
    assert_eq!(r.app.animation_interval_ms(), 100, "back to the main screen");
}

#[test]
fn the_light_puts_the_murloc_to_bed_and_wakes_it_and_a_sleeper_refuses_play() {
    let mut r = Rig::start_hatched(0);
    let ev = r.tap(action_icon(3));
    assert!(r.game().sleeping && has_sound(&ev, "sleep"));
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Sleep);
    let ev = r.tap(action_icon(1));
    assert!(has_sound(&ev, "error"));
    let ev = r.tap(action_icon(3));
    assert!(!r.game().sleeping && has_sound(&ev, "wake"));
}

#[test]
fn stroking_the_creature_gives_joy_and_a_heart_but_not_while_it_sleeps() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs.joy = 50;
    let ev = r.tap(CREATURE_BODY);
    assert!(has_sound(&ev, "caress"));
    assert_eq!(r.game().needs.joy, 55);
    assert!(r.app.heart_active(r.now_ms).is_some());
    r.game_mut().sleeping = true;
    let ev = r.tap(CREATURE_BODY);
    assert!(has_sound(&ev, "error"));
    assert_eq!(r.game().needs.joy, 55);
}

#[test]
fn the_evolve_button_works_only_when_it_is_offered() {
    let mut r = Rig::start_hatched(0);
    r.tap(EVOLVE_BUTTON); // not offered: this is no button
    assert_eq!(r.game().stage, Stage::Baby);
    r.game_mut().xp = 5 * 100;
    r.game_mut().needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
    assert!(r.game().evolution_offered());
    let ev = r.tap(EVOLVE_BUTTON);
    assert_eq!(r.game().stage, Stage::Murloc);
    assert!(has_sound(&ev, "evolve") && ev.contains(&Event::Save));
}

// ---- menu and settings ----

#[test]
fn the_title_and_a_swipe_up_open_the_menu_and_its_rows_work() {
    let mut r = Rig::start_hatched(0);
    r.tap(TITLE);
    assert_eq!(r.app.scene(), Scene::Menu);
    r.tap(menu_row(3)); // close
    assert_eq!(r.app.scene(), Scene::Main);

    r.gesture(Gesture::SwipeUp);
    assert_eq!(r.app.scene(), Scene::Menu);
    r.tap(menu_row(0));
    assert_eq!(r.app.scene(), Scene::SetClock { first: false });
    r.gesture(Gesture::SwipeDown); // leave without setting
    assert_eq!(r.app.scene(), Scene::Main);

    r.tap(TITLE);
    r.tap(menu_row(1));
    assert_eq!(r.app.scene(), Scene::Settings);
    r.gesture(Gesture::SwipeDown);
    assert_eq!(r.app.scene(), Scene::Main);

    r.tap(TITLE);
    r.tap_at(20, 300); // outside the rows closes the menu
    assert_eq!(r.app.scene(), Scene::Main);
}

fn open_settings(r: &mut Rig) {
    r.tap(TITLE);
    r.tap(menu_row(1));
    assert_eq!(r.app.scene(), Scene::Settings);
}

#[test]
fn the_language_is_chosen_once_at_the_first_start_and_not_in_the_settings() {
    for (button, language) in [(LANG_DE, Language::De), (LANG_EN, Language::En)] {
        let mut r = Rig::new();
        r.app = App::first_start(Settings { language: Language::De, ..Settings::default() });
        assert_eq!(r.app.scene(), Scene::LanguageSelect);
        // a swipe or a tap beside the buttons does nothing
        r.gesture(Gesture::SwipeLeft);
        r.tap(Rect::new(5, 5, 10, 10));
        assert_eq!(r.app.scene(), Scene::LanguageSelect);
        r.tap(button);
        assert_eq!(r.app.language(), language);
        assert_eq!(r.app.scene(), Scene::AreaSelect { choice: 0 }, "the area comes next");
    }
    // later there is no way to change it: no row of the settings has a language
    let mut r = Rig::start_hatched(0);
    open_settings(&mut r);
    let before = r.app.language();
    for i in 0..SETTINGS_ROWS - 1 {
        r.tap(settings_row(i));
        r.tap(row_left(settings_row(i)));
        assert_eq!(r.app.language(), before, "row {i}");
    }
}

#[test]
fn neither_the_area_nor_the_time_zone_can_be_changed_in_the_settings() {
    let mut r = Rig::start_hatched(2);
    open_settings(&mut r);
    let (area, zone) = (r.game().area, r.game().tz_offset_min);
    for i in 0..SETTINGS_ROWS - 1 {
        r.tap(row_right(settings_row(i)));
        r.tap(row_left(settings_row(i)));
        assert_eq!(r.game().area, area, "row {i}");
        assert_eq!(r.game().tz_offset_min, zone, "row {i}");
    }
    assert_eq!(SETTINGS_ROWS, 4, "brightness, volume, sound, back");
}

#[test]
fn the_first_screen_draws_both_languages_and_stays_in_the_circle() {
    let mut r = Rig::new();
    r.app = App::first_start(Settings::default());
    let fb = r.render(true);
    // both buttons are drawn: their edge color is on the edge of each
    for b in [LANG_DE, LANG_EN] {
        assert_eq!(fb.get(b.x + b.w / 2, b.y), rgb565(120, 140, 205), "{b:?}");
    }
}

#[test]
fn brightness_and_volume_step_stay_in_range_and_report_the_new_value() {
    let mut r = Rig::start_hatched(0);
    open_settings(&mut r);
    let ev = r.tap(row_right(settings_row(0)));
    // the default is 82 %: one step up is 90 %
    assert!(ev.contains(&Event::BrightnessChanged(Settings::brightness_from_percent(90))));
    for _ in 0..40 {
        r.tap(row_right(settings_row(0)));
    }
    assert_eq!(r.app.settings.brightness, 255);
    assert_eq!(Settings::brightness_percent(r.app.settings.brightness), 100);
    let mut seen = Vec::new();
    for _ in 0..40 {
        r.tap(row_left(settings_row(0)));
        let p = Settings::brightness_percent(r.app.settings.brightness);
        if seen.last() != Some(&p) {
            seen.push(p);
        }
    }
    assert_eq!(seen, [90, 80, 70, 60, 50, 40, 30, 20, 10, 0], "steps of ten down to 0 %");
    assert!(r.app.settings.brightness > 0, "0 % is not black, the screen can still be found");

    let ev = r.tap(row_left(settings_row(1)));
    assert!(ev.contains(&Event::VolumeChanged(60)));
    for _ in 0..20 {
        r.tap(row_left(settings_row(1)));
    }
    assert_eq!(r.app.settings.volume, 0);
    for _ in 0..20 {
        r.tap(row_right(settings_row(1)));
    }
    assert_eq!(r.app.settings.volume, 100);
}

#[test]
fn the_sound_can_be_switched_off_and_on() {
    let mut r = Rig::start_hatched(0);
    open_settings(&mut r);
    r.tap(settings_row(2));
    assert!(!r.app.settings.sound_on);
    r.tap(settings_row(2));
    assert!(r.app.settings.sound_on);
}

#[test]
fn the_back_row_returns_to_the_game() {
    let mut r = Rig::start_hatched(0);
    open_settings(&mut r);
    let ev = r.tap(settings_row(SETTINGS_ROWS - 1));
    assert_eq!(r.app.scene(), Scene::Main);
    assert!(ev.is_empty());
}

// ---- drawing ----

fn first_pixel_differs(a: &Framebuffer, b: &Framebuffer) -> bool {
    a.to_rgb() != b.to_rgb()
}

#[test]
fn every_screen_draws_something_with_the_real_assets_and_with_none() {
    let none = MemAssets::new();
    let mut rig = Rig::new();
    let mut scenes: Vec<(&str, Framebuffer, Framebuffer)> = Vec::new();
    let mut shoot = |name: &'static str, rig: &Rig| {
        let with = rig.render(false);
        let mut without = Framebuffer::new(false);
        Renderer::new().render(&rig.app, &mut without, &none, rig.now_unix, rig.now_ms);
        scenes.push((name, with, without));
    };
    shoot("area", &rig);
    rig.tap(AREA_OK);
    shoot("clock", &rig);
    rig.tap(CLOCK_OK);
    shoot("egg", &rig);
    for _ in 0..3 {
        rig.tap(SCREEN);
    }
    shoot("hatch", &rig);
    rig.pass(2);
    rig.game_mut().poops = 2;
    shoot("main", &rig);
    rig.tap(action_icon(0));
    shoot("feed", &rig);
    rig.tap(SCREEN);
    rig.tap(TITLE);
    shoot("menu", &rig);
    rig.tap(menu_row(1));
    shoot("settings", &rig);
    for (name, with, without) in &scenes {
        for (what, fb) in [("with assets", with), ("without assets", without)] {
            let lit = fb.pixels().iter().filter(|&&p| p != 0).count();
            assert!(lit > W * H / 3, "{name} {what}: only {lit} pixels drawn");
        }
        assert!(first_pixel_differs(with, without), "{name}: the assets change nothing");
    }
    // every screen looks different from the others
    for i in 0..scenes.len() {
        for j in i + 1..scenes.len() {
            assert!(first_pixel_differs(&scenes[i].1, &scenes[j].1), "{} and {}", scenes[i].0, scenes[j].0);
        }
    }
}

#[test]
fn the_picture_is_the_same_in_both_byte_orders() {
    let rig = Rig::start_hatched(2);
    assert_eq!(rig.render(false).to_rgb(), rig.render(true).to_rgb());
}

#[test]
fn need_bars_show_the_value_in_green_yellow_or_red() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 90, joy: 45, energy: 10, hygiene: 100 };
    let fb = r.render(false);
    let color = |i: usize| {
        let b = need_bar(i);
        fb.get(b.x + 2, b.y + 3)
    };
    assert_eq!(color(0), rgb565(90, 200, 100));
    assert_eq!(color(1), rgb565(240, 200, 60));
    assert_eq!(color(2), rgb565(230, 70, 60));
    // the end of a half-full bar is empty
    let b = need_bar(1);
    assert_eq!(fb.get(b.x + b.w - 3, b.y + 3), rgb565(30, 34, 50));
}

#[test]
fn a_low_need_blinks_its_icon() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs.food = 10;
    r.now_ms = 0;
    let on = r.render(false);
    r.now_ms = 350;
    let off = r.render(false);
    let icon = need_icon(0);
    let region = |fb: &Framebuffer| (0..ICON).map(|dx| fb.get(icon.x + dx, icon.y + 24)).collect::<Vec<_>>();
    assert_ne!(region(&on), region(&off));
}

#[test]
fn night_and_sleep_darken_the_background() {
    let day = Rig::start_hatched(0);
    let mut night = Rig::start_hatched(0);
    night.game_mut().sleeping = true;
    let pixel = |r: &Rig| r.render(false).get(20, 120);
    assert_ne!(pixel(&day), pixel(&night));
}

#[test]
fn the_language_changes_the_picture() {
    let mut r = Rig::start_hatched(0);
    let de = r.render(false);
    r.app.settings.language = Language::En;
    let en = r.render(false);
    assert!(first_pixel_differs(&de, &en));
}

#[test]
fn area_names_exist_in_both_languages_and_contain_no_game_names() {
    for lang in [Language::De, Language::En] {
        for i in 0..6 {
            let n = area_name(lang, i);
            assert!(!n.is_empty());
            let l = n.to_lowercase();
            assert!(!l.contains("elwynn") && !l.contains("durotar") && !l.contains("teldrassil") && !l.contains("tirisfal") && !l.contains("mulgore") && !l.contains("morogh"));
        }
    }
}

#[test]
fn the_time_zone_is_written_as_hours_and_minutes() {
    assert_eq!(render::format_offset(0), "+0:00");
    assert_eq!(render::format_offset(330), "+5:30");
    assert_eq!(render::format_offset(-720), "-12:00");
    assert_eq!(render::format_offset(-15), "-0:15");
}

// ---- a whole playthrough ----

/// Plays the game through the touch screen for a day, caring the way a player would, and checks
/// that it stays healthy and evolves.
#[test]
fn four_days_of_good_care_through_the_touch_screen_keep_the_murloc_well_and_evolve_it() {
    let mut r = Rig::new();
    r.gesture(Gesture::SwipeLeft);
    r.gesture(Gesture::SwipeLeft);
    r.tap(AREA_OK);
    r.tap(CLOCK_OK);
    for _ in 0..3 {
        r.tap(SCREEN);
    }
    r.pass(2);
    assert_eq!(r.app.scene(), Scene::Main);

    let mut evolved_at = None;
    for step in 0..110 * 12 {
        let before = (r.game().needs, r.game().sleeping, r.game().poops, r.game().weight);
        r.pass(300); // five minutes
        assert_eq!(r.game().care_mistakes, 0, "step {step}: before {before:?}, after {:?}", r.game().needs);
        if r.app.scene() != Scene::Main {
            continue;
        }
        // A player looks after the murloc first, then puts it to bed when it is tired, and looks
        // after it again right after waking it.
        if r.game().sleeping {
            if r.game().needs.energy < 95 {
                continue;
            }
            r.tap(action_icon(3)); // wake up
        }
        if r.game().poops > 0 || r.game().needs.hygiene < 60 {
            r.tap(action_icon(2));
        }
        for k in 0..3 {
            if r.game().needs.food <= 70 {
                r.tap(action_icon(0));
                r.tap(food_icon((step + k) % 3));
            }
        }
        // (a training game costs up to 25 energy and a need of 10 or less is a care mistake)
        if r.game().needs.energy < 60 {
            r.tap(action_icon(3)); // to bed
            continue;
        }
        // joy comes from stroking the murloc (a game gives only 4 and costs 25 energy)
        if r.game().needs.joy < 70 {
            r.tap(CREATURE_BODY);
            r.tap(CREATURE_BODY);
            if r.game().needs.energy >= 70 {
                r.play_fish(5);
            }
        }
        if r.game().evolution_offered() {
            r.tap(EVOLVE_BUTTON);
            evolved_at = Some(step);
        }
    }
    let g = r.game();
    assert_eq!(g.care_mistakes, 0, "needs: {:?}", g.needs);
    assert_eq!(g.stage, Stage::Murloc, "level {}", g.level());
    assert!(evolved_at.is_some());
    assert!(g.streak >= 1 && g.bond > 0);
    // and the screen still draws
    assert!(r.render(false).pixels().iter().any(|&p| p != 0));
}

// ---- the clock dialog ----

#[test]
fn the_clock_dialog_shows_the_local_time_and_sets_the_clock() {
    let mut r = Rig::new();
    r.tap(AREA_OK);
    assert_eq!(r.app.scene(), Scene::SetClock { first: true });
    // it starts with the current time (2027-01-15 08:00 UTC, zone +0)
    assert_eq!((r.app.clock.value(0), r.app.clock.value(1), r.app.clock.value(2)), (2027, 1, 15));
    assert_eq!((r.app.clock.value(3), r.app.clock.value(4)), (8, 0));
    // a zone of +2 h, then 10:30 on 3 March 2028 as seen on the player's watch
    r.tap(CLOCK_TZ_PLUS);
    r.tap(CLOCK_TZ_PLUS);
    r.tap(clock_up(0)); // 2028
    for _ in 0..2 {
        r.tap(clock_up(1)); // March
    }
    for _ in 0..12 {
        r.tap(clock_down(2)); // day 15 -> 3
    }
    for _ in 0..2 {
        r.tap(clock_up(3)); // 10
    }
    for _ in 0..30 {
        r.tap(clock_up(4)); // :30
    }
    let ev = r.tap(CLOCK_OK);
    let want_utc = murlocgotchi_hw_drivers::pcf85063::DateTime { year: 2028, month: 3, day: 3, weekday: 0, hour: 8, minute: 30, second: 0 }.to_unix();
    assert!(ev.contains(&Event::ClockSet(want_utc)), "{ev:?}");
    assert_eq!(r.game().tz_offset_min, 120);
    assert_eq!(r.game().last_unix, want_utc, "the game does not age by the jump");
    assert_eq!(r.app.scene(), Scene::Egg);
}

#[test]
fn clock_fields_wrap_and_the_day_stays_valid() {
    use murlocgotchi_hw_drivers::pcf85063::DateTime;
    let mut c = ClockEdit::new(DateTime { year: 2028, month: 1, day: 31, weekday: 0, hour: 23, minute: 59, second: 0 }.to_unix(), 0);
    c.step(4, 1);
    assert_eq!(c.value(4), 0, "59 wraps to 0");
    c.step(3, 1);
    assert_eq!(c.value(3), 0, "23 wraps to 0");
    c.step(1, 1); // February: 31 -> 29 (2028 is a leap year)
    assert_eq!((c.value(1), c.value(2)), (2, 29));
    c.step(0, 1); // 2029: not a leap year
    assert_eq!((c.value(0), c.value(2)), (2029, 28));
    c.step(2, 1);
    assert_eq!(c.value(2), 1, "day 28 wraps to 1 in a 28-day month");
    for _ in 0..100 {
        c.step(0, -1);
    }
    assert_eq!(c.value(0), 2025, "the year stops at 2025");
    for _ in 0..100 {
        c.step(0, 1);
    }
    assert_eq!(c.value(0), 2099);
    c.step_zone(-1);
    c.step_zone(-1);
    assert_eq!(c.tz_min, -120);
    for _ in 0..30 {
        c.step_zone(1);
    }
    assert_eq!(c.tz_min, 840);
}

#[test]
fn the_time_zone_in_the_dialog_keeps_the_typed_local_time() {
    let mut c = ClockEdit::new(T0, 0);
    let before = c.local;
    c.step_zone(1);
    assert_eq!(c.local, before);
    assert_eq!(c.utc_unix(), before.to_unix() - 3600);
}

// ---- drawing only what moves ----

/// Plays a lot of different moments and, like the firmware, redraws the whole screen when the
/// signature changes and otherwise only the animated area. What is on the "panel" must always
/// be exactly what a full drawing gives.
#[test]
fn drawing_only_the_animated_area_gives_the_same_picture_as_drawing_everything() {
    let mut r = Rig::start_hatched(1);
    let mut panel = Framebuffer::new(true);
    let mut renderer = Renderer::new();
    let mut last_sig = None;
    let mut partial = 0;
    let mut full = 0;
    // when the panel was drawn last: a screen that stands still (a list, a dialog) shows the
    // picture of that time, also when the animation underneath it would have moved on
    let mut shown_ms = 0;
    for step in 0..400u64 {
        // a mix of things happening
        match step % 23 {
            3 => {
                r.tap(action_icon(1));
            }
            7 => {
                r.tap(CREATURE_BODY);
            }
            11 => {
                r.tap(action_icon(0));
                r.tap(food_icon((step % 3) as usize));
            }
            13 => {
                r.tap(action_icon(2));
            }
            17 => {
                r.tap(action_icon(3));
            }
            19 => {
                r.tap(TITLE);
            }
            20 => {
                r.gesture(Gesture::SwipeDown);
            }
            _ => {}
        }
        // the battery runs down, blinking at the end, and is gone at the end of the test
        match step {
            60 => r.app.set_battery(Some(Battery { percent: 4, charging: false })),
            200 => r.app.set_battery(Some(Battery { percent: 18, charging: true })),
            300 => r.app.set_battery(None),
            _ => {}
        }
        if step == 150 {
            let g = r.game_mut();
            g.xp = 5 * 100;
            g.needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
        }
        let ev = r.pass(if step % 7 == 0 { 600 } else { 3 });
        let _ = ev;
        r.now_ms += 250; // animations keep running between the clock ticks
        r.app.tick(r.now_ms, &mut r.rng);

        let sig = r.app.visual_signature(r.now_unix);
        if last_sig != Some(sig) {
            panel.set_clip(None);
            renderer.render(&r.app, &mut panel, assets(), r.now_unix, r.now_ms);
            last_sig = Some(sig);
            full += 1;
            shown_ms = r.now_ms;
            r.app.mark_drawn();
        } else if let Some((x, y, w, h)) = r.app.animated_area(r.now_ms).map(|a| (a.x, a.y, a.w, a.h)) {
            panel.set_clip(Some((x, y, w, h)));
            renderer.render(&r.app, &mut panel, assets(), r.now_unix, r.now_ms);
            panel.set_clip(None);
            r.app.mark_drawn();
            shown_ms = r.now_ms;
            partial += 1;
        }
        let mut reference = Framebuffer::new(true);
        Renderer::new().render(&r.app, &mut reference, assets(), r.now_unix, shown_ms);
        assert!(panel.pixels() == reference.pixels(), "step {step}: the panel differs from a full drawing (scene {:?})", r.app.scene());
    }
    assert!(partial > 50 && full > 20, "the test should exercise both paths ({partial} partial, {full} full)");
}

#[test]
fn a_standing_screen_has_no_animated_area_and_a_moving_one_has() {
    let mut r = Rig::new();
    assert!(r.app.animated_area(0).is_none(), "area selection stands still");
    r.tap(AREA_OK);
    assert!(r.app.animated_area(0).is_none(), "so does the clock dialog");
    r.tap(CLOCK_OK);
    assert!(r.app.animated_area(0).is_some(), "the egg wobbles");
    for _ in 0..3 {
        r.tap(SCREEN);
    }
    r.pass(2);
    let area = r.app.animated_area(0).unwrap();
    assert!(area.contains(233, 250), "the creature is in it");
    r.tap(TITLE);
    assert!(r.app.animated_area(0).is_none(), "a menu stands still");
}

#[test]
fn the_signature_changes_with_what_is_visible_and_not_with_time_alone() {
    let mut r = Rig::start_hatched(0);
    let s0 = r.app.visual_signature(r.now_unix);
    r.now_ms += 5000; // only animation time passes
    assert_eq!(r.app.visual_signature(r.now_unix), s0);
    r.game_mut().needs.food -= 1;
    assert_ne!(r.app.visual_signature(r.now_unix), s0);
    let s1 = r.app.visual_signature(r.now_unix);
    r.app.settings.language = Language::En;
    assert_ne!(r.app.visual_signature(r.now_unix), s1);
}

#[test]
fn everything_that_is_preloaded_exists_among_the_generated_files() {
    let a = assets();
    let mut games = vec![Game::new(T0, Area::ALL[2])]; // an egg
    for (stage, skin) in [(Stage::Baby, 0), (Stage::Baby, 1), (Stage::Murloc, 0), (Stage::Murloc, 1)] {
        let mut g = Game::new(T0, Area::ALL[5]);
        g.stage = stage;
        g.skin = skin;
        games.push(g);
    }
    for g in &games {
        let paths = preload_paths(Some(g), a);
        for p in &paths {
            // a meta file is optional: the placeholders have none
            assert!(p.ends_with(".mgm") || a.get(p).is_some(), "{p} is preloaded but not generated ({:?}, skin {})", g.stage, g.skin);
        }
        assert!(paths.iter().any(|p| p.starts_with("bg/a") && p.ends_with("d.mgi")));
        assert!(paths.iter().any(|p| p.starts_with("bg/a") && p.ends_with("n.mgi")));
    }
    assert!(preload_paths(None, a).iter().all(|p| a.get(p).is_some()));
}

#[test]
fn a_cache_in_front_of_the_files_draws_the_same_picture() {
    struct Mem(&'static MemAssets);
    impl FileSource for Mem {
        fn load(&mut self, path: &str) -> Option<Vec<u8>> {
            self.0.get(path).map(|b| b.to_vec())
        }
    }
    let r = Rig::start_hatched(1);
    let cached = CachedAssets::new(Mem(assets()), 3 * 1024 * 1024);
    cached.prefetch(preload_paths(Some(r.game()), assets()).iter().map(String::as_str));
    let draw = |a: &dyn Assets| {
        let mut fb_buf = vec![0u16; W * H];
        let mut fb = Framebuffer::over(&mut fb_buf, false);
        Renderer::new().render(&r.app, &mut fb, a, r.now_unix, r.now_ms);
        drop(fb);
        fb_buf
    };
    assert!(draw(&cached) == draw(assets()), "the cache changed the picture");
    assert!(cached.stats().hits > 0 && cached.stats().loads > 0);
}

#[test]
fn the_food_ends_up_at_the_open_mouth_and_the_chosen_food_is_the_one_drawn() {
    // the end point of the flight lies on the dark inside of the open mouth, for both stages
    for (adult, file) in [(false, "spr/b0eat.mgi"), (true, "spr/a0eat.mgi")] {
        let bytes = assets().get(file).unwrap();
        let img = murlocgotchi_assets_format::image::Image::parse(bytes.as_slice()).unwrap();
        let (mut px, mut al) = (vec![0u16; 240 * 240], vec![0u8; 240 * 240]);
        img.decode_frame(3, &mut px, &mut al).unwrap(); // the frame with the mouth wide open
        let (x, y) = food_flight(adult, 1.0);
        let (sx, sy) = ((x - CREATURE.x) as usize, (y - CREATURE.y) as usize);
        assert!(al[sy * 240 + sx] > 200 && px[sy * 240 + sx] == rgb565(70, 25, 40), "adult {adult}: ({sx}, {sy}) is not on the mouth");
    }
    // eating different food draws different pictures (and the same food the same one)
    let eat_picture = |food: usize| {
        let mut r = Rig::start_hatched(0);
        r.tap(action_icon(0)); // open the food picker
        r.tap(food_icon(food));
        assert_eq!(r.app.eating(r.now_ms), Some(food as u8));
        let mut fb_buf = vec![0u16; W * H];
        let mut fb = Framebuffer::over(&mut fb_buf, false);
        // two frames into the animation the food is on its way
        Renderer::new().render(&r.app, &mut fb, assets(), r.now_unix, r.now_ms + 250);
        drop(fb);
        fb_buf
    };
    assert!(eat_picture(0) != eat_picture(2));
    assert!(eat_picture(1) == eat_picture(1));
}

#[test]
fn the_animated_area_covers_every_pixel_the_creature_and_its_effects_can_touch() {
    let a = assets();
    let inside = |x: i32, y: i32| CREATURE_ANIM.contains(x, y);
    // every visible pixel of every frame of every animation
    for stage in ['b', 'a'] {
        for skin in 0..2 {
            for anim in ["idle", "eat", "play", "sleep", "sad", "stun", "evolve"] {
                // (only a grown-up has the evolve animation)
                let Some(bytes) = a.get(&format!("spr/{stage}{skin}{anim}.mgi")) else {
                    assert!(anim == "evolve" && stage == 'b');
                    continue;
                };
                let img = murlocgotchi_assets_format::image::Image::parse(bytes.as_slice()).unwrap();
                let (mut px, mut al) = (vec![0u16; 240 * 240], vec![0u8; 240 * 240]);
                for f in 0..img.frames() {
                    img.decode_frame(f, &mut px, &mut al).unwrap();
                    for (i, &v) in al.iter().enumerate() {
                        let (x, y) = (CREATURE.x + (i % 240) as i32, CREATURE.y + (i / 240) as i32);
                        assert!(v == 0 || inside(x, y), "{stage}{skin}{anim} frame {f}: ({x}, {y}) is outside the animated area");
                    }
                }
            }
        }
    }
    // the effects: the food on its way (both stages), the rising heart, the bubbles
    let corners = |r: Rect| [(r.x, r.y), (r.x + r.w - 1, r.y + r.h - 1)];
    let mut effects = Vec::new();
    for adult in [false, true] {
        for step in 0..=5 {
            let (x, y) = food_flight(adult, step as f32 * 0.2);
            effects.push(Rect::new(x - ICON / 2, y - ICON / 2, ICON, ICON));
        }
    }
    for rise in 0..=50 {
        effects.push(Rect::new(CREATURE.x + 160, CREATURE.y + 40 - rise, ICON, ICON));
    }
    for (dx, dy) in [(40, 120), (150, 90), (95, 40)] {
        for lift in [0, 29] {
            effects.push(Rect::new(CREATURE.x + dx, CREATURE.y + dy - lift, ICON, ICON));
        }
    }
    for r in effects {
        for (x, y) in corners(r) {
            assert!(inside(x, y), "an effect at ({}, {}, {}x{}) reaches outside the animated area", r.x, r.y, r.w, r.h);
        }
    }
}


// ---- the saved game of a newer version ----

/// An app at the start with a save of a newer version, the language chosen.
fn newer_save_rig(language_button: Rect) -> Rig {
    let mut r = Rig::new();
    r.app = App::newer_save_start(Settings::default());
    assert_eq!(r.app.scene(), Scene::LanguageSelect, "the language is asked first");
    r.tap(language_button);
    r
}

#[test]
fn a_save_of_a_newer_version_shows_a_notice_after_the_language_choice() {
    let r = newer_save_rig(LANG_EN);
    assert_eq!(r.app.language(), Language::En);
    assert_eq!(r.app.scene(), Scene::NewerSave { confirm: false });
    assert!(r.app.game.is_none());
    // a normal first start goes to the area choice as before
    let mut r = Rig::new();
    r.app = App::first_start(Settings::default());
    r.tap(LANG_DE);
    assert_eq!(r.app.scene(), Scene::AreaSelect { choice: 0 });
}

#[test]
fn playing_without_saving_starts_a_new_game_and_does_not_erase_anything() {
    let mut r = newer_save_rig(LANG_DE);
    let ev = r.tap(NOTICE_TOP);
    assert_eq!(r.app.scene(), Scene::AreaSelect { choice: 0 });
    assert!(!ev.contains(&Event::EraseSave), "{ev:?}");
    // the game goes on as a new one
    r.tap(AREA_OK);
    assert!(r.app.game.is_some());
}

#[test]
fn erasing_asks_first_and_cancelling_leaves_everything_as_it_was() {
    let mut r = newer_save_rig(LANG_DE);
    let ev = r.tap(NOTICE_BOTTOM);
    assert_eq!(r.app.scene(), Scene::NewerSave { confirm: true });
    assert!(!ev.contains(&Event::EraseSave), "{ev:?}");
    // the question has "cancel" where the erase button was
    let ev = r.tap(NOTICE_BOTTOM);
    assert_eq!(r.app.scene(), Scene::NewerSave { confirm: false });
    assert!(!ev.contains(&Event::EraseSave), "{ev:?}");
    // a tap beside the buttons and a swipe change nothing, on either screen
    for confirm in [false, true] {
        let mut ev = r.tap(Rect::new(20, 230, 20, 20));
        ev.extend(r.gesture(Gesture::SwipeLeft));
        ev.extend(r.gesture(Gesture::SwipeUp));
        assert!(ev.is_empty(), "{ev:?}");
        assert_eq!(r.app.scene(), Scene::NewerSave { confirm });
        r.tap(NOTICE_BOTTOM);
    }
}

#[test]
fn the_yes_of_the_question_erases_once_and_starts_a_new_game() {
    let mut r = newer_save_rig(LANG_EN);
    r.tap(NOTICE_BOTTOM);
    let ev = r.tap(NOTICE_TOP);
    assert_eq!(ev.iter().filter(|e| **e == Event::EraseSave).count(), 1, "{ev:?}");
    assert_eq!(r.app.scene(), Scene::AreaSelect { choice: 0 });
    // from here on it is a normal new game that saves
    let ev = r.tap(AREA_OK);
    assert!(ev.contains(&Event::Save), "{ev:?}");
    assert!(!ev.contains(&Event::EraseSave), "{ev:?}");
}

#[test]
fn the_notice_and_the_question_draw_in_both_languages_with_a_red_erase_button() {
    for button in [LANG_DE, LANG_EN] {
        let mut r = newer_save_rig(button);
        let edge = |fb: &Framebuffer, b: Rect| fb.get(b.x + b.w / 2, b.y);
        let fb = r.render(true);
        assert_eq!(edge(&fb, NOTICE_TOP), rgb565(120, 140, 205), "the play button is a normal one");
        assert_eq!(edge(&fb, NOTICE_BOTTOM), rgb565(220, 110, 110), "the erase button is red");
        r.tap(NOTICE_BOTTOM);
        let fb = r.render(true);
        assert_eq!(edge(&fb, NOTICE_TOP), rgb565(220, 110, 110), "the yes of the question is red");
        assert_eq!(edge(&fb, NOTICE_BOTTOM), rgb565(120, 140, 205), "cancel is a normal button");
    }
}

// An older or damaged save: the same choice as for a newer one, never replaced silently.

fn unreadable_save_rig(language_button: Rect) -> Rig {
    let mut r = Rig::new();
    r.app = App::unreadable_save_start(Settings::default());
    r.tap(language_button);
    r
}

#[test]
fn an_older_or_damaged_save_shows_the_notice_and_erases_only_on_the_yes_of_the_question() {
    let mut r = unreadable_save_rig(LANG_EN);
    assert_eq!(r.app.scene(), Scene::NewerSave { confirm: false });
    assert!(r.app.save_is_unreadable());
    // the question, then cancel: nothing is erased
    let mut ev = r.tap(NOTICE_BOTTOM);
    ev.extend(r.tap(NOTICE_BOTTOM));
    assert!(!ev.contains(&Event::EraseSave), "{ev:?}");
    // play without saving: a new game, the flag is gone, nothing erased
    let ev = r.tap(NOTICE_TOP);
    assert!(!ev.contains(&Event::EraseSave), "{ev:?}");
    assert!(!r.app.save_is_unreadable());
    assert_eq!(r.app.scene(), Scene::AreaSelect { choice: 0 });
    // the yes of the question erases once
    let mut r = unreadable_save_rig(LANG_DE);
    r.tap(NOTICE_BOTTOM);
    let ev = r.tap(NOTICE_TOP);
    assert_eq!(ev.iter().filter(|e| **e == Event::EraseSave).count(), 1, "{ev:?}");
}

#[test]
fn the_notice_for_an_older_save_has_its_own_wording_in_both_languages() {
    for button in [LANG_DE, LANG_EN] {
        let newer = newer_save_rig(button).render(true);
        let older = unreadable_save_rig(button).render(true);
        assert_ne!(newer.pixels(), older.pixels(), "the text must differ");
        // the buttons are the same
        let edge = |fb: &Framebuffer, b: Rect| fb.get(b.x + b.w / 2, b.y);
        assert_eq!(edge(&older, NOTICE_TOP), rgb565(120, 140, 205));
        assert_eq!(edge(&older, NOTICE_BOTTOM), rgb565(220, 110, 110));
    }
}

#[test]
fn a_normal_new_game_start_does_not_show_a_notice() {
    let mut r = Rig::new();
    r.app = App::first_start(Settings::default());
    r.tap(LANG_EN);
    assert!(!r.app.save_is_unreadable());
    assert_eq!(r.app.scene(), Scene::AreaSelect { choice: 0 });
}

#[test]
fn the_two_screens_of_the_notice_look_different_to_the_host() {
    let mut r = newer_save_rig(LANG_DE);
    let first = r.app.visual_signature(T0);
    r.tap(NOTICE_BOTTOM);
    assert_ne!(r.app.visual_signature(T0), first, "the host must redraw for the question");
}

#[test]
fn the_battery_shows_at_the_top_of_the_main_screen_and_the_egg_in_its_color() {
    let mut r = Rig::new();
    r.tap(AREA_OK);
    r.tap(CLOCK_OK);
    assert_eq!(r.app.scene(), Scene::Egg);
    let probe = |r: &Rig| r.render(false).get(BATTERY.x + 4, BATTERY.y + BATTERY.h / 2);
    for percent in [100u8, 15, 7] {
        let b = Battery { percent, charging: false };
        r.app.set_battery(Some(b));
        assert_eq!(probe(&r), b.color(), "egg, {percent} %");
    }
    let mut r = Rig::start_hatched(0);
    for percent in [100u8, 21, 20, 11, 10, 6] {
        let b = Battery { percent, charging: false };
        r.app.set_battery(Some(b));
        assert_eq!(probe(&r), b.color(), "main screen, {percent} %");
    }
    // without a battery (running from USB only) nothing is drawn there
    r.app.set_battery(None);
    let bg = probe(&r);
    r.app.set_battery(Some(Battery { percent: 100, charging: false }));
    assert_ne!(probe(&r), bg);
}

#[test]
fn a_nearly_empty_battery_blinks_and_the_others_stand_still() {
    let mut r = Rig::start_hatched(0);
    let area_without = r.app.animated_area(0).unwrap();
    r.app.set_battery(Some(Battery { percent: 30, charging: false }));
    assert_eq!(r.app.animated_area(0), Some(area_without), "a healthy battery adds no redraw area");
    r.app.set_battery(Some(Battery { percent: 5, charging: false }));
    let area = r.app.animated_area(0).unwrap();
    assert!(area.contains(BATTERY.x, BATTERY.y) && area.contains(BATTERY.x + BATTERY.w - 1, BATTERY.y + BATTERY.h - 1), "the blinking battery is redrawn");
    let on = r.render(false).get(BATTERY.x + 4, BATTERY.y + BATTERY.h / 2);
    r.now_ms += 500;
    let off = r.render(false).get(BATTERY.x + 4, BATTERY.y + BATTERY.h / 2);
    assert_ne!(on, off, "it is drawn in one half period and not in the other");
}

#[test]
fn a_new_battery_reading_redraws_the_screen() {
    let mut r = Rig::start_hatched(0);
    let s0 = r.app.visual_signature(r.now_unix);
    r.app.set_battery(Some(Battery { percent: 80, charging: false }));
    let s1 = r.app.visual_signature(r.now_unix);
    assert_ne!(s0, s1);
    r.app.set_battery(Some(Battery { percent: 79, charging: false }));
    assert_ne!(r.app.visual_signature(r.now_unix), s1);
    r.app.set_battery(Some(Battery { percent: 79, charging: true }));
    assert_ne!(r.app.visual_signature(r.now_unix), s1);
}

#[test]
fn the_list_of_games_closes_with_back_a_tap_beside_it_or_a_swipe_and_starts_nothing() {
    for close in [Some(games_row(MiniGame::ALL.len())), Some(SCREEN), None] {
        let mut r = Rig::start_hatched(0);
        r.tap(action_icon(1));
        assert_eq!(r.app.scene(), Scene::Games);
        let ev = match close {
            Some(rect) => r.tap(Rect::new(rect.x, if rect == SCREEN { 2 } else { rect.y }, rect.w.min(20), rect.h.min(20))),
            None => r.gesture(Gesture::SwipeDown),
        };
        assert_eq!(r.app.scene(), Scene::Main, "{close:?}");
        assert!(r.app.session().is_none() && !has_sound(&ev, "error"), "{close:?}");
    }
}

#[test]
fn a_murloc_that_cannot_play_does_not_open_the_list_and_one_that_went_to_bed_in_it_does_not_start() {
    let mut r = Rig::start_hatched(0);
    r.tap(action_icon(3)); // light off: asleep
    let ev = r.tap(action_icon(1));
    assert!(has_sound(&ev, "error") && r.app.scene() == Scene::Main);

    let mut r = Rig::start_hatched(0);
    r.tap(action_icon(1));
    assert_eq!(r.app.scene(), Scene::Games);
    r.game_mut().sleeping = true;
    let ev = r.tap(games_row(0));
    assert!(has_sound(&ev, "error"), "no game for a sleeper");
    assert!(r.app.fishing().is_none() && r.app.scene() == Scene::Main);
}

/// A murloc below the energy a game needs.
fn tired_rig() -> Rig {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 90, joy: 90, energy: 10, hygiene: 90 };
    assert_eq!(r.game().can_play(), Err(murlocgotchi_core::ActionError::TooTired));
    r
}

#[test]
fn a_game_refused_for_too_little_energy_shows_a_hint_that_goes_after_its_time() {
    let mut r = tired_rig();
    assert_eq!(r.app.hint(r.now_ms), None, "no hint before anything is refused");
    let ev = r.tap(action_icon(1));
    assert!(has_sound(&ev, "error"), "the error sound stays");
    assert_eq!(r.app.scene(), Scene::Main);
    assert_eq!(r.app.hint(r.now_ms), Some(Key::HintTooTired));
    let start = r.now_ms;
    assert_eq!(r.app.hint(start + HINT_MS - 1), Some(Key::HintTooTired), "still there just before its time is up");
    assert_eq!(r.app.hint(start + HINT_MS), None, "gone when its time is up");
    const { assert!(HINT_MS >= 1500 && HINT_MS <= 2000) };
    // the text is written for both languages and not empty
    for lang in [Language::De, Language::En] {
        assert!(!tr(lang, Key::HintTooTired).is_empty() && !tr(lang, Key::HintAsleep).is_empty());
    }
    assert_ne!(tr(Language::De, Key::HintTooTired), tr(Language::En, Key::HintTooTired));
    // a second refusal starts the time again
    r.pass(1);
    r.tap(action_icon(1));
    assert_eq!(r.app.hint(r.now_ms + HINT_MS - 1), Some(Key::HintTooTired));
    assert_eq!(r.app.hint(start + HINT_MS), Some(Key::HintTooTired), "the old end does not cut the new hint short");
}

#[test]
fn a_game_refused_in_the_list_because_the_murloc_tired_meanwhile_brings_the_hint_to_the_main_screen() {
    let mut r = Rig::start_hatched(0);
    r.tap(action_icon(1));
    assert_eq!(r.app.scene(), Scene::Games);
    r.game_mut().needs.energy = 5;
    let ev = r.tap(games_row(0));
    assert!(has_sound(&ev, "error"));
    assert_eq!((r.app.scene(), r.app.hint(r.now_ms)), (Scene::Main, Some(Key::HintTooTired)));
}

#[test]
fn a_sleeper_gets_its_own_hint_and_an_accepted_game_none() {
    let mut r = Rig::start_hatched(0);
    r.tap(action_icon(3)); // light off: asleep
    assert!(r.game().sleeping);
    let ev = r.tap(action_icon(1));
    assert!(has_sound(&ev, "error"));
    assert_eq!(r.app.hint(r.now_ms), Some(Key::HintAsleep));

    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
    r.tap(action_icon(1));
    assert_eq!(r.app.scene(), Scene::Games);
    r.tap(games_row(MiniGame::Fishing.index()));
    assert_eq!(r.app.scene(), Scene::Fishing);
    assert_eq!(r.app.hint(r.now_ms), None, "nothing was refused");
}

#[test]
fn the_fight_button_is_only_there_for_a_murloc_that_may_fight_so_a_fight_is_never_refused() {
    let mut r = tired_rig();
    assert!(r.game().can_fight().is_err());
    let ev = r.tap(FIGHT_BUTTON);
    assert!(r.app.hint(r.now_ms).is_none() && r.app.scene() == Scene::Main && !has_sound(&ev, "menu"));
}

#[test]
fn the_hint_is_drawn_only_while_it_shows_and_the_redraw_area_covers_it_and_its_removal() {
    let mut r = tired_rig();
    let before = r.render(false);
    r.tap(action_icon(1));
    let shown = r.render(false);
    assert!(before.pixels() != shown.pixels(), "the hint changes the picture");
    // the pixels of the pill are the only difference
    let changed = |a: &Framebuffer, b: &Framebuffer| -> Vec<(i32, i32)> {
        (0..H as i32).flat_map(|y| (0..W as i32).map(move |x| (x, y))).filter(|&(x, y)| a.get(x, y) != b.get(x, y)).collect()
    };
    for (x, y) in changed(&before, &shown) {
        assert!(HINT.contains(x, y), "({x}, {y}) is outside the hint");
    }
    // the hint stays out of the face of the creature
    const { assert!(HINT.y >= CREATURE_ANIM.y + CREATURE_ANIM.h - 8, "below the creature") };
    // the redraw area includes the hint while it shows and a moment after, not for ever
    let covers = |a: Rect| a.x <= HINT.x && a.y <= HINT.y && a.x + a.w >= HINT.x + HINT.w && a.y + a.h >= HINT.y + HINT.h;
    let start = r.now_ms;
    assert!(covers(r.app.animated_area(start).unwrap()));
    assert!(covers(r.app.animated_area(start + HINT_MS + 100).unwrap()), "the removal is drawn once");
    assert!(!covers(r.app.animated_area(start + HINT_MS + 1000).unwrap()));
    r.pass(3);
    assert!(r.app.hint(r.now_ms).is_none(), "and it is gone later");
}

#[test]
fn the_list_of_games_stands_still_and_draws_one_button_per_game_and_back_in_both_languages() {
    let mut r = Rig::start_hatched(0);
    r.tap(action_icon(1));
    assert!(r.app.animated_area(r.now_ms).is_none(), "a list stands still");
    let main_sig = {
        let m = Rig::start_hatched(0);
        m.app.visual_signature(m.now_unix)
    };
    assert_ne!(r.app.visual_signature(r.now_unix), main_sig);
    for lang in [Language::De, Language::En] {
        r.app.settings.language = lang;
        let fb = r.render(false);
        // the button edge color shows at the left edge of every row, the dimmed picture elsewhere
        for i in 0..=MiniGame::ALL.len() {
            let row = games_row(i);
            assert_ne!(fb.get(row.x + 10, row.y + 5), fb.get(row.x - 10, row.y + 5), "row {i} in {lang:?}");
        }
    }
}

// ---- skins: the colors that are installed ----

/// The generated files with only the picture sets of these skins (stage letters b and a).
fn assets_with_skins(skins: &[u8]) -> MemAssets {
    let mut m = MemAssets::new();
    for a in generate_all() {
        let keep = match a.path.strip_prefix("spr/").and_then(|f| f.strip_suffix(".mgi")) {
            Some(name) if name.starts_with('b') || name.starts_with('a') => name.chars().nth(1).and_then(|c| c.to_digit(10)).is_none_or(|d| skins.contains(&(d as u8))),
            _ => true,
        };
        if keep {
            m.insert(&a.path, a.bytes);
        }
    }
    m
}

#[test]
fn the_installed_skins_are_the_ones_with_a_baby_picture_set() {
    assert_eq!(installed_skins(assets()), SKIN_POOL_ALL, "the generated placeholders have every skin");
    assert_eq!(installed_skins(&assets_with_skins(&[1])), 0b10);
    assert_eq!(installed_skins(&MemAssets::new()), 0, "no card: none");
}

#[test]
fn a_skin_without_pictures_falls_back_to_the_first_skin_that_has_some() {
    let only1 = assets_with_skins(&[1]);
    assert_eq!(effective_skin(&only1, 'b', 1), 1);
    assert_eq!(effective_skin(&only1, 'b', 0), 1, "skin 0 is missing: skin 1");
    assert_eq!(effective_skin(&only1, 'a', 5), 1);
    // nothing on the card: the game's own skin, the stand-in draws it
    assert_eq!(effective_skin(&MemAssets::new(), 'b', 5), 5);
}

#[test]
fn a_creature_of_a_missing_skin_is_drawn_with_the_skin_that_is_there() {
    let only1 = assets_with_skins(&[1]);
    let draw = |skin: u8| {
        let mut r = Rig::start_hatched(0);
        r.game_mut().skin = skin;
        let mut fb = Framebuffer::new(false);
        Renderer::new().render(&r.app, &mut fb, &only1, r.now_unix, r.now_ms);
        fb
    };
    // skins 0 and 5 are not installed: they look like skin 1
    assert!(draw(0).pixels() == draw(1).pixels());
    assert!(draw(5).pixels() == draw(1).pixels());
    // and the files that get loaded are the ones of skin 1
    let mut g = Game::new(T0, Area::ALL[0]);
    g.stage = Stage::Baby;
    g.skin = 0;
    let paths = preload_paths(Some(&g), &only1);
    assert!(paths.contains(&String::from("spr/b1idle.mgi")) && !paths.iter().any(|p| p.starts_with("spr/b0")), "{paths:?}");
}

#[test]
fn only_installed_skins_hatch_and_a_card_without_pictures_allows_all() {
    let hatch = |pool: u8| {
        let mut r = Rig::new();
        r.app.set_skin_pool(pool);
        r.tap(AREA_OK);
        r.tap(CLOCK_OK);
        for _ in 0..3 {
            r.tap(SCREEN);
        }
        r.pass(2);
        r.game().skin
    };
    assert_eq!(hatch(0b0010_0000), 5, "only skin 5 is installed");
    assert_eq!(hatch(0b0000_0100), 2);
    // no pictures on the card (pool 0): every skin may hatch, here the scripted generator's pick
    let any = hatch(0);
    assert!(any < SKIN_COUNT);
}

#[test]
fn a_grown_up_without_its_own_color_gets_the_color_chosen_for_it() {
    // only the existence of the idle picture matters here: stand-in bytes will do
    let with = |stage: char, skins: &[u8]| {
        let mut m = MemAssets::new();
        for n in skins {
            m.insert(&format!("spr/{stage}{n}idle.mgi"), vec![0]);
        }
        m
    };
    // the grown-up murloc exists in all six colors: each baby color grows up into the same number
    // (3 is the game's "purple", 4 its "dark purple")
    let grown = with('a', &[0, 1, 2, 3, 4, 5]);
    for own in 0..SKIN_COUNT {
        assert_eq!(effective_skin(&grown, 'a', own), own, "skin {own}");
    }
    assert_eq!(crate::render::GROWN_UP_FALLBACK, [0, 1, 2, 3, 4, 5]);
    // a grown-up color that is missing on the card: the first one that is there
    let partial = with('a', &[1, 2, 5]);
    assert_eq!(effective_skin(&partial, 'a', 3), 1);
    assert_eq!(effective_skin(&partial, 'a', 4), 1);
    assert_eq!(effective_skin(&partial, 'a', 0), 1);
    assert_eq!(effective_skin(&partial, 'a', 5), 5, "its own color is kept");
    // babies take no fixed color: the first that exists
    assert_eq!(effective_skin(&with('b', &[2, 4]), 'b', 3), 2);
}

#[test]
fn the_color_of_a_new_egg_is_known_before_it_hatches_and_the_baby_has_it() {
    let mut r = Rig::new();
    r.app.set_skin_pool(0b0010_0000); // only skin 5 is installed
    r.tap(AREA_OK);
    r.tap(CLOCK_OK);
    assert!(r.game().is_egg());
    assert_eq!(r.game().skin, 5, "chosen with the egg");
    for _ in 0..3 {
        r.tap(SCREEN);
    }
    r.pass(2);
    assert_eq!(r.game().skin, 5, "the baby keeps it");
}

#[test]
fn the_preload_plan_loads_the_egg_and_the_hatching_first_and_the_rest_of_the_baby_later() {
    let a = assets();
    let mut g = Game::new(T0, Area::ALL[0]);
    let (now, later) = preload_plan(Some(&g), a);
    assert!(now.iter().any(|p| p == "spr/egg.mgi") && now.iter().any(|p| p == "spr/b0hatch.mgi"), "{now:?}");
    assert_eq!(later.first().map(String::as_str), Some("spr/b0idle.mgi"), "the baby idle is the first thing to load after");
    assert!(later.iter().any(|p| p == "spr/b0sleep.mgi") && !now.iter().any(|p| p.starts_with("spr/") && p.contains("sleep")));
    // a baby: its idle at once, the other animations later
    g.stage = Stage::Baby;
    let (now, later) = preload_plan(Some(&g), a);
    assert!(now.iter().any(|p| p == "spr/b0idle.mgi") && !now.iter().any(|p| p == "spr/b0eat.mgi"));
    // the animations of a baby (it has no evolve animation of its own), the stunned look, then the
    // grown-up form it will evolve into: its idle, the evolve animation and the meta file
    assert_eq!(later, ["spr/b0eat.mgi", "spr/b0play.mgi", "spr/b0sleep.mgi", "spr/b0sad.mgi", "spr/b0stun.mgi", "spr/a0idle.mgi", "spr/a0evolve.mgi", "spr/a0meta.mgm"]);
    // a start loads everything but the rare files, which come in the quiet moments
    assert_eq!(preload_rare(Some(&g), a), ["spr/b0stun.mgi", "spr/a0idle.mgi", "spr/a0evolve.mgi", "spr/a0meta.mgm"]);
    assert!(!preload_paths(Some(&g), a).iter().any(|p| p.contains("stun") || p.contains("evolve.mgi") && p.starts_with("spr")));
    // a grown-up has no such thing to prepare, and plays the evolve animation itself
    g.stage = Stage::Murloc;
    let (_, later) = preload_plan(Some(&g), a);
    assert_eq!(later, ["eat", "play", "sleep", "sad", "stun", "evolve"].map(|n| format!("spr/a0{n}.mgi")));
    assert_eq!(preload_rare(Some(&g), a), ["spr/a0stun.mgi", "spr/a0evolve.mgi"]);
    g.stage = Stage::Baby;
    let (now, later) = preload_plan(Some(&g), a);
    // both parts together are what the full preload gives and the rare files (and all of it exists)
    let all = preload_paths(Some(&g), a);
    let rare = preload_rare(Some(&g), a);
    assert_eq!(all.len() + rare.len(), now.len() + later.len());
    assert!(all.iter().chain(&rare).all(|p| p.ends_with(".mgm") || a.get(p).is_some()));
}

#[test]
fn the_hatching_starts_again_after_a_slow_load() {
    let mut r = Rig::new();
    r.tap(AREA_OK);
    r.tap(CLOCK_OK);
    for _ in 0..3 {
        r.tap(SCREEN);
    }
    assert!(matches!(r.app.scene(), Scene::Hatch { .. }));
    r.now_ms += 1400; // the host was loading
    r.app.restart_hatch(r.now_ms);
    r.now_ms += 400;
    r.app.update(r.now_unix, r.now_ms, &mut r.rng);
    assert!(matches!(r.app.scene(), Scene::Hatch { .. }), "400 ms after the restart it is still hatching");
    r.now_ms += 1200;
    r.app.update(r.now_unix, r.now_ms, &mut r.rng);
    assert_eq!(r.app.scene(), Scene::Main);
}

// ---- the meta file of a creature ----

/// The generated placeholder files plus a meta file for the baby of skins 0 and 1.
fn assets_with_meta(text: &str) -> MemAssets {
    let mut m = MemAssets::new();
    for a in generate_all() {
        m.insert(&a.path, a.bytes);
    }
    for skin in 0..SKIN_COUNT {
        m.insert(&format!("spr/b{skin}meta.mgm"), text.as_bytes().to_vec());
    }
    m
}

#[test]
fn the_food_flies_to_the_measured_mouth_and_comes_in_from_the_right() {
    for progress in [0.0f32, 0.5, 1.0] {
        assert_eq!(food_flight_to(None, false, progress), food_flight(false, progress), "no mouth: the placeholder's");
    }
    assert_eq!(food_flight_to(Some((300, 250)), false, 1.0), (300, 250), "it ends on the mouth");
    let start = food_flight_to(Some((300, 250)), false, 0.0);
    assert!(start.0 > 300 && start.1 > 250, "it starts to the right and below: {start:?}");
}

#[test]
fn a_meta_file_sets_the_mouth_the_stroke_area_and_the_redraw_area_of_the_creature() {
    let meta = assets_with_meta("MGM1\nmouth 176 134\nbody 10 10 30 30\nanim 20 30 100 150\n");
    let mut r = Rig::start_hatched(0);
    assert_eq!(*r.app.creature_meta(), CreatureMeta::default(), "nothing looked up yet");
    assert_eq!(r.app.animated_area(0), Some(CREATURE_ANIM), "the placeholder's redraw area");
    r.app.refresh_creature_meta(&meta);
    assert_eq!(r.app.creature_meta().mouth_on_screen(), Some((CREATURE.x + 176, CREATURE.y + 134)));
    assert_eq!(r.app.animated_area(0), Some(Rect::new(CREATURE.x + 20, CREATURE.y + 30, 100, 150)));
    // a stroke works inside the measured box and no longer at the old place
    r.game_mut().needs.joy = 50;
    let outside = r.tap(CREATURE_BODY);
    assert!(!has_sound(&outside, "caress"), "the old body box is no longer touched");
    let inside = r.tap(Rect::new(CREATURE.x + 10, CREATURE.y + 10, 30, 30));
    assert!(has_sound(&inside, "caress"));
    // an egg or a missing file go back to the placeholder numbers
    r.app.refresh_creature_meta(&MemAssets::new());
    assert_eq!(*r.app.creature_meta(), CreatureMeta::default());
}

/// The food flies in from the right of the mouth, and with a measured mouth that start lies outside
/// the redraw box of the creature. Drawing only the box must still give the picture of a full
/// drawing at every step, also after the meal: no piece of the food stays behind.
#[test]
fn the_food_leaves_nothing_behind_when_only_the_redraw_box_is_drawn() {
    let measured = assets_with_meta("MGM1\nmouth 176 134\nbody 64 46 127 176\nanim 2 2 236 224\nfeet 129 220\nhead 160 71\n");
    for food in 0..4usize {
        let mut r = Rig::start_hatched(0);
        r.app.refresh_creature_meta(&measured);
        r.game_mut().needs = Needs { food: 30, joy: 90, energy: 90, hygiene: 90 };
        let mut panel = Framebuffer::new(true);
        let mut renderer = Renderer::new();
        r.app.mark_drawn();
        renderer.render(&r.app, &mut panel, &measured, r.now_unix, r.now_ms);
        let mut last_sig = Some(r.app.visual_signature(r.now_unix));
        r.tap(action_icon(0));
        r.tap(food_icon(food));
        assert!(r.app.eating(r.now_ms).is_some(), "the meal started");
        for step in 0..40u64 {
            r.now_ms += 100;
            r.app.tick(r.now_ms, &mut r.rng);
            let sig = r.app.visual_signature(r.now_unix);
            if last_sig != Some(sig) {
                panel.set_clip(None);
                renderer.render(&r.app, &mut panel, &measured, r.now_unix, r.now_ms);
                last_sig = Some(sig);
                r.app.mark_drawn();
            } else if let Some(a) = r.app.animated_area(r.now_ms) {
                panel.set_clip(Some((a.x, a.y, a.w, a.h)));
                renderer.render(&r.app, &mut panel, &measured, r.now_unix, r.now_ms);
                panel.set_clip(None);
                r.app.mark_drawn();
            }
            let mut reference = Framebuffer::new(true);
            Renderer::new().render(&r.app, &mut reference, &measured, r.now_unix, r.now_ms);
            assert!(panel.pixels() == reference.pixels(), "food {food}, step {step} ({} ms): the panel differs from a full drawing", r.now_ms);
        }
    }
}

#[test]
fn the_meta_file_is_part_of_what_is_loaded_for_a_creature() {
    let a = assets();
    let mut g = Game::new(T0, Area::ALL[0]);
    g.stage = Stage::Baby;
    let (now, _) = preload_plan(Some(&g), a);
    assert!(now.iter().any(|p| p == "spr/b0meta.mgm"), "{now:?}");
    g.stage = Stage::Egg;
    let (now, later) = preload_plan(Some(&g), a);
    assert!(!now.iter().any(|p| p.ends_with("meta.mgm")) && later.iter().any(|p| p == "spr/b0meta.mgm"));
}

#[test]
fn a_sleeper_gets_the_zzz_and_the_screen_redraws_where_they_rise() {
    let mut r = Rig::start_hatched(0);
    let awake = r.render(false);
    r.tap(action_icon(3)); // light off
    assert!(r.game().sleeping);
    let asleep = r.render(false);
    let z = crate::effects::SLEEP_Z_AREA;
    let differs = (z.y..z.y + z.h).any(|y| (z.x..z.x + z.w).any(|x| asleep.get(x, y) != awake.get(x, y)));
    assert!(differs, "the Zzz show in their area");
    let area = r.app.animated_area(r.now_ms).expect("a sleeper still moves (the Zzz)");
    assert!(area.contains(z.x, z.y) && area.contains(z.x + z.w - 1, z.y + z.h - 1), "{area:?}");
}

// ---- specialization and the screen with the attributes ----

/// A murloc ready to specialize: level 10, every need up.
fn rig_ready_to_specialize() -> Rig {
    let mut r = Rig::start_hatched(0);
    {
        let g = r.game_mut();
        g.stage = Stage::Murloc;
        g.care_mistakes = 0;
        g.potential = [20; 5];
        g.xp = 9 * 100;
        g.needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
    }
    assert!(r.game().specialization_offer().is_some());
    r
}

#[test]
fn the_button_opens_the_choice_and_a_tap_on_a_row_takes_it_with_a_heart() {
    let mut r = rig_ready_to_specialize();
    let area = r.app.animated_area(r.now_ms).expect("the button pulses");
    assert!(area.contains(EVOLVE_BUTTON.x, EVOLVE_BUTTON.y), "the button is redrawn");
    let ev = r.tap(EVOLVE_BUTTON);
    assert_eq!(r.app.scene(), Scene::Specialize);
    assert!(has_sound(&ev, "menu"));
    let offer = r.game().specialization_offer().unwrap();
    let ev = r.tap(specialize_row(0));
    assert_eq!(r.app.scene(), Scene::Main);
    assert_eq!(r.game().specialization, Some(offer.recommended()), "the first row is the recommended one");
    assert!(has_sound(&ev, "evolve") && ev.contains(&Event::Save));
    assert!(r.app.heart_active(r.now_ms).is_some());
    assert!(r.game().specialization_offer().is_none());
    // the button is gone
    let ev = r.tap(EVOLVE_BUTTON);
    assert!(!has_sound(&ev, "menu") && r.app.scene() == Scene::Main);
}

#[test]
fn later_puts_the_offer_off_and_leaving_does_not() {
    let mut r = rig_ready_to_specialize();
    let n = r.game().specialization_offer().unwrap().len();
    r.tap(EVOLVE_BUTTON);
    let ev = r.tap(specialize_row(n)); // "later"
    assert_eq!(r.app.scene(), Scene::Main);
    assert!(ev.contains(&Event::Save) && r.game().specialization.is_none());
    assert!(r.game().specialization_offer().is_none(), "not again at this level");
    r.game_mut().xp = 10 * 100; // the next level
    assert!(r.game().specialization_offer().is_some());

    // a swipe leaves the choice and the offer stays
    r.tap(EVOLVE_BUTTON);
    assert_eq!(r.app.scene(), Scene::Specialize);
    r.gesture(Gesture::SwipeDown);
    assert_eq!(r.app.scene(), Scene::Main);
    assert!(r.game().specialization_offer().is_some());
    // a tap beside the rows changes nothing and stays in the choice
    r.tap(EVOLVE_BUTTON);
    r.tap(Rect::new(0, 440, 20, 20));
    assert_eq!(r.app.scene(), Scene::Specialize);
    assert!(r.game().specialization.is_none());
}

#[test]
fn the_menu_opens_the_attributes_and_the_choice_draws_in_both_languages() {
    let mut r = rig_ready_to_specialize();
    let main = r.render(false);
    r.tap(TITLE);
    r.tap(menu_row(2));
    assert_eq!(r.app.scene(), Scene::Stats);
    let stats = r.render(false);
    assert!(stats.pixels() != main.pixels());
    r.tap(SCREEN);
    assert_eq!(r.app.scene(), Scene::Main);
    // the stats with a specialization and the choice, in German and English: different pictures
    r.game_mut().specialization = Some(Specialization::Oracle);
    let (mut s_de, mut s_en) = (None, None);
    for (lang, slot) in [(Language::De, &mut s_de), (Language::En, &mut s_en)] {
        r.app.settings.language = lang;
        r.tap(TITLE);
        r.tap(menu_row(2));
        *slot = Some(r.render(false).pixels().to_vec());
        r.tap(SCREEN);
    }
    assert!(s_de != s_en);
    let mut r = rig_ready_to_specialize();
    r.tap(EVOLVE_BUTTON);
    let choice = r.render(false);
    let row = specialize_row(0);
    assert_ne!(choice.get(row.x + 10, row.y + 5), main.get(row.x + 10, row.y + 5), "the first row is a button");
}

// ---- the other training games: punching bag, rune memory, meditation ----

impl Rig {
    /// The controller icon, then the game in the list that opens.
    fn start(&mut self, game: MiniGame) {
        self.tap(action_icon(1));
        assert_eq!(self.app.scene(), Scene::Games);
        self.tap(games_row(game.index()));
        assert_ne!(self.app.scene(), Scene::Games);
        assert_ne!(self.app.scene(), Scene::Main, "{game:?} did not start");
    }

    /// Let `ms` milliseconds of the running game pass in steps of 33 ms like the main loop of the
    /// firmware. Returns what was asked of the host.
    fn run_game(&mut self, ms: u64) -> Vec<Event> {
        let mut events = Vec::new();
        let end = self.now_ms + ms;
        while self.now_ms < end {
            self.now_ms += 33;
            events.extend(self.app.tick(self.now_ms, &mut self.rng));
        }
        events
    }

    /// Tap the middle of the bag as it hangs now.
    fn hit_bag(&mut self) -> Vec<Event> {
        let (x, y) = self.app.bag().expect("the bag game runs").position();
        self.gesture(tap_at(x, y))
    }

    /// Tap rune `k` of the rune game.
    fn tap_rune(&mut self, k: u8) -> Vec<Event> {
        self.tap(crate::runes::tile(usize::from(k)))
    }

    /// Run the rune game until it is the player's turn.
    fn wait_for_runes(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        for _ in 0..1000 {
            if self.app.runes().is_some_and(|r| r.expected().is_some()) {
                return events;
            }
            events.extend(self.run_game(33));
        }
        panic!("the rune game never asked for a tap");
    }

    /// Play one round of the rune game right (the row shows, then the player repeats it).
    fn play_rune_round(&mut self) -> Vec<Event> {
        let mut events = self.wait_for_runes();
        while let Some(k) = self.app.runes().and_then(|r| r.expected()) {
            events.extend(self.tap_rune(k));
            events.extend(self.run_game(100));
        }
        events
    }

    /// A hatched murloc with known needs, whose first care of the day has been counted already (so
    /// the bond of the daily bonus does not mix into the numbers).
    fn trainee() -> Rig {
        let mut r = Rig::start_hatched(0);
        r.game_mut().needs = Needs { food: 80, joy: 40, energy: 80, hygiene: 80 };
        r.game_mut().weight = 40;
        r.game_mut().bond = 10;
        r.game_mut().last_care_day = (r.now_unix / 86_400) as u32;
        r
    }
}

#[test]
fn the_list_of_games_holds_four_games_in_order_and_each_starts_its_own_game() {
    assert_eq!(MiniGame::ALL, [MiniGame::Bag, MiniGame::Fishing, MiniGame::Runes, MiniGame::Meditation]);
    assert_eq!(MiniGame::ALL.len(), GAME_SLOTS);
    for (game, scene, kind) in [
        (MiniGame::Bag, Scene::Bag, Training::Bag),
        (MiniGame::Fishing, Scene::Fishing, Training::Fishing),
        (MiniGame::Runes, Scene::Runes, Training::Runes),
        (MiniGame::Meditation, Scene::Meditation, Training::Meditation),
    ] {
        let mut r = Rig::trainee();
        let before = r.game().clone();
        r.tap(action_icon(1));
        assert_eq!(r.app.scene(), Scene::Games);
        let ev = r.tap(games_row(game.index()));
        assert!(has_sound(&ev, "menu"), "{game:?}");
        assert_eq!(r.app.scene(), scene, "{game:?}");
        assert!(r.app.scene().is_game());
        assert_eq!(r.app.session().map(|s| s.kind()), Some(kind));
        assert_eq!(r.app.session().map(|s| s.score()), Some(0));
        assert_eq!(*r.game(), before, "nothing is given before the game ends: {game:?}");
        // the middle of the screen is not a game that ends it
        assert!(!r.app.session().unwrap().is_over());
    }
}

#[test]
fn the_bag_scores_a_tap_on_it_and_a_tap_beside_it_does_nothing() {
    let mut r = Rig::trainee();
    r.start(MiniGame::Bag);
    r.run_game(500);
    let (x, y) = r.app.bag().unwrap().position();
    let ev = r.gesture(tap_at(x + 120, y));
    assert!(ev.is_empty() && r.app.bag().unwrap().score() == 0);
    let ev = r.hit_bag();
    assert!(has_sound(&ev, "tap"));
    assert_eq!(r.app.bag().unwrap().score(), 1);
}

#[test]
fn leaving_the_bag_early_gives_strength_experience_bond_and_the_costs_for_the_hits_so_far() {
    let mut r = Rig::trainee();
    r.start(MiniGame::Bag);
    for _ in 0..12 {
        r.run_game(100);
        r.hit_bag();
    }
    assert_eq!(r.app.bag().unwrap().score(), 12);
    let ev = r.gesture(Gesture::SwipeDown);
    assert_eq!(r.app.scene(), Scene::Main);
    assert!(ev.contains(&Event::Save));
    // 12 hits: strength 12 / 4 = 3, bond 2 + 3 / 6, experience 3, weight 12 / 3
    let g = r.game();
    assert_eq!(g.needs, Needs { food: 75, joy: 46, energy: 56, hygiene: 80 });
    assert_eq!((g.training[Attribute::Strength.index()], g.xp, g.bond, g.weight), (3, 3, 12, 36));
    assert_eq!(g.training[Attribute::Agility.index()], 0);
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Play);
    assert!(r.app.heart_active(r.now_ms).is_none(), "three points are no heart");
    assert!(r.app.session().is_none());
}

#[test]
fn a_bag_game_that_runs_out_shows_the_results_first_pays_once_and_a_good_result_gives_a_heart() {
    let mut r = Rig::trainee();
    r.start(MiniGame::Bag);
    let mut events = Vec::new();
    while !r.app.session().unwrap().is_over() {
        events.extend(r.run_game(100));
        r.hit_bag();
    }
    assert_eq!(r.app.scene(), Scene::Bag, "the results show");
    assert_eq!(events.iter().filter(|e| **e == Event::Save).count(), 1, "the result is given once");
    assert!(has_sound(&events, "favorite"));
    let hits = r.app.bag().unwrap().score();
    assert!(hits >= 72, "{hits} hits");
    let g = r.game().clone();
    assert_eq!(g.training[Attribute::Strength.index()], 18, "the most one game trains");
    assert_eq!((g.xp, g.needs.energy, g.needs.food, g.needs.joy), (18, 56, 75, 46));
    assert_eq!(g.bond, 10 + 2 + 3);
    assert_eq!(r.app.trained().map(|t| (t.gain, t.trained)), Some((18, 18)));
    // a tap right after the end does not skip the results
    r.tap(SCREEN);
    assert_eq!(r.app.scene(), Scene::Bag);
    r.run_game(1000);
    r.tap(SCREEN);
    assert_eq!(r.app.scene(), Scene::Main);
    assert_eq!(*r.game(), g, "nothing more is given when leaving");
    assert!(r.app.heart_active(r.now_ms).is_some() && r.app.pose(r.now_ms).0 == Pose::Play);
}

#[test]
fn the_rune_game_shows_the_row_takes_the_taps_and_a_mistake_ends_it_with_the_rounds_done() {
    let mut r = Rig::trainee();
    r.start(MiniGame::Runes);
    let ev = r.play_rune_round();
    assert!(has_sound(&ev, "tap") && has_sound(&ev, "play"));
    assert_eq!(r.app.runes().unwrap().score(), 1);
    let ev = r.play_rune_round();
    assert_eq!(r.app.runes().unwrap().score(), 2);
    r.wait_for_runes();
    let next = r.app.runes().unwrap().expected().unwrap();
    let ev2 = r.tap_rune((next + 1) % 4);
    assert!(has_sound(&ev2, "sad"));
    assert!(!ev.contains(&Event::Save));
    let ev = r.run_game(1500);
    assert!(r.app.runes().unwrap().is_over());
    assert_eq!(ev.iter().filter(|e| **e == Event::Save).count(), 1);
    // two rounds: intellect 4, experience 4, bond 2, energy -10, food -4, joy +4, no weight lost
    let g = r.game();
    assert_eq!(g.needs, Needs { food: 76, joy: 44, energy: 55, hygiene: 80 });
    assert_eq!((g.training[Attribute::Intellect.index()], g.xp, g.bond, g.weight), (4, 4, 12, 40));
    r.run_game(1000);
    r.tap(SCREEN);
    assert_eq!(r.app.scene(), Scene::Main);
}

#[test]
fn nine_rounds_of_the_rune_game_train_the_most_and_end_it() {
    let mut r = Rig::trainee();
    r.start(MiniGame::Runes);
    for round in 1..=9 {
        r.play_rune_round();
        assert_eq!(r.app.runes().unwrap().score(), round);
    }
    r.run_game(1500);
    assert!(r.app.runes().unwrap().is_over());
    assert_eq!(r.game().training[Attribute::Intellect.index()], 18);
    assert!(r.app.trained().is_some_and(|t| t.outcome.heart));
}

#[test]
fn taps_beside_the_runes_and_during_the_show_do_nothing() {
    let mut r = Rig::trainee();
    r.start(MiniGame::Runes);
    r.run_game(1000);
    assert!(r.app.runes().unwrap().expected().is_none() || r.app.runes().unwrap().score() == 0);
    let ev = r.tap_rune(2);
    assert!(ev.is_empty() || !has_sound(&ev, "sad"), "a tap while the row is shown is no mistake");
    r.wait_for_runes();
    let ev = r.gesture(tap_at(30, 233));
    assert!(ev.is_empty());
    assert_eq!(r.app.runes().unwrap().score(), 0);
}

#[test]
fn the_meditation_counts_taps_on_the_beat_and_trains_spirit() {
    let mut r = Rig::trainee();
    r.start(MiniGame::Meditation);
    let start = r.now_ms;
    let mut taps = 0;
    while !r.app.session().unwrap().is_over() {
        let before = r.now_ms;
        r.run_game(33);
        // tap on every beat (the first one comes after a second, then one a second)
        let (a, b) = (before - start, r.now_ms - start);
        if b >= 1000 && (b - 1000) / 1000 != (a.max(1000) - 1000) / 1000 || a < 1000 && b >= 1000 {
            taps += 1;
            r.tap(SCREEN);
        }
        assert!(r.now_ms - start < 20_000);
    }
    assert_eq!(taps, 15, "one tap for each of the fifteen beats");
    assert_eq!(r.app.meditation().unwrap().score(), 15);
    // 15 beats: spirit 7, experience 7, bond 2 + 1, energy -5, food -3, joy +4
    let g = r.game();
    assert_eq!(g.needs, Needs { food: 77, joy: 44, energy: 65, hygiene: 80 });
    assert_eq!((g.training[Attribute::Spirit.index()], g.xp, g.bond, g.weight), (7, 7, 13, 40));
    assert!(r.app.trained().is_some_and(|t| t.outcome.heart));
}

#[test]
fn a_tap_beside_the_beat_in_the_meditation_is_stray_and_scores_nothing() {
    let mut r = Rig::trainee();
    r.start(MiniGame::Meditation);
    r.run_game(500);
    let ev = r.tap(SCREEN);
    assert!(has_sound(&ev, "error"));
    assert_eq!(r.app.meditation().unwrap().score(), 0);
}

#[test]
fn every_game_can_be_left_at_once_and_still_gives_its_costs_and_no_training() {
    for (game, costs) in [
        (MiniGame::Bag, Needs { food: 75, joy: 46, energy: 56, hygiene: 80 }),
        (MiniGame::Fishing, Needs { food: 76, joy: 44, energy: 55, hygiene: 80 }),
        (MiniGame::Runes, Needs { food: 76, joy: 44, energy: 55, hygiene: 80 }),
        (MiniGame::Meditation, Needs { food: 77, joy: 44, energy: 65, hygiene: 80 }),
    ] {
        let mut r = Rig::trainee();
        r.start(game);
        let ev = r.gesture(Gesture::SwipeDown);
        assert_eq!(r.app.scene(), Scene::Main, "{game:?}");
        assert!(ev.contains(&Event::Save) && has_sound(&ev, "menu"), "{game:?}");
        assert_eq!(r.game().needs, costs, "{game:?}");
        assert_eq!(r.game().training, [0; 5], "{game:?}");
        assert_eq!(r.app.pose(r.now_ms).0, Pose::Play);
    }
}

#[test]
fn every_game_ends_when_the_night_puts_the_murloc_to_bed_and_gives_nothing() {
    for game in MiniGame::ALL {
        let mut r = Rig::trainee();
        let before = r.game().needs;
        r.start(game);
        r.game_mut().sleeping = true;
        r.pass(1);
        assert_eq!(r.app.scene(), Scene::Main, "{game:?}");
        assert!(r.app.session().is_none());
        assert_eq!(r.game().needs, before);
    }
}

#[test]
fn an_egg_and_a_sleeper_cannot_start_a_game_and_are_told_so() {
    // an egg: the controller icon is not there to be pressed, a tap on the egg is tapping the egg
    let mut r = Rig::new();
    r.tap(AREA_OK);
    r.tap(CLOCK_OK);
    assert_eq!(r.app.scene(), Scene::Egg);
    r.tap(action_icon(1));
    assert_ne!(r.app.scene(), Scene::Games);
    // a sleeper
    for game in MiniGame::ALL {
        let mut r = Rig::trainee();
        r.tap(action_icon(1));
        r.game_mut().sleeping = true;
        let ev = r.tap(games_row(game.index()));
        assert!(has_sound(&ev, "error"), "{game:?}");
        assert!(r.app.session().is_none() && r.app.scene() == Scene::Main);
    }
}

#[test]
fn the_results_of_every_game_draw_in_both_languages_with_the_gain_line() {
    let green = rgb565(90, 210, 110);
    for game in MiniGame::ALL {
        let mut shots = Vec::new();
        for lang in [Language::De, Language::En] {
            let mut r = Rig::trainee();
            r.app.settings.language = lang;
            r.start(game);
            match game {
                MiniGame::Bag => {
                    r.run_game(300);
                    r.hit_bag();
                    r.run_game(10_200);
                }
                MiniGame::Fishing => {
                    r.run_game(9_000);
                }
                MiniGame::Runes => {
                    r.wait_for_runes();
                    let k = r.app.runes().unwrap().expected().unwrap();
                    r.tap_rune((k + 1) % 4);
                    r.run_game(1_500);
                }
                MiniGame::Meditation => {
                    r.run_game(16_000);
                }
            }
            assert!(r.app.session().is_some_and(|s| s.is_over()), "{game:?}");
            assert!(r.app.scene().is_game());
            let fb = r.render(false);
            let lit = fb.pixels().iter().filter(|&&p| p == green).count();
            assert!(lit > 100, "{game:?} {lang:?}: the gain line is missing ({lit} px)");
            shots.push(fb.pixels().to_vec());
        }
        assert!(shots[0] != shots[1], "{game:?}: both languages look the same");
    }
}

/// Play a whole game of every kind with the host's way of drawing (a full picture when the
/// signature changes, otherwise only the area the game reports) and check that what is on the
/// "panel" is always what a full drawing gives.
fn drawing_only_the_area_gives_the_same_picture(game: MiniGame, steps: u64, lang: Language) -> (u32, u32) {
    let mut r = Rig::start_hatched(1);
    r.app.settings.language = lang;
    r.start(game);
    let mut panel = Framebuffer::new(true);
    let mut renderer = Renderer::new();
    let mut last_sig = None;
    let (mut partial, mut full) = (0, 0);
    for step in 0..steps {
        r.now_ms += 33;
        r.app.tick(r.now_ms, &mut r.rng);
        // play: hit the bag now and then, tap the runes right, tap the beat
        match game {
            MiniGame::Bag if step % 4 == 0 => {
                r.hit_bag();
            }
            MiniGame::Runes if step % 12 == 0 => {
                if let Some(k) = r.app.runes().and_then(|g| g.expected()) {
                    r.tap_rune(if step % 96 == 0 { (k + 1) % 4 } else { k });
                }
            }
            MiniGame::Meditation if step % 30 == 0 => {
                r.tap(SCREEN);
            }
            _ => {}
        }
        if r.app.scene() == Scene::Main {
            break;
        }
        let sig = r.app.visual_signature(r.now_unix);
        if last_sig != Some(sig) {
            panel.set_clip(None);
            renderer.render(&r.app, &mut panel, assets(), r.now_unix, r.now_ms);
            last_sig = Some(sig);
            full += 1;
            r.app.mark_drawn();
        } else if let Some(a) = r.app.animated_area(r.now_ms) {
            panel.set_clip(Some((a.x, a.y, a.w, a.h)));
            renderer.render(&r.app, &mut panel, assets(), r.now_unix, r.now_ms);
            panel.set_clip(None);
            r.app.mark_drawn();
            partial += 1;
        }
        let mut reference = Framebuffer::new(true);
        Renderer::new().render(&r.app, &mut reference, assets(), r.now_unix, r.now_ms);
        assert!(panel.pixels() == reference.pixels(), "{game:?} step {step}: the panel differs from a full drawing");
    }
    (partial, full)
}

#[test]
fn drawing_only_the_area_of_the_bag_game_gives_the_same_picture_as_drawing_everything() {
    let (partial, full) = drawing_only_the_area_gives_the_same_picture(MiniGame::Bag, 400, Language::De);
    assert!(partial > 200 && full >= 2, "{partial} partial, {full} full");
}

#[test]
fn drawing_only_the_area_of_the_rune_game_gives_the_same_picture_as_drawing_everything() {
    // a mistake at the first tap of step 96 ends the game: both the show and the end are in it
    let (partial, full) = drawing_only_the_area_gives_the_same_picture(MiniGame::Runes, 500, Language::En);
    assert!(partial > 5 && full >= 2, "{partial} partial, {full} full");
}

#[test]
fn drawing_only_the_area_of_the_meditation_gives_the_same_picture_as_drawing_everything() {
    let (partial, full) = drawing_only_the_area_gives_the_same_picture(MiniGame::Meditation, 500, Language::De);
    assert!(partial > 200 && full >= 2, "{partial} partial, {full} full");
}

#[test]
fn the_games_ask_for_a_fast_enough_redraw_and_the_main_screen_goes_back_to_slow() {
    for (game, ms) in [(MiniGame::Bag, 33), (MiniGame::Fishing, 33), (MiniGame::Runes, 50), (MiniGame::Meditation, 50)] {
        let mut r = Rig::trainee();
        assert_eq!(r.app.animation_interval_ms(), 100);
        r.start(game);
        assert_eq!(r.app.animation_interval_ms(), ms, "{game:?}");
        r.gesture(Gesture::SwipeDown);
        assert_eq!(r.app.animation_interval_ms(), 100, "back on the main screen");
    }
}

#[test]
fn the_bag_and_the_meditation_redraw_a_part_of_the_panel_per_picture_and_the_runes_only_when_something_changes() {
    let panel = 466 * 466;
    for (game, limit) in [(MiniGame::Bag, panel / 3), (MiniGame::Meditation, panel / 3), (MiniGame::Runes, panel / 3)] {
        let mut r = Rig::trainee();
        r.start(game);
        r.app.mark_drawn();
        let (mut total, mut frames, mut drawn) = (0, 0, 0);
        for _ in 0..200 {
            r.run_game(33);
            frames += 1;
            if let Some(a) = r.app.animated_area(r.now_ms) {
                total += a.w * a.h;
                drawn += 1;
            }
            r.app.mark_drawn();
        }
        let average = total / frames;
        assert!(average < limit, "{game:?}: {average} px on average over {drawn} of {frames} frames");
        if game == MiniGame::Runes {
            assert!(drawn < frames / 2, "the rune game stands still between two changes: {drawn} of {frames}");
        } else {
            assert!(drawn > frames / 2, "{game:?} moves all the time: {drawn} of {frames}");
        }
    }
}

// ---- the fight ----

/// One pixel of a drawing.
fn px(fb: &Framebuffer, x: i32, y: i32) -> u16 {
    fb.pixels()[y as usize * W + x as usize]
}

impl Rig {
    /// Let `ms` pass on the millisecond counter and move the fight on (as the main loop does).
    fn fight_pass(&mut self, ms: u64) -> Vec<Event> {
        self.now_ms += ms;
        self.app.tick(self.now_ms, &mut self.rng)
    }

    /// The sword, and the fight begins.
    fn start_fight(&mut self) {
        self.tap(FIGHT_BUTTON);
        assert_eq!(self.app.scene(), Scene::Battle);
    }
}

#[test]
fn the_sword_starts_a_fight_only_for_a_murloc_that_is_up_to_it() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
    r.start_fight();
    assert!(r.app.fight().is_some());
    // too tired: no button, and a tap on the spot does nothing
    let mut tired = Rig::start_hatched(0);
    tired.game_mut().needs.energy = 10;
    tired.tap(FIGHT_BUTTON);
    assert_eq!(tired.app.scene(), Scene::Main);
    assert!(tired.app.fight().is_none());
    // asleep: the same
    let mut asleep = Rig::start_hatched(0);
    asleep.game_mut().sleeping = true;
    asleep.tap(FIGHT_BUTTON);
    assert_eq!(asleep.app.scene(), Scene::Main);
}

#[test]
fn the_sword_is_drawn_only_while_a_fight_is_possible() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
    let with = r.render(false);
    let sig = r.app.visual_signature(r.now_unix);
    r.game_mut().needs.energy = 10;
    assert_ne!(sig, r.app.visual_signature(r.now_unix), "the screen is drawn again when the sword goes");
    let without = r.render(false);
    let c = FIGHT_BUTTON;
    let differs = (c.y..c.y + c.h).any(|y| (c.x..c.x + c.w).any(|x| px(&with, x, y) != px(&without, x, y)));
    assert!(differs, "the sword is in the picture");
}

#[test]
fn fleeing_goes_back_at_once_and_costs_nothing() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
    let before = (r.game().xp, r.game().needs, r.game().bond);
    r.start_fight();
    let ev = r.tap(fight_choice(2));
    assert_eq!(r.app.scene(), Scene::Main);
    assert!(r.app.fight().is_none());
    assert!(!ev.contains(&Event::Save), "nothing happened that is worth saving");
    assert_eq!((r.game().xp, r.game().needs, r.game().bond), before);
}

#[test]
fn a_fight_played_to_its_end_gives_its_reward_once_and_a_tap_leaves() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
    let xp = r.game().xp;
    r.start_fight();
    let mut saves = 0;
    for _ in 0..60 {
        match r.app.fight().map(|f| f.phase()) {
            Some(crate::fight::Phase::Choose) => {
                saves += r.tap(fight_choice(0)).iter().filter(|e| **e == Event::Save).count();
            }
            Some(crate::fight::Phase::Showing { .. }) => {
                saves += r.fight_pass(crate::fight::SHOW_MS).iter().filter(|e| **e == Event::Save).count();
            }
            _ => break,
        }
    }
    let view = r.app.fight().expect("the result shows");
    assert!(matches!(view.phase(), crate::fight::Phase::Result { .. }), "{:?}", view.phase());
    let reward = view.reward().expect("a reward");
    assert_eq!(saves, 1, "the reward is saved once, when the result comes up");
    assert_eq!(r.game().xp, xp + reward.xp);
    // a tap in the first moments is the one that struck the last blow
    r.tap(SCREEN);
    assert_eq!(r.app.scene(), Scene::Battle);
    r.fight_pass(crate::fight::RESULT_GUARD_MS);
    r.tap(SCREEN);
    assert_eq!(r.app.scene(), Scene::Main);
    assert!(r.app.fight().is_none());
    assert_eq!(r.game().xp, xp + reward.xp, "leaving gives nothing more");
}

#[test]
fn a_choice_while_the_blows_show_is_ignored_and_the_screen_moves_by_itself() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
    r.start_fight();
    r.tap(fight_choice(1));
    let turns = r.app.fight().unwrap().battle().turns();
    r.tap(fight_choice(0));
    assert_eq!(r.app.fight().unwrap().battle().turns(), turns);
    assert_eq!(r.app.animated_area(r.now_ms), Some(SCREEN), "it moves all over");
    r.fight_pass(crate::fight::SHOW_MS);
    assert!(matches!(r.app.fight().unwrap().phase(), crate::fight::Phase::Choose | crate::fight::Phase::Result { .. }));
}

#[test]
fn the_fight_is_drawn_in_all_its_phases_with_and_without_the_pictures_of_a_card() {
    for cards in [true, false] {
        let mut r = Rig::start_hatched(0);
        r.game_mut().needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
        r.start_fight();
        let draw = |r: &Rig| {
            let mut fb = Framebuffer::new(false);
            if cards {
                Renderer::new().render(&r.app, &mut fb, assets(), r.now_unix, r.now_ms);
            } else {
                Renderer::new().render(&r.app, &mut fb, &MemAssets::new(), r.now_unix, r.now_ms);
            }
            fb
        };
        let choose = draw(&r);
        let sig_choose = r.app.visual_signature(r.now_unix);
        r.tap(fight_choice(1));
        let showing = draw(&r);
        assert_ne!(sig_choose, r.app.visual_signature(r.now_unix), "the buttons go: another picture");
        // the buttons are in the first picture only
        let b = fight_choice(0);
        assert!((b.y..b.y + b.h).any(|y| (b.x..b.x + b.w).any(|x| px(&choose, x, y) != px(&showing, x, y))));
        for _ in 0..40 {
            match r.app.fight().map(|f| f.phase()) {
                Some(crate::fight::Phase::Choose) => {
                    r.tap(fight_choice(0));
                }
                Some(crate::fight::Phase::Showing { .. }) => {
                    r.fight_pass(crate::fight::SHOW_MS);
                }
                _ => break,
            }
        }
        let sig_before = r.app.visual_signature(r.now_unix);
        let result = draw(&r);
        assert_ne!(px(&choose, CENTER_X, 120), px(&result, CENTER_X, 120), "cards={cards}: the result is written on top");
        assert_eq!(r.app.animated_area(r.now_ms), None, "the result stands still");
        assert_eq!(sig_before, r.app.visual_signature(r.now_unix));
    }
}

#[test]
fn the_choices_of_a_fight_are_three_separate_buttons() {
    for i in 0..2 {
        let (a, b) = (fight_choice(i).inflate(4), fight_choice(i + 1).inflate(4));
        assert!(a.x + a.w <= b.x, "{i} and {} overlap", i + 1);
    }
    // none of them is on a button of the main screen that stays when the fight is left
    assert!(!fight_choice(0).inflate(4).contains(CENTER_X, 120));
}

// ---- the effects over the creature and in the fight ----

use crate::effects::{BURST_YELLOW, CRUMBS_AFTER_MS, CRUMB_BROWN, CRUMB_TAN, QUEASY_LIGHT, SHIELD_EDGE, STARS_MS, STAR_GOLD};

fn count_color(fb: &Framebuffer, color: u16) -> usize {
    (0..H as i32).map(|y| (0..W as i32).filter(|&x| fb.get(x, y) == color).count()).sum()
}

impl Rig {
    /// The picture at `now_ms + after_ms` (the state stays as it is).
    fn render_at(&self, after_ms: u64, cards: &MemAssets) -> Framebuffer<'static> {
        let mut fb = Framebuffer::new(false);
        Renderer::new().render(&self.app, &mut fb, cards, self.now_unix, self.now_ms + after_ms);
        fb
    }
}

#[test]
fn crumbs_fall_while_the_murloc_eats_and_are_gone_when_it_has_eaten() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs.food = 40;
    r.tap(action_icon(0));
    r.tap(food_icon(1));
    assert!(r.app.eating_for(r.now_ms).is_some());
    let crumbs = |fb: &Framebuffer| count_color(fb, CRUMB_TAN) + count_color(fb, CRUMB_BROWN);
    assert_eq!(crumbs(&r.render_at(0, assets())), 0, "the food is still on its way");
    assert_eq!(crumbs(&r.render_at(CRUMBS_AFTER_MS - 1, assets())), 0);
    assert!(crumbs(&r.render_at(900, assets())) > 8, "crumbs while it chews");
    assert_eq!(crumbs(&r.render_at(1600, assets())), 0, "none after the meal");
    assert_eq!(r.app.eating_for(r.now_ms + 1600), None);
}

#[test]
fn the_crumbs_come_out_of_the_measured_mouth() {
    let meta = assets_with_meta("MGM1\nmouth 100 130\nanim 40 40 140 160\n");
    let mut r = Rig::start_hatched(0);
    r.app.refresh_creature_meta(&meta);
    r.game_mut().needs.food = 40;
    r.tap(action_icon(0));
    r.tap(food_icon(0));
    let fb = r.render_at(CRUMBS_AFTER_MS + 40, &meta);
    let (mx, my) = r.app.creature_meta().mouth_on_screen().unwrap();
    let near = (my - 12..my + 12).any(|y| (mx - 12..mx + 12).any(|x| [CRUMB_TAN, CRUMB_BROWN].contains(&fb.get(x, y))));
    assert!(near, "the first crumb is at the mouth ({mx}, {my})");
}

#[test]
fn stars_shine_for_two_seconds_after_a_specialization_and_an_evolution() {
    let stars = |fb: &Framebuffer| count_color(fb, STAR_GOLD);
    let mut r = rig_ready_to_specialize();
    assert_eq!(r.app.stars_active(r.now_ms), None);
    assert_eq!(stars(&r.render_at(500, assets())), 0, "none before");
    r.tap(EVOLVE_BUTTON);
    r.tap(specialize_row(0));
    assert_eq!(r.app.scene(), Scene::Main);
    assert_eq!(r.app.stars_active(r.now_ms), Some(0));
    assert!(stars(&r.render_at(800, assets())) > 20, "the stars shine");
    assert_eq!(stars(&r.render_at(STARS_MS + 100, assets())), 0, "and are gone");
    assert_eq!(r.app.stars_active(r.now_ms + STARS_MS), None);

    // the evolution of the baby
    let mut e = Rig::start_hatched(0);
    {
        let g = e.game_mut();
        g.xp = 5 * 100;
        g.needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
    }
    assert!(e.game().evolution_offered());
    e.tap(EVOLVE_BUTTON);
    assert_eq!(e.game().stage, Stage::Murloc);
    assert!(stars(&e.render_at(800, assets())) > 20);
    // a tap that does nothing gives no stars
    let mut n = Rig::start_hatched(0);
    n.tap(CREATURE_BODY);
    assert_eq!(n.app.stars_active(n.now_ms), None);
}

#[test]
fn stars_wait_for_the_murloc_to_come_back_from_a_training_game_that_gave_a_level() {
    let mut r = Rig::trainee();
    r.game_mut().xp = 98;
    r.start(MiniGame::Bag);
    for _ in 0..12 {
        r.run_game(100);
        r.hit_bag();
    }
    assert_eq!(r.app.stars_active(r.now_ms), None, "not while the game runs");
    r.gesture(Gesture::SwipeDown);
    assert_eq!(r.app.scene(), Scene::Main);
    assert_eq!(r.game().level(), 2);
    assert!(r.app.stars_active(r.now_ms).is_some(), "the level shows when the murloc is back");
    // a game without a level gives none
    let mut q = Rig::trainee();
    q.game_mut().xp = 10;
    q.start(MiniGame::Bag);
    for _ in 0..12 {
        q.run_game(100);
        q.hit_bag();
    }
    q.gesture(Gesture::SwipeDown);
    assert_eq!(q.app.stars_active(q.now_ms), None);
}

#[test]
fn stars_wait_for_the_murloc_to_come_back_from_a_fight_that_gave_a_level() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
    r.game_mut().xp = 99; // a win gives 20, a defeat 5: either one is a level
    r.start_fight();
    for _ in 0..60 {
        match r.app.fight().map(|f| f.phase()) {
            Some(crate::fight::Phase::Choose) => {
                r.tap(fight_choice(0));
            }
            Some(crate::fight::Phase::Showing { .. }) => {
                r.fight_pass(crate::fight::SHOW_MS);
            }
            _ => break,
        }
    }
    assert!(r.app.fight().unwrap().reward().unwrap().leveled_up);
    assert_eq!(r.app.stars_active(r.now_ms), None, "not on the result screen");
    r.fight_pass(crate::fight::RESULT_GUARD_MS);
    r.tap(SCREEN);
    assert_eq!(r.app.scene(), Scene::Main);
    assert!(r.app.stars_active(r.now_ms).is_some());
}

#[test]
fn the_time_alone_giving_a_level_shows_the_stars_without_a_new_sound() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().xp = 99;
    let mut stars = false;
    for _ in 0..20 {
        r.game_mut().needs = Needs { food: 100, joy: 100, energy: 100, hygiene: 100 };
        let ev = r.pass(60);
        assert!(!has_sound(&ev, "evolve"), "no new sound");
        stars |= r.app.stars_active(r.now_ms).is_some();
    }
    assert!(r.game().level() >= 2 && stars);
}

#[test]
fn a_creature_that_is_not_well_gets_green_bubbles_and_a_healthy_one_does_not() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
    assert_eq!(count_color(&r.render_at(0, assets()), QUEASY_LIGHT), 0);
    r.game_mut().needs.food = 10;
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Sad, "hungry, but never neglected before: only sad, no bubbles");
    assert_eq!(count_color(&r.render_at(0, assets()), QUEASY_LIGHT), 0);
    r.game_mut().care_mistakes = 3;
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Sick);
    assert!(count_color(&r.render_at(0, assets()), QUEASY_LIGHT) > 20);
    // asleep it is not shown
    r.game_mut().sleeping = true;
    assert_eq!(count_color(&r.render_at(0, assets()), QUEASY_LIGHT), 0);
}

/// Plays `steps` of 100 ms like the firmware (the whole screen when the signature changes, else
/// the animated area) and checks after each one that the panel equals a full drawing. Returns how
/// many partial drawings were made.
fn partial_matches_full(r: &mut Rig, cards: &MemAssets, steps: u32) -> u32 {
    let mut panel = Framebuffer::new(true);
    let mut renderer = Renderer::new();
    let mut last_sig = None;
    let mut shown_ms = r.now_ms;
    let mut partial = 0;
    for step in 0..steps {
        r.now_ms += 100;
        r.app.tick(r.now_ms, &mut r.rng);
        let sig = r.app.visual_signature(r.now_unix);
        if last_sig != Some(sig) {
            panel.set_clip(None);
            renderer.render(&r.app, &mut panel, cards, r.now_unix, r.now_ms);
            last_sig = Some(sig);
            shown_ms = r.now_ms;
            r.app.mark_drawn();
        } else if let Some(a) = r.app.animated_area(r.now_ms) {
            panel.set_clip(Some((a.x, a.y, a.w, a.h)));
            renderer.render(&r.app, &mut panel, cards, r.now_unix, r.now_ms);
            panel.set_clip(None);
            r.app.mark_drawn();
            shown_ms = r.now_ms;
            partial += 1;
        }
        let mut reference = Framebuffer::new(true);
        Renderer::new().render(&r.app, &mut reference, cards, r.now_unix, shown_ms);
        assert!(panel.pixels() == reference.pixels(), "step {step}: the panel differs from a full drawing ({:?})", r.app.scene());
    }
    partial
}

#[test]
fn the_effects_over_the_creature_leave_nothing_outside_the_area_that_is_redrawn() {
    // the placeholder numbers and a measured creature (a box that still holds the placeholder pictures), for each effect
    let measured = assets_with_meta("MGM1\nmouth 120 120\nbody 60 60 100 100\nanim 30 0 201 240\n");
    for (cards, meta) in [(assets(), false), (&measured, true)] {
        // eating
        let mut r = Rig::start_hatched(0);
        if meta {
            r.app.refresh_creature_meta(cards);
        }
        r.game_mut().needs.food = 40;
        r.tap(action_icon(0));
        r.tap(food_icon(1));
        assert!(partial_matches_full(&mut r, cards, 25) > 10, "eating, meta {meta}");
        // the stars of a specialization
        let mut s = rig_ready_to_specialize();
        if meta {
            s.app.refresh_creature_meta(cards);
        }
        s.tap(EVOLVE_BUTTON);
        s.tap(specialize_row(0));
        assert!(partial_matches_full(&mut s, cards, 30) > 10, "stars, meta {meta}");
        // an unwell one
        let mut u = Rig::start_hatched(0);
        if meta {
            u.app.refresh_creature_meta(cards);
        }
        u.game_mut().needs.food = 10;
        u.game_mut().care_mistakes = 3;
        assert_eq!(u.app.pose(u.now_ms).0, Pose::Sick);
        assert!(partial_matches_full(&mut u, cards, 25) > 10, "unwell, meta {meta}");
    }
}

/// A fight whose first round, played with `choice`, has a blow that `wanted` accepts: the rig,
/// set `into` milliseconds into that blow, and the blow. Searches over the dice of the rig.
fn fight_with_blow(choice: usize, wanted: impl Fn(&murlocgotchi_core::Strike) -> bool, into: u64) -> (Rig, murlocgotchi_core::Strike) {
    for seed in 1..3000 {
        let mut r = Rig::start_hatched(0);
        r.rng = XorShift32::new(seed);
        r.game_mut().needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
        r.start_fight();
        r.tap(fight_choice(choice));
        let view = r.app.fight().unwrap();
        let strikes: Vec<_> = view.last().unwrap().strikes.iter().flatten().copied().collect();
        let each = crate::fight::SHOW_MS / strikes.len() as u64;
        if let Some(i) = strikes.iter().position(&wanted) {
            r.now_ms += i as u64 * each + into;
            assert_eq!(r.app.fight().unwrap().current_strike(r.now_ms).map(|(_, s, _)| s), Some(strikes[i]));
            return (r, strikes[i]);
        }
    }
    panic!("no such blow in 3000 fights");
}

#[test]
fn a_murloc_that_defends_holds_up_a_shield_and_one_that_does_not_has_none() {
    let edge = |r: &Rig, cards: &MemAssets| count_color(&r.render_at(0, cards), SHIELD_EDGE);
    for cards in [assets(), &MemAssets::new()] {
        let (r, strike) = fight_with_blow(1, |s| s.defended, 600);
        assert!(strike.defended && edge(&r, cards) > 100, "the shield of a defended blow");
        // the attack of the murloc and the plain blows of the enemy have none
        let (r, strike) = fight_with_blow(0, |s| s.attacker == murlocgotchi_core::Side::Enemy, 600);
        assert!(!strike.defended && edge(&r, cards) == 0);
        let (r, strike) = fight_with_blow(0, |s| s.attacker == murlocgotchi_core::Side::Player, 600);
        assert!(strike.damage > 0 && edge(&r, cards) == 0);
    }
    // the shield goes when the blow is over
    let (mut r, _) = fight_with_blow(1, |s| s.defended, 600);
    r.now_ms += crate::fight::SHOW_MS;
    assert_eq!(edge(&r, assets()), 0);
}

#[test]
fn a_critical_hit_bursts_for_a_moment_and_an_ordinary_one_does_not() {
    let burst = |r: &Rig| count_color(&r.render_at(0, assets()), BURST_YELLOW);
    let (r, strike) = fight_with_blow(0, |s| s.critical, 100);
    assert!(strike.critical && burst(&r) > 20, "the burst of a critical hit");
    let (r, strike) = fight_with_blow(0, |s| s.critical, 500);
    assert!(strike.critical && burst(&r) == 0, "it is over after a moment");
    let (r, strike) = fight_with_blow(0, |s| !s.critical, 100);
    assert!(!strike.critical && burst(&r) == 0, "an ordinary blow has none");
}

// ---- where the texts land, with the built-in font and with a proportional one ----

mod font_layout;
mod poses;
