//! The developer console: lines typed on the computer (the console page of the installer sends
//! them over the USB serial line) that change the game, so a tester can reach a level, a stage
//! or a state without waiting days. The firmware passes every console line to [`App::console`]
//! and sends the answer back as text.
//!
//! Commands (lowercase, numbers in decimal):
//!
//! ```text
//! help                     the list below
//! status                   stage, level, experience, needs, skin, attributes
//! xp N                     set the experience points
//! addxp N                  add experience points
//! level N                  set the level (1 to 100) by setting the experience
//! needs full               all needs to 100
//! needs F J E H            food, joy, energy, hygiene (0 to 100)
//! skin N                   the color (0 to 5), shown at once
//! stage baby | murloc      change the stage (not for an egg)
//! train ATTR N             add N training points to str, agi, sta, int or spi
//! ```
use crate::app::{App, Event};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use murlocgotchi_core::values::{MAX_LEVEL, SKIN_COUNT, XP_PER_LEVEL};
use murlocgotchi_core::{Attribute, Game, Stage};

const HELP: &str = "commands: status | xp N | addxp N | level N | needs full | needs F J E H | skin N | stage baby|murloc | train str|agi|sta|int|spi N | help";

fn attribute(name: &str) -> Option<Attribute> {
    Some(match name {
        "str" => Attribute::Strength,
        "agi" => Attribute::Agility,
        "sta" => Attribute::Stamina,
        "int" => Attribute::Intellect,
        "spi" => Attribute::Spirit,
        _ => return None,
    })
}

fn number(word: Option<&str>) -> Option<u32> {
    word.filter(|w| !w.is_empty() && w.len() <= 10 && w.bytes().all(|c| c.is_ascii_digit())).and_then(|w| w.parse().ok())
}

/// A readable summary of the game.
fn status(g: &Game) -> String {
    let n = &g.needs;
    let mut s = format!("stage={:?} level={} xp={} skin={} needs={}/{}/{}/{} hp={}", g.stage, g.level(), g.xp, g.skin, n.food, n.joy, n.energy, n.hygiene, g.max_hp());
    for (name, a) in [("str", Attribute::Strength), ("agi", Attribute::Agility), ("sta", Attribute::Stamina), ("int", Attribute::Intellect), ("spi", Attribute::Spirit)] {
        let i = a.index();
        s.push_str(&format!(" | {name} {} (training {}/{}, potential {})", g.attribute_value(a), g.training[i], g.training_cap(a), g.potential[i]));
    }
    s
}

