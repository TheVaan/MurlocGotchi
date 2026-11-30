use super::*;
use crate::assets::MemAssets;
use alloc::sync::Arc;
use alloc::vec;
use murlocgotchi_gen_assets::testfont;

/// The four files of the test font as the fonts of a picture.
pub(crate) fn test_fonts() -> Arc<Fonts> {
    let files = testfont::font_files().into_iter().map(|(_, b)| Arc::new(b));
    Arc::new(Fonts::from_files(files).expect("the test font is valid"))
}

fn lit(fb: &Framebuffer) -> Vec<(i32, i32)> {
    let mut v = Vec::new();
    for y in 0..H as i32 {
        for x in 0..W as i32 {
            if fb.get(x, y) != 0 {
                v.push((x, y));
            }
        }
    }
    v
}

#[test]
fn widths_follow_the_character_count_and_scale() {
    assert_eq!(text_width("", 3), 0);
    assert_eq!(text_width("A", 1), 5);
    assert_eq!(text_width("AB", 1), 11);
    assert_eq!(text_width("AB", 3), 33);
    assert_eq!(text_width("ß", 1), text_width("SS", 1));
    assert_eq!(text_width("abc", 2), text_width("ABC", 2));
}

#[test]
fn drawing_sets_pixels_only_where_the_glyph_is() {
    let mut fb = Framebuffer::new(false);
    let white = rgb565(255, 255, 255);
    draw_text(&mut fb, 10, 20, "I", 2, white);
    // "I" has a bar on its first and last rows: row 2 (the first glyph row after the dots)
    assert_eq!(fb.get(10, 20 + 2 * 2), white);
    assert_eq!(fb.get(10 + 4 * 2, 20 + 2 * 2), white);
    // and the dot rows above are empty, as is the area left of the glyph
    assert_eq!(fb.get(10, 20), 0);
    assert_eq!(fb.get(9, 20 + 2 * 2), 0);
}

#[test]
fn the_same_text_looks_the_same_with_both_byte_orders() {
    let mut a = Framebuffer::new(false);
    let mut b = Framebuffer::new(true);
    draw_text(&mut a, 5, 5, "HALLO ÄÖ!", 2, rgb565(200, 100, 50));
    draw_text(&mut b, 5, 5, "HALLO ÄÖ!", 2, rgb565(200, 100, 50));
    assert_eq!(a.to_rgb(), b.to_rgb());
}

#[test]
fn text_near_the_edge_is_clipped_not_a_crash() {
    let mut fb = Framebuffer::new(false);
    draw_text(&mut fb, -20, -5, "CLIP", 4, rgb565(255, 0, 0));
    draw_text(&mut fb, 440, 460, "CLIP", 4, rgb565(255, 0, 0));
    let mut fb = Framebuffer::new(true);
    fb.set_fonts(Some(test_fonts()));
    draw_text(&mut fb, -20, -5, "Clip", 4, rgb565(255, 0, 0));
    draw_text(&mut fb, 440, 460, "Clip", 4, rgb565(255, 0, 0));
    draw_text(&mut fb, 10_000, -10_000, "Clip", 10, rgb565(255, 0, 0));
}

#[test]
fn without_a_font_the_built_in_one_draws_and_measures_as_before() {
    let mut fb = Framebuffer::new(false);
    assert_eq!(measure(&fb, "Hallo", 3), text_width("Hallo", 3));
    draw_label(&mut fb, 233, 100, "Hallo", 3, rgb565(255, 255, 255));
    let mut old = Framebuffer::new(false);
    let shadow = rgb565(20, 20, 40);
    // (the shadow lies scale / 2 + 1 = 2 pixels to the right and below)
    draw_text(&mut old, 233 - text_width("Hallo", 3) / 2 + 2, 100 + 2, "Hallo", 3, shadow);
    draw_text(&mut old, 233 - text_width("Hallo", 3) / 2, 100, "Hallo", 3, rgb565(255, 255, 255));
    assert!(fb.pixels() == old.pixels());
}

#[test]
fn a_scale_picks_the_nearest_file_and_magnifies_when_the_wish_is_far_bigger() {
    let fonts = test_fonts();
    let pick = |s: i32| {
        let st = fonts.style(s).unwrap();
        (st.font.size(), st.k)
    };
    // the wish is an em of 10 * scale pixels
    assert_eq!(pick(1), (16, 1));
    assert_eq!(pick(2), (24, 1));
    assert_eq!(pick(3), (32, 1));
    assert_eq!(pick(4), (48, 1));
    assert_eq!(pick(5), (48, 1));
    assert_eq!(pick(7), (48, 1));
    assert_eq!(pick(8), (48, 2));
    assert_eq!(pick(10), (48, 2));
    // a card with one file only: it is magnified
    let one = Fonts::from_files([Arc::new(testfont::font_file(24))]).unwrap();
    assert_eq!(one.sizes(), vec![24]);
    let st = one.style(7).unwrap();
    assert_eq!((st.font.size(), st.k), (24, 3));
    let st = one.style(2).unwrap();
    assert_eq!((st.font.size(), st.k), (24, 1));
}

