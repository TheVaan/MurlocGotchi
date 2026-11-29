//! Checks the files the importer page made from a real wow.export folder with the decoder the
//! firmware uses. Not part of the normal test run (it needs the output of
//! `tools/importer/render-check.mjs`): run it with
//! `MG_IMPORT_OUT=<out folder> cargo test -p murlocgotchi-importer-wasm --test real_output -- --ignored --nocapture`.
use murlocgotchi_assets_format::image::Image;
use std::path::PathBuf;

/// The row (from the top) of the lowest opaque pixel of a frame, and how many pixels are opaque.
fn feet_row_and_area(img: &Image, frame: u16) -> (Option<usize>, usize) {
    let (w, h) = (usize::from(img.width()), usize::from(img.height()));
    let (mut pixels, mut alpha) = (vec![0u16; w * h], vec![0u8; w * h]);
    img.decode_frame(frame, &mut pixels, &mut alpha).expect("a frame that decodes");
    let area = alpha.iter().filter(|&&a| a > 0).count();
    let feet = (0..h).rev().find(|&y| alpha[y * w..(y + 1) * w].iter().any(|&a| a > 0));
    (feet, area)
}

#[test]
#[ignore = "needs the output of tools/importer/render-check.mjs"]
fn the_made_files_decode_and_stand_on_the_feet_row() {
    let out = PathBuf::from(std::env::var("MG_IMPORT_OUT").expect("set MG_IMPORT_OUT to the output folder")).join("spr");
    let mut checked = 0;
    for entry in std::fs::read_dir(&out).expect("the spr folder") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("mgi") {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let img = Image::parse(&bytes).unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
        assert_eq!((img.width(), img.height()), (240, 240), "{}", path.display());
        // an animation has several pictures and a speed, a still picture one and no speed
        let animated = img.frames() >= 2 && img.fps() > 0;
        let still = img.frames() == 1 && img.fps() == 0;
        assert!(img.has_alpha() && (animated || still), "{}", path.display());
        let mut lowest = 0;
        let mut min_area = usize::MAX;
        let mut last_area = 0;
        for f in 0..img.frames() {
            let (feet, area) = feet_row_and_area(&img, f);
            lowest = lowest.max(feet.expect("something is drawn"));
            min_area = min_area.min(area);
            last_area = area;
        }
        // a hatching creature starts tiny and ends full size
        let hatching = path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with("hatch.mgi"));
        println!("{}: {} frames at {} fps, {} bytes, lowest opaque row {lowest}, smallest drawing {min_area} px", path.display(), img.frames(), img.fps(), bytes.len());
        assert!(lowest <= 225, "the creature stands lower than the feet row 220 + margin: {lowest}");
        if hatching {
            assert!(last_area > 5000 && min_area < last_area / 4, "{min_area} px growing to {last_area} px");
        } else {
            assert!(min_area > 2000, "the creature is nearly empty in a frame: {min_area} px");
        }
        checked += 1;
    }
    assert!(checked >= 1, "no .mgi files in {}", out.display());
}
