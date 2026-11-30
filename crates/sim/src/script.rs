//! Scripts for the headless mode: one command per line, `#` starts a comment.
//!
//! ```text
//! shot NAME                  write NAME.png (the screen as it is now)
//! loading NAME MS            write NAME.png: the loading screen MS milliseconds into its pulse
//! transfer NAME MS working|done|failed FILES TOTAL BYTES TOTAL TEXT   write NAME.png: the USB transfer screen
//! press TARGET               tap a named place: ok next prev egg feed play bath light evolve
//!                            title creature food0..food3 menu-clock menu-settings menu-close
//!                            row0..row3 rowleft0..rowleft3 rowright0..rowright3 (settings)
//!                            lang-de lang-en (the language choice at the first start)
//!                            clock-ok zone-minus zone-plus up0..up4 down0..down4 (clock dialog)
//! format NAME ask|working|done|failed|toosmall [PERCENT]   write NAME.png: the SD card format question or its progress
//! tap X Y                    tap a pixel
//! press fish                tap the middle of the fish that is in the air (an error if there is none)
//! press game-bag|game-fishing|game-runes|game-meditation|games-back   a row of the list of games
//! press fight|fight-attack|fight-defend|fight-flee   the sword on the main screen, the three choices of a fight
//! press bag                 tap the middle of the punching bag as it hangs now (an error outside that game)
//! press rune                tap the rune the rune game wants next (an error if it is not the player's turn)
//! press rune-wrong          tap a rune that is not the next one
//! press beat                tap the middle of the screen (the meditation counts the time of the tap)
//! swipe left|right|up|down
//! wait SECONDS               let time pass (fractions allowed), animations move on
//! advance DURATION           let time pass while the device runs: 90s 30m 24h 2d
//! offline DURATION           the same for a device that was off or asleep
//! time HH:MM                 set the clock (UTC) to the next such time
//! screen on|off              the screen goes on or off (night sleep needs it off)
//! first-start                the device as at its very first start (the language choice comes first)
//! newer-save                 the device at the start with a saved game of a newer version
//! press notice-top|notice-bottom   the two buttons of that notice and its question
//! lang de|en
//! font test|builtin|dir PATH   the font text is drawn with: the generated test font, the built-in one, or the
//!                            files f16.mgf to f48.mgf of a folder (what the importer made); `shot` shows it
//! meta b0|a0|... LINE; LINE ...  lay a meta file over the creature of that stage letter and skin (the lines
//!                            of `ui::creature_meta`, divided by `;`, e.g. `meta b0 head 118 60; feet 120 218`);
//!                            `meta b0 none` takes it away
//! set food|joy|energy|hygiene|poops|weight|age|favorite|skin|xp|mistakes|neglect N ...   change the game directly
//! expect scene language|area|clock|egg|hatch|main|feed|menu|settings|fishing|bag|runes|meditation|games|newer-save|erase-question
//! expect stage egg|baby|murloc
//! expect sleeping yes|no
//! expect pose idle|eat|play|sleep|sad|sick|evolve
//! ```
use crate::Sim;
use murlocgotchi_core::{Language, Stage};
use murlocgotchi_hw_drivers::gesture::Gesture;
use murlocgotchi_ui::layout::*;
use murlocgotchi_ui::{app::SETTINGS_ROWS, MiniGame, Scene};
use std::fmt;
use std::path::{Path, PathBuf};

/// The font files `f16.mgf` to `f48.mgf` of a folder (the output of the importer, its `font` folder).
pub fn load_font_dir(dir: &Path) -> std::io::Result<Vec<murlocgotchi_ui::Bytes>> {
    let mut files = Vec::new();
    for size in [16, 24, 32, 48] {
        let path = dir.join(format!("f{size}.mgf"));
        if path.exists() {
            files.push(murlocgotchi_ui::Bytes::new(std::fs::read(path)?));
        }
    }
    Ok(files)
}

/// The tour through all screens, used when no script is given.
pub const TOUR: &str = include_str!("../scenarios/tour.txt");

#[derive(Debug)]
pub struct ScriptError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ScriptError {}

/// What a script made.
#[derive(Debug, Default)]
pub struct Report {
    pub screenshots: Vec<PathBuf>,
}

fn err<T>(line: usize, message: impl Into<String>) -> Result<T, ScriptError> {
    Err(ScriptError { line, message: message.into() })
}

/// `90s`, `30m`, `24h`, `2d` in seconds.
pub fn parse_duration(text: &str) -> Option<u64> {
    let (num, unit) = text.split_at(text.len().checked_sub(1)?);
    let n: u64 = num.parse().ok()?;
    let mult = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86_400,
        _ => return None,
    };
    n.checked_mul(mult)
}

