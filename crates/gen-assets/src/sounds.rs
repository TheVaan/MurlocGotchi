//! The placeholder sounds: short note sequences, 16 kHz mono 16 bit. Made from sine and square
//! waves, nothing taken from any game.
use murlocgotchi_assets_format::sound::GAME_RATE;

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Square,
}

/// One note: frequency in Hz (0 = pause), length in ms, wave, and a slide to this frequency.
struct Note {
    hz: f32,
    ms: u32,
    wave: Wave,
    slide_to: Option<f32>,
}

fn n(hz: f32, ms: u32) -> Note {
    Note { hz, ms, wave: Wave::Sine, slide_to: None }
}

fn sq(hz: f32, ms: u32) -> Note {
    Note { hz, ms, wave: Wave::Square, slide_to: None }
}

fn slide(from: f32, to: f32, ms: u32) -> Note {
    Note { hz: from, ms, wave: Wave::Sine, slide_to: Some(to) }
}

fn render(notes: &[Note]) -> Vec<i16> {
    let rate = f32::from(GAME_RATE);
    let mut out = Vec::new();
    let mut phase = 0.0f32;
    for note in notes {
        let count = (rate * note.ms as f32 / 1000.0) as usize;
        let fade = (rate * 0.006) as usize; // 6 ms ramps against clicks
        for i in 0..count {
            let t = i as f32 / count.max(1) as f32;
            let hz = match note.slide_to {
                Some(to) => note.hz + (to - note.hz) * t,
                None => note.hz,
            };
            phase += hz / rate;
            phase -= phase.floor();
            let raw = if hz <= 0.0 {
                0.0
            } else {
                match note.wave {
                    Wave::Sine => (phase * std::f32::consts::TAU).sin(),
                    Wave::Square => {
                        if phase < 0.5 {
                            0.6
                        } else {
                            -0.6
                        }
                    }
                }
            };
            let env = (i.min(count - 1 - i) as f32 / fade.max(1) as f32).min(1.0);
            out.push((raw * env * 0.4 * 32767.0) as i16);
        }
    }
    out
}

/// All sounds: name and samples.
pub fn all() -> Vec<(&'static str, Vec<i16>)> {
    vec![
        ("tap", render(&[n(1200.0, 30)])),
        ("menu", render(&[n(700.0, 40), n(900.0, 40)])),
        ("feed", render(&[n(440.0, 70), n(554.0, 90)])),
        ("favorite", render(&[n(523.0, 90), n(659.0, 90), n(784.0, 140)])),
        ("candy", render(&[n(880.0, 60), n(1047.0, 90)])),
        ("play", render(&[slide(392.0, 784.0, 220)])),
        ("clean", render(&[n(600.0, 50), n(900.0, 50), n(700.0, 50), n(1000.0, 70)])),
        ("caress", render(&[n(880.0, 140)])),
        ("sleep", render(&[n(523.0, 200), n(392.0, 200), n(330.0, 320)])),
        ("wake", render(&[n(330.0, 120), n(392.0, 120), n(523.0, 200)])),
        ("hatch", render(&[n(523.0, 110), n(659.0, 110), n(784.0, 110), n(1047.0, 260)])),
        ("evolve", render(&[n(523.0, 100), n(659.0, 100), n(784.0, 100), n(659.0, 90), n(784.0, 90), n(1047.0, 300)])),
        ("sad", render(&[slide(330.0, 233.0, 420)])),
        ("hungry", render(&[n(440.0, 90), n(0.0, 60), n(440.0, 90)])),
        ("error", render(&[sq(200.0, 160)])),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_fifteen_distinct_named_sounds_of_sensible_length() {
        let s = all();
        assert_eq!(s.len(), 15);
        let mut names: Vec<_> = s.iter().map(|x| x.0).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 15);
        for (name, samples) in &s {
            let ms = samples.len() as u32 * 1000 / u32::from(GAME_RATE);
            assert!((25..=800).contains(&ms), "{name}: {ms} ms");
        }
    }

    #[test]
    fn sounds_are_audible_not_clipped_and_start_and_end_softly() {
        for (name, samples) in all() {
            let peak = samples.iter().map(|s| i32::from(*s).abs()).max().unwrap();
            assert!(peak > 5_000, "{name} is too quiet ({peak})");
            assert!(peak < 20_000, "{name} is too loud ({peak})");
            assert!(i32::from(samples[0]).abs() < 600, "{name} starts with a click");
            assert!(i32::from(*samples.last().unwrap()).abs() < 600, "{name} ends with a click");
        }
    }

    #[test]
    fn the_sounds_differ_from_each_other() {
        let s = all();
        for i in 0..s.len() {
            for j in i + 1..s.len() {
                assert_ne!(s[i].1, s[j].1, "{} and {}", s[i].0, s[j].0);
            }
        }
    }
}
