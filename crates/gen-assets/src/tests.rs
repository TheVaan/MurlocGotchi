use super::*;
use murlocgotchi_assets_format::image::Image;
use murlocgotchi_assets_format::sound::Sound;
use std::collections::HashSet;

fn find<'a>(all: &'a [Asset], path: &str) -> &'a Asset {
    all.iter().find(|a| a.path == path).unwrap_or_else(|| panic!("no asset {path}"))
}

#[test]
fn the_generator_makes_the_expected_files() {
    let all = generate_all();
    // 12 backgrounds, 6 skins x (7 adult + 6 baby animations + hatch), egg x3, poop, 15 icons,
    // 16 sounds, 1 font; 5 enemy kinds x 4 animations
    assert_eq!(all.len(), 12 + 6 * (7 + 6 + 1) + 3 + 1 + 5 * 4 + 16 + 16 + 1);
    for needed in ["bg/a0d.mgi", "bg/a5n.mgi", "spr/b0idle.mgi", "spr/a1sad.mgi", "spr/b1hatch.mgi", "spr/a5sad.mgi", "spr/b5hatch.mgi", "spr/egg.mgi", "spr/poop.mgi", "icons/heart.mgi", "snd/tap.mgs", "font/default.mgf"] {
        find(&all, needed);
    }
}

#[test]
fn file_names_are_unique_lowercase_fat_8_3_names() {
    let all = generate_all();
    let mut seen = HashSet::new();
    for a in &all {
        assert!(seen.insert(a.path.clone()), "duplicate {}", a.path);
        assert_eq!(a.path, a.path.to_lowercase());
        let parts: Vec<&str> = a.path.split('/').collect();
        assert_eq!(parts.len(), 2, "{}", a.path);
        assert!(parts[0].len() <= 8, "directory of {}", a.path);
        let (name, ext) = parts[1].rsplit_once('.').expect("extension");
        assert!(!name.is_empty() && name.len() <= 8, "name of {}", a.path);
        assert!(ext.len() <= 3, "extension of {}", a.path);
        assert!(a.path.chars().all(|c| c.is_ascii_alphanumeric() || c == '/' || c == '.' || c == '_'));
    }
}

#[test]
fn every_image_parses_and_has_the_size_of_its_kind() {
    for a in generate_all() {
        if !a.path.ends_with(".mgi") {
            continue;
        }
        let img = Image::parse(&a.bytes).unwrap_or_else(|e| panic!("{}: {e:?}", a.path));
        let (w, h, frames, alpha) = (img.width(), img.height(), img.frames(), img.has_alpha());
        match a.path.split('/').next().unwrap() {
            "bg" => assert_eq!((w, h, frames, alpha), (466, 466, 1, false), "{}", a.path),
            "icons" => assert_eq!((w, h, frames, alpha), (48, 48, 1, true), "{}", a.path),
            "spr" if a.path == "spr/poop.mgi" => assert_eq!((w, h, frames), (64, 64, 1)),
            "spr" if a.path.starts_with("spr/e") && a.path.as_bytes().get(5).is_some_and(u8::is_ascii_digit) => {
                assert_eq!((w, h, alpha), (160, 160, true), "{}", a.path);
                let want = match a.path.rsplit_once('/').unwrap().1.trim_start_matches(|c: char| c == 'e' || c.is_ascii_digit()) {
                    "idle.mgi" => 4,
                    "attack.mgi" => 4,
                    "hurt.mgi" => 3,
                    "defeat.mgi" => 4,
                    other => panic!("unexpected enemy picture {other}"),
                };
                assert_eq!(frames, want, "{}", a.path);
            }
            "spr" => {
                assert_eq!((w, h, alpha), (240, 240, true), "{}", a.path);
                let want = match a.path.as_str() {
                    p if p.ends_with("idle.mgi") || p.ends_with("eat.mgi") || p.ends_with("play.mgi") => 6,
                    p if p.ends_with("sleep.mgi") || p.ends_with("sad.mgi") || p.ends_with("stun.mgi") || p.ends_with("egg.mgi") => 4,
                    p if p.ends_with("hatch.mgi") || p.ends_with("evolve.mgi") => 8,
                    _ => 1,
                };
                assert_eq!(frames, want, "{}", a.path);
            }
            other => panic!("unexpected directory {other}"),
        }
    }
}

#[test]
fn every_frame_decodes() {
    for a in generate_all() {
        if !a.path.ends_with(".mgi") {
            continue;
        }
        let img = Image::parse(&a.bytes).unwrap();
        let mut p = vec![0u16; img.pixels()];
        let mut al = vec![0u8; img.pixels()];
        for f in 0..img.frames() {
            img.decode_frame(f, &mut p, &mut al).unwrap_or_else(|e| panic!("{} frame {f}: {e:?}", a.path));
        }
    }
}

#[test]
fn creature_frames_stay_under_the_streaming_budget() {
    // Phase 0 measured: 12 fps from the card works at about 31 KB per frame (SD reads ~1 MB/s).
    // The placeholders need not be that small yet, but they must be in the same range.
    for a in generate_all() {
        if a.path.starts_with("spr/b") || a.path.starts_with("spr/a") {
            let img = Image::parse(&a.bytes).unwrap();
            let per_frame = a.bytes.len() / usize::from(img.frames());
            assert!(per_frame < 45_000, "{}: {per_frame} bytes per frame", a.path);
        }
    }
}

#[test]
fn sounds_and_the_font_parse() {
    let all = generate_all();
    for a in &all {
        if a.path.ends_with(".mgs") {
            let s = Sound::parse(&a.bytes).unwrap();
            assert_eq!(s.rate(), 16_000, "{}", a.path);
            assert!(s.len() > 400, "{}", a.path);
        }
    }
    let f = font::Font::parse(&find(&all, "font/default.mgf").bytes).unwrap();
    assert_eq!((f.width(), f.height()), (5, 9));
    for c in "ABCXYZ0189 ÄÖÜ!?".chars() {
        assert!(f.glyph(c).is_some(), "missing {c}");
    }
}

#[test]
fn generating_twice_gives_identical_files() {
    let (a, b) = (generate_all(), generate_all());
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x.path, y.path);
        assert!(x.bytes == y.bytes, "{} differs between runs", x.path);
    }
}

#[test]
fn only_our_own_names_and_no_game_files_are_involved() {
    // The generator reads no input files at all: everything is drawn from shapes in code.
    // This test documents that by checking the descriptions never name a game.
    for a in generate_all() {
        let d = a.description.to_lowercase();
        assert!(!d.contains("blizzard") && !d.contains("warcraft"), "{}", a.path);
    }
}
