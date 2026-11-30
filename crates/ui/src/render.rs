//! Drawing the scenes into a frame buffer.
use crate::app::{App, MiniGame, Pose, Scene, SETTINGS_ROWS};
use crate::assets::{anim_info, Assets, ImageDrawer};
use crate::fb::{fill_circle, rgb565, Framebuffer, Logged, H, W};
use crate::fishing::{FishGame, MAX_MISSES, TIME_BAR, WATER_Y};
use crate::i18n::{area_name, tr, Key};
use crate::layout::*;
use crate::text::{draw_label, draw_text_centered, fit_scale, measure, Fonts, FONT_PATHS};
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use murlocgotchi_core::{time, Attribute, Game, Language, Settings, Specialization, Stage, Trained, Training};

mod battle;
mod training;

const WHITE: u16 = rgb565(250, 250, 250);
const BUTTON: u16 = rgb565(38, 46, 82);
const BUTTON_EDGE: u16 = rgb565(120, 140, 205);

/// Colors of the stand-ins drawn when an asset file is missing.
const AREA_FALLBACK: [(u8, u8, u8); 6] = [(80, 150, 90), (200, 215, 235), (120, 90, 170), (200, 110, 70), (180, 190, 100), (80, 90, 80)];

/// The sounds the UI asks for (`Event::Sound`), with a file `snd/<name>.mgs` each.
pub const SOUNDS: [&str; 16] = ["tap", "menu", "feed", "favorite", "candy", "play", "clean", "caress", "sleep", "wake", "hatch", "evolve", "sad", "hungry", "error", "startup"];

/// The files a game is going to need right away: both backgrounds of its area, the animations of
/// its current stage and skin (the egg and the hatching for an egg), poop and every icon. Load
/// them before the first drawing, so a slow source does not stall the game later. Without a game
/// (area choice) just the first background.
pub fn preload_paths(game: Option<&Game>, assets: &dyn Assets) -> Vec<String> {
    let (mut now, later, _) = plan_parts(game, assets);
    now.extend(later);
    now
}

/// The files that [`preload_plan`] has in its "later" part and [`preload_paths`] leaves out: what
/// is rarely needed (the stunned and the evolve animation, the grown-up form of a baby). A host
/// that loads everything at its start reads these in its quiet moments after it.
pub fn preload_rare(game: Option<&Game>, assets: &dyn Assets) -> Vec<String> {
    plan_parts(game, assets).2
}

/// The same files in two parts: what the screen needs at once (loaded before drawing) and what
/// can wait (the other animations of the stage, loaded one by one when the game has time, so a
/// change of stage does not stall the game for as long as the big pictures of a real creature
/// take). Without a game (area choice) just the first background.
pub fn preload_plan(game: Option<&Game>, assets: &dyn Assets) -> (Vec<String>, Vec<String>) {
    let (now, mut later, rare) = plan_parts(game, assets);
    later.extend(rare);
    (now, later)
}

/// The plan in three parts: now, later, and the rare files (which come last of the later ones).
fn plan_parts(game: Option<&Game>, assets: &dyn Assets) -> (Vec<String>, Vec<String>, Vec<String>) {
    let (mut now, mut later, mut rare): (Vec<String>, Vec<String>, Vec<String>) = (Vec::new(), Vec::new(), Vec::new());
    let Some(g) = game else {
        now.push(String::from("bg/a0d.mgi"));
        return (now, later, rare);
    };
    let area = g.area.index();
    now.push(format!("bg/a{area}d.mgi"));
    now.push(format!("bg/a{area}n.mgi"));
    // (stage letter, skin) of the pictures of the creature as it is now and, for an egg, as the baby
    // it becomes: the color was chosen when the egg was made
    let (letter, skin) = match g.stage {
        Stage::Egg => ('b', effective_skin(assets, 'b', g.skin)),
        Stage::Baby => ('b', effective_skin(assets, 'b', g.skin)),
        Stage::Murloc => ('a', effective_skin(assets, 'a', g.skin)),
    };
    if g.stage == Stage::Egg {
        now.extend(["spr/egg.mgi", "spr/egg1.mgi", "spr/egg2.mgi"].map(String::from));
        now.push(format!("spr/b{skin}hatch.mgi"));
        // the baby is needed the moment the egg breaks, so its idle comes first
        later.push(format!("spr/b{skin}idle.mgi"));
        later.push(format!("spr/b{skin}meta.mgm"));
    } else {
        now.push(format!("spr/{letter}{skin}idle.mgi"));
        now.push(format!("spr/{letter}{skin}meta.mgm"));
    }
    for anim in ["eat", "play", "sleep", "sad"] {
        later.push(format!("spr/{letter}{skin}{anim}.mgi"));
    }
    // the stunned look, and for a grown-up the evolve animation (a baby does not play it: it
    // plays in the new form, after evolving; so does a specialization)
    rare.push(format!("spr/{letter}{skin}stun.mgi"));
    if letter == 'a' {
        rare.push(format!("spr/a{skin}evolve.mgi"));
    }
    // a baby is going to evolve one day: its grown-up form (the idle and the evolve animation, so
    // the evolution does not wait for the card) is read in the quiet moments as well
    if g.stage == Stage::Baby {
        let grown = effective_skin(assets, 'a', g.skin);
        rare.extend(["idle.mgi", "evolve.mgi", "meta.mgm"].map(|f| format!("spr/a{grown}{f}")));
    }
    now.push(String::from("spr/poop.mgi"));
    // the font files of the card, those that exist (a card without them keeps the built-in font)
    now.extend(FONT_PATHS.iter().filter(|p| assets.exists(p)).map(|p| String::from(*p)));
    // the sounds: loaded now, so the first one does not wait for the card in the middle of a game
    for name in SOUNDS {
        now.push(format!("snd/{name}.mgs"));
    }
    for icon in ["nfood", "njoy", "nenergy", "nhygiene", "afeed", "aplay", "abath", "alight", "heart", "settings", "evolve", "afight", "food0", "food1", "food2", "candy"] {
        now.push(format!("icons/{icon}.mgi"));
    }
    (now, later, rare)
}

