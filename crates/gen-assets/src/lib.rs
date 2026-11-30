//! Generates the placeholder assets: own artwork and sounds made from shapes and tones, written
//! in the asset formats of `murlocgotchi-assets-format`. Nothing here comes from any game.
//!
//! File names are FAT 8.3 names (lowercase, at most 8 characters and a 3-letter extension), because
//! the firmware reads the SD card with a library that only knows short names.
//!
//! ```text
//! bg/a<area><d|n>.mgi          backgrounds, e.g. a0d.mgi = area 0 by day (466 x 466)
//! spr/<b|a><skin><anim>.mgi    creature animations (skin 0 to 5: baby blue, green, orange, pink, purple, white; grown-up blue, green, orange, purple, dark purple, white), e.g. b0idle.mgi, a1sleep.mgi, b0stun.mgi, a0evolve.mgi (240 x 240)
//! spr/b<skin>hatch.mgi         the baby hatching
//! spr/egg.mgi egg1.mgi egg2.mgi  the egg (wobbling, cracked once, cracked twice)
//! spr/poop.mgi                 64 x 64
//! icons/<name>.mgi             48 x 48
//! snd/<name>.mgs               16 kHz mono sounds
//! font/default.mgf             the placeholder font
//! ```
use canvas::Canvas;
use murlocgotchi_assets_format::{
    font,
    image::{self, Encoding, Frame},
    sound,
};

pub mod backgrounds;
pub mod canvas;
pub mod enemies;
pub mod fontdata;
pub mod icons;
pub mod murloc;
pub mod png;
pub mod sounds;
pub mod testfont;

/// One generated file.
pub struct Asset {
    /// Path below the output directory, with `/`.
    pub path: String,
    pub bytes: Vec<u8>,
    /// What it is, for the manifest.
    pub description: String,
    /// A picture for the preview sheets (the frames side by side).
    pub preview: Option<Canvas>,
}

/// Frames side by side, shrunk by `shrink`, for the previews.
fn strip(frames: &[Canvas], shrink: usize) -> Canvas {
    let small: Vec<Canvas> = frames.iter().map(|f| if shrink > 1 { f.shrunk(shrink) } else { f.clone() }).collect();
    let (w, h) = (small[0].w, small[0].h);
    let mut out = Canvas::new(w * small.len() + small.len() - 1, h);
    for (i, f) in small.iter().enumerate() {
        out.paste(f, i * (w + 1), 0);
    }
    out
}

fn image_asset(path: String, desc: String, frames: &[Canvas], fps: u8, has_alpha: bool, encoding: Encoding, shrink: usize) -> Asset {
    let data: Vec<(Vec<u16>, Vec<u8>)> = frames.iter().map(Canvas::to_frame).collect();
    let fr: Vec<Frame> = data.iter().map(|(p, a)| Frame { pixels: p, alpha: if has_alpha { a } else { &[] } }).collect();
    let bytes = image::encode(frames[0].w as u16, frames[0].h as u16, fps, has_alpha, encoding, &fr).expect("generated frames are valid");
    Asset { path, bytes, description: desc, preview: Some(strip(frames, shrink)) }
}

fn font_sample() -> Canvas {
    let glyphs = fontdata::glyphs();
    let lines = ["ABCDEFGHIJKLM", "NOPQRSTUVWXYZ", "0123456789 ÄÖÜ", ".,:;!?'-+=/%()<>*_"];
    let scale = 4usize;
    let (cw, ch) = ((usize::from(fontdata::WIDTH) + 1) * scale, (usize::from(fontdata::HEIGHT) + 1) * scale);
    let mut cv = Canvas::filled(20 * cw, lines.len() * ch + scale, [255.0, 255.0, 255.0]);
    for (row, line) in lines.iter().enumerate() {
        for (col, c) in line.chars().enumerate() {
            let Some((_, rows)) = glyphs.iter().find(|g| g.0 == c) else { continue };
            for (y, bits) in rows.iter().enumerate() {
                for x in 0..usize::from(fontdata::WIDTH) {
                    if bits & (0x80 >> x) != 0 {
                        let (px, py) = ((col * (usize::from(fontdata::WIDTH) + 1) + x) * scale, (row * (usize::from(fontdata::HEIGHT) + 1) + y) * scale);
                        cv.rect(px as f32, py as f32, (px + scale) as f32 - 0.01, (py + scale) as f32 - 0.01, [30.0, 30.0, 60.0]);
                    }
                }
            }
        }
    }
    cv
}

