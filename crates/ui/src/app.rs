//! The state of the screens and what a touch does. No pixels in here (see `render`), and no game
//! rules (see `murlocgotchi_core`): this connects the two.
use crate::battery::Battery;
use crate::bag::BagGame;
use crate::creature_meta::CreatureMeta;
use crate::effects::Cheers;
use crate::fight::{FightView, Phase as FightPhase};
use crate::i18n::Key;
use crate::fishing::{FishGame, Phase, RESULT_GUARD_MS, RESULT_MS};
use crate::layout::*;
use crate::meditation::MeditationGame;
use crate::render::effective_skin;
use crate::runes::RuneGame;
use crate::training::{Session, Tick};
use alloc::vec::Vec;
use murlocgotchi_core::values::SKIN_POOL_ALL;
use murlocgotchi_core::{ActionError, Area, BattleAction, BattleOutcome, Catchup, Game, Language, Outcome, Rng, Settings, Stage, Trained};
use murlocgotchi_hw_drivers::gesture::Gesture;
use murlocgotchi_hw_drivers::pcf85063::DateTime;

/// How long the hatching animation shows (eight frames and a moment of calm).
pub const HATCH_MS: u64 = 1500;
const EAT_MS: u64 = 1500;
const PLAY_MS: u64 = 1200;
/// How long the evolve pose shows (the stars shine a little shorter, see `effects::STARS_MS`).
pub const EVOLVE_MS: u64 = 2400;
const HEART_MS: u64 = 1500;
const BUBBLES_MS: u64 = 900;
/// How long the hint about a refused action stays (the area keeps being redrawn a little longer,
/// so that its removal is drawn too).
pub const HINT_MS: u64 = 1800;
/// How often the animated area is redrawn, usually (a training game says how often it wants it).
const ANIM_MS: u64 = 100;

/// A need below this makes the creature sad.
pub const SAD_BELOW: u8 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// The very first start: pick the language (it cannot be changed later, only here).
    LanguageSelect,
    /// First start: pick the area, then the egg appears. The area belongs to a new egg: it is
    /// chosen here and nowhere else.
    AreaSelect { choice: u8 },
    Egg,
    Hatch { start_ms: u64 },
    Main,
    /// The food picker over the main screen.
    Feed,
    Menu,
    Settings,
    /// The choice of a specialization (the offer is [`Game::specialization_offer`]).
    Specialize,
    /// The five attributes with their training.
    Stats,
    /// The list of mini games, opened by the controller icon.
    Games,
    /// The mini game "catch fish" (its state is in [`App::fishing`]).
    Fishing,
    /// The other training games: the punching bag, the rune memory, the meditation.
    Bag,
    Runes,
    Meditation,
    /// A fight against an enemy (its state is in [`App::fight`]).
    Battle,
    /// The clock dialog. `first` = the first start, after it the egg shows.
    SetClock { first: bool },
    /// The saved game is from a newer version of the game: play without saving (it stays on the
    /// device) or erase it and start anew. With `confirm` the question "really erase?" shows.
    NewerSave { confirm: bool },
}

impl Scene {
    /// One of the training games runs (or shows its results).
    pub fn is_game(self) -> bool {
        matches!(self, Scene::Fishing | Scene::Bag | Scene::Runes | Scene::Meditation)
    }
}

/// What the host should do after an input or an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Play this sound (file name in `snd/` without the extension).
    Sound(&'static str),
    /// The state changed in a way that should be saved.
    Save,
    /// The player set the clock: this is the new time (UTC seconds). The host writes it to the RTC.
    ClockSet(u64),
    BrightnessChanged(u8),
    VolumeChanged(u8),
    /// The player chose to erase the saved game of a newer version: the host wipes the storage so
    /// that the new game can be saved from now on.
    EraseSave,
}

/// The mini games the controller icon offers. A new game: add it here, give it a name in `i18n`
/// (`Key::GameFishing` is the model) and start it in [`App::start_game`]. The list has room for
/// [`GAME_SLOTS`] games; more need a scrolling list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MiniGame {
    Bag,
    Fishing,
    Runes,
    Meditation,
}

impl MiniGame {
    /// The games in the order of the list.
    pub const ALL: [MiniGame; 4] = [MiniGame::Bag, MiniGame::Fishing, MiniGame::Runes, MiniGame::Meditation];

    /// The row of the game in the list of games.
    pub fn index(self) -> usize {
        self as usize
    }
}

const _: () = assert!(MiniGame::ALL.len() <= GAME_SLOTS);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Transient {
    /// Eating the food with this number (0 to 2 the meals, 3 the treat).
    Eat(u8),
    Play,
    /// An evolution or a specialization has just happened.
    Evolve,
}

/// Which animation of the creature to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    Idle,
    Eat,
    Play,
    Sleep,
    Sad,
    /// Unwell, see [`Game::is_sick`]: the stunned look (slot `stun`, else `sad`).
    Sick,
    /// Evolving or specializing, right after it happened (slot `evolve`, else `play`).
    Evolve,
}

/// What the clock dialog shows: local time (as on the player's watch) and the time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockEdit {
    pub tz_min: i16,
    pub local: DateTime,
}

impl ClockEdit {
    pub fn new(now_unix: u64, tz_min: i16) -> Self {
        Self { tz_min, local: DateTime::from_unix(now_unix).shifted(i64::from(tz_min) * 60) }
    }

    /// The time as UTC seconds.
    pub fn utc_unix(&self) -> u64 {
        (self.local.to_unix() as i64 - i64::from(self.tz_min) * 60).max(0) as u64
    }