/// The slots to try for a pose, first to last: the one made for it, then what comes closest. A
/// creature that has only some of the slots still shows something that fits (a stunned one
/// without `stun` looks sad, one that evolves without `evolve` dances like when it plays).
pub fn pose_slots(pose: Pose) -> &'static [&'static str] {
    match pose {
        Pose::Idle => &["idle"],
        Pose::Eat => &["eat", "idle"],
        Pose::Play => &["play", "idle"],
        Pose::Sleep => &["sleep", "idle"],
        Pose::Sad => &["sad", "idle"],
        Pose::Sick => &["stun", "sad", "idle"],
        Pose::Evolve => &["evolve", "play", "idle"],
    }
}

/// The skins that have a picture set for a baby on the card (bit n = skin n): what can hatch. A
/// card with none of them gives 0 (the stand-ins draw every skin).
pub fn installed_skins(assets: &dyn Assets) -> u8 {
    (0..murlocgotchi_core::values::SKIN_COUNT).filter(|n| assets.exists(&format!("spr/b{n}idle.mgi"))).fold(0, |mask, n| mask | 1 << n)
}

/// The grown-up color a creature gets when there is none of its own (index = the skin it hatched
/// with: blue, green, orange, pink, purple, white). The retail game has a grown-up murloc for
/// each of the six baby colors (the one of the pink baby is called purple there, the one of the
/// purple baby dark purple), and the importer numbers them like the babies, so every color grows
/// up into the same number. A card without that grown-up color falls through to the first one it
/// has (see [`effective_skin`]); this table is the place to say otherwise.
pub const GROWN_UP_FALLBACK: [u8; murlocgotchi_core::values::SKIN_COUNT as usize] = [0, 1, 2, 3, 4, 5];

/// The skin to draw a creature of this stage (`'b'` baby, `'a'` grown up) with. Its own if the
/// card has the pictures for it; for a grown-up the color of [`GROWN_UP_FALLBACK`]; otherwise the
/// first skin that has some, so a card with only some of the colors still shows a creature;
/// without any pictures its own (the stand-in shows it).
pub fn effective_skin(assets: &dyn Assets, stage: char, skin: u8) -> u8 {
    let has = |n: u8| assets.exists(&format!("spr/{stage}{n}idle.mgi"));
    if has(skin) {
        return skin;
    }
    if stage == 'a' {
        if let Some(&mapped) = GROWN_UP_FALLBACK.get(usize::from(skin)) {
            if has(mapped) {
                return mapped;
            }
        }
    }
    (0..murlocgotchi_core::values::SKIN_COUNT).find(|&n| has(n)).unwrap_or(skin)
}