impl App {
    /// Run one console line. Returns the answer (one line of text) and what the host should do
    /// (a change of the game asks for a save). Unknown or bad commands change nothing.
    pub fn console(&mut self, line: &str) -> (String, Vec<Event>) {
        let mut words = line.split_whitespace();
        let Some(cmd) = words.next() else { return (String::from(HELP), Vec::new()) };
        if cmd == "help" {
            return (String::from(HELP), Vec::new());
        }
        let Some(g) = self.game.as_mut() else {
            return (String::from("no game yet: choose the area first"), Vec::new());
        };
        let (a, b, c, d, extra) = (words.next(), words.next(), words.next(), words.next(), words.next());
        let changed = |text: String| (text, vec![Event::Save]);
        let bad = || (format!("bad command: {line} (type help)"), Vec::new());
        let egg = || (String::from("an egg has no experience, attributes or stage yet"), Vec::new());
        if extra.is_some() {
            return bad();
        }
        match cmd {
            "status" if a.is_none() => (status(g), Vec::new()),
            "xp" | "addxp" | "level" if g.is_egg() => egg(),
            "xp" => match (number(a), b) {
                (Some(n), None) => {
                    g.xp = n;
                    changed(format!("xp={} level={}", g.xp, g.level()))
                }
                _ => bad(),
            },
            "addxp" => match (number(a), b) {
                (Some(n), None) => {
                    g.add_xp(n);
                    changed(format!("xp={} level={}", g.xp, g.level()))
                }
                _ => bad(),
            },
            "level" => match (number(a), b) {
                (Some(n), None) if (1..=u32::from(MAX_LEVEL)).contains(&n) => {
                    g.xp = (n - 1) * XP_PER_LEVEL;
                    changed(format!("xp={} level={}", g.xp, g.level()))
                }
                _ => bad(),
            },
            "needs" => {
                let values = [a, b, c, d].map(|w| number(w).filter(|&v| v <= 100).map(|v| v as u8));
                if a == Some("full") && b.is_none() {
                    g.needs.food = 100;
                    g.needs.joy = 100;
                    g.needs.energy = 100;
                    g.needs.hygiene = 100;
                } else if let [Some(f), Some(j), Some(e), Some(h)] = values {
                    (g.needs.food, g.needs.joy, g.needs.energy, g.needs.hygiene) = (f, j, e, h);
                } else {
                    return bad();
                }
                let n = g.needs;
                changed(format!("needs={}/{}/{}/{}", n.food, n.joy, n.energy, n.hygiene))
            }
            "skin" => match (number(a), b) {
                (Some(n), None) if n < u32::from(SKIN_COUNT) => {
                    g.skin = n as u8;
                    changed(format!("skin={}", g.skin))
                }
                _ => bad(),
            },
            "stage" if g.is_egg() => egg(),
            "stage" => match (a, b) {
                (Some("baby"), None) => {
                    g.stage = Stage::Baby;
                    changed(String::from("stage=Baby"))
                }
                (Some("murloc"), None) => {
                    g.stage = Stage::Murloc;
                    changed(String::from("stage=Murloc"))
                }
                _ => bad(),
            },
            "train" if g.is_egg() => egg(),
            "train" => match (a.and_then(attribute), number(b), c) {
                (Some(attr), Some(n), None) => {
                    let gain = g.add_training(attr, n.min(255) as u8);
                    changed(format!("trained {gain} (now {}/{})", g.training[attr.index()], g.training_cap(attr)))
                }
                _ => bad(),
            },
            _ => bad(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use murlocgotchi_core::{Area, Settings};

    fn app_with_baby() -> App {
        let mut g = Game::new(0, Area::ALL[0]);
        g.stage = Stage::Baby;
        g.potential = [20; 5];
        App::with_game(g, Settings::default())
    }

    fn run(app: &mut App, line: &str) -> (String, bool) {
        let (text, events) = app.console(line);
        (text, events.contains(&Event::Save))
    }

    #[test]
    fn xp_and_level_change_the_level_and_ask_for_a_save() {
        let mut app = app_with_baby();
        assert_eq!(run(&mut app, "xp 500"), (String::from("xp=500 level=6"), true));
        assert_eq!(app.game.as_ref().unwrap().level(), 6);
        assert_eq!(run(&mut app, "addxp 100"), (String::from("xp=600 level=7"), true));
        assert_eq!(run(&mut app, "level 10"), (String::from("xp=900 level=10"), true));
        assert_eq!(run(&mut app, "level 100").0, "xp=9900 level=100");
    }

    #[test]
    fn bad_numbers_and_commands_change_nothing() {
        let mut app = app_with_baby();
        let before = app.game.clone();
        for line in ["xp", "xp abc", "xp -1", "xp 5 6", "level 0", "level 101", "level 5 5", "skin 6", "skin 7", "skin 8", "needs 1 2 3", "needs 1 2 3 101", "needs", "stage adult", "train xyz 3", "train str", "fly", "status now"] {
            let (text, saved) = run(&mut app, line);
            assert!(text.starts_with("bad command"), "{line}: {text}");
            assert!(!saved, "{line}");
        }
        assert_eq!(app.game, before);
    }

    #[test]
    fn needs_skin_stage_and_training() {
        let mut app = app_with_baby();
        assert_eq!(run(&mut app, "needs 10 20 30 40"), (String::from("needs=10/20/30/40"), true));
        assert_eq!(run(&mut app, "needs full").0, "needs=100/100/100/100");
        assert_eq!(run(&mut app, "skin 5"), (String::from("skin=5"), true));
        assert_eq!(app.game.as_ref().unwrap().skin, 5);
        assert_eq!(run(&mut app, "stage murloc").0, "stage=Murloc");
        assert_eq!(app.game.as_ref().unwrap().stage, Stage::Murloc);
        assert_eq!(run(&mut app, "stage baby").0, "stage=Baby");
        // potential 20 means a cap of 89
        assert_eq!(run(&mut app, "train str 50").0, "trained 50 (now 50/89)");
        assert_eq!(run(&mut app, "train str 50").0, "trained 39 (now 89/89)");
        assert_eq!(run(&mut app, "train agi 3").0, "trained 3 (now 3/89)");
    }

    #[test]
    fn status_and_help_change_nothing_and_an_egg_refuses() {
        let mut app = app_with_baby();
        let (text, saved) = run(&mut app, "status");
        assert!(!saved && text.starts_with("stage=Baby level=1 xp=0") && text.contains("str 11 (training 0/89, potential 20)"), "{text}");
        assert!(run(&mut app, "help").0.starts_with("commands:"));
        assert!(run(&mut app, "").0.starts_with("commands:"));

        let mut egg = App::with_game(Game::new(0, Area::ALL[0]), Settings::default());
        for line in ["xp 5", "level 3", "stage murloc", "train str 1"] {
            assert!(run(&mut egg, line).0.starts_with("an egg has no"), "{line}");
        }
        // status and needs work on an egg
        assert!(run(&mut egg, "status").0.starts_with("stage=Egg"));
        assert!(run(&mut egg, "needs full").1);

        // before any game exists
        let mut none = App::first_start(Settings::default());
        assert_eq!(run(&mut none, "xp 5").0, "no game yet: choose the area first");
        assert!(run(&mut none, "help").0.starts_with("commands:"));
    }

    #[test]
    fn a_level_from_the_console_offers_the_evolution_like_a_played_one() {
        let mut app = app_with_baby();
        run(&mut app, "needs full");
        assert!(!app.game.as_ref().unwrap().evolution_offered());
        run(&mut app, "level 5");
        assert!(app.game.as_ref().unwrap().evolution_offered(), "level 5 and every need up");
    }
}
