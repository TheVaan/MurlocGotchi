//! The state of the screens and what a touch does. No pixels in here (see `render`), and no game
//! rules (see `murlocgotchi_core`): this connects the two.
use crate::layout::*;
use alloc::vec::Vec;
use murlocgotchi_core::{ActionError, Area, Catchup, Game, Language, Outcome, Rng, Settings};
use murlocgotchi_hw_drivers::gesture::Gesture;

/// How long the hatching animation shows (eight frames and a moment of calm).
pub const HATCH_MS: u64 = 1500;
const EAT_MS: u64 = 1500;
const PLAY_MS: u64 = 1200;
const HEART_MS: u64 = 1500;
const BUBBLES_MS: u64 = 900;

/// A need below this makes the creature sad.
pub const SAD_BELOW: u8 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// First start: pick the area, then the egg appears.
    AreaSelect { choice: u8 },
    Egg,
    Hatch { start_ms: u64 },
    Main,
    /// The food picker over the main screen.
    Feed,
    Menu,
    Settings,
}

/// What the host should do after an input or an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Play this sound (file name in `snd/` without the extension).
    Sound(&'static str),
    /// The state changed in a way that should be saved.
    Save,
    /// The player wants to set the clock (the host shows the clock dialog).
    SetClockRequested,
    BrightnessChanged(u8),
    VolumeChanged(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Transient {
    Eat,
    Play,
}

/// Which animation of the creature to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    Idle,
    Eat,
    Play,
    Sleep,
    Sad,
}

pub struct App {
    pub game: Option<Game>,
    pub settings: Settings,
    scene: Scene,
    transient: Option<(Transient, u64)>,
    heart_until: u64,
    bubbles_until: u64,
}

/// Row indexes in the menu and in the settings.
const MENU_ROWS: usize = 3;
pub const SETTINGS_ROWS: usize = 7;

impl App {
    /// A fresh start: nothing saved, the area choice comes first.
    pub fn new(settings: Settings) -> Self {
        Self { game: None, settings, scene: Scene::AreaSelect { choice: 0 }, transient: None, heart_until: 0, bubbles_until: 0 }
    }

    /// Continue a saved game.
    pub fn with_game(game: Game, settings: Settings) -> Self {
        let scene = if game.is_egg() { Scene::Egg } else { Scene::Main };
        Self { game: Some(game), settings, scene, transient: None, heart_until: 0, bubbles_until: 0 }
    }

    pub fn scene(&self) -> Scene {
        self.scene
    }

    pub fn language(&self) -> Language {
        self.settings.language
    }

    /// The animation to show for the creature now.
    pub fn pose(&self, now_ms: u64) -> (Pose, u64) {
        let Some(g) = &self.game else { return (Pose::Idle, 0) };
        if g.sleeping {
            return (Pose::Sleep, 0);
        }
        if let Some((kind, start)) = self.transient {
            let (dur, pose) = match kind {
                Transient::Eat => (EAT_MS, Pose::Eat),
                Transient::Play => (PLAY_MS, Pose::Play),
            };
            if now_ms < start + dur {
                return (pose, start);
            }
        }
        if g.needs.lowest() < SAD_BELOW {
            (Pose::Sad, 0)
        } else {
            (Pose::Idle, 0)
        }
    }

    pub fn heart_active(&self, now_ms: u64) -> Option<u64> {
        (now_ms < self.heart_until).then(|| self.heart_until - now_ms)
    }

    pub fn bubbles_active(&self, now_ms: u64) -> bool {
        now_ms < self.bubbles_until
    }

    /// The screen goes off (PWR short press) or on; the night rule of the game depends on it.
    pub fn set_screen_off(&mut self, off: bool) {
        if let Some(g) = self.game.as_mut() {
            g.set_screen_off(off);
        }
    }

    /// Bring the game up to date with the clock while running (call about once a second).
    pub fn update<R: Rng + ?Sized>(&mut self, now_unix: u64, now_ms: u64, rng: &mut R) -> Vec<Event> {
        self.advance(now_unix, now_ms, Catchup::Live, rng)
    }

    /// Catch up after the device was off or in light sleep.
    pub fn resume<R: Rng + ?Sized>(&mut self, now_unix: u64, now_ms: u64, rng: &mut R) -> Vec<Event> {
        self.advance(now_unix, now_ms, Catchup::Offline, rng)
    }

    fn advance<R: Rng + ?Sized>(&mut self, now_unix: u64, now_ms: u64, mode: Catchup, rng: &mut R) -> Vec<Event> {
        let mut ev = Vec::new();
        if let Some(g) = self.game.as_mut() {
            let r = g.advance(now_unix, mode, rng);
            if r.hatched {
                self.scene = Scene::Hatch { start_ms: now_ms };
                ev.push(Event::Sound("hatch"));
                ev.push(Event::Save);
            }
            if r.slip_ups > 0 && mode == Catchup::Live {
                ev.push(Event::Sound("hungry"));
            }
        }
        if let Scene::Hatch { start_ms } = self.scene {
            if now_ms.saturating_sub(start_ms) >= HATCH_MS {
                self.scene = Scene::Main;
            }
        }
        ev
    }

    /// A finished touch gesture.
    pub fn handle<R: Rng + ?Sized>(&mut self, gesture: Gesture, now_unix: u64, now_ms: u64, rng: &mut R) -> Vec<Event> {
        let mut ev = Vec::new();
        match self.scene {
            Scene::AreaSelect { choice } => self.area_select(gesture, choice, now_unix, &mut ev),
            Scene::Egg => match gesture {
                Gesture::Tap(_) => self.tap_egg(now_ms, rng, &mut ev),
                Gesture::SwipeUp => self.scene = Scene::Menu,
                _ => {}
            },
            Scene::Hatch { .. } => {}
            Scene::Main => self.main_screen(gesture, now_ms, &mut ev),
            Scene::Feed => self.feed_picker(gesture, now_ms, &mut ev),
            Scene::Menu => self.menu(gesture, &mut ev),
            Scene::Settings => self.settings_screen(gesture, &mut ev),
        }
        ev
    }

    fn area_select(&mut self, g: Gesture, choice: u8, now_unix: u64, ev: &mut Vec<Event>) {
        let count = Area::ALL.len() as u8;
        let step = |d: i8| Scene::AreaSelect { choice: (choice as i8 + d).rem_euclid(count as i8) as u8 };
        match g {
            Gesture::SwipeLeft => self.scene = step(1),
            Gesture::SwipeRight => self.scene = step(-1),
            Gesture::Tap(p) => {
                let (x, y) = (i32::from(p.x), i32::from(p.y));
                if AREA_NEXT.contains(x, y) {
                    self.scene = step(1);
                } else if AREA_PREV.contains(x, y) {
                    self.scene = step(-1);
                } else if AREA_OK.inflate(6).contains(x, y) {
                    let area = Area::from_index(choice).unwrap_or(Area::ALL[0]);
                    self.game = Some(Game::new(now_unix, area));
                    self.scene = Scene::Egg;
                    ev.push(Event::Sound("menu"));
                    ev.push(Event::Save);
                }
            }
            _ => {}
        }
    }

    fn tap_egg<R: Rng + ?Sized>(&mut self, now_ms: u64, rng: &mut R, ev: &mut Vec<Event>) {
        let Some(g) = self.game.as_mut() else { return };
        match g.tap_egg(rng) {
            Ok(out) if out.hatched => {
                self.scene = Scene::Hatch { start_ms: now_ms };
                ev.push(Event::Sound("hatch"));
                ev.push(Event::Save);
            }
            Ok(_) => ev.push(Event::Sound("tap")),
            Err(_) => self.scene = Scene::Main,
        }
    }

    fn main_screen(&mut self, g: Gesture, now_ms: u64, ev: &mut Vec<Event>) {
        let p = match g {
            Gesture::Tap(p) => p,
            Gesture::SwipeUp => {
                self.scene = Scene::Menu;
                return;
            }
            _ => return,
        };
        let (x, y) = (i32::from(p.x), i32::from(p.y));
        let App { game, scene, transient, heart_until, bubbles_until, .. } = self;
        let Some(game) = game.as_mut() else { return };

        if game.evolution_offered() && EVOLVE_BUTTON.inflate(8).contains(x, y) {
            if game.evolve() {
                *heart_until = now_ms + HEART_MS;
                ev.push(Event::Sound("evolve"));
                ev.push(Event::Save);
            }
            return;
        }
        if TITLE.inflate(4).contains(x, y) {
            *scene = Scene::Menu;
            return;
        }
        for i in 0..4 {
            if !action_icon(i).inflate(6).contains(x, y) {
                continue;
            }
            match i {
                0 => *scene = Scene::Feed,
                1 => {
                    let r = game.play();
                    if finish(heart_until, r, "play", now_ms, ev).is_some() {
                        *transient = Some((Transient::Play, now_ms));
                    }
                }
                2 => {
                    let r = game.clean();
                    if finish(heart_until, r, "clean", now_ms, ev).is_some() {
                        *bubbles_until = now_ms + BUBBLES_MS;
                    }
                }
                _ => {
                    let falls_asleep = !game.sleeping;
                    let r = game.toggle_light();
                    finish(heart_until, r, if falls_asleep { "sleep" } else { "wake" }, now_ms, ev);
                }
            }
            return;
        }
        if CREATURE_BODY.contains(x, y) {
            let r = game.caress();
            finish(heart_until, r, "caress", now_ms, ev);
        }
    }

    fn feed_picker(&mut self, g: Gesture, now_ms: u64, ev: &mut Vec<Event>) {
        let p = match g {
            Gesture::Tap(p) => p,
            _ => {
                self.scene = Scene::Main;
                return;
            }
        };
        let (x, y) = (i32::from(p.x), i32::from(p.y));
        let App { game, scene, transient, heart_until, .. } = self;
        *scene = Scene::Main;
        let Some(game) = game.as_mut() else { return };
        for i in 0..4usize {
            if !food_icon(i).inflate(8).contains(x, y) {
                continue;
            }
            let (res, sound) = if i < 3 { (game.feed(i as u8), "feed") } else { (game.feed_candy(), "candy") };
            let loved = matches!(res, Ok(o) if o.heart);
            if finish(heart_until, res, if loved { "favorite" } else { sound }, now_ms, ev).is_some() {
                *transient = Some((Transient::Eat, now_ms));
            }
            return;
        }
    }

    fn menu(&mut self, g: Gesture, ev: &mut Vec<Event>) {
        let p = match g {
            Gesture::Tap(p) => p,
            _ => {
                self.scene = Scene::Main;
                return;
            }
        };
        let (x, y) = (i32::from(p.x), i32::from(p.y));
        self.scene = Scene::Main;
        for i in 0..MENU_ROWS {
            if menu_row(i).contains(x, y) {
                ev.push(Event::Sound("menu"));
                match i {
                    0 => ev.push(Event::SetClockRequested),
                    1 => self.scene = Scene::Settings,
                    _ => {}
                }
                return;
            }
        }
    }

    fn settings_screen(&mut self, g: Gesture, ev: &mut Vec<Event>) {
        let p = match g {
            Gesture::Tap(p) => p,
            Gesture::SwipeDown => {
                self.scene = Scene::Main;
                return;
            }
            _ => return,
        };
        let (x, y) = (i32::from(p.x), i32::from(p.y));
        for i in 0..SETTINGS_ROWS {
            let row = settings_row(i);
            if !row.inflate(2).contains(x, y) {
                continue;
            }
            let dir = if row_left(row).contains(x, y) { -1 } else { 1 };
            self.adjust(i, dir, ev);
            return;
        }
    }

    /// Change one setting by one step (`dir` -1 or +1; toggles ignore the direction).
    fn adjust(&mut self, row: usize, dir: i32, ev: &mut Vec<Event>) {
        match row {
            0 => {
                self.settings.language = if self.settings.language == Language::De { Language::En } else { Language::De };
            }
            1 => {
                let b = (i32::from(self.settings.brightness) + dir * 16).clamp(16, 255) as u8;
                self.settings.brightness = b;
                ev.push(Event::BrightnessChanged(b));
            }
            2 => {
                let v = (i32::from(self.settings.volume) + dir * 10).clamp(0, 100) as u8;
                self.settings.volume = v;
                ev.push(Event::VolumeChanged(v));
            }
            3 => self.settings.sound_on = !self.settings.sound_on,
            4 => {
                if let Some(g) = self.game.as_mut() {
                    let next = i32::from(g.tz_offset_min) + dir * 60;
                    if let Ok(next) = i16::try_from(next) {
                        let _ = g.set_timezone(next); // out of range: the value stays
                    }
                }
            }
            5 => {
                if let Some(g) = self.game.as_mut() {
                    let n = Area::ALL.len() as i32;
                    let next = (i32::from(g.area.index()) + dir).rem_euclid(n) as u8;
                    g.set_area(Area::from_index(next).unwrap_or(g.area));
                }
            }
            _ => {
                self.scene = Scene::Main;
                return;
            }
        }
        ev.push(Event::Sound("tap"));
        ev.push(Event::Save);
    }
}

/// Apply the result of an action: sound and save on success, an error sound otherwise.
fn finish(heart_until: &mut u64, res: Result<Outcome, ActionError>, sound: &'static str, now_ms: u64, ev: &mut Vec<Event>) -> Option<Outcome> {
    match res {
        Ok(out) => {
            if out.heart {
                *heart_until = now_ms + HEART_MS;
            }
            ev.push(Event::Sound(sound));
            ev.push(Event::Save);
            Some(out)
        }
        Err(_) => {
            ev.push(Event::Sound("error"));
            None
        }
    }
}