    /// The value of field `i`: year, month, day, hour, minute.
    pub fn value(&self, i: usize) -> u16 {
        let l = &self.local;
        match i {
            0 => l.year,
            1 => u16::from(l.month),
            2 => u16::from(l.day),
            3 => u16::from(l.hour),
            _ => u16::from(l.minute),
        }
    }

    fn days_in_month(year: u16, month: u8) -> u8 {
        match month {
            2 => {
                if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                    29
                } else {
                    28
                }
            }
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    /// One step up (`dir` = 1) or down (-1) in field `i`; fields wrap around, the day stays valid.
    pub fn step(&mut self, i: usize, dir: i32) {
        let l = &mut self.local;
        let wrap = |v: i32, lo: i32, hi: i32| if v > hi { lo } else if v < lo { hi } else { v };
        match i {
            0 => l.year = (i32::from(l.year) + dir).clamp(2025, 2099) as u16,
            1 => l.month = wrap(i32::from(l.month) + dir, 1, 12) as u8,
            2 => l.day = wrap(i32::from(l.day) + dir, 1, i32::from(Self::days_in_month(l.year, l.month))) as u8,
            3 => l.hour = wrap(i32::from(l.hour) + dir, 0, 23) as u8,
            _ => l.minute = wrap(i32::from(l.minute) + dir, 0, 59) as u8,
        }
        l.day = l.day.min(Self::days_in_month(l.year, l.month));
        l.second = 0;
        // recompute the weekday
        self.local = DateTime::from_unix(self.local.to_unix());
    }

    /// One hour more or less of time zone; the local time on the dialog stays as typed.
    pub fn step_zone(&mut self, dir: i32) {
        let next = i32::from(self.tz_min) + dir * 60;
        if let Ok(next) = i16::try_from(next) {
            if (-720..=840).contains(&next) {
                self.tz_min = next;
            }
        }
    }
}

pub struct App {
    pub game: Option<Game>,
    pub settings: Settings,
    pub clock: ClockEdit,
    scene: Scene,
    transient: Option<(Transient, u64)>,
    /// The short text over the main screen that explains a refused action, and when it began.
    hint: Option<(Key, u64)>,
    heart_until: u64,
    bubbles_until: u64,
    /// Until when the flight of the food (it comes in from the right of the mouth, beyond the redraw
    /// box of a measured creature) still has to be redrawn: the meal and two animation steps after.
    food_until: u64,
    /// The training game that runs (or shows its results) while a game scene is on.
    session: Option<Session>,
    /// The result of the game has been given to the murloc (needs, bond, experience, training) already.
    settled: bool,
    /// What the murloc got from it (the results screen shows it); `None` if it could not train.
    trained: Option<Trained>,
    /// The game earned a heart (a gain of 5 or more); it shows when the murloc is back on screen.
    training_heart: bool,
    /// The saved game is from a newer version: the notice comes after the language choice.
    newer_save: bool,
    /// With `newer_save`: the save is older or damaged instead (other wording in the notice).
    unreadable_save: bool,
    /// What the power chip reports; `None` when there is no battery or it could not be read.
    battery: Option<Battery>,
    /// The skins that may hatch (see [`Game::skin_pool`]); given to every game this app makes.
    skin_pool: u8,
    /// What the importer measured about the creature on the card (mouth, boxes); empty = the
    /// numbers of the placeholder creature.
    creature_meta: CreatureMeta,
    /// The fight that runs (or shows its result) while the battle scene is on.
    fight: Option<FightView>,
    /// The stars of a level-up, an evolution or a specialization (see `effects`).
    cheers: Cheers,
}

/// Row indexes in the menu and in the settings.
const MENU_ROWS: usize = 4;
pub const SETTINGS_ROWS: usize = 4;

impl App {
    /// The very first start of a device: the language is asked first, then the area.
    pub fn first_start(settings: Settings) -> Self {
        let mut app = Self::new(settings);
        app.scene = Scene::LanguageSelect;
        app
    }

    /// The start with a saved game of a newer version that this firmware cannot read: the language
    /// is asked first (its own settings cannot be read), then the notice. Nothing is saved until
    /// the player chooses to erase it ([`Event::EraseSave`]).
    pub fn newer_save_start(settings: Settings) -> Self {
        let mut app = Self::first_start(settings);
        app.newer_save = true;
        app
    }

    /// Like [`App::newer_save_start`], for a save of an OLDER version or a damaged one: the same
    /// choice (play without saving, or erase), other wording. The old save is never replaced
    /// silently.
    pub fn unreadable_save_start(settings: Settings) -> Self {
        let mut app = Self::newer_save_start(settings);
        app.unreadable_save = true;
        app
    }

    /// True while the notice is about an older or damaged save, not a newer one.
    pub fn save_is_unreadable(&self) -> bool {
        self.unreadable_save
    }

    /// A fresh start: nothing saved, the area choice comes first (the language is the one in
    /// `settings`).
    pub fn new(settings: Settings) -> Self {
        Self { game: None, settings, clock: ClockEdit::new(0, 0), scene: Scene::AreaSelect { choice: 0 }, transient: None, hint: None, heart_until: 0, bubbles_until: 0, food_until: 0, session: None, settled: false, trained: None, training_heart: false, newer_save: false, unreadable_save: false, battery: None, skin_pool: SKIN_POOL_ALL, creature_meta: CreatureMeta::default(), fight: None, cheers: Cheers::default() }
    }