#[test]
fn damaged_files_are_left_out_and_without_any_good_file_there_is_no_font() {
    let good = testfont::font_file(24);
    let mut bad = good.clone();
    bad.truncate(bad.len() - 5);
    let mut wrong_version = good.clone();
    wrong_version[4] = 1;
    assert!(Fonts::from_files([Arc::new(bad.clone()), Arc::new(wrong_version), Arc::new(vec![1, 2, 3])]).is_none());
    let f = Fonts::from_files([Arc::new(bad), Arc::new(good.clone()), Arc::new(good)]).unwrap();
    assert_eq!(f.sizes(), vec![24], "the bad one is skipped and a size counts once");
    // from a store: only the paths of the importer are looked at, a missing file changes nothing
    let mut m = MemAssets::new();
    assert!(Fonts::load(&m).is_none());
    m.insert("font/f32.mgf", testfont::font_file(32));
    m.insert("font/default.mgf", vec![0; 10]);
    assert_eq!(Fonts::load(&m).unwrap().sizes(), vec![32]);
}

#[test]
fn a_font_draws_the_text_as_written_and_the_built_in_one_in_capitals() {
    let white = rgb565(255, 255, 255);
    let draw = |fonts: Option<Arc<Fonts>>, text: &str| {
        let mut fb = Framebuffer::new(false);
        fb.set_fonts(fonts);
        draw_text(&mut fb, 20, 100, text, 3, white);
        fb
    };
    let fonts = test_fonts();
    // the font has two cases: "hallo" and "HALLO" differ, and "Füttern" is not "FÜTTERN"
    assert!(draw(Some(fonts.clone()), "hallo").pixels() != draw(Some(fonts.clone()), "HALLO").pixels());
    assert!(draw(Some(fonts.clone()), "Füttern").pixels() != draw(Some(fonts.clone()), "FÜTTERN").pixels());
    // the built-in font does not
    assert!(draw(None, "hallo").pixels() == draw(None, "HALLO").pixels());
    assert!(draw(None, "Füttern").pixels() == draw(None, "FÜTTERN").pixels());
    // and the two fonts look different
    assert!(draw(None, "Hallo").pixels() != draw(Some(fonts), "Hallo").pixels());
}

#[test]
fn the_edges_of_the_letters_blend_into_the_background() {
    let mut fb = Framebuffer::new(false);
    fb.set_fonts(Some(test_fonts()));
    let (back, text) = (rgb565(10, 40, 90), rgb565(250, 250, 250));
    fb.clear(back);
    draw_text(&mut fb, 100, 100, "Oo", 5, text);
    let colors: std::collections::BTreeSet<u16> = lit(&fb).into_iter().map(|(x, y)| fb.get(x, y)).collect();
    assert!(colors.contains(&text) && colors.contains(&back));
    assert!(colors.len() > 4, "grades between the two: {}", colors.len());
}

#[test]
fn clipping_and_the_byte_order_never_change_the_picture() {
    let color = rgb565(240, 200, 100);
    let draw = |swap: bool, clip: Option<(i32, i32, i32, i32)>, scale: i32| {
        let mut fb = Framebuffer::new(swap);
        fb.set_fonts(Some(test_fonts()));
        fb.fill_rect(0, 0, 466, 466, rgb565(30, 60, 40));
        fb.set_clip(clip);
        draw_label(&mut fb, 233, 150, "Gezeitenjäger 12", scale, color);
        fb.set_clip(None);
        fb
    };
    for scale in [2, 3, 5, 10] {
        let full = draw(false, None, scale);
        assert_eq!(full.to_rgb(), draw(true, None, scale).to_rgb(), "swap, scale {scale}");
        for clip in [(100, 140, 120, 40), (0, 0, 466, 466), (233, 150, 1, 1), (300, 120, 160, 200), (-30, 100, 90, 100)] {
            let clipped = draw(false, Some(clip), scale);
            let (x0, y0, x1, y1) = (clip.0.max(0), clip.1.max(0), (clip.0 + clip.2).min(466), (clip.1 + clip.3).min(466));
            let back = rgb565(30, 60, 40);
            for y in 0..466 {
                for x in 0..466 {
                    let inside = x >= x0 && x < x1 && y >= y0 && y < y1;
                    let want = if inside { full.get(x, y) } else { back };
                    assert_eq!(clipped.get(x, y), want, "({x}, {y}) scale {scale} clip {clip:?}");
                }
            }
            assert_eq!(draw(true, Some(clip), scale).to_rgb(), clipped.to_rgb(), "swap with clip {clip:?}");
        }
    }
}

