use super::*;
use murlocgotchi_ui::Bytes;
use crate::script::{parse_duration, run, TOUR};
use std::path::PathBuf;
use std::sync::OnceLock;

fn assets() -> &'static MemAssets {
    static A: OnceLock<MemAssets> = OnceLock::new();
    A.get_or_init(generated_assets)
}

/// A new device that shares the generated assets (they are made once for all tests).
fn sim() -> Sim {
    struct Shared;
    impl Assets for Shared {
        fn get(&self, path: &str) -> Option<Bytes> {
            assets().get(path)
        }
    }
    Sim::new(Box::new(Shared))
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mg-sim-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn run_ok(sim: &mut Sim, text: &str) {
    let out = temp_dir("scratch");
    if let Err(e) = run(sim, text, &out) {
        panic!("{e}");
    }
}

fn run_err(sim: &mut Sim, text: &str) -> script::ScriptError {
    run(sim, text, &temp_dir("err")).expect_err("the script should fail")
}

// ---- the fishing game ----

#[test]
fn the_fishing_scenario_plays_a_game_and_writes_its_pictures() {
    let out = temp_dir("fishing");
    let mut s = sim();
    let report = run(&mut s, include_str!("../scenarios/fishing.txt"), &out).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(report.screenshots.len(), 7);
    let log = s.log.join("\n");
    for needle in ["Sound(\"play\")", "Sound(\"sad\")", "Save"] {
        assert!(log.contains(needle), "no {needle} in the log:\n{log}");
    }
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn press_fish_needs_a_fish_in_the_air() {
    let mut s = sim();
    run_ok(&mut s, "press ok\npress clock-ok\npress egg\npress egg\npress egg\nwait 2\npress play\npress game-fishing");
    let e = run_err(&mut s, "press fish");
    assert!(e.message.contains("no fish"), "{e}");
}

// ---- the other training games ----

/// Run a scenario file and check what it wrote and what the log shows.
fn run_scenario(name: &str, text: &str, pictures: usize, sounds: &[&str]) {
    let out = temp_dir(name);
    let mut s = sim();
    let report = run(&mut s, text, &out).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(report.screenshots.len(), pictures, "{name}");
    let log = s.log.join("\n");
    for needle in sounds {
        assert!(log.contains(&format!("Sound(\"{needle}\")")) || *needle == "Save" && log.contains("Save"), "{name}: no {needle} in the log:\n{log}");
    }
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn the_bag_scenario_plays_a_game_and_writes_its_pictures() {
    run_scenario("bag", include_str!("../scenarios/bag.txt"), 6, &["tap", "menu", "Save"]);
}

#[test]
fn the_rune_scenario_plays_rounds_makes_a_mistake_and_writes_its_pictures() {
    run_scenario("runes", include_str!("../scenarios/runes.txt"), 9, &["tap", "play", "sad", "menu", "Save"]);
}

#[test]
fn the_meditation_scenario_taps_on_and_beside_the_beat_and_writes_its_pictures() {
    run_scenario("meditation", include_str!("../scenarios/meditation.txt"), 7, &["caress", "error", "menu", "Save"]);
}

#[test]
fn the_poses_scenario_shows_the_unwell_pose_the_evolution_and_the_effects_of_a_meta_file() {
    run_scenario("poses", include_str!("../scenarios/poses.txt"), 12, &["evolve", "caress", "sleep", "menu", "Save"]);
}

#[test]
fn the_meta_command_lays_a_file_over_the_creature_and_takes_it_away_again() {
    let mut s = sim();
    run_ok(&mut s, "press ok\npress clock-ok\npress egg\npress egg\npress egg\nwait 2");
    assert!(s.app.creature_meta().feet.is_none());
    // (the color of the baby is rolled, so all six are laid; `swipe down` makes the app look the file up)
    let lay = (0..6).map(|n| format!("meta b{n} feet 120 200; head 118 60\n")).collect::<String>();
    run_ok(&mut s, &format!("{lay}swipe down"));
    assert_eq!(s.app.creature_meta().feet, Some((120, 200)));
    assert_eq!(s.app.creature_meta().head, Some((118, 60)));
    let take = (0..6).map(|n| format!("meta b{n} none\n")).collect::<String>();
    run_ok(&mut s, &format!("{take}swipe down"));
    assert!(s.app.creature_meta().feet.is_none());
    assert!(run_err(&mut s, "meta x0 feet 1 2").message.contains("cannot understand"));
    assert!(run_err(&mut s, "expect pose sick").message.contains("expected pose sick"));
    run_ok(&mut s, "set food 5 mistakes 3\nexpect pose sick");
}

#[test]
fn the_press_targets_of_the_games_need_their_game_to_run() {
    let mut s = sim();
    run_ok(&mut s, "press ok\npress clock-ok\npress egg\npress egg\npress egg\nwait 2");
    assert!(run_err(&mut s, "press bag").message.contains("punching bag"));
    assert!(run_err(&mut s, "press rune").message.contains("rune game"));
    run_ok(&mut s, "press play\npress game-runes\nexpect scene runes");
    // the row is still shown: it is not the player's turn yet
    assert!(run_err(&mut s, "press rune-wrong").message.contains("rune game"));
    run_ok(&mut s, "wait 2\npress rune");
}

#[test]
fn the_fight_scenario_plays_rounds_and_flees_and_writes_its_pictures() {
    run_scenario("fight", include_str!("../scenarios/fight.txt"), 6, &["menu", "tap", "wake"]);
}

#[test]
fn the_effects_scenario_writes_its_pictures_and_its_critical_hit_really_bursts() {
    let text = include_str!("../scenarios/effects.txt");
    run_scenario("effects", text, 13, &["menu", "tap", "wake", "feed", "Save"]);
    // the dice are fixed, so the picture named critical hit has the yellow rays in it; if the
    // script before it changes, the critical hit moves and this test says so
    let (before, _) = text.split_once("shot fx_01_critical_hit").unwrap();
    let mut s = sim();
    run_ok(&mut s, &format!("{before}shot fx_00x"));
    let ray = murlocgotchi_ui::fb::rgb565(255, 238, 150);
    let fb = s.render();
    let rays = (0..466).map(|y| (0..466).filter(|&x| fb.get(x, y) == ray).count()).sum::<usize>();
    assert!(rays > 100, "no burst in the picture of the critical hit ({rays} pixels)");
}

#[test]
fn every_game_row_in_the_list_starts_its_own_scene() {
    for (row, scene) in [("game-bag", "bag"), ("game-fishing", "fishing"), ("game-runes", "runes"), ("game-meditation", "meditation")] {
        let mut s = sim();
        run_ok(&mut s, &format!("press ok\npress clock-ok\npress egg\npress egg\npress egg\nwait 2\npress play\npress {row}\nexpect scene {scene}\nswipe down\nexpect scene main"));
    }
}

// ---- the tour ----

#[test]
fn the_tour_through_all_screens_runs_and_writes_all_screenshots() {
    let out = temp_dir("tour");
    let mut s = sim();
    let report = run(&mut s, TOUR, &out).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(report.screenshots.len(), 26);
    for path in &report.screenshots {
        let bytes = std::fs::read(path).unwrap();
        assert_eq!(&bytes[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A], "{}", path.display());
        assert!(bytes.len() > 400_000, "{} is only {} bytes", path.display(), bytes.len());
    }
    // the log shows what the game did: it hatched, was fed, evolved, saved ...
    let log = s.log.join("\n");
    for needle in ["Sound(\"hatch\")", "Sound(\"feed\")", "Sound(\"clean\")", "Sound(\"evolve\")", "Sound(\"sleep\")", "Save"] {
        assert!(log.contains(needle), "no {needle} in the log:\n{log}");
    }
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn the_tour_makes_identical_pictures_every_time() {
    let (a, b) = (temp_dir("det-a"), temp_dir("det-b"));
    let (ra, rb) = (run(&mut sim(), TOUR, &a).unwrap(), run(&mut sim(), TOUR, &b).unwrap());
    for (x, y) in ra.screenshots.iter().zip(&rb.screenshots) {
        assert!(std::fs::read(x).unwrap() == std::fs::read(y).unwrap(), "{} differs", x.display());
    }
    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

// ---- time ----

#[test]
fn durations_are_parsed_in_seconds_minutes_hours_and_days() {
    assert_eq!(parse_duration("90s"), Some(90));
    assert_eq!(parse_duration("30m"), Some(1800));
    assert_eq!(parse_duration("24h"), Some(86_400));
    assert_eq!(parse_duration("2d"), Some(172_800));
    for bad in ["", "m", "10", "1.5h", "10x", "-5m"] {
        assert_eq!(parse_duration(bad), None, "{bad:?}");
    }
}

#[test]
fn a_device_that_runs_for_a_day_runs_down_but_one_that_was_off_keeps_a_floor() {
    let setup = "press ok\npress egg\npress egg\npress egg\nwait 2\n";
    let mut live = sim();
    run_ok(&mut live, setup);
    run_ok(&mut live, "advance 24h\n");
    let g = live.app.game.as_ref().unwrap();
    assert!(g.needs.all_zero() && g.care_mistakes > 20, "{:?}", g.needs);

    let mut off = sim();
    run_ok(&mut off, setup);
    run_ok(&mut off, "offline 24h\n");
    let g = off.app.game.as_ref().unwrap();
    assert_eq!(g.needs.lowest(), 15);
    assert_eq!(g.care_mistakes, 0);
}

#[test]
fn the_clock_can_be_set_to_a_time_of_day() {
    let mut s = sim();
    run_ok(&mut s, "press ok\n");
    run_ok(&mut s, "time 06:30\n");
    assert_eq!(s.now_unix() % 86_400, 6 * 3600 + 30 * 60);
    let before = s.now_unix();
    run_ok(&mut s, "time 06:30\n");
    assert_eq!(s.now_unix(), before + 86_400, "the same time again means tomorrow");
}

#[test]
fn the_night_rule_works_through_the_simulator() {
    let mut s = sim();
    run_ok(&mut s, "press ok\npress egg\npress egg\npress egg\nwait 2\n");
    run_ok(&mut s, "time 23:00\nscreen off\nadvance 30m\nexpect sleeping no\nadvance 40m\nexpect sleeping yes\nscreen on\nexpect sleeping no\n");
}

// ---- errors in scripts ----

#[test]
fn a_bad_script_line_is_reported_with_its_number() {
    let e = run_err(&mut sim(), "# a comment\nshot a\n\nfrobnicate now\n");
    assert_eq!(e.line, 4);
    assert!(e.message.contains("frobnicate"), "{}", e.message);
    assert_eq!(run_err(&mut sim(), "press nothing\n").line, 1);
    assert_eq!(run_err(&mut sim(), "swipe sideways\n").line, 1);
    assert_eq!(run_err(&mut sim(), "advance 10x\n").line, 1);
    assert_eq!(run_err(&mut sim(), "wait soon\n").line, 1);
    assert_eq!(run_err(&mut sim(), "time 25:00\n").line, 1);
    assert_eq!(run_err(&mut sim(), "set food 5\n").line, 1, "no game yet");
}

#[test]
fn an_unmet_expectation_stops_the_script() {
    let e = run_err(&mut sim(), "expect scene area\nexpect scene main\nshot never\n");
    assert_eq!(e.line, 2);
    assert!(e.message.contains("area"), "{}", e.message);
    let e = run_err(&mut sim(), "press ok\nexpect stage murloc\n");
    assert_eq!(e.line, 2);
}

#[test]
fn every_named_target_exists() {
    let mut s = sim();
    run_ok(&mut s, "press ok\npress egg\npress egg\npress egg\nwait 2\n");
    for name in ["ok", "next", "prev", "egg", "feed", "play", "bath", "light", "evolve", "title", "creature", "menu-clock", "menu-settings", "menu-close", "food0", "food3", "row0", "row3", "rowleft2", "rowright2", "lang-de", "lang-en"] {
        // `press` only finds out whether the name is known; the effect does not matter here
        let out = temp_dir("names");
        let mut fresh = sim();
        assert!(run(&mut fresh, &format!("press {name}\n"), &out).is_ok(), "{name}");
    }
}

#[test]
fn set_changes_the_game_directly() {
    let mut s = sim();
    run_ok(&mut s, "press ok\npress egg\npress egg\npress egg\nwait 2\nset food 12 joy 34 energy 56 hygiene 78 poops 2 weight 9 age 100 favorite 1 skin 1\n");
    let g = s.app.game.as_ref().unwrap();
    assert_eq!((g.needs.food, g.needs.joy, g.needs.energy, g.needs.hygiene), (12, 34, 56, 78));
    assert_eq!((g.poops, g.weight, g.age_min, g.favorite_food, g.skin), (2, 9, 100, 1, 1));
}

#[test]
fn screenshots_of_different_screens_differ() {
    let out = temp_dir("diff");
    let mut s = sim();
    run(&mut s, "shot a\npress ok\nshot b\n", &out).unwrap();
    assert_ne!(std::fs::read(out.join("a.png")).unwrap(), std::fs::read(out.join("b.png")).unwrap());
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn the_clock_dialog_sets_the_clock_of_the_simulated_device() {
    let mut s = sim();
    assert_eq!(s.now_unix() % 86_400, 8 * 3600, "the simulated day starts at 08:00 UTC");
    run_ok(&mut s, "press ok\nexpect scene clock\npress up3\npress up3\npress up4\npress clock-ok\nexpect scene egg\n");
    assert_eq!(s.now_unix() % 86_400, 10 * 3600 + 60, "10:01 after two hours and a minute more");
    assert!(s.log.iter().any(|l| l.contains("ClockSet")));
    // the game was not aged by the jump of two hours
    assert_eq!(s.app.game.as_ref().unwrap().age_min, 0);
}


// ---- the saved game of a newer version ----

#[test]
fn the_newer_save_scenario_ends_with_one_erase_request_and_five_pictures() {
    let out = temp_dir("newer-save");
    let mut s = sim();
    let report = run(&mut s, include_str!("../scenarios/newer_save.txt"), &out).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(report.screenshots.len(), 5);
    let log = s.log.join("\n");
    assert_eq!(log.matches("EraseSave").count(), 1, "{log}");
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn playing_without_saving_never_asks_the_host_to_erase() {
    let mut s = sim();
    run_ok(&mut s, "newer-save\npress lang-en\npress notice-top\nexpect scene area");
    assert!(!s.log.join("\n").contains("EraseSave"));
}

// ---- formatting the SD card ----

#[test]
fn the_format_scenario_writes_six_pictures() {
    let out = temp_dir("format");
    let mut s = sim();
    let report = run(&mut s, include_str!("../scenarios/format.txt"), &out).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(report.screenshots.len(), 6);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn an_unknown_format_state_is_an_error() {
    let mut s = sim();
    let e = run_err(&mut s, "format x sideways");
    assert!(e.message.contains("unknown format state"), "{e}");
}

// ---- the battery indicator ----

#[test]
fn the_battery_scenario_writes_eleven_pictures_and_the_blinking_ones_differ() {
    let out = temp_dir("battery");
    let mut s = sim();
    let report = run(&mut s, include_str!("../scenarios/battery.txt"), &out).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(report.screenshots.len(), 11);
    let (a, b) = (std::fs::read(out.join("battery_05_a.png")).unwrap(), std::fs::read(out.join("battery_05_b.png")).unwrap());
    assert_ne!(a, b, "a blinking battery looks different half a second later");
    assert_eq!(s.app.battery(), None);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn a_bad_battery_command_is_an_error() {
    let mut s = sim();
    for bad in ["battery", "battery 101", "battery x", "battery 50 full"] {
        let e = run_err(&mut s, bad);
        assert!(e.message.contains("battery"), "{bad}: {e}");
    }
}

// ---- the specialization ----

#[test]
fn the_specialization_scenario_chooses_and_shows_the_attributes() {
    let out = temp_dir("specialize");
    let mut s = sim();
    let report = run(&mut s, include_str!("../scenarios/specialize.txt"), &out).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(report.screenshots.len(), 4);
    assert!(s.app.game.as_ref().unwrap().specialization.is_some());
    let _ = std::fs::remove_dir_all(&out);
}

// ---- the font ----

#[test]
fn the_font_scenario_writes_the_screens_with_the_test_font_and_with_the_built_in_one() {
    let out = temp_dir("font");
    let mut s = sim();
    let report = run(&mut s, include_str!("../scenarios/font.txt"), &out).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(report.screenshots.len(), 9);
    let read = |n: &str| std::fs::read(out.join(format!("{n}.png"))).unwrap();
    assert_ne!(read("font_main"), read("builtin_main"), "the font changes the text of the main screen");
    assert_ne!(read("font_games"), read("builtin_games"));
    // the same font twice gives the same picture
    let mut again = sim();
    let out2 = temp_dir("font2");
    run(&mut again, include_str!("../scenarios/font.txt"), &out2).unwrap();
    assert_eq!(read("font_stats"), std::fs::read(out2.join("font_stats.png")).unwrap());
    let _ = std::fs::remove_dir_all(&out);
    let _ = std::fs::remove_dir_all(&out2);
}

#[test]
fn a_font_folder_without_valid_files_is_an_error_and_the_built_in_font_stays() {
    let mut s = sim();
    let dir = temp_dir("nofont");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("f24.mgf"), [1, 2, 3]).unwrap();
    let e = run_err(&mut s, &format!("font dir {}", dir.display()));
    assert!(e.message.contains("no valid font"), "{e}");
    let e = run_err(&mut s, "font dir /nonexistent/for/sure");
    assert!(e.message.contains("no valid font") || e.message.contains("cannot read"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}