    /// Continue a saved game.
    pub fn with_game(mut game: Game, settings: Settings) -> Self {
        // an egg that is loaded keeps the color it has (the one chosen when it was made)
        if game.is_egg() {
            game.skin_chosen = true;
        }
        let scene = if game.is_egg() { Scene::Egg } else { Scene::Main };
        let clock = ClockEdit::new(game.last_unix, game.tz_offset_min);
        Self { game: Some(game), settings, clock, scene, transient: None, hint: None, heart_until: 0, bubbles_until: 0, food_until: 0, session: None, settled: false, trained: None, training_heart: false, newer_save: false, unreadable_save: false, battery: None, skin_pool: SKIN_POOL_ALL, creature_meta: CreatureMeta::default(), fight: None, cheers: Cheers::default() }
    }

    pub fn scene(&self) -> Scene {
        self.scene
    }

    pub fn language(&self) -> Language {
        self.settings.language
    }

    /// Tell the app what the battery reports (the host reads it every few seconds). A new value
    /// shows on the next full drawing.
    pub fn set_battery(&mut self, battery: Option<Battery>) {
        self.battery = battery;
    }

    pub fn battery(&self) -> Option<Battery> {
        self.battery
    }

    /// Look up the meta file of the creature that is on the screen now (call it whenever the
    /// stage or the skin changes, and at the start). Without a file the placeholder numbers stay.
    pub fn refresh_creature_meta(&mut self, assets: &dyn crate::assets::Assets) {
        self.creature_meta = match self.game.as_ref() {
            Some(g) if g.stage == Stage::Baby => CreatureMeta::load(assets, 'b', effective_skin(assets, 'b', g.skin)),
            Some(g) if g.stage == Stage::Murloc => CreatureMeta::load(assets, 'a', effective_skin(assets, 'a', g.skin)),
            _ => CreatureMeta::default(),
        };
    }

    pub fn creature_meta(&self) -> &CreatureMeta {
        &self.creature_meta
    }

    /// Tell the app which skins are installed (one bit each, from [`crate::installed_skins`]): only
    /// those hatch. A pool of 0 (no pictures on the card) keeps every skin possible.
    pub fn set_skin_pool(&mut self, pool: u8) {
        self.skin_pool = if pool == 0 { SKIN_POOL_ALL } else { pool };
        if let Some(g) = self.game.as_mut() {
            g.set_skin_pool(self.skin_pool);
        }
    }

    /// The host was busy for a while (a slow load): the hatching animation starts again from
    /// here instead of having run out meanwhile.
    pub fn restart_hatch(&mut self, now_ms: u64) {
        if let Scene::Hatch { start_ms } = &mut self.scene {
            *start_ms = now_ms;
        }
    }

    /// The training game that runs now (or shows its results), while there is one.
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    /// The fishing game, while there is one.
    pub fn fishing(&self) -> Option<&FishGame> {
        match &self.session {
            Some(Session::Fishing(g)) => Some(g),
            _ => None,
        }
    }

    /// The punching bag game, while there is one.
    pub fn bag(&self) -> Option<&BagGame> {
        match &self.session {
            Some(Session::Bag(g)) => Some(g),
            _ => None,
        }
    }

    /// The rune memory game, while there is one.
    pub fn runes(&self) -> Option<&RuneGame> {
        match &self.session {
            Some(Session::Runes(g)) => Some(g),
            _ => None,
        }
    }

    /// The meditation game, while there is one.
    pub fn meditation(&self) -> Option<&MeditationGame> {
        match &self.session {
            Some(Session::Meditation(g)) => Some(g),
            _ => None,
        }
    }

    /// The fight that runs now (or shows its result), while there is one.
    pub fn fight(&self) -> Option<&FightView> {
        self.fight.as_ref()
    }

    /// What the murloc got from the game that has ended (shown on its results screen).
    pub fn trained(&self) -> Option<Trained> {
        self.trained
    }

    /// How often the host should redraw the animated area now.
    pub fn animation_interval_ms(&self) -> u64 {
        match (self.scene.is_game(), &self.session) {
            (true, Some(s)) => s.animation_ms(),
            _ => ANIM_MS,
        }
    }

    /// The host has drawn the screen (all of it or the animated area): from here on only what has
    /// moved since needs to be drawn again.
    pub fn mark_drawn(&mut self) {
        if let Some(s) = self.session.as_mut() {
            s.mark_drawn();
        }
    }

    /// The animation to show for the creature now.
    pub fn pose(&self, now_ms: u64) -> (Pose, u64) {
        let Some(g) = &self.game else { return (Pose::Idle, 0) };
        if g.sleeping {
            return (Pose::Sleep, 0);
        }
        if let Some((kind, start)) = self.transient {
            let (dur, pose) = match kind {
                Transient::Eat(_) => (EAT_MS, Pose::Eat),
                Transient::Play => (PLAY_MS, Pose::Play),
                Transient::Evolve => (EVOLVE_MS, Pose::Evolve),
            };
            if now_ms < start + dur {
                return (pose, start);
            }
        }
        if g.is_sick() {
            (Pose::Sick, 0)
        } else if g.needs.lowest() < SAD_BELOW {
            (Pose::Sad, 0)
        } else {
            (Pose::Idle, 0)
        }
    }

    /// The food being eaten (0 to 2 the meals, 3 the treat) while the eating animation runs.
    pub fn eating(&self, now_ms: u64) -> Option<u8> {
        match self.transient {
            Some((Transient::Eat(food), start)) if now_ms < start + EAT_MS => Some(food),
            _ => None,
        }
    }