#[test]
fn the_capitals_sit_where_the_built_in_ones_sat() {
    let white = rgb565(255, 255, 255);
    for scale in [2, 3, 4, 5, 7, 10] {
        let rows = |fonts: Option<Arc<Fonts>>| {
            let mut fb = Framebuffer::new(false);
            fb.set_fonts(fonts);
            draw_text(&mut fb, 100, 100, "H", scale, white);
            let ys: Vec<i32> = lit(&fb).iter().map(|p| p.1).collect();
            (*ys.iter().min().unwrap(), *ys.iter().max().unwrap() + 1)
        };
        let (b0, b1) = rows(None);
        let (s0, s1) = rows(Some(test_fonts()));
        assert_eq!((b0, b1), (100 + 2 * scale, 100 + 9 * scale));
        // the middle line is the same to within a pixel or two, the size to within a third (the
        // four files cannot give every scale its exact em)
        assert!(((s0 + s1) - (b0 + b1)).abs() <= 3, "scale {scale}: font {s0}..{s1}, built-in {b0}..{b1}");
        assert!(((s1 - s0) - (b1 - b0)).abs() * 3 <= b1 - b0, "scale {scale}: font {s0}..{s1}, built-in {b0}..{b1}");
    }
}

#[test]
fn centered_text_that_would_leave_the_panel_gets_smaller_and_short_text_is_not_touched() {
    let mut fb = Framebuffer::new(false);
    let white = rgb565(255, 255, 255);
    for fonts in [None, Some(test_fonts())] {
        fb.set_fonts(fonts.clone());
        fb.clear(0);
        let long = "Sehr langer Text hier!";
        draw_text_centered(&mut fb, 233, 20, long, 4, white);
        draw_text_centered(&mut fb, 233, 400, long, 4, white);
        for (x, y) in lit(&fb) {
            let (dx, dy) = (x - 233, y - 233);
            assert!(dx * dx + dy * dy <= 233 * 233, "({x}, {y}) is outside the panel, font {}", fonts.is_some());
        }
        // a short text in the middle keeps its scale: same picture as drawing it by hand
        fb.clear(0);
        draw_text_centered(&mut fb, 233, 200, "OK", 4, white);
        let mut by_hand = Framebuffer::new(false);
        by_hand.set_fonts(fonts);
        let x = 233 - measure(&by_hand, "OK", 4) / 2;
        draw_text(&mut by_hand, x, 200, "OK", 4, white);
        assert!(fb.pixels() == by_hand.pixels());
    }
}

#[test]
fn a_text_is_fitted_to_a_width_by_going_down_in_scale() {
    let mut fb = Framebuffer::new(false);
    fb.set_fonts(Some(test_fonts()));
    let w4 = measure(&fb, "Gezeitenjäger", 4);
    assert_eq!(fit_scale(&fb, "Gezeitenjäger", 4, w4), 4);
    let s = fit_scale(&fb, "Gezeitenjäger", 4, w4 - 1);
    assert!(s < 4 && measure(&fb, "Gezeitenjäger", s) <= w4 - 1);
    assert_eq!(fit_scale(&fb, "Gezeitenjäger", 4, 1), 1, "never below 1");
}

#[test]
fn the_log_tells_where_a_text_was_drawn() {
    let mut fb = Framebuffer::new(false);
    draw_text(&mut fb, 10, 10, "A", 2, 0xFFFF);
    assert!(fb.take_log().is_empty(), "nothing is logged unless asked for");
    fb.start_log();
    draw_text(&mut fb, 10, 10, "Hi", 2, 0xFFFF);
    fb.set_fonts(Some(test_fonts()));
    draw_text(&mut fb, 100, 100, "Hi", 3, 0xFFFF);
    let log = fb.take_log();
    assert_eq!(log.len(), 2);
    let (Logged::Text(a), Logged::Text(b)) = (&log[0], &log[1]) else { panic!("texts expected") };
    assert!(!a.styled && b.styled);
    assert_eq!((a.x0, a.y0, a.x1, a.y1), (10, 10, 10 + text_width("Hi", 2), 10 + 18));
    assert!(b.x0 >= 100 && b.x1 <= 100 + measure(&fb, "Hi", 3) + 3 && b.y0 >= 100);
    // the box is the ink: every lit pixel is inside it
    let mut fb = Framebuffer::new(false);
    fb.set_fonts(Some(test_fonts()));
    fb.start_log();
    draw_text(&mut fb, 100, 100, "Gjä", 5, 0xFFFF);
    let Some(Logged::Text(t)) = fb.take_log().pop() else { panic!() };
    let all = lit(&fb);
    assert!(all.iter().all(|&(x, y)| x >= t.x0 && x < t.x1 && y >= t.y0 && y < t.y1));
    assert!(all.iter().any(|p| p.0 == t.x0) && all.iter().any(|p| p.1 == t.y1 - 1), "and it touches the box on the left and below");
}
