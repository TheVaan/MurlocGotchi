//! Checks the font files the importer page made from a real TrueType file with the decoder the
//! firmware uses. Not part of the normal test run (it needs the output of
//! `tools/importer/font-check.mjs`): run it with
//! `MG_FONT_OUT=<out folder> cargo test -p murlocgotchi-importer-wasm --test real_font_output -- --ignored --nocapture`.
use murlocgotchi_assets_format::font2::Font2;
use std::path::PathBuf;

const SIZES: [u8; 4] = [16, 24, 32, 48];

#[test]
#[ignore = "needs the output of tools/importer/font-check.mjs"]
fn the_made_font_files_decode_and_grow_with_the_size() {
    let dir = PathBuf::from(std::env::var("MG_FONT_OUT").expect("set MG_FONT_OUT to the output folder")).join("font");
    let files: Vec<Vec<u8>> = SIZES.iter().map(|s| std::fs::read(dir.join(format!("f{s}.mgf"))).unwrap_or_else(|e| panic!("f{s}.mgf: {e}"))).collect();
    let fonts: Vec<Font2> = files.iter().zip(SIZES).map(|(b, s)| Font2::parse(b).unwrap_or_else(|e| panic!("f{s}.mgf: {e:?}"))).collect();

    let count = fonts[0].len();
    // ASCII 0x20..0x7E (95), Latin-1 0xA0..0xFF (96) and 10 typographic signs: 201 at most
    assert!((150..=201).contains(&count), "{count} glyphs");
    let mut widths = Vec::new();
    for (f, (bytes, size)) in fonts.iter().zip(files.iter().zip(SIZES)) {
        assert_eq!(f.size(), size);
        assert_eq!(f.len(), count, "every size has the same characters");
        assert!(f.line_height() >= size && f.line_height() < size * 2, "line height {} for size {size}", f.line_height());
        assert!(f.ascent() > 0 && f.ascent() < f.line_height(), "ascent {}", f.ascent());
        for c in ['A', 'a', 'ä', 'ß', ' ', '?', '0'] {
            assert!(f.glyph(c).is_some(), "{c:?} is missing at size {size}");
        }
        // the letters have a picture, the space has none; a capital stands on the baseline
        let a = f.glyph('A').unwrap();
        assert!(a.width > 0 && a.height > 0 && a.bearing_y > 0 && i32::from(a.bearing_y) <= i32::from(f.ascent()) + 2);
        let mut ink = 0usize;
        a.for_each_pixel(|_, _, _| ink += 1);
        assert!(ink > 10, "the A has {ink} pixels");
        assert_eq!(f.glyph(' ').unwrap().width, 0);
        let w = f.text_width("Hello");
        println!("size {size}: {count} glyphs, {} bytes, line height {}, ascent {}, \"Hello\" is {w} px", bytes.len(), f.line_height(), f.ascent());
        widths.push(w);
    }
    assert!(widths.windows(2).all(|p| p[0] < p[1]), "the text gets wider with the size: {widths:?}");
}