    /// How long the murloc has been eating, while the eating animation runs.
    pub fn eating_for(&self, now_ms: u64) -> Option<u64> {
        match self.transient {
            Some((Transient::Eat(_), start)) if now_ms < start + EAT_MS => Some(now_ms.saturating_sub(start)),
            _ => None,
        }
    }

    /// How long the stars of a level-up have been shining, while they do.
    pub fn stars_active(&self, now_ms: u64) -> Option<u64> {
        self.cheers.stars_since(now_ms)
    }

    /// The box the creature and its effects are redrawn in while the main screen moves: the one
    /// the importer measured for the creature, or the placeholder's.
    pub fn creature_anim_box(&self) -> Rect {
        self.creature_meta.anim_on_screen(CREATURE_ANIM)
    }

    pub fn heart_active(&self, now_ms: u64) -> Option<u64> {
        (now_ms < self.heart_until).then(|| self.heart_until - now_ms)
    }

    pub fn bubbles_active(&self, now_ms: u64) -> bool {
        now_ms < self.bubbles_until
    }

    /// The text that explains why the last action was refused, while it shows.
    pub fn hint(&self, now_ms: u64) -> Option<Key> {
        self.hint.filter(|&(_, start)| now_ms >= start && now_ms < start + HINT_MS).map(|(key, _)| key)
    }

    /// Whether the area of the hint still needs drawing: while it shows and for two animation
    /// steps after, so the host draws the picture without it once.
    fn hint_area_dirty(&self, now_ms: u64) -> bool {
        self.hint.is_some_and(|(_, start)| now_ms >= start && now_ms < start + HINT_MS + 2 * ANIM_MS)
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
            // the time alone gave a level while the murloc is on the main screen: the stars (no sound)
            if r.leveled_up && !r.hatched && mode == Catchup::Live && self.scene == Scene::Main {
                self.cheers.start_stars(now_ms);
            }
        }
        // the night rule put the murloc to bed in the middle of the game: it is over, nothing to give
        if (self.scene.is_game() || matches!(self.scene, Scene::Games | Scene::Battle)) && self.game.as_ref().is_some_and(|g| g.sleeping) {
            self.session = None;
            self.fight = None;
            self.scene = Scene::Main;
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
            Scene::LanguageSelect => self.language_select(gesture, &mut ev),
            Scene::AreaSelect { choice } => self.area_select(gesture, choice, now_unix, rng, &mut ev),
            Scene::Egg => match gesture {
                Gesture::Tap(_) => self.tap_egg(now_ms, rng, &mut ev),
                Gesture::SwipeUp => self.scene = Scene::Menu,
                _ => {}
            },
            Scene::Hatch { .. } => {}
            Scene::Main => self.main_screen(gesture, now_ms, rng, &mut ev),
            Scene::Battle => self.battle_screen(gesture, now_ms, rng, &mut ev),
            Scene::Feed => self.feed_picker(gesture, now_ms, &mut ev),
            Scene::Menu => self.menu(gesture, now_unix, &mut ev),
            Scene::Settings => self.settings_screen(gesture, &mut ev),
            Scene::Specialize => self.specialize_screen(gesture, now_ms, &mut ev),
            Scene::Stats => {
                // a tap or any gesture leaves
                self.scene = Scene::Main;
            }
            Scene::Games => self.games_menu(gesture, now_ms, rng, &mut ev),
            Scene::Fishing | Scene::Bag | Scene::Runes | Scene::Meditation => self.game_screen(gesture, now_ms, &mut ev),
            Scene::SetClock { first } => self.clock_screen(gesture, first, &mut ev),
            Scene::NewerSave { confirm } => self.newer_save_screen(gesture, confirm, &mut ev),
        }
        ev
    }

    /// The notice about a saved game of a newer version. First screen: the top button plays on
    /// without saving (the old save stays on the device), the bottom one asks whether to erase it.
    /// The question has the erasing button on top and "cancel" at the bottom, so a second tap in
    /// the same place cannot erase by mistake.
    fn newer_save_screen(&mut self, g: Gesture, confirm: bool, ev: &mut Vec<Event>) {
        let Gesture::Tap(p) = g else { return };
        let (x, y) = (i32::from(p.x), i32::from(p.y));
        let top = NOTICE_TOP.inflate(4).contains(x, y);
        let bottom = NOTICE_BOTTOM.inflate(4).contains(x, y);
        if !top && !bottom {
            return;
        }
        ev.push(Event::Sound("menu"));
        match (confirm, top) {
            (false, true) => {
                self.newer_save = false;
                self.unreadable_save = false;
                self.scene = Scene::AreaSelect { choice: 0 };
            }
            (false, false) => self.scene = Scene::NewerSave { confirm: true },
            (true, true) => {
                self.newer_save = false;
                self.unreadable_save = false;
                self.scene = Scene::AreaSelect { choice: 0 };
                ev.push(Event::EraseSave);
            }
            (true, false) => self.scene = Scene::NewerSave { confirm: false },
        }
    }

    fn language_select(&mut self, g: Gesture, ev: &mut Vec<Event>) {
        let Gesture::Tap(p) = g else { return };
        let (x, y) = (i32::from(p.x), i32::from(p.y));
        let language = if LANG_DE.inflate(4).contains(x, y) {
            Language::De
        } else if LANG_EN.inflate(4).contains(x, y) {
            Language::En
        } else {
            return;
        };
        self.settings.language = language;
        self.scene = if self.newer_save { Scene::NewerSave { confirm: false } } else { Scene::AreaSelect { choice: 0 } };
        ev.push(Event::Sound("menu"));
    }