fn target(name: &str) -> Option<Rect> {
    let index = |prefix: &str, max: usize| name.strip_prefix(prefix).and_then(|n| n.parse::<usize>().ok()).filter(|i| *i < max);
    Some(match name {
        "ok" => AREA_OK,
        "next" => AREA_NEXT,
        "prev" => AREA_PREV,
        "egg" => SCREEN,
        "feed" => action_icon(0),
        "play" => action_icon(1),
        "game-bag" => games_row(MiniGame::Bag.index()),
        "game-fishing" => games_row(MiniGame::Fishing.index()),
        "game-runes" => games_row(MiniGame::Runes.index()),
        "game-meditation" => games_row(MiniGame::Meditation.index()),
        "games-back" => games_row(MiniGame::ALL.len()),
        "beat" => SCREEN,
        "fight" => FIGHT_BUTTON,
        "fight-attack" => fight_choice(0),
        "fight-defend" => fight_choice(1),
        "fight-flee" => fight_choice(2),
        "bath" => action_icon(2),
        "light" => action_icon(3),
        "evolve" => EVOLVE_BUTTON,
        "title" => TITLE,
        "creature" => CREATURE_BODY,
        "menu-clock" => menu_row(0),
        "menu-settings" => menu_row(1),
        "menu-stats" => menu_row(2),
        "menu-close" => menu_row(3),
        "spec-0" => specialize_row(0),
        "spec-1" => specialize_row(1),
        "spec-2" => specialize_row(2),
        "spec-later" => specialize_row(3),
        "clock-ok" => CLOCK_OK,
        "zone-minus" => CLOCK_TZ_MINUS,
        "zone-plus" => CLOCK_TZ_PLUS,
        "lang-de" => LANG_DE,
        "lang-en" => LANG_EN,
        "notice-top" => NOTICE_TOP,
        "notice-bottom" => NOTICE_BOTTOM,
        _ => {
            if let Some(i) = index("up", CLOCK_FIELDS) {
                clock_up(i)
            } else if let Some(i) = index("down", CLOCK_FIELDS) {
                clock_down(i)
            } else if let Some(i) = index("food", 4) {
                food_icon(i)
            } else if let Some(i) = index("rowleft", SETTINGS_ROWS) {
                row_left(settings_row(i))
            } else if let Some(i) = index("rowright", SETTINGS_ROWS) {
                row_right(settings_row(i))
            } else {
                settings_row(index("row", SETTINGS_ROWS)?)
            }
        }
    })
}

fn scene_name(s: Scene) -> &'static str {
    match s {
        Scene::LanguageSelect => "language",
        Scene::AreaSelect { .. } => "area",
        Scene::Egg => "egg",
        Scene::Hatch { .. } => "hatch",
        Scene::Main => "main",
        Scene::Feed => "feed",
        Scene::Menu => "menu",
        Scene::Settings => "settings",
        Scene::Specialize => "specialize",
        Scene::Stats => "stats",
        Scene::SetClock { .. } => "clock",
        Scene::Games => "games",
        Scene::Fishing => "fishing",
        Scene::Bag => "bag",
        Scene::Runes => "runes",
        Scene::Meditation => "meditation",
        Scene::Battle => "battle",
        Scene::NewerSave { confirm: false } => "newer-save",
        Scene::NewerSave { confirm: true } => "erase-question",
    }
}