pub struct Renderer {
    drawer: ImageDrawer,
    /// The proportional font of the card, read once (`None`: not read yet, or there is none).
    fonts: Option<Arc<Fonts>>,
    fonts_read: bool,
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer {
    pub fn new() -> Self {
        Self { drawer: ImageDrawer::default(), fonts: None, fonts_read: false }
    }

    /// Read the font files of the card now (the firmware does it right after the preload, so the
    /// first picture does not wait for it). Without this call the first drawing does it. A card
    /// without font files, or with damaged ones, leaves the built-in font; it is not looked at again.
    pub fn load_fonts(&mut self, assets: &dyn Assets) {
        self.fonts = Fonts::load(assets).map(Arc::new);
        self.fonts_read = true;
    }

    /// Draw with this font from now on (`None`: the built-in one), whatever the card holds (for
    /// the simulator, which has no card).
    pub fn use_fonts(&mut self, fonts: Option<Fonts>) {
        self.fonts = fonts.map(Arc::new);
        self.fonts_read = true;
    }

    /// The pixel sizes of the font in use, empty for the built-in font.
    pub fn font_sizes(&self) -> Vec<u8> {
        self.fonts.as_ref().map(|f| f.sizes()).unwrap_or_default()
    }

    /// Draw the whole screen for the current state. `now_unix` is the clock (for day and night),
    /// `now_ms` a steadily running millisecond counter (for animations).
    pub fn render(&mut self, app: &App, fb: &mut Framebuffer, assets: &dyn Assets, now_unix: u64, now_ms: u64) {
        self.render_with(app, fb, assets, now_unix, now_ms, &mut || {});
    }

    /// The same, calling `tick` between the big steps of the main screen (background, creature,
    /// the needs), so the caller can keep other work going during the 50 ms a whole screen takes:
    /// the firmware tops up the sound buffer there.
    pub fn render_with(&mut self, app: &App, fb: &mut Framebuffer, assets: &dyn Assets, now_unix: u64, now_ms: u64, tick: &mut dyn FnMut()) {
        if !self.fonts_read {
            self.load_fonts(assets);
        }
        fb.set_fonts(self.fonts.clone());
        let lang = app.language();
        match app.scene() {
            Scene::LanguageSelect => self.language_select(fb, assets),
            Scene::AreaSelect { choice } => self.area_select(fb, assets, lang, choice),
            Scene::Egg => {
                if let Some(g) = &app.game {
                    self.background(fb, assets, g, now_unix);
                    self.egg(fb, assets, g, now_ms);
                    if let Some(b) = app.battery() {
                        b.draw(fb, now_ms);
                    }
                    draw_label(fb, CENTER_X, 64, tr(lang, Key::TapEgg), 3, WHITE);
                }
            }
            Scene::Hatch { start_ms } => {
                if let Some(g) = &app.game {
                    self.background(fb, assets, g, now_unix);
                    let path = format!("spr/b{}hatch.mgi", effective_skin(assets, 'b', g.skin));
                    let frames = anim_info(assets, &path).map_or(8, |a| a.0);
                    let frame = ((now_ms.saturating_sub(start_ms) * 8 / 1000) as u16).min(frames.saturating_sub(1));
                    if !self.drawer.draw(fb, assets, &path, frame, CREATURE.x, CREATURE.y) {
                        fill_circle(fb, CENTER_X, 290, 50, rgb565(120, 190, 85));
                    }
                }
            }
            Scene::Fishing | Scene::Bag | Scene::Runes | Scene::Meditation => {
                if let (Some(g), Some(s)) = (&app.game, app.session()) {
                    self.training(app, s, g, fb, assets, lang, now_unix);
                }
            }
            Scene::Battle => {
                if let (Some(g), Some(v)) = (&app.game, app.fight()) {
                    self.battle(app.creature_meta(), v, g, fb, assets, lang, now_unix, now_ms);
                }
            }
            Scene::NewerSave { confirm } => self.newer_save(fb, assets, lang, confirm, app.save_is_unreadable()),
            Scene::SetClock { .. } => {
                if let Some(g) = &app.game {
                    self.background(fb, assets, g, now_unix);
                    fb.dim(1, 3);
                    self.clock_dialog(app, fb, lang);
                }
            }
            Scene::Main | Scene::Feed | Scene::Menu | Scene::Games | Scene::Specialize | Scene::Stats | Scene::Settings => {
                if let Some(g) = &app.game {
                    self.main_screen(app, g, fb, assets, now_unix, now_ms, tick);
                }
                match app.scene() {
                    Scene::Feed => self.feed_picker(fb, assets, lang),
                    Scene::Menu => self.menu(fb, lang),
                    Scene::Games => self.games_menu(fb, lang),
                    Scene::Specialize => self.specialize(app, fb, lang),
                    Scene::Stats => self.stats(app, fb, lang),
                    Scene::Settings => self.settings(app, fb, lang),
                    _ => {}
                }
            }
        }
    }

    fn background(&mut self, fb: &mut Framebuffer, assets: &dyn Assets, game: &Game, now_unix: u64) {
        let night = game.background_is_night(now_unix);
        self.background_for(fb, assets, game.area.index(), night);
    }

    fn background_for(&mut self, fb: &mut Framebuffer, assets: &dyn Assets, area: u8, night: bool) {
        let path = format!("bg/a{}{}.mgi", area, if night { 'n' } else { 'd' });
        if !self.drawer.draw(fb, assets, &path, 0, 0, 0) {
            let (r, g, b) = AREA_FALLBACK[usize::from(area.min(5))];
            let k = if night { 3 } else { 1 };
            fb.clear(rgb565(r / k, g / k, b / k));
        }
    }

    fn icon(&mut self, fb: &mut Framebuffer, assets: &dyn Assets, name: &str, r: Rect) {
        let path = format!("icons/{name}.mgi");
        if !self.drawer.draw(fb, assets, &path, 0, r.x, r.y) {
            fb.fill_rect(r.x + 8, r.y + 8, r.w - 16, r.h - 16, rgb565(200, 200, 90));
        }
    }

    /// The language choice at the very first start: both languages in their own words, so
    /// nobody has to read a language they do not know.
    fn language_select(&mut self, fb: &mut Framebuffer, assets: &dyn Assets) {
        self.background_for(fb, assets, 0, false);
        draw_label(fb, CENTER_X, 92, "Sprache / Language", 3, WHITE);
        button(fb, LANG_DE, tr(Language::De, Key::LanguageName), 4);
        button(fb, LANG_EN, tr(Language::En, Key::LanguageName), 4);
    }

    /// The notice about a saved game of a newer version, and the question before it is erased.
    fn newer_save(&mut self, fb: &mut Framebuffer, assets: &dyn Assets, lang: Language, confirm: bool, unreadable: bool) {
        self.background_for(fb, assets, 0, false);
        fb.dim(1, 3);
        let (title, body) = match (confirm, unreadable) {
            (true, _) => (Key::EraseTitle, Key::EraseBody),
            (false, false) => (Key::NewerTitle, Key::NewerBody),
            (false, true) => (Key::UnreadableTitle, Key::UnreadableBody),
        };
        draw_label(fb, CENTER_X, 86, tr(lang, title), 3, WHITE);
        for (i, line) in tr(lang, body).lines().enumerate() {
            draw_label(fb, CENTER_X, 132 + i as i32 * 26, line, 2, WHITE);
        }
        if confirm {
            danger_button(fb, NOTICE_TOP, tr(lang, Key::EraseYes), 2);
            button(fb, NOTICE_BOTTOM, tr(lang, Key::EraseNo), 2);
        } else {
            button(fb, NOTICE_TOP, tr(lang, Key::NewerPlay), 2);
            danger_button(fb, NOTICE_BOTTOM, tr(lang, Key::NewerErase), 2);
        }
    }

    fn area_select(&mut self, fb: &mut Framebuffer, assets: &dyn Assets, lang: Language, choice: u8) {
        self.background_for(fb, assets, choice, false);
        draw_label(fb, CENTER_X, 58, tr(lang, Key::ChooseArea), 3, WHITE);
        draw_label(fb, CENTER_X, 314, area_name(lang, choice), 5, WHITE);
        draw_label(fb, AREA_PREV.center_x(), 205, "<", 7, WHITE);
        draw_label(fb, AREA_NEXT.center_x(), 205, ">", 7, WHITE);
        button(fb, AREA_OK, tr(lang, Key::Ok), 3);
        // dots for the position
        for i in 0..6 {
            let c = if i == choice { WHITE } else { rgb565(120, 130, 150) };
            fill_circle(fb, CENTER_X - 50 + i32::from(i) * 20, 372, 4, c);
        }
    }

    fn egg(&mut self, fb: &mut Framebuffer, assets: &dyn Assets, g: &Game, now_ms: u64) {
        let (path, frame) = match g.egg_taps {
            0 => {
                let frames = anim_info(assets, "spr/egg.mgi").map_or(4, |a| a.0).max(1);
                ("spr/egg.mgi", ((now_ms * 6 / 1000) % u64::from(frames)) as u16)
            }
            1 => ("spr/egg1.mgi", 0),
            _ => ("spr/egg2.mgi", 0),
        };
        if !self.drawer.draw(fb, assets, path, frame, CREATURE.x, CREATURE.y) {
            fill_circle(fb, CENTER_X, 280, 60, rgb565(246, 238, 210));
        }
    }

    fn creature(&mut self, app: &App, g: &Game, fb: &mut Framebuffer, assets: &dyn Assets, now_ms: u64) {
        let (pose, start) = app.pose(now_ms);
        let stage = if g.stage == Stage::Baby { 'b' } else { 'a' };
        let skin = effective_skin(assets, stage, g.skin);
        let meta = app.creature_meta();
        // the first slot of the pose that the creature has (a slot its meta file says it lacks is
        // not even asked for); the evolution plays once and stays on its last picture
        let mut shown = None;
        for slot in pose_slots(pose) {
            if meta.has_slot(slot) == Some(false) {
                continue;
            }
            let path = format!("spr/{stage}{skin}{slot}.mgi");
            let Some((frames, fps)) = anim_info(assets, &path) else { continue };
            let (frames, n) = (u64::from(frames.max(1)), now_ms.saturating_sub(start) * u64::from(fps) / 1000);
            let frame = if pose == Pose::Evolve { n.min(frames - 1) } else { n % frames } as u16;
            if self.drawer.draw(fb, assets, &path, frame, CREATURE.x, CREATURE.y) {
                shown = Some(frame);
                break;
            }
        }
        let frame = shown.unwrap_or_else(|| {
            let c = if g.skin == 0 { rgb565(70, 160, 215) } else { rgb565(120, 190, 85) };
            fill_circle(fb, CENTER_X, 280, 55, c);
            0
        });
        // the food on its way to the mouth: the first five frames of each round of the animation
        if let (Pose::Eat, Some(food)) = (pose, app.eating(now_ms)) {
            if frame < 5 {
                let (x, y) = food_flight_to(app.creature_meta().mouth_on_screen(), g.stage != Stage::Baby, f32::from(frame) * 0.2);
                let name = ["food0", "food1", "food2", "candy"][usize::from(food.min(3))];
                self.icon(fb, assets, name, Rect::new(x - ICON / 2, y - ICON / 2, ICON, ICON));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn main_screen(&mut self, app: &App, g: &Game, fb: &mut Framebuffer, assets: &dyn Assets, now_unix: u64, now_ms: u64, tick: &mut dyn FnMut()) {
        let lang = app.language();
        self.background(fb, assets, g, now_unix);
        tick();

        for (i, (x, y)) in POOPS.iter().enumerate().take(usize::from(g.poops)) {
            let _ = i;
            if !self.drawer.draw(fb, assets, "spr/poop.mgi", 0, *x, *y) {
                fill_circle(fb, x + 32, y + 40, 20, rgb565(125, 80, 45));
            }
        }
        self.creature(app, g, fb, assets, now_ms);
        if g.sleeping {
            crate::effects::sleep_z_from(fb, now_ms, crate::effects::sleep_z_anchor(app.creature_meta()));
        }
        crate::effects::over_creature(fb, app, g, now_ms);
        tick();

        // needs: icon and bar; a low need blinks
        let values = [g.needs.food, g.needs.joy, g.needs.energy, g.needs.hygiene];
        let names = ["nfood", "njoy", "nenergy", "nhygiene"];
        for i in 0..4 {
            let low = values[i] < 30;
            if !low || (now_ms / 350) % 2 == 0 {
                self.icon(fb, assets, names[i], need_icon(i));
            }
            let bar = need_bar(i);
            fb.fill_rect(bar.x, bar.y, bar.w, bar.h, rgb565(30, 34, 50));
            let fill = bar.w * i32::from(values[i]) / 100;
            let color = match values[i] {
                60..=100 => rgb565(90, 200, 100),
                30..=59 => rgb565(240, 200, 60),
                _ => rgb565(230, 70, 60),
            };
            fb.fill_rect(bar.x, bar.y, fill, bar.h, color);
            fb.rect_outline(bar.x - 1, bar.y - 1, bar.w + 2, bar.h + 2, 1, rgb565(10, 12, 24));
        }

        tick();

        if let Some(b) = app.battery() {
            b.draw(fb, now_ms);
        }

        // stage and level
        let stage = match g.stage {
            Stage::Egg => "",
            Stage::Baby => tr(lang, Key::Baby),
            Stage::Murloc => tr(lang, Key::Murloc),
        };
        let line = format!("{stage} {} {}", tr(lang, Key::Level), g.level());
        draw_label(fb, CENTER_X, 102, &line, 2, WHITE);

        if g.evolution_offered() || g.specialization_offer().is_some() {
            let pulse = if (now_ms / 400) % 2 == 0 { 4 } else { 0 };
            let r = EVOLVE_BUTTON.inflate(pulse);
            fill_circle(fb, r.x + r.w / 2, r.y + r.h / 2, r.w / 2 + 6, rgb565(30, 90, 50));
            self.icon(fb, assets, "evolve", EVOLVE_BUTTON);
        }

        // the sword at the left, where the evolve button is at the right: a fight is possible
        if g.can_fight().is_ok() {
            let r = FIGHT_BUTTON;
            // a light disc with a dark rim: the dueling flag is brown and would be lost on a dark one
            fill_circle(fb, r.x + r.w / 2, r.y + r.h / 2, r.w / 2 + 6, rgb565(96, 60, 36));
            fill_circle(fb, r.x + r.w / 2, r.y + r.h / 2, r.w / 2 + 3, rgb565(236, 222, 184));
            self.icon(fb, assets, "afight", r);
        }

        // effects
        if let Some(left) = app.heart_active(now_ms) {
            let rise = ((1500 - left.min(1500)) / 30) as i32;
            let r = crate::effects::heart_spot(app.creature_meta(), app.pose(now_ms).0, app.creature_anim_box(), rise);
            self.icon(fb, assets, "heart", r);
        }
        if app.bubbles_active(now_ms) {
            let lift = ((now_ms / 20) % 30) as i32;
            for (x, y) in crate::effects::bubble_spots(app.creature_meta()) {
                let r = crate::effects::keep_inside(Rect::new(x, y - lift, ICON, ICON), app.creature_anim_box());
                self.icon(fb, assets, "abath", r);
            }
        }

        // the four actions; the light shows when the murloc sleeps
        let actions = ["afeed", "aplay", "abath", "alight"];
        for (i, name) in actions.iter().enumerate() {
            let r = action_icon(i);
            if i == 3 && g.sleeping {
                fill_circle(fb, r.x + r.w / 2, r.y + r.h / 2, r.w / 2 + 5, rgb565(90, 90, 160));
            }
            self.icon(fb, assets, name, r);
        }

        // why the last action was refused, on top of everything
        if let Some(key) = app.hint(now_ms) {
            fb.fill_rect(HINT.x, HINT.y, HINT.w, HINT.h, rgb565(30, 34, 50));
            fb.rect_outline(HINT.x, HINT.y, HINT.w, HINT.h, 2, rgb565(240, 200, 60));
            draw_label(fb, HINT.center_x(), HINT.y + 5, tr(lang, key), 2, WHITE);
        }
    }

    /// The fishing game: the background, the fish (the picture of the first food), the water over
    /// its lower part, the heart of a catch and, on top, the score, the time bar and the misses. When the
    /// game is over the same picture is darkened and the result is written over it.
    #[allow(clippy::too_many_arguments)]
    fn fishing(&mut self, f: &FishGame, g: &Game, fb: &mut Framebuffer, assets: &dyn Assets, lang: Language, now_unix: u64, trained: Option<Trained>) {
        self.background(fb, assets, g, now_unix);
        if let Some(fish) = f.fish() {
            self.icon(fb, assets, "food0", fish.icon_rect());
        }
        let w = W as i32;
        fb.fill_rect(0, WATER_Y, w, H as i32 - WATER_Y, rgb565(36, 96, 168));
        fb.fill_rect(0, WATER_Y, w, 4, rgb565(140, 200, 240));
        if let Some(c) = f.catch() {
            self.icon(fb, assets, "heart", c.icon_rect());
        }

        if !f.is_over() {
            draw_label(fb, CENTER_X, 34, &format!("{}", f.score()), 5, WHITE);
            let track = rgb565(30, 34, 50);
            fb.fill_rect(TIME_BAR.x, TIME_BAR.y, TIME_BAR.w, TIME_BAR.h, track);
            let left = f.time_left_permille() as i32;
            let color = if left < 250 { rgb565(230, 70, 60) } else { rgb565(90, 200, 100) };
            fb.fill_rect(TIME_BAR.x, TIME_BAR.y, TIME_BAR.w * left / 1000, TIME_BAR.h, color);
            fb.rect_outline(TIME_BAR.x - 1, TIME_BAR.y - 1, TIME_BAR.w + 2, TIME_BAR.h + 2, 1, rgb565(10, 12, 24));
            for i in 0..MAX_MISSES {
                let c = if i < f.misses() { rgb565(230, 70, 60) } else { track };
                fill_circle(fb, CENTER_X - 28 + i32::from(i) * 28, 114, 7, c);
            }
        }

        if f.is_over() {
            self.result(fb, lang, Key::Caught, f.score(), Training::Fishing, trained);
        }
    }

    fn feed_picker(&mut self, fb: &mut Framebuffer, assets: &dyn Assets, lang: Language) {
        fb.dim(2, 5);
        draw_label(fb, CENTER_X, 130, tr(lang, Key::Feed), 4, WHITE);
        for (i, name) in ["food0", "food1", "food2", "candy"].iter().enumerate() {
            let r = food_icon(i);
            fill_circle(fb, r.x + r.w / 2, r.y + r.h / 2, r.w / 2 + 8, rgb565(50, 60, 100));
            self.icon(fb, assets, name, r);
        }
    }

    fn menu(&mut self, fb: &mut Framebuffer, lang: Language) {
        fb.dim(2, 5);
        for (i, key) in [Key::MenuSetClock, Key::MenuSettings, Key::MenuStats, Key::MenuClose].iter().enumerate() {
            button(fb, menu_row(i), tr(lang, *key), 3);
        }
    }

    /// The choice of a specialization over the dimmed main screen: the title, one button per
    /// choice (name and the sum of its two attributes, the strongest first), then "later".
    fn specialize(&mut self, app: &App, fb: &mut Framebuffer, lang: Language) {
        fb.dim(2, 5);
        draw_label(fb, CENTER_X, 104, tr(lang, Key::SpecTitle), 3, WHITE);
        let Some(offer) = app.game.as_ref().and_then(Game::specialization_offer) else { return };
        let g = app.game.as_ref().expect("an offer comes from a game");
        for (i, choice) in offer.choices().enumerate() {
            let key = match choice {
                Specialization::Warrior => Key::SpecWarrior,
                Specialization::Tidehunter => Key::SpecTidehunter,
                Specialization::Oracle => Key::SpecOracle,
            };
            let (a, b) = choice.pair();
            let sum = u32::from(g.attribute_value(a)) + u32::from(g.attribute_value(b));
            button(fb, specialize_row(i), &format!("{} {sum}", tr(lang, key)), 2);
        }
        button(fb, specialize_row(offer.len()), tr(lang, Key::SpecLater), 2);
    }

    /// The five attributes over the dimmed main screen: name, value and the training against its limit.
    fn stats(&mut self, app: &App, fb: &mut Framebuffer, lang: Language) {
        // darker than the other overlays: the level line behind would show through the title
        fb.dim(1, 7);
        let Some(g) = app.game.as_ref() else { return };
        // a dark plate behind the title hides the level line of the main screen
        fb.fill_rect(CENTER_X - 100, 98, 200, 30, rgb565(12, 14, 28));
        draw_label(fb, CENTER_X, 96, tr(lang, Key::MenuStats), 3, WHITE);
        if let Some(s) = g.specialization {
            let key = match s {
                Specialization::Warrior => Key::SpecWarrior,
                Specialization::Tidehunter => Key::SpecTidehunter,
                Specialization::Oracle => Key::SpecOracle,
            };
            draw_label(fb, CENTER_X, 126, tr(lang, key), 2, rgb565(240, 200, 100));
        }
        let rows = [(Key::AttrStrength, Attribute::Strength), (Key::AttrAgility, Attribute::Agility), (Key::AttrStamina, Attribute::Stamina), (Key::AttrIntellect, Attribute::Intellect), (Key::AttrSpirit, Attribute::Spirit)];
        for (i, (key, attr)) in rows.iter().enumerate() {
            let y = 158 + i as i32 * 44;
            let boosted = g.specialization.is_some_and(|s| s.boosts(*attr));
            crate::text::draw_text(fb, 80, y + 6, tr(lang, *key), 2, WHITE);
            let value = format!("{}", g.attribute_value(*attr));
            let value_x = 296 - measure(fb, &value, 3);
            crate::text::draw_text(fb, value_x, y, &value, 3, if boosted { rgb565(240, 200, 100) } else { WHITE });
            let training = format!("{}/{}", g.training[attr.index()], g.training_cap(*attr));
            let training_x = 386 - measure(fb, &training, 2);
            crate::text::draw_text(fb, training_x, y + 6, &training, 2, rgb565(170, 190, 230));
        }
    }

    /// The list of games over the dimmed main screen: a title, one button per game, then "back".
    fn games_menu(&mut self, fb: &mut Framebuffer, lang: Language) {
        fb.dim(2, 5);
        draw_label(fb, CENTER_X, 130, tr(lang, Key::Games), 4, WHITE);
        for (i, game) in MiniGame::ALL.into_iter().enumerate() {
            let key = match game {
                MiniGame::Bag => Key::GameBag,
                MiniGame::Fishing => Key::GameFishing,
                MiniGame::Runes => Key::GameRunes,
                MiniGame::Meditation => Key::GameMeditation,
            };
            button(fb, games_row(i), tr(lang, key), 3);
        }
        button(fb, games_row(MiniGame::ALL.len()), tr(lang, Key::Back), 3);
    }

    fn clock_dialog(&mut self, app: &App, fb: &mut Framebuffer, lang: Language) {
        draw_label(fb, CENTER_X, 36, tr(lang, Key::MenuSetClock), 3, WHITE);
        button(fb, CLOCK_TZ_MINUS, "<", 3);
        button(fb, CLOCK_TZ_PLUS, ">", 3);
        let zone = format!("UTC{}", format_offset(app.clock.tz_min));
        draw_text_centered(fb, CENTER_X, 88, &zone, 2, WHITE);
        let names = [Key::ClockYear, Key::ClockMonth, Key::ClockDay, Key::ClockHour, Key::ClockMinute];
        for (i, key) in names.iter().enumerate() {
            let value = clock_value(i);
            draw_text_centered(fb, value.center_x(), 118, tr(lang, *key), 2, rgb565(190, 200, 230));
            button(fb, clock_up(i), "+", 3);
            button(fb, clock_down(i), "-", 3);
            let v = app.clock.value(i);
            let (text, scale) = if i == 0 { (format!("{v}"), 2) } else { (format!("{v:02}"), 3) };
            draw_label(fb, value.center_x(), value.y + (value.h - 9 * scale) / 2, &text, scale, WHITE);
        }
        button(fb, CLOCK_OK, tr(lang, Key::Ok), 3);
    }

    fn settings(&mut self, app: &App, fb: &mut Framebuffer, lang: Language) {
        fb.dim(1, 4);
        let s = &app.settings;
        let rows: [String; SETTINGS_ROWS] = [
            format!("{} {}", tr(lang, Key::SetBrightness), Settings::brightness_percent(s.brightness)),
            format!("{} {}", tr(lang, Key::SetVolume), s.volume),
            format!("{} {}", tr(lang, Key::SetSound), tr(lang, if s.sound_on { Key::On } else { Key::Off })),
            String::from(tr(lang, Key::Back)),
        ];
        for (i, text) in rows.iter().enumerate() {
            let r = settings_row(i);
            // the arrows at both ends need 44 px each
            button_padded(fb, r, text, 2, 44);
            if i < SETTINGS_ROWS - 1 {
                draw_text_centered(fb, r.x + 24, r.y + r.h / 2 - 12, "<", 3, WHITE);
                draw_text_centered(fb, r.x + r.w - 24, r.y + r.h / 2 - 12, ">", 3, WHITE);
            }
        }
    }
}

/// `+5:30` for a time zone offset in minutes.
pub fn format_offset(minutes: i16) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let m = minutes.unsigned_abs();
    format!("{sign}{}:{:02}", m / 60, m % 60)
}

/// Space kept free at each side of the text of a button, in pixels.
const BUTTON_PAD: i32 = 12;

pub(crate) fn button(fb: &mut Framebuffer, r: Rect, text: &str, scale: i32) {
    button_colored(fb, r, text, scale, BUTTON_PAD, BUTTON, BUTTON_EDGE);
}

/// A button whose text must keep `pad` pixels from each side (a row with arrows at its ends).
fn button_padded(fb: &mut Framebuffer, r: Rect, text: &str, scale: i32, pad: i32) {
    button_colored(fb, r, text, scale, pad, BUTTON, BUTTON_EDGE);
}

/// A button for something that cannot be undone: reddish.
pub(crate) fn danger_button(fb: &mut Framebuffer, r: Rect, text: &str, scale: i32) {
    button_colored(fb, r, text, scale, BUTTON_PAD, rgb565(104, 34, 38), rgb565(220, 110, 110));
}

/// The text goes at `scale`, or smaller when it would not fit between the sides of the button
/// (a proportional font can be wider than the built-in one).
fn button_colored(fb: &mut Framebuffer, r: Rect, text: &str, scale: i32, pad: i32, fill: u16, edge: u16) {
    fb.fill_rect(r.x, r.y, r.w, r.h, fill);
    fb.rect_outline(r.x, r.y, r.w, r.h, 2, edge);
    fb.log_entry(Logged::Button(r));
    let s = fit_scale(fb, text, scale, r.w - 2 * pad);
    draw_text_centered(fb, r.x + r.w / 2, r.y + (r.h - 9 * s) / 2, text, s, WHITE);
}

/// For the tests and the simulator: the local hour on screen.
pub fn local_hour(app: &App, now_unix: u64) -> u8 {
    app.game.as_ref().map_or(0, |g| time::local_hour(now_unix, g.tz_offset_min))
}