    fn area_select<R: Rng + ?Sized>(&mut self, g: Gesture, choice: u8, now_unix: u64, rng: &mut R, ev: &mut Vec<Event>) {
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
                    let mut game = Game::new(now_unix, area);
                    game.set_skin_pool(self.skin_pool);
                    // the color is rolled now, not at hatching: the device can load its pictures
                    // while the egg is tapped
                    game.choose_skin(rng);
                    self.game = Some(game);
                    self.clock = ClockEdit::new(now_unix, 0);
                    self.scene = Scene::SetClock { first: true };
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

    fn main_screen<R: Rng + ?Sized>(&mut self, g: Gesture, now_ms: u64, rng: &mut R, ev: &mut Vec<Event>) {
        let p = match g {
            Gesture::Tap(p) => p,
            Gesture::SwipeUp => {
                self.scene = Scene::Menu;
                return;
            }
            _ => return,
        };
        let (x, y) = (i32::from(p.x), i32::from(p.y));
        let body = self.creature_meta.body_on_screen(CREATURE_BODY);
        let App { game, scene, heart_until, bubbles_until, fight, cheers, transient, hint, .. } = self;
        let Some(game) = game.as_mut() else { return };

        // the sword: a fight, if the murloc is up to one
        if FIGHT_BUTTON.inflate(8).contains(x, y) && game.can_fight().is_ok() {
            if let Some(view) = FightView::start(game, rng) {
                *fight = Some(view);
                *scene = Scene::Battle;
                ev.push(Event::Sound("menu"));
                return;
            }
        }
        if game.specialization_offer().is_some() && EVOLVE_BUTTON.inflate(8).contains(x, y) {
            *scene = Scene::Specialize;
            ev.push(Event::Sound("menu"));
            return;
        }
        if game.evolution_offered() && EVOLVE_BUTTON.inflate(8).contains(x, y) {
            if game.evolve() {
                *heart_until = now_ms + HEART_MS;
                *transient = Some((Transient::Evolve, now_ms));
                cheers.start_stars(now_ms);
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
                // the controller: a list of the games to choose from
                1 => match game.can_play() {
                    Ok(()) => {
                        *scene = Scene::Games;
                        ev.push(Event::Sound("menu"));
                    }
                    Err(e) => refuse(hint, e, now_ms, ev),
                },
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
        if body.contains(x, y) {
            let r = game.caress();
            finish(heart_until, r, "caress", now_ms, ev);
        }
    }

    /// The choice of a specialization: the strongest pair first, then "later". A tap on a choice
    /// takes it (with a heart), "later" puts the offer off until the next level, anything else
    /// leaves the offer as it is.
    fn specialize_screen(&mut self, g: Gesture, now_ms: u64, ev: &mut Vec<Event>) {
        let Gesture::Tap(p) = g else {
            self.scene = Scene::Main;
            return;
        };
        let (x, y) = (i32::from(p.x), i32::from(p.y));
        let Some(game) = self.game.as_mut() else {
            self.scene = Scene::Main;
            return;
        };
        let Some(offer) = game.specialization_offer() else {
            self.scene = Scene::Main;
            return;
        };
        for (i, choice) in offer.choices().enumerate() {
            if specialize_row(i).contains(x, y) {
                if game.specialize(choice) {
                    self.heart_until = now_ms + HEART_MS;
                    self.transient = Some((Transient::Evolve, now_ms));
                    self.cheers.start_stars(now_ms);
                    ev.push(Event::Sound("evolve"));
                    ev.push(Event::Save);
                }
                self.scene = Scene::Main;
                return;
            }
        }
        if specialize_row(offer.len()).contains(x, y) {
            game.decline_specialization();
            ev.push(Event::Sound("menu"));
            ev.push(Event::Save);
            self.scene = Scene::Main;
        }
    }

    /// The list of games: a tap on a game starts it, a tap beside the rows, on "back" or any
    /// other gesture goes back to the murloc.
    fn games_menu<R: Rng + ?Sized>(&mut self, g: Gesture, now_ms: u64, rng: &mut R, ev: &mut Vec<Event>) {
        let Gesture::Tap(p) = g else {
            self.scene = Scene::Main;
            return;
        };
        let (x, y) = (i32::from(p.x), i32::from(p.y));
        self.scene = Scene::Main;
        for (i, game) in MiniGame::ALL.into_iter().enumerate() {
            if games_row(i).contains(x, y) {
                self.start_game(game, now_ms, rng, ev);
                return;
            }
        }
        if games_row(MiniGame::ALL.len()).contains(x, y) {
            ev.push(Event::Sound("menu"));
        }
    }

    /// Start a mini game, if the murloc is up to it (it may have gone to bed since the list opened).
    fn start_game<R: Rng + ?Sized>(&mut self, game: MiniGame, now_ms: u64, rng: &mut R, ev: &mut Vec<Event>) {
        let refused = self.game.as_ref().map_or(Err(ActionError::IsEgg), Game::can_play);
        if let Err(e) = refused {
            refuse(&mut self.hint, e, now_ms, ev);
            // back on the main screen, where the hint shows
            self.scene = Scene::Main;
            return;
        }
        let (session, scene) = match game {
            MiniGame::Bag => (Session::Bag(BagGame::new(now_ms)), Scene::Bag),
            MiniGame::Fishing => (Session::Fishing(FishGame::new(now_ms)), Scene::Fishing),
            MiniGame::Runes => (Session::Runes(RuneGame::new(now_ms, rng)), Scene::Runes),
            MiniGame::Meditation => (Session::Meditation(MeditationGame::new(now_ms)), Scene::Meditation),
        };
        self.session = Some(session);
        self.settled = false;
        self.trained = None;
        self.scene = scene;
        ev.push(Event::Sound("menu"));
    }

    /// What a touch does in a training game: a tap is the game's own (catch the fish, hit the bag,
    /// pick a rune, tap on the beat), a swipe down leaves (what is reached so far counts), and on
    /// the results a tap goes back to the murloc.
    fn game_screen(&mut self, g: Gesture, now_ms: u64, ev: &mut Vec<Event>) {
        let Some(s) = self.session.as_mut() else {
            self.scene = Scene::Main;
            return;
        };
        match (s.phase(), g) {
            (Phase::Playing, Gesture::Tap(p)) => {
                if let Some(sound) = s.tap(i32::from(p.x), i32::from(p.y), now_ms) {
                    ev.push(Event::Sound(sound));
                }
            }
            (Phase::Playing, Gesture::SwipeDown) => {
                s.finish(now_ms);
                self.settle_training(ev);
                self.leave_training(now_ms);
            }
            (Phase::Over { since_ms }, Gesture::Tap(_) | Gesture::SwipeDown) if now_ms.saturating_sub(since_ms) >= RESULT_GUARD_MS => {
                self.leave_training(now_ms);
            }
            _ => {}
        }
    }

    /// Give the result of the game to the murloc, once: needs, weight, bond, experience and the
    /// training of the game's attribute.
    fn settle_training(&mut self, ev: &mut Vec<Event>) {
        if self.settled {
            return;
        }
        let (Some(s), Some(game)) = (self.session.as_ref(), self.game.as_mut()) else { return };
        self.settled = true;
        if let Ok(t) = game.train(s.kind(), s.score()) {
            self.trained = Some(t);
            self.training_heart = t.outcome.heart;
            self.cheers.level_from_training = t.leveled_up;
            ev.push(Event::Sound(if t.outcome.heart { "favorite" } else { "menu" }));
            ev.push(Event::Save);
        }
    }

    /// Back to the murloc: it shows the play animation, and a heart for a good result.
    fn leave_training(&mut self, now_ms: u64) {
        self.session = None;
        self.trained = None;
        self.scene = Scene::Main;
        self.transient = Some((Transient::Play, now_ms));
        if core::mem::take(&mut self.training_heart) {
            self.heart_until = now_ms + HEART_MS;
        }
        if core::mem::take(&mut self.cheers.level_from_training) {
            self.cheers.start_stars(now_ms);
        }
    }

    /// The fight: while it waits for a choice a tap on attack, defend or flee plays the round; on
    /// the result a tap goes back to the murloc (not in the first moments).
    fn battle_screen<R: Rng + ?Sized>(&mut self, g: Gesture, now_ms: u64, rng: &mut R, ev: &mut Vec<Event>) {
        let Some(view) = self.fight.as_mut() else {
            self.scene = Scene::Main;
            return;
        };
        match (view.phase(), g) {
            (FightPhase::Choose, Gesture::Tap(p)) => {
                let (x, y) = (i32::from(p.x), i32::from(p.y));
                let choices = [(BattleAction::Attack, "tap"), (BattleAction::Defend, "menu"), (BattleAction::Flee, "wake")];
                let Some((_, &(action, sound))) = choices.iter().enumerate().find(|(i, _)| fight_choice(*i).inflate(4).contains(x, y)) else { return };
                view.choose(action, now_ms, rng);
                ev.push(Event::Sound(sound));
                // fleeing has nothing to show: the fight is over at once
                self.advance_fight(now_ms, rng, ev);
            }
            (FightPhase::Result { .. }, Gesture::Tap(_) | Gesture::SwipeDown) if view.may_leave(now_ms) => self.leave_fight(now_ms),
            _ => {}
        }
    }

    /// Move the fight on: after the blows of a round have shown, the next choice or the result
    /// comes; the reward is given and saved the moment the result comes up.
    fn advance_fight<R: Rng + ?Sized>(&mut self, now_ms: u64, rng: &mut R, ev: &mut Vec<Event>) {
        let (Some(view), Some(game)) = (self.fight.as_mut(), self.game.as_mut()) else { return };
        if !view.step(game, now_ms, rng) {
            return;
        }
        if view.fled() {
            self.leave_fight(now_ms);
            return;
        }
        let leveled = view.reward().is_some_and(|r| r.leveled_up);
        ev.push(Event::Sound(match view.outcome() {
            Some(BattleOutcome::Victory) if leveled => "evolve",
            Some(BattleOutcome::Victory) => "favorite",
            _ => "sad",
        }));
        ev.push(Event::Save);
    }

    /// Back to the murloc; a victory shows a heart.
    fn leave_fight(&mut self, now_ms: u64) {
        let reward = self.fight.take().and_then(|v| v.reward());
        if reward.is_some_and(|r| r.heart) {
            self.heart_until = now_ms + HEART_MS;
        }
        if reward.is_some_and(|r| r.leveled_up) {
            self.cheers.start_stars(now_ms);
        }
        self.scene = Scene::Main;
    }

    /// Move the training game on to `now_ms` (the host calls this every pass of its loop; it does
    /// nothing in any other scene).
    pub fn tick<R: Rng + ?Sized>(&mut self, now_ms: u64, rng: &mut R) -> Vec<Event> {
        let mut ev = Vec::new();
        if self.scene == Scene::Battle {
            self.advance_fight(now_ms, rng, &mut ev);
            return ev;
        }
        if !self.scene.is_game() {
            return ev;
        }
        let Some(s) = self.session.as_mut() else { return ev };
        match s.phase() {
            Phase::Playing => {
                let Tick { sound, finished } = s.step(now_ms, rng);
                if let Some(sound) = sound {
                    ev.push(Event::Sound(sound));
                }
                if finished {
                    self.settle_training(&mut ev);
                }
            }
            Phase::Over { since_ms } => {
                if now_ms.saturating_sub(since_ms) >= RESULT_MS {
                    self.leave_training(now_ms);
                }
            }
        }
        ev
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
        let App { game, scene, transient, heart_until, food_until, .. } = self;
        *scene = Scene::Main;
        let Some(game) = game.as_mut() else { return };
        for i in 0..4usize {
            if !food_icon(i).inflate(8).contains(x, y) {
                continue;
            }
            let (res, sound) = if i < 3 { (game.feed(i as u8), "feed") } else { (game.feed_candy(), "candy") };
            let loved = matches!(res, Ok(o) if o.heart);
            if finish(heart_until, res, if loved { "favorite" } else { sound }, now_ms, ev).is_some() {
                *transient = Some((Transient::Eat(i as u8), now_ms));
                *food_until = now_ms + EAT_MS + 2 * ANIM_MS;
            }
            return;
        }
    }

    fn menu(&mut self, g: Gesture, now_unix: u64, ev: &mut Vec<Event>) {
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
                    0 => {
                        let tz = self.game.as_ref().map_or(0, |g| g.tz_offset_min);
                        self.clock = ClockEdit::new(now_unix, tz);
                        self.scene = Scene::SetClock { first: false };
                    }
                    1 => self.scene = Scene::Settings,
                    2 => self.scene = Scene::Stats,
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
                // percent, in steps of ten: from 82 % up gives 90 %, down 80 %, then 70 % ...
                let now = i32::from(Settings::brightness_percent(self.settings.brightness));
                let next = if dir > 0 { (now / 10 + 1) * 10 } else if now % 10 == 0 { now - 10 } else { now / 10 * 10 };
                let b = Settings::brightness_from_percent(next.clamp(0, 100) as u8);
                self.settings.brightness = b;
                ev.push(Event::BrightnessChanged(b));
            }
            1 => {
                let v = (i32::from(self.settings.volume) + dir * 10).clamp(0, 100) as u8;
                self.settings.volume = v;
                ev.push(Event::VolumeChanged(v));
            }
            2 => self.settings.sound_on = !self.settings.sound_on,
            _ => {
                self.scene = Scene::Main;
                return;
            }
        }
        ev.push(Event::Sound("tap"));
        ev.push(Event::Save);
    }
}

impl App {
    fn clock_screen(&mut self, g: Gesture, first: bool, ev: &mut Vec<Event>) {
        let next = if first { Scene::Egg } else { Scene::Main };
        let p = match g {
            Gesture::Tap(p) => p,
            Gesture::SwipeDown => {
                // leave without setting anything
                self.scene = next;
                return;
            }
            _ => return,
        };
        let (x, y) = (i32::from(p.x), i32::from(p.y));
        if CLOCK_TZ_MINUS.contains(x, y) {
            self.clock.step_zone(-1);
            ev.push(Event::Sound("tap"));
            return;
        }
        if CLOCK_TZ_PLUS.contains(x, y) {
            self.clock.step_zone(1);
            ev.push(Event::Sound("tap"));
            return;
        }
        for i in 0..CLOCK_FIELDS {
            if clock_up(i).contains(x, y) || clock_down(i).contains(x, y) {
                let dir = if clock_up(i).contains(x, y) { 1 } else { -1 };
                self.clock.step(i, dir);
                ev.push(Event::Sound("tap"));
                return;
            }
        }
        if CLOCK_OK.inflate(6).contains(x, y) {
            let unix = self.clock.utc_unix();
            if let Some(g) = self.game.as_mut() {
                let _ = g.set_timezone(self.clock.tz_min);
                // setting the clock is not time that passed in the game
                g.set_time_reference(unix);
            }
            self.scene = next;
            ev.push(Event::ClockSet(unix));
            ev.push(Event::Sound("menu"));
            ev.push(Event::Save);
        }
    }

