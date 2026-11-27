//! The game's sounds as note sequences for the square-wave synthesizer. The names are the ones
//! the UI reports in `Event::Sound`; they match the sound files of the asset set (`snd/<name>.mgs`),
//! which are played when the card has them: these notes are the fallback, so the game has sound
//! with an empty card, too. Phase 0 measurements apply: nothing shorter than about 60 ms, rests
//! between notes, tones below 600 Hz are weak.
use crate::audio;
use murlocgotchi_hw_drivers::tone::{note, Note};

const MENU: &[Note] = &[note(700, 60), note(0, 20), note(900, 60)];
const FEED: &[Note] = &[note(784, 70), note(0, 20), note(988, 90)];
const FAVORITE: &[Note] = &[note(880, 80), note(0, 20), note(1109, 80), note(0, 20), note(1319, 140)];
const CANDY: &[Note] = &[note(1047, 60), note(0, 20), note(1319, 90)];
const PLAY: &[Note] = &[note(784, 60), note(0, 15), note(880, 60), note(0, 15), note(988, 60), note(0, 15), note(1175, 80)];
const CLEAN: &[Note] = &[note(988, 50), note(0, 20), note(1319, 50), note(0, 20), note(1047, 50), note(0, 20), note(1397, 70)];
const CARESS: &[Note] = &[note(1175, 140)];
const SLEEP: &[Note] = &[note(988, 150), note(0, 20), note(784, 150), note(0, 20), note(659, 260)];
const WAKE: &[Note] = &[note(659, 100), note(0, 20), note(784, 100), note(0, 20), note(988, 160)];
const HATCH: &[Note] = &[note(784, 100), note(0, 20), note(988, 100), note(0, 20), note(1175, 100), note(0, 20), note(1568, 220)];
const EVOLVE: &[Note] = &[
    note(784, 90),
    note(0, 20),
    note(988, 90),
    note(0, 20),
    note(1175, 90),
    note(0, 20),
    note(988, 80),
    note(0, 20),
    note(1175, 80),
    note(0, 20),
    note(1568, 260),
];
const SAD: &[Note] = &[note(740, 200), note(0, 30), note(622, 200), note(0, 30), note(523, 320)];
const HUNGRY: &[Note] = &[note(880, 80), note(0, 60), note(880, 80)];
const ERROR: &[Note] = &[note(523, 120), note(0, 30), note(415, 160)];
/// The start melody as notes (the file `snd/startup.mgs` is a softer version of it).
const STARTUP: &[Note] = &[
    note(392, 100),
    note(0, 20),
    note(523, 100),
    note(0, 20),
    note(659, 100),
    note(0, 20),
    note(784, 100),
    note(0, 20),
    note(1047, 220),
    note(0, 80),
    note(880, 100),
    note(0, 20),
    note(784, 100),
    note(0, 20),
    note(659, 100),
    note(0, 40),
    note(1047, 400),
];

/// The notes for a sound name, or `None` for a name this firmware has no sound for.
pub fn notes(name: &str) -> Option<&'static [Note]> {
    Some(match name {
        "tap" => audio::TAP,
        "menu" => MENU,
        "feed" => FEED,
        "favorite" => FAVORITE,
        "candy" => CANDY,
        "play" => PLAY,
        "clean" => CLEAN,
        "caress" => CARESS,
        "sleep" => SLEEP,
        "wake" => WAKE,
        "hatch" => HATCH,
        "evolve" => EVOLVE,
        "sad" => SAD,
        "hungry" => HUNGRY,
        "error" => ERROR,
        "startup" => STARTUP,
        _ => return None,
    })
}
