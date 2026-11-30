//! Where the texts of every screen land: inside the round panel, inside their buttons, and not on
//! each other. Every screen is drawn in both languages with the built-in font and with the test
//! font (a proportional font with real lower case and umlauts), and the texts are read back from
//! the log of the frame buffer, so a new text or a new screen is checked without a change here.
//! `real_font_from_the_importer` does the same with the files the importer made from a real
//! TrueType font (not in the repository, see the test).
use super::*;
use crate::fb::{Logged, TextBox};
use crate::fight::Phase;
use crate::text::Fonts;
use alloc::sync::Arc;
use murlocgotchi_gen_assets::testfont;

type Shots = Vec<(String, Vec<Logged>)>;

/// An asset store with just the font files (the pictures do not matter for the texts).
fn font_assets(files: Vec<(String, Vec<u8>)>) -> MemAssets {
    let mut m = MemAssets::new();
    for (path, bytes) in files {
        m.insert(&path, bytes);
    }
    m
}

fn fresh(lang: Language) -> Rig {
    let mut r = Rig::start_hatched(0);
    r.app.settings.language = lang;
    r
}

/// Draw the current screen of `r` and keep what was written where.
fn shoot(out: &mut Shots, assets: &MemAssets, name: &str, r: &Rig) {
    let mut fb = Framebuffer::new(false);
    fb.start_log();
    Renderer::new().render(&r.app, &mut fb, assets, r.now_unix, r.now_ms);
    out.push((String::from(name), fb.take_log()));
}

/// Every screen of the game, in one language.
fn all_screens(lang: Language, assets: &MemAssets) -> Shots {
    let mut out: Shots = Vec::new();
    let tag = |s: &str| format!("{s} ({lang:?})");

    // the language choice and the notices at the start
    let mut r = Rig::new();
    r.app = App::first_start(Settings::default());
    shoot(&mut out, assets, &tag("language"), &r);
    let button = if lang == Language::De { LANG_DE } else { LANG_EN };
    for (name, rig) in [("newer save", newer_save_rig(button)), ("old save", unreadable_save_rig(button))] {
        let mut r = rig;
        shoot(&mut out, assets, &tag(name), &r);
        r.tap(NOTICE_BOTTOM);
        shoot(&mut out, assets, &tag(&format!("{name}, erase?")), &r);
    }

    // the area, the clock, the egg
    let mut r = Rig::new();
    r.app.settings.language = lang;
    for i in 0..6 {
        shoot(&mut out, assets, &tag(&format!("area {i}")), &r);
        r.gesture(Gesture::SwipeLeft);
    }
    r.tap(AREA_OK);
    shoot(&mut out, assets, &tag("clock"), &r);
    r.tap(CLOCK_OK);
    shoot(&mut out, assets, &tag("egg"), &r);

    // the main screen of a baby and of a murloc of a high level, and what opens over it
    let mut r = fresh(lang);
    r.game_mut().poops = 2;
    shoot(&mut out, assets, &tag("main, baby"), &r);
    r.game_mut().stage = Stage::Murloc;
    r.game_mut().xp = 9800;
    shoot(&mut out, assets, &tag("main, level 99"), &r);
    r.game_mut().xp = 100;
    r.tap(action_icon(0));
    shoot(&mut out, assets, &tag("feed"), &r);
    r.tap(SCREEN);
    r.tap(TITLE);
    shoot(&mut out, assets, &tag("menu"), &r);
    r.tap(menu_row(0));
    shoot(&mut out, assets, &tag("set the clock"), &r);
    let mut r = fresh(lang);
    r.app.settings.brightness = 255;
    r.app.settings.volume = 100;
    open_settings(&mut r);
    shoot(&mut out, assets, &tag("settings"), &r);
    let mut r = fresh(lang);
    r.tap(action_icon(1));
    shoot(&mut out, assets, &tag("games"), &r);

    // the attributes and the choice of a specialization
    let mut r = rig_ready_to_specialize();
    r.app.settings.language = lang;
    r.tap(EVOLVE_BUTTON);
    shoot(&mut out, assets, &tag("specialization"), &r);
    r.gesture(Gesture::SwipeDown);
    for s in [None, Some(Specialization::Warrior), Some(Specialization::Tidehunter), Some(Specialization::Oracle)] {
        r.game_mut().specialization = s;
        r.tap(TITLE);
        r.tap(menu_row(2));
        shoot(&mut out, assets, &tag(&format!("attributes {s:?}")), &r);
        r.tap(SCREEN);
    }

    // the training games, running and at their results
    for game in MiniGame::ALL {
        let mut r = Rig::trainee();
        r.app.settings.language = lang;
        r.start(game);
        r.run_game(1500);
        shoot(&mut out, assets, &tag(&format!("{game:?}")), &r);
        if game == MiniGame::Runes {
            r.wait_for_runes();
            shoot(&mut out, assets, &tag("Runes, your turn"), &r);
            let wrong = (r.app.runes().and_then(|g| g.expected()).unwrap_or(0) + 1) % 4;
            r.tap_rune(wrong);
        }
        for _ in 0..120 {
            if r.app.trained().is_some() {
                break;
            }
            r.run_game(1000);
        }
        r.run_game(300);
        shoot(&mut out, assets, &tag(&format!("{game:?}, result")), &r);
    }

    // the fight: the choice, a blow, and both results (the seed decides who wins)
    let mut results = [false, false];
    for seed in 1..80u32 {
        let mut r = fresh(lang);
        r.game_mut().needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
        r.game_mut().xp = 99; // a win is a new level
        r.rng = XorShift32::new(seed);
        r.start_fight();
        if seed == 1 {
            shoot(&mut out, assets, &tag("fight, choose"), &r);
        }
        for _ in 0..200 {
            match r.app.fight().map(|f| f.phase()) {
                Some(Phase::Choose) => {
                    r.tap(fight_choice(0));
                    if seed == 1 {
                        shoot(&mut out, assets, &tag("fight, blow"), &r);
                    }
                }
                Some(Phase::Showing { .. }) => {
                    r.fight_pass(crate::fight::SHOW_MS);
                }
                _ => break,
            }
        }
        if let Some(Phase::Result { .. }) = r.app.fight().map(|f| f.phase()) {
            let won = r.app.fight().and_then(|f| f.outcome()) == Some(murlocgotchi_core::BattleOutcome::Victory);
            if !results[usize::from(won)] {
                results[usize::from(won)] = true;
                shoot(&mut out, assets, &tag(if won { "fight won" } else { "fight lost" }), &r);
            }
        }
        if results == [true, true] {
            break;
        }
    }
    out
}