    /// The part of the screen that moves by itself (animations, blinking, effects), as a
    /// rectangle (x, y, w, h), or `None` when the screen stands still. While
    /// [`visual_signature`](Self::visual_signature) stays the same, only this area changes.
    pub fn animated_area(&self, now_ms: u64) -> Option<Rect> {
        let g = self.game.as_ref()?;
        let creature = Rect::new(CREATURE.x - 20, CREATURE.y - 30, CREATURE.w + 40, CREATURE.h + 30);
        let bounds = |a: Rect, b: Rect| {
            let (x0, y0) = (a.x.min(b.x), a.y.min(b.y));
            let (x1, y1) = ((a.x + a.w).max(b.x + b.w), (a.y + a.h).max(b.y + b.h));
            Rect::new(x0, y0, x1 - x0, y1 - y0)
        };
        // a nearly empty battery blinks at the top, where the needs blink too
        let blink = |r: Rect| if self.battery.is_some_and(|b| b.blinks()) { bounds(r, BATTERY_AREA) } else { r };
        match self.scene {
            Scene::Egg => Some(blink(creature)),
            Scene::Hatch { .. } => Some(creature),
            Scene::Main => {
                // (the crumbs, the stars and the bubbles of the unwell are drawn only inside it)
                let mut r = self.creature_anim_box();
                if g.needs.lowest() < SAD_BELOW {
                    // a low need blinks its icon at the top
                    r = bounds(r, Rect::new(need_icon(0).x, need_icon(0).y, need_icon(3).x + ICON - need_icon(0).x, ICON));
                }
                if g.sleeping {
                    // the Zzz rise above the sleeper
                    r = bounds(r, crate::effects::sleep_z_area(crate::effects::sleep_z_anchor(&self.creature_meta)));
                }
                if g.evolution_offered() || g.specialization_offer().is_some() {
                    r = bounds(r, EVOLVE_BUTTON.inflate(10));
                }
                if self.hint_area_dirty(now_ms) {
                    r = bounds(r, HINT);
                }
                if now_ms < self.food_until {
                    // the food flies in from beyond the box of the creature, and its last picture has to go
                    r = bounds(r, food_flight_area(self.creature_meta.mouth_on_screen(), g.stage != Stage::Baby));
                }
                Some(blink(r))
            }
            // the fight moves everywhere (both sprites, the numbers); it stands still on the result
            Scene::Battle => self.fight.as_ref().filter(|f| !matches!(f.phase(), FightPhase::Result { .. })).map(|_| SCREEN),
            Scene::Fishing | Scene::Bag | Scene::Runes | Scene::Meditation => self.session.as_ref().filter(|s| !s.is_over()).and_then(Session::dirty_area),
            _ => None,
        }
    }