/// Run a script on `sim`; screenshots go to `out_dir`.
pub fn run(sim: &mut Sim, text: &str, out_dir: &Path) -> Result<Report, ScriptError> {
    let mut report = Report::default();
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let content = raw.split('#').next().unwrap_or("").trim();
        if content.is_empty() {
            continue;
        }
        let words: Vec<&str> = content.split_whitespace().collect();
        match words.as_slice() {
            ["shot", name] => {
                let path = out_dir.join(format!("{name}.png"));
                if let Err(e) = sim.screenshot(&path) {
                    return err(line, format!("cannot write {}: {e}", path.display()));
                }
                report.screenshots.push(path);
            }
            ["loading", name, ms] => {
                let Ok(ms) = ms.parse::<u64>() else { return err(line, "loading needs a time in milliseconds") };
                let path = out_dir.join(format!("{name}.png"));
                if let Err(e) = sim.screenshot_loading(&path, ms) {
                    return err(line, format!("cannot write {}: {e}", path.display()));
                }
                report.screenshots.push(path);
            }
            ["transfer", name, ms, status, files_done, files_total, bytes_done, bytes_total, text @ ..] => {
                let Ok(ms) = ms.parse::<u64>() else { return err(line, "transfer needs a time in milliseconds") };
                let status = match *status {
                    "working" => murlocgotchi_ui::TransferStatus::Working,
                    "done" => murlocgotchi_ui::TransferStatus::Done,
                    "failed" => murlocgotchi_ui::TransferStatus::Failed,
                    other => return err(line, format!("unknown status {other}")),
                };
                let numbers: Vec<Option<u32>> = [files_done, files_total, bytes_done, bytes_total].iter().map(|n| n.parse().ok()).collect();
                let [Some(fd), Some(ft), Some(bd), Some(bt)] = numbers[..] else { return err(line, "transfer needs four numbers") };
                let text = text.join(" ");
                let view = murlocgotchi_ui::TransferView { status, files_done: fd, files_total: ft, bytes_done: bd, bytes_total: bt, text: &text };
                let path = out_dir.join(format!("{name}.png"));
                if let Err(e) = sim.screenshot_transfer(&path, &view, ms) {
                    return err(line, format!("cannot write {}: {e}", path.display()));
                }
                report.screenshots.push(path);
            }
            ["format", name, state, rest @ ..] => {
                use murlocgotchi_ui::FormatState;
                let percent = rest.first().and_then(|p| p.parse::<u16>().ok()).unwrap_or(0);
                let state = match *state {
                    "ask" => FormatState::Ask,
                    "working" => FormatState::Working { permille: percent.min(100) * 10 },
                    "done" => FormatState::Done,
                    "failed" => FormatState::Failed,
                    "toosmall" => FormatState::TooSmall,
                    other => return err(line, format!("unknown format state {other}")),
                };
                let path = out_dir.join(format!("{name}.png"));
                if let Err(e) = sim.screenshot_format(&path, state, 7580) {
                    return err(line, format!("cannot write {}: {e}", path.display()));
                }
                report.screenshots.push(path);
            }
            ["font", "test"] => sim.use_test_font(),
            ["font", "builtin"] => sim.use_builtin_font(),
            ["font", "dir", dir] => match load_font_dir(Path::new(dir)) {
                Ok(files) => {
                    if !sim.use_font(files) {
                        return err(line, format!("no valid font file (f16.mgf to f48.mgf) in {dir}"));
                    }
                }
                Err(e) => return err(line, format!("cannot read {dir}: {e}")),
            },
            ["battery", "none"] => sim.app.set_battery(None),
            ["battery", percent, rest @ ..] => match (percent.parse::<u8>(), rest) {
                (Ok(p), []) if p <= 100 => sim.app.set_battery(Some(murlocgotchi_ui::Battery { percent: p, charging: false })),
                (Ok(p), ["charging"]) if p <= 100 => sim.app.set_battery(Some(murlocgotchi_ui::Battery { percent: p, charging: true })),
                _ => return err(line, "battery needs none, or a percentage from 0 to 100 and optionally charging"),
            },
            ["press", "fish"] => {
                if !sim.tap_fish() {
                    return err(line, "there is no fish in the air");
                }
            }
            ["press", "bag"] => {
                if !sim.tap_bag() {
                    return err(line, "the punching bag game is not running");
                }
            }
            ["press", which @ ("rune" | "rune-wrong")] => {
                if !sim.tap_rune(*which == "rune") {
                    return err(line, "it is not the player's turn in the rune game");
                }
            }
            ["press", name] => match target(name) {
                Some(r) => sim.tap((r.x + r.w / 2) as u16, (r.y + r.h / 2) as u16),
                None => return err(line, format!("unknown target {name}")),
            },
            ["tap", x, y] => match (x.parse(), y.parse()) {
                (Ok(x), Ok(y)) => sim.tap(x, y),
                _ => return err(line, "tap needs two numbers"),
            },
            ["swipe", dir] => sim.gesture(match *dir {
                "left" => Gesture::SwipeLeft,
                "right" => Gesture::SwipeRight,
                "up" => Gesture::SwipeUp,
                "down" => Gesture::SwipeDown,
                _ => return err(line, format!("unknown direction {dir}")),
            }),
            ["wait", secs] => match secs.parse::<f64>() {
                Ok(s) if s >= 0.0 => sim.wait_ms((s * 1000.0) as u64),
                _ => return err(line, "wait needs a number of seconds"),
            },
            [cmd @ ("advance" | "offline"), d] => match parse_duration(d) {
                Some(secs) => sim.skip_secs(secs, *cmd == "offline"),
                None => return err(line, format!("bad duration {d} (use 90s, 30m, 24h, 2d)")),
            },
            ["time", hhmm] => {
                let Some((h, m)) = hhmm.split_once(':').and_then(|(h, m)| Some((h.parse::<u64>().ok()?, m.parse::<u64>().ok()?))) else {
                    return err(line, "time needs HH:MM");
                };
                if h > 23 || m > 59 {
                    return err(line, "time out of range");
                }
                let now = sim.now_unix();
                let mut target = now / 86_400 * 86_400 + h * 3600 + m * 60;
                if target <= now {
                    target += 86_400;
                }
                sim.set_unix(target);
            }
            ["newer-save"] => {
                sim.app = murlocgotchi_ui::App::newer_save_start(sim.app.settings);
                sim.app.set_skin_pool(murlocgotchi_ui::installed_skins(sim.assets.as_ref()));
            }
            ["first-start"] => {
                sim.app = murlocgotchi_ui::App::first_start(sim.app.settings);
                sim.app.set_skin_pool(murlocgotchi_ui::installed_skins(sim.assets.as_ref()));
            }
            ["screen", state @ ("on" | "off")] => sim.set_screen_off(*state == "off"),
            ["lang", l @ ("de" | "en")] => sim.app.settings.language = if *l == "de" { Language::De } else { Language::En },
            ["set", rest @ ..] if !rest.is_empty() && rest.len() % 2 == 0 => {
                for pair in rest.chunks(2) {
                    let Ok(n) = pair[1].parse::<u32>() else { return err(line, format!("bad number {}", pair[1])) };
                    let Some(g) = sim.app.game.as_mut() else { return err(line, "there is no game yet") };
                    let b = n.min(255) as u8;
                    match pair[0] {
                        "food" => g.needs.food = b.min(100),
                        "joy" => g.needs.joy = b.min(100),
                        "energy" => g.needs.energy = b.min(100),
                        "hygiene" => g.needs.hygiene = b.min(100),
                        "poops" => g.poops = b.min(3),
                        "weight" => g.weight = b.min(100),
                        "age" => g.age_min = n,
                        "xp" => g.xp = n,
                        "favorite" => g.favorite_food = b.min(2),
                        "skin" => g.skin = b.min(murlocgotchi_core::values::SKIN_COUNT - 1),
                        "mistakes" => g.care_mistakes = n,
                        "neglect" => g.neglect_ticks = b.min(murlocgotchi_core::values::NEGLECT_LIMIT),
                        other => return err(line, format!("cannot set {other}")),
                    }
                }
            }
            ["meta", id, rest @ ..] if id.len() == 2 && id.starts_with(['a', 'b']) && id.as_bytes()[1].is_ascii_digit() && !rest.is_empty() => {
                if *rest == ["none"] {
                    sim.set_meta(id, None);
                } else {
                    let text = rest.join(" ");
                    let lines: Vec<&str> = text.split(';').map(str::trim).filter(|l| !l.is_empty()).collect();
                    sim.set_meta(id, Some(&lines));
                }
            }
            ["expect", "pose", value] => {
                use murlocgotchi_ui::Pose;
                let pose = sim.app.pose(sim.now_ms()).0;
                let name = match pose {
                    Pose::Idle => "idle",
                    Pose::Eat => "eat",
                    Pose::Play => "play",
                    Pose::Sleep => "sleep",
                    Pose::Sad => "sad",
                    Pose::Sick => "sick",
                    Pose::Evolve => "evolve",
                };
                if name != *value {
                    return err(line, format!("expected pose {value}, but it is {name}"));
                }
            }
            ["expect", what, value] => {
                let (actual, ok) = match *what {
                    "scene" => {
                        let a = scene_name(sim.app.scene());
                        (a.to_string(), a == *value)
                    }
                    "stage" => match sim.app.game.as_ref() {
                        Some(g) => {
                            let a = match g.stage {
                                Stage::Egg => "egg",
                                Stage::Baby => "baby",
                                Stage::Murloc => "murloc",
                            };
                            (a.to_string(), a == *value)
                        }
                        None => ("no game".to_string(), false),
                    },
                    "sleeping" => match sim.app.game.as_ref() {
                        Some(g) => {
                            let a = if g.sleeping { "yes" } else { "no" };
                            (a.to_string(), a == *value)
                        }
                        None => ("no game".to_string(), false),
                    },
                    other => return err(line, format!("cannot expect {other}")),
                };
                if !ok {
                    return err(line, format!("expected {what} {value}, but it is {actual}"));
                }
            }
            _ => return err(line, format!("cannot understand \"{content}\"")),
        }
    }
    Ok(report)
}
