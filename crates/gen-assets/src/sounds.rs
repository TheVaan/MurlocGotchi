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

/// The start melody: a rising broken chord, then a turn and a ringing C major chord, in a soft
/// bell sound (a sine with two quieter overtones that die away), not the square of the others.
///
/// Made with the speaker in mind (found with a recording of the board): the four notes of the
/// final chord start 25 ms apart and each partial has its own phase, so the chord has no single
/// huge peak (a first version had a crest factor of 6.8 and made the amplifier crackle at the
/// chord), and the loudness is even over the melody.
fn startup() -> Vec<i16> {
    let rate = f32::from(GAME_RATE);
    // (start in ms, frequency in Hz, how fast it dies away in ms, level)
    let notes: [(u32, f32, f32, f32); 12] = [
        (0, 392.0, 150.0, 1.0),     // G4
        (130, 523.25, 150.0, 1.0),  // C5
        (260, 659.25, 150.0, 1.0),  // E5
        (390, 783.99, 160.0, 1.0),  // G5
        (520, 1046.5, 260.0, 1.0),  // C6
        (880, 880.0, 160.0, 1.0),   // A5
        (1000, 783.99, 160.0, 1.0), // G5
        (1120, 659.25, 160.0, 1.0), // E5
        (1300, 523.25, 420.0, 0.5), // the chord: C5, E5, G5, C6, rolled
        (1325, 659.25, 420.0, 0.5),
        (1350, 783.99, 420.0, 0.5),
        (1375, 1046.5, 420.0, 0.5),
    ];
    let total_ms = 2300u32;
    let len = (rate * total_ms as f32 / 1000.0) as usize;
    let mut mix = vec![0.0f32; len];
    for (index, (start_ms, hz, decay_ms, level)) in notes.into_iter().enumerate() {
        let start = (rate * start_ms as f32 / 1000.0) as usize;
        let phase = index as f32 * 2.399; // the golden angle: every note starts at another phase
        for (i, m) in mix.iter_mut().enumerate().skip(start) {
            let t = (i - start) as f32 / rate;
            let decay = (-t * 1000.0 / decay_ms).exp();
            let attack = (t / 0.008).min(1.0);
            let w = std::f32::consts::TAU * hz * t;
            *m += level * attack * decay * ((w + phase).sin() + 0.30 * (2.0 * w + 2.0 * phase).sin() * decay + 0.10 * (3.0 * w + 3.0 * phase).sin() * decay * decay);
        }
    }
    // a smooth end: the last 200 ms fade to nothing
    let fade = (rate * 0.2) as usize;
    for (i, m) in mix.iter_mut().enumerate() {
        if i + fade >= len {
            *m *= (len - 1 - i) as f32 / fade as f32;
        }
    }
    let peak = mix.iter().fold(0.0f32, |p, m| p.max(m.abs())).max(1e-6);
    mix.iter().map(|m| (m / peak * 9000.0) as i16).collect()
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
        ("startup", startup()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_sixteen_distinct_named_sounds_of_sensible_length() {
        let s = all();
        assert_eq!(s.len(), 16);
        let mut names: Vec<_> = s.iter().map(|x| x.0).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 16);
        for (name, samples) in &s {
            let ms = samples.len() as u32 * 1000 / u32::from(GAME_RATE);
            // the start melody is the one long sound
            let longest = if *name == "startup" { 3000 } else { 800 };
            assert!((25..=longest).contains(&ms), "{name}: {ms} ms");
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
    fn the_start_melody_has_no_single_huge_peak_and_an_even_loudness() {
        let s = all().into_iter().find(|x| x.0 == "startup").unwrap().1;
        let peak = s.iter().map(|v| f32::from(*v).abs()).fold(0.0, f32::max);
        let rms = (s.iter().map(|v| f32::from(*v).powi(2)).sum::<f32>() / s.len() as f32).sqrt();
        assert!(peak / rms < 4.6, "crest factor {} (the first version had 6.8 and crackled)", peak / rms);
        // the loudest 120 ms window is not more than 2.5 times the loudest of the first notes
        let window_peak = |from_ms: usize| s[from_ms * 16..(from_ms + 120) * 16].iter().map(|v| f32::from(*v).abs()).fold(0.0, f32::max);
        let first_notes = (0..5).map(|i| window_peak(i * 130)).fold(0.0, f32::max);
        let chord = window_peak(1300);
        assert!(chord < first_notes * 1.3, "the chord ({chord}) must not jump out over the notes ({first_notes})");
        assert!(first_notes > 3000.0, "the notes are quiet: {first_notes}");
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