    /// A number that changes whenever something changes that is not covered by
    /// [`animated_area`](Self::animated_area): another screen, other needs, a new level, a
    /// different background, other settings. When it changes, redraw the whole screen.
    pub fn visual_signature(&self, now_unix: u64) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |v: u64| {
            h = (h ^ v).wrapping_mul(0x0000_0100_0000_01b3);
            h ^= h >> 29;
        };
        match self.scene {
            Scene::LanguageSelect => mix(8),
            Scene::AreaSelect { choice } => {
                mix(1);
                mix(u64::from(choice));
            }
            Scene::Egg => mix(2),
            Scene::Hatch { .. } => mix(3),
            Scene::Main => mix(4),
            Scene::Feed => mix(5),
            Scene::Menu => mix(6),
            Scene::Settings => mix(7),
            Scene::Specialize => mix(41),
            Scene::Stats => mix(42),
            Scene::Games => mix(40),
            Scene::Battle => {
                mix(50);
                mix(self.fight.as_ref().map_or(0, |f| match f.phase() {
                    FightPhase::Choose => 1,
                    FightPhase::Showing { .. } => 2,
                    FightPhase::Result { .. } => 3,
                }));
            }
            Scene::Fishing | Scene::Bag | Scene::Runes | Scene::Meditation => {
                mix(20 + self.session.as_ref().map_or(0, |s| s.kind() as u64));
                mix(u64::from(self.session.as_ref().is_some_and(Session::is_over)));
            }
            Scene::SetClock { first } => {
                mix(8);
                mix(u64::from(first));
            }
            Scene::NewerSave { confirm } => {
                mix(30);
                mix(u64::from(confirm));
            }
        }
        let s = &self.settings;
        mix(u64::from(s.language.index()));
        mix(u64::from(s.brightness) << 16 | u64::from(s.volume) << 8 | u64::from(s.sound_on));
        mix(self.clock.utc_unix());
        mix(self.clock.tz_min as u64);
        mix(self.battery.map_or(u64::MAX, |b| u64::from(b.percent) | u64::from(b.charging) << 8));
        if let Some(g) = &self.game {
            mix(u64::from(g.needs.food) | u64::from(g.needs.joy) << 8 | u64::from(g.needs.energy) << 16 | u64::from(g.needs.hygiene) << 24);
            mix(u64::from(g.poops) | u64::from(g.egg_taps) << 8 | u64::from(g.sleeping) << 16 | u64::from(g.skin) << 24);
            mix(u64::from(g.level()) | u64::from(g.area.index()) << 16 | (g.stage as u64) << 24);
            mix(u64::from(g.evolution_offered()) | u64::from(g.background_is_night(now_unix)) << 8 | u64::from(g.specialization_offer().is_some()) << 16 | u64::from(g.can_fight().is_ok()) << 24);
            // the attributes show on their own screen and the choice
            mix(g.training.iter().fold(0u64, |h, &t| h << 8 ^ u64::from(t)) ^ g.potential.iter().fold(0u64, |h, &t| h << 5 ^ u64::from(t)));
            mix(g.specialization.map_or(0, |s| u64::from(s.index()) + 1) | u64::from(g.specialization_declined_level) << 8);
            mix(g.tz_offset_min as u64);
        }
        h
    }
}

/// An action was refused: the error sound, and for too little energy or sleep a hint that says why
/// (an egg has no such buttons, the other reasons are not a matter of the player's choice).
fn refuse(hint: &mut Option<(Key, u64)>, err: ActionError, now_ms: u64, ev: &mut Vec<Event>) {
    ev.push(Event::Sound("error"));
    match err {
        ActionError::TooTired => *hint = Some((Key::HintTooTired, now_ms)),
        ActionError::Asleep => *hint = Some((Key::HintAsleep, now_ms)),
        _ => {}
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