fn inside_panel(x: i32, y: i32) -> bool {
    let (dx, dy) = (x - 233, y - 233);
    dx * dx + dy * dy <= 229 * 229
}

fn overlap(a: &TextBox, b: &TextBox) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

/// What is wrong with the texts of a screen, as lines of words.
fn problems(name: &str, log: &[Logged]) -> Vec<String> {
    let mut bad = Vec::new();
    let texts: Vec<&TextBox> = log.iter().filter_map(|l| if let Logged::Text(t) = l { Some(t) } else { None }).collect();
    let buttons: Vec<Rect> = log.iter().filter_map(|l| if let Logged::Button(r) = l { Some(*r) } else { None }).collect();
    for t in &texts {
        for (x, y) in [(t.x0, t.y0), (t.x1 - 1, t.y0), (t.x0, t.y1 - 1), (t.x1 - 1, t.y1 - 1)] {
            if !inside_panel(x, y) {
                bad.push(format!("{name}: \"{}\" sticks out of the round panel at ({x}, {y}) ({:?})", t.text, (t.x0, t.y0, t.x1, t.y1)));
                break;
            }
        }
        // a button that holds the middle of the text holds all of it, with some air at the sides
        let (mx, my) = ((t.x0 + t.x1) / 2, (t.y0 + t.y1) / 2);
        if let Some(b) = buttons.iter().rev().find(|b| b.contains(mx, my)) {
            if t.x0 < b.x + 8 || t.x1 > b.x + b.w - 8 || t.y0 < b.y || t.y1 > b.y + b.h {
                bad.push(format!("{name}: \"{}\" does not fit its button {b:?}: {:?}", t.text, (t.x0, t.y0, t.x1, t.y1)));
            }
        }
    }
    // texts do not lie on each other (a shadow is the same text a little to the side)
    for (i, a) in texts.iter().enumerate() {
        for b in &texts[i + 1..] {
            if a.text != b.text && overlap(a, b) {
                bad.push(format!("{name}: \"{}\" {:?} and \"{}\" {:?} overlap", a.text, (a.x0, a.y0, a.x1, a.y1), b.text, (b.x0, b.y0, b.x1, b.y1)));
            }
        }
    }
    bad
}

fn check(assets: &MemAssets, styled: bool) -> usize {
    let mut bad = Vec::new();
    let mut count = 0;
    for lang in [Language::De, Language::En] {
        for (name, log) in all_screens(lang, assets) {
            let texts = log.iter().filter(|l| matches!(l, Logged::Text(_))).count();
            assert!(texts > 0, "{name}: no text was logged");
            for l in &log {
                if let Logged::Text(t) = l {
                    assert_eq!(t.styled, styled, "{name}: \"{}\" was drawn with the wrong font", t.text);
                }
            }
            count += texts;
            bad.extend(problems(&name, &log));
        }
    }
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.join("\n"));
    count
}

#[test]
fn every_text_of_every_screen_fits_with_the_test_font() {
    let assets = font_assets(testfont::font_files());
    assert!(check(&assets, true) > 300);
}

#[test]
fn every_text_of_every_screen_fits_with_the_built_in_font() {
    assert!(check(&MemAssets::new(), false) > 300);
}

#[test]
fn a_card_with_one_font_file_still_fits() {
    // only the smallest file: the bigger scales are magnified from it (a lone big file could not
    // be made smaller for a narrow button, the importer writes all four)
    let assets = font_assets(vec![(testfont::path(16), testfont::font_file(16))]);
    check(&assets, true);
}

/// With the files the importer made from a real font (Friz Quadrata of the game: not in the
/// repository). `MG_REAL_FONT_DIR` is the folder with `f16.mgf` to `f48.mgf`, for example
/// `MG_REAL_FONT_DIR=/path/out/font cargo test -p murlocgotchi-ui real_font -- --ignored --nocapture`.
#[test]
#[ignore = "needs the font files of the importer in MG_REAL_FONT_DIR"]
fn real_font_from_the_importer() {
    let dir = std::env::var("MG_REAL_FONT_DIR").expect("MG_REAL_FONT_DIR");
    let files: Vec<(String, Vec<u8>)> = ["f16", "f24", "f32", "f48"].iter().map(|n| (format!("font/{n}.mgf"), std::fs::read(format!("{dir}/{n}.mgf")).expect("font file"))).collect();
    let assets = font_assets(files);
    let fonts = Fonts::load(&assets).expect("valid files");
    println!("sizes {:?}", fonts.sizes());
    let _: Arc<Fonts> = Arc::new(fonts);
    println!("{} texts checked", check(&assets, true));
}
