//! The placeholder font as a list of glyphs for the font file; the glyphs themselves live in
//! `murlocgotchi_assets_format::builtin_font`, which the firmware and the simulator draw from.
pub use murlocgotchi_assets_format::builtin_font::{HEIGHT, WIDTH};
use murlocgotchi_assets_format::builtin_font;

/// All glyphs as `(character, nine rows)`.
pub fn glyphs() -> Vec<(char, Vec<u8>)> {
    builtin_font::chars().map(|c| (c, builtin_font::glyph_rows(c).expect("listed characters exist").to_vec())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_font_file_holds_every_built_in_glyph() {
        assert_eq!(glyphs().len(), 58);
        assert!(glyphs().iter().any(|g| g.0 == 'Ä'));
    }
}