/// Make every asset (in memory).
pub fn generate_all() -> Vec<Asset> {
    let mut out = Vec::new();

    // backgrounds: opaque, nothing to gain from run-length coding
    for area in 0..6u8 {
        for night in [false, true] {
            let cv = backgrounds::generate(area, night);
            out.push(image_asset(
                format!("bg/a{area}{}.mgi", if night { 'n' } else { 'd' }),
                format!("background, area {area}, {}", if night { "night" } else { "day" }),
                &[cv],
                0,
                false,
                Encoding::Raw,
                3,
            ));
        }
    }

    // the creature
    for skin in 0..murloc::SKIN_COUNT {
        for adult in [false, true] {
            let stage = if adult { 'a' } else { 'b' };
            for (name, fps, frames) in murloc::animations(murloc::Look { adult, skin }) {
                // a baby never plays the evolve animation: it plays in the new form, after evolving
                if name == "evolve" && !adult {
                    continue;
                }
                out.push(image_asset(
                    format!("spr/{stage}{skin}{name}.mgi"),
                    format!("{} murloc, skin {skin}, {name}", if adult { "adult" } else { "baby" }),
                    &frames,
                    fps,
                    true,
                    Encoding::Rle,
                    2,
                ));
            }
        }
        out.push(image_asset(format!("spr/b{skin}hatch.mgi"), format!("baby hatching, skin {skin}"), &murloc::hatch(skin), 8, true, Encoding::Rle, 2));
    }
    out.push(image_asset("spr/egg.mgi".into(), "egg, wobbling".into(), &murloc::egg_wobble(), 6, true, Encoding::Rle, 2));
    out.push(image_asset("spr/egg1.mgi".into(), "egg, one crack".into(), &[murloc::egg(0.0, 1)], 0, true, Encoding::Rle, 2));
    out.push(image_asset("spr/egg2.mgi".into(), "egg, two cracks".into(), &[murloc::egg(0.0, 2)], 0, true, Encoding::Rle, 2));
    out.push(image_asset("spr/poop.mgi".into(), "poop".into(), &[murloc::poop()], 0, true, Encoding::Rle, 1));

    // the enemies of the battle: five kinds with four animations each (`spr/e<kind><name>.mgi`, at most 8 characters: `e0attack`)
    for kind in 0..enemies::KINDS {
        for (name, fps, frames) in enemies::animations(kind) {
            out.push(image_asset(format!("spr/e{kind}{name}.mgi"), format!("enemy {} ({kind}), {name}", enemies::NAMES[kind]), &frames, fps, true, Encoding::Rle, 2));
        }
    }

    // icons
    for (name, cv) in icons::all() {
        out.push(image_asset(format!("icons/{name}.mgi"), format!("icon {name}"), &[cv], 0, true, Encoding::Rle, 1));
    }

    // sounds
    for (name, samples) in sounds::all() {
        out.push(Asset {
            path: format!("snd/{name}.mgs"),
            bytes: sound::encode(sound::GAME_RATE, &samples),
            description: format!("sound {name}, {} ms", samples.len() * 1000 / usize::from(sound::GAME_RATE)),
            preview: None,
        });
    }

    // font
    let glyphs = fontdata::glyphs();
    let refs: Vec<(char, &[u8])> = glyphs.iter().map(|(c, r)| (*c, r.as_slice())).collect();
    out.push(Asset {
        path: "font/default.mgf".into(),
        bytes: font::encode(fontdata::WIDTH, fontdata::HEIGHT, &refs).expect("font is valid"),
        description: format!("placeholder font, {} x {}, {} glyphs, capitals only", fontdata::WIDTH, fontdata::HEIGHT, glyphs.len()),
        preview: Some(font_sample()),
    });
    out
}

#[cfg(test)]
mod tests;
