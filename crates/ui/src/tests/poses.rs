//! The unwell (stunned) pose, the evolve pose and what a creature's meta file moves: the heart,
//! the stars, the Zzz, the bubbles, the crumbs and the shield. Every test here draws with the
//! generated placeholder creature; a meta file is made up in the test.
use super::*;
use crate::creature_meta::CreatureMeta;
use crate::effects::{self, BURST_YELLOW, STAR_GOLD};
use crate::render::pose_slots;
use std::cell::RefCell;

/// The generated files, with some replaced or taken away by `edit`.
fn cards(edit: impl FnOnce(&mut MemAssets)) -> MemAssets {
    let mut m = MemAssets::new();
    for a in generate_all() {
        m.insert(&a.path, a.bytes);
    }
    edit(&mut m);
    m
}

/// The generated files and a meta file for every stage and skin of the placeholder creature.
fn cards_with_meta(text: &str) -> MemAssets {
    cards(|m| {
        for stage in ['b', 'a'] {
            for skin in 0..SKIN_COUNT {
                m.insert(&format!("spr/{stage}{skin}meta.mgm"), text.as_bytes().to_vec());
            }
        }
    })
}

fn copy_file(m: &mut MemAssets, from: &str, to: &str) {
    let bytes = m.get(from).expect("a generated file").to_vec();
    m.insert(to, bytes);
}

/// The pixels of one color (native colors, see `Framebuffer::get`).
fn pixels_of(fb: &Framebuffer, color: u16) -> Vec<(i32, i32)> {
    (0..H as i32).flat_map(|y| (0..W as i32).map(move |x| (x, y))).filter(|&(x, y)| fb.get(x, y) == color).collect()
}

/// A rig whose murloc is unwell: a need at the bottom after three care mistakes.
fn unwell_rig() -> Rig {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 5, joy: 60, energy: 60, hygiene: 60 };
    r.game_mut().care_mistakes = 3;
    r
}

/// A baby that is ready to evolve.
fn evolving_rig() -> Rig {
    let mut r = Rig::start_hatched(0);
    r.game_mut().xp = 5 * 100;
    r.game_mut().needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
    assert!(r.game().evolution_offered());
    r
}

// ---- the poses ----

#[test]
fn an_unwell_murloc_shows_the_stunned_pose_a_hungry_one_only_the_sad_one() {
    let mut r = Rig::start_hatched(0);
    r.game_mut().needs = Needs { food: 20, joy: 60, energy: 60, hygiene: 60 };
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Sad);
    r.game_mut().needs.food = 5;
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Sad, "never neglected before");
    r.game_mut().care_mistakes = 3;
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Sick);
    r.game_mut().needs.food = 60;
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Idle, "fed: well at once");
    // the order: sleeping before anything, what it does right now before being unwell
    r.game_mut().needs.food = 5;
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Sick);
    r.game_mut().sleeping = true;
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Sleep);
    r.game_mut().sleeping = false;
    r.tap(action_icon(0));
    r.tap(food_icon(0));
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Eat, "eating comes before being unwell");
}

#[test]
fn every_pose_has_slots_to_try_and_ends_on_one_every_creature_has() {
    for pose in [Pose::Idle, Pose::Eat, Pose::Play, Pose::Sleep, Pose::Sad, Pose::Sick, Pose::Evolve] {
        let slots = pose_slots(pose);
        assert_eq!(slots.last(), Some(&"idle"), "{pose:?}: {slots:?}");
        assert!(slots.iter().all(|s| crate::creature_meta::SLOTS.contains(s)), "{pose:?} names a slot the meta file does not know");
    }
    assert_eq!(pose_slots(Pose::Sick), ["stun", "sad", "idle"]);
    assert_eq!(pose_slots(Pose::Evolve), ["evolve", "play", "idle"]);
}

#[test]
fn the_stun_picture_is_drawn_for_an_unwell_one_and_the_sad_one_when_there_is_none() {
    let r = unwell_rig();
    let with = cards(|_| {});
    let without = cards(|m| m.remove("spr/b0stun.mgi"));
    // a card on which the stun file is the sad one under another name: the same picture as none at all
    let sad_as_stun = cards(|m| copy_file(m, "spr/b0sad.mgi", "spr/b0stun.mgi"));
    let (a, b, c) = (r.render_at(0, &with), r.render_at(0, &without), r.render_at(0, &sad_as_stun));
    assert!(a.pixels() != b.pixels(), "the stun picture shows");
    assert!(b.pixels() == c.pixels(), "without it the sad picture takes its place");
    // and with neither, the idle one (a card with only the basics still shows a creature)
    let bare = cards(|m| {
        m.remove("spr/b0stun.mgi");
        m.remove("spr/b0sad.mgi");
    });
    let idle_as_both = cards(|m| {
        copy_file(m, "spr/b0idle.mgi", "spr/b0stun.mgi");
        m.remove("spr/b0sad.mgi");
    });
    assert!(r.render_at(0, &bare).pixels() == r.render_at(0, &idle_as_both).pixels());
    // the stunned creature sways: two moments differ
    assert!(r.render_at(0, &with).pixels() != r.render_at(400, &with).pixels());
}

#[test]
fn a_meta_file_that_says_a_slot_is_missing_is_not_asked_for_it() {
    /// Remembers every path it is asked for.
    struct Spy<'a> {
        inner: &'a MemAssets,
        asked: RefCell<Vec<String>>,
    }
    impl Assets for Spy<'_> {
        fn get(&self, path: &str) -> Option<crate::Bytes> {
            self.asked.borrow_mut().push(path.to_string());
            self.inner.get(path)
        }
        fn exists(&self, path: &str) -> bool {
            self.asked.borrow_mut().push(path.to_string());
            self.inner.exists(path)
        }
    }
    let mut r = unwell_rig();
    let card = cards_with_meta("MGM1\nslots idle eat play sleep sad\n");
    r.app.refresh_creature_meta(&card);
    let spy = Spy { inner: &card, asked: RefCell::new(Vec::new()) };
    let mut fb = Framebuffer::new(false);
    Renderer::new().render(&r.app, &mut fb, &spy, r.now_unix, r.now_ms);
    let asked = spy.asked.borrow();
    assert!(!asked.iter().any(|p| p.contains("stun")), "the card was asked for a file the meta file says is not there");
    assert!(asked.iter().any(|p| p == "spr/b0sad.mgi"), "the fallback is drawn");
    // without the slot line it is asked for (and found)
    let plain = cards_with_meta("MGM1\nmouth 100 100\n");
    r.app.refresh_creature_meta(&plain);
    let spy = Spy { inner: &plain, asked: RefCell::new(Vec::new()) };
    Renderer::new().render(&r.app, &mut fb, &spy, r.now_unix, r.now_ms);
    assert!(spy.asked.borrow().iter().any(|p| p == "spr/b0stun.mgi"));
}

#[test]
fn the_bubbles_of_an_unwell_one_follow_the_head_of_its_stun_picture() {
    // the number and the mean height of the green pixels with a head at the given height
    let bubbles = |head_y: i32| {
        let card = cards_with_meta(&format!("MGM1
head.sick 120 {head_y}
anim 2 2 236 232
"));
        let mut r = unwell_rig();
        r.app.refresh_creature_meta(&card);
        let ys: Vec<i32> = pixels_of(&r.render_at(0, &card), effects::QUEASY_LIGHT).into_iter().map(|p| p.1).collect();
        (ys.len(), ys.iter().sum::<i32>() / ys.len().max(1) as i32)
    };
    let ((na, ya), (nb, yb)) = (bubbles(50), bubbles(120));
    assert!(na > 20 && nb > 20, "bubbles in both ({na}, {nb})");
    assert!(yb > ya + 30, "the bubbles of the lower head are lower ({ya} against {yb})");
    // without a file they are where they always were
    let plain = unwell_rig();
    assert!(pixels_of(&plain.render_at(0, assets()), effects::QUEASY_LIGHT).len() > 20);
}

// ---- the evolve pose ----

#[test]
fn evolving_and_specializing_show_the_evolve_pose_for_two_and_a_half_seconds() {
    let mut r = evolving_rig();
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Idle);
    r.tap(EVOLVE_BUTTON);
    assert_eq!(r.game().stage, Stage::Murloc);
    assert_eq!(r.app.pose(r.now_ms).0, Pose::Evolve);
    assert_eq!(r.app.pose(r.now_ms + crate::app::EVOLVE_MS - 1).0, Pose::Evolve);
    assert_eq!(r.app.pose(r.now_ms + crate::app::EVOLVE_MS).0, Pose::Idle);
    // the specialization too
    let mut s = rig_ready_to_specialize();
    assert_eq!(s.app.pose(s.now_ms).0, Pose::Idle);
    s.tap(EVOLVE_BUTTON);
    s.tap(specialize_row(0));
    assert!(s.game().specialization.is_some());
    assert_eq!(s.app.pose(s.now_ms).0, Pose::Evolve);
    // "later" and a refused evolution change nothing
    let mut n = rig_ready_to_specialize();
    n.tap(EVOLVE_BUTTON);
    n.tap(specialize_row(3));
    assert_eq!(n.app.pose(n.now_ms).0, Pose::Idle);
}

#[test]
fn the_evolve_picture_plays_once_and_stays_on_its_last_frame_and_without_one_the_creature_dances() {
    // the stars of the evolution are gone after STARS_MS and so is the flash: only the creature is left
    let mut r = evolving_rig();
    r.tap(EVOLVE_BUTTON);
    let with = cards(|_| {});
    let (late, later) = (r.render_at(crate::app::EVOLVE_MS - 200, &with), r.render_at(crate::app::EVOLVE_MS - 1, &with));
    assert!(late.pixels() == later.pixels(), "eight frames at eight a second are over after one second: the last stays");
    assert!(r.render_at(100, &with).pixels() != late.pixels(), "and it moved before");
    // without the file the dance of the play slot is drawn instead (the same bytes, so the same picture)
    let without = cards(|m| m.remove("spr/a0evolve.mgi"));
    let play_as_evolve = cards(|m| copy_file(m, "spr/a0play.mgi", "spr/a0evolve.mgi"));
    assert!(r.render_at(500, &without).pixels() == r.render_at(500, &play_as_evolve).pixels());
    assert!(r.render_at(500, &without).pixels() != r.render_at(500, &with).pixels());
}

#[test]
fn the_flash_of_the_evolution_bursts_twice_and_is_over_before_the_stars_are() {
    let mut r = evolving_rig();
    r.tap(EVOLVE_BUTTON);
    // (the heart that shows meanwhile has a few of the same yellow: count what the flash adds)
    let burst = |after: u64| count_color(&r.render_at(after, assets()), BURST_YELLOW);
    let rest = burst(1500);
    assert!(burst(120) > rest + 20, "the first burst");
    assert!(burst(effects::EVOLVE_SECOND_FLASH_MS + 120) > rest + 20, "the second one");
    assert!(burst(effects::BURST_MS + 100) <= rest + 5, "a calm moment between them");
    assert!(burst(effects::EVOLVE_SECOND_FLASH_MS + effects::BURST_MS + 100) <= rest + 5, "over");
    assert!(count_color(&r.render_at(1200, assets()), STAR_GOLD) > 20, "while the stars still shine");
    // no flash for an ordinary pose
    let q = Rig::start_hatched(0);
    assert!(count_color(&q.render_at(120, assets()), BURST_YELLOW) <= rest + 5);
}

#[test]
fn the_flash_never_leaves_the_box_it_may_draw_in() {
    for bounds in [Rect::new(143, 118, 201, 237), Rect::new(160, 150, 70, 60), Rect::new(100, 100, 30, 30), Rect::new(0, 0, 466, 466)] {
        for center in [(250, 250), (170, 160), (110, 110), (230, 300), (0, 0)] {
            for t in (0..1200).step_by(30) {
                let mut fb = Framebuffer::new(false);
                effects::evolve_flash(&mut fb, bounds, center, t);
                for y in 0..H as i32 {
                    for x in 0..W as i32 {
                        assert!(fb.get(x, y) == 0 || bounds.contains(x, y), "({x}, {y}) at {t} ms outside {bounds:?} (center {center:?})");
                    }
                }
            }
        }
    }
}

#[test]
fn the_evolution_leaves_nothing_outside_the_area_that_is_redrawn() {
    let measured = cards_with_meta("MGM1\nmouth 120 120\nbody 60 60 100 100\nhead 120 60\nfeet 120 218\nanim 30 0 201 240\n");
    for (card, meta) in [(assets(), false), (&measured, true)] {
        let mut r = evolving_rig();
        if meta {
            r.app.refresh_creature_meta(card);
        }
        r.tap(EVOLVE_BUTTON);
        if meta {
            r.app.refresh_creature_meta(card);
        }
        assert!(partial_matches_full(&mut r, card, 30) > 10, "the evolution, meta {meta}");
        // and the unwell one with a stun picture that sways
        let mut u = unwell_rig();
        if meta {
            u.app.refresh_creature_meta(card);
        }
        assert!(partial_matches_full(&mut u, card, 25) > 10, "unwell, meta {meta}");
    }
}

// ---- what the meta file moves ----

#[test]
fn the_heart_rises_above_the_head_of_the_file_and_always_inside_the_redraw_box() {
    let none = CreatureMeta::default();
    let bounds = Rect::new(143, 118, 201, 237);
    // no head: where it always was
    for rise in [0, 25, 50] {
        assert_eq!(effects::heart_spot(&none, Pose::Idle, bounds, rise), Rect::new(CREATURE.x + 160, CREATURE.y + 40 - rise, ICON, ICON));
    }
    let m = CreatureMeta::parse("MGM1\nhead 100 90\n");
    let at_rest = effects::heart_spot(&m, Pose::Idle, bounds, 0);
    let risen = effects::heart_spot(&m, Pose::Idle, bounds, 40);
    assert!(at_rest.x > CREATURE.x + 100 && at_rest.y + ICON <= CREATURE.y + 100, "it starts beside and above the head: {at_rest:?}");
    assert!(risen.y < at_rest.y, "and rises");
    // wherever the head is, however small the box, the heart stays in it
    for head in ["0 0", "240 240", "120 5", "5 120", "240 0"] {
        let m = CreatureMeta::parse(&format!("MGM1\nhead {head}\n"));
        for b in [bounds, Rect::new(200, 200, 60, 60), Rect::new(0, 0, 466, 466)] {
            for rise in 0..=50 {
                let r = effects::heart_spot(&m, Pose::Idle, b, rise);
                assert!(b.w < ICON || (r.x >= b.x && r.x + r.w <= b.x + b.w), "{head} {b:?} {rise}: {r:?}");
                assert!(b.h < ICON || (r.y >= b.y && r.y + r.h <= b.y + b.h), "{head} {b:?} {rise}: {r:?}");
            }
        }
    }
}

#[test]
fn the_bubbles_of_the_bath_surround_the_measured_body_from_the_ground_up() {
    let none = effects::bubble_spots(&CreatureMeta::default());
    assert_eq!(none, [(CREATURE.x + 40, CREATURE.y + 120), (CREATURE.x + 150, CREATURE.y + 90), (CREATURE.x + 95, CREATURE.y + 40)]);
    let m = CreatureMeta::parse("MGM1\nbody 60 40 120 170\nfeet 120 210\n");
    let spots = effects::bubble_spots(&m);
    let (body, ground) = (m.body_on_screen(Rect::new(0, 0, 1, 1)), m.feet_on_screen().unwrap().1);
    for (x, y) in spots {
        let center = (x + ICON / 2, y + ICON / 2);
        assert!(center.0 >= body.x && center.0 <= body.x + body.w, "{center:?} beside the body {body:?}");
        assert!(center.1 >= body.y && center.1 <= ground, "{center:?} between the head and the ground");
    }
    assert!(spots[0].1 > spots[1].1 && spots[1].1 > spots[2].1, "from low to high");
    // only the feet are known: the bubbles stand on them; only the body: on its lower edge
    let feet_only = effects::bubble_spots(&CreatureMeta::parse("MGM1\nfeet 120 200\n"));
    assert!(feet_only.iter().all(|&(_, y)| y + ICON / 2 <= CREATURE.y + 200));
}

#[test]
fn a_box_is_moved_the_least_that_puts_it_inside() {
    let b = Rect::new(100, 100, 100, 100);
    assert_eq!(effects::keep_inside(Rect::new(120, 120, 20, 20), b), Rect::new(120, 120, 20, 20), "already inside");
    assert_eq!(effects::keep_inside(Rect::new(50, 250, 20, 20), b), Rect::new(100, 180, 20, 20));
    assert_eq!(effects::keep_inside(Rect::new(190, 90, 20, 20), b), Rect::new(180, 100, 20, 20));
    assert_eq!(effects::keep_inside(Rect::new(0, 0, 150, 20), b), Rect::new(100, 100, 150, 20), "bigger than the box: its corner");
}

#[test]
fn the_zzz_rise_from_the_head_of_the_lying_creature_and_the_screen_redraws_where_they_rise() {
    let m = CreatureMeta::parse("MGM1\nhead.sleep 60 150\n");
    let anchor = effects::sleep_z_anchor(&m);
    assert_eq!(anchor, (CREATURE.x + 60 + 25, CREATURE.y + 150 + 5));
    assert_eq!(effects::sleep_z_anchor(&CreatureMeta::default()), (CREATURE.x + 185, CREATURE.y + 110), "the placeholder's start");
    assert_eq!(effects::sleep_z_area((CREATURE.x + 185, CREATURE.y + 110)), effects::SLEEP_Z_AREA);
    // the standing head serves when there is no lying one
    assert_eq!(effects::sleep_z_anchor(&CreatureMeta::parse("MGM1\nhead 60 150\n")), anchor);
    // every Z of every moment lies inside its area, for starts all over the screen
    for start in [anchor, (10, 10), (460, 460), (233, 40), (CREATURE.x + 185, CREATURE.y + 110)] {
        let area = effects::sleep_z_area(start);
        assert!(area.x >= 0 && area.y >= 0 && area.x + area.w <= W as i32 && area.y + area.h <= H as i32, "{area:?} is on the screen");
        for now in (0..2400).step_by(100) {
            let mut fb = Framebuffer::new(false);
            effects::sleep_z_from(&mut fb, now, start);
            for y in 0..H as i32 {
                for x in 0..W as i32 {
                    assert!(fb.get(x, y) == 0 || area.contains(x, y), "({x}, {y}) at {now} ms, start {start:?}");
                }
            }
        }
    }
}

#[test]
fn a_sleeper_and_a_stroke_leave_nothing_outside_the_area_with_a_measured_creature() {
    let measured = cards_with_meta("MGM1\nmouth 100 130\nbody 60 60 100 130\nhead 110 70\nhead.sleep 90 170\nfeet 110 215\nanim 20 20 200 210\n");
    for card in [&measured, assets()] {
        let mut sleeper = Rig::start_hatched(0);
        sleeper.app.refresh_creature_meta(card);
        sleeper.tap(action_icon(3));
        assert!(sleeper.game().sleeping);
        assert!(partial_matches_full(&mut sleeper, card, 40) > 10, "a sleeper");
        // the heart of a caress and the bubbles of the bath
        let mut loved = Rig::start_hatched(0);
        loved.app.refresh_creature_meta(card);
        loved.game_mut().needs.joy = 40;
        let body = loved.app.creature_meta().body_on_screen(CREATURE_BODY);
        loved.tap(body);
        assert!(loved.app.heart_active(loved.now_ms).is_some());
        assert!(partial_matches_full(&mut loved, card, 20) > 5, "a heart");
        let mut washed = Rig::start_hatched(0);
        washed.app.refresh_creature_meta(card);
        washed.game_mut().poops = 2;
        washed.game_mut().needs.hygiene = 50;
        washed.tap(action_icon(2));
        assert!(washed.app.bubbles_active(washed.now_ms));
        assert!(partial_matches_full(&mut washed, card, 12) > 5, "bubbles");
    }
}

#[test]
fn the_crumbs_land_on_the_ground_under_the_feet_and_stay_there() {
    let bounds = Rect::new(143, 118, 201, 237);
    let mouth = (250, 270);
    let ground = 300;
    // with a ground at y = 300 no crumb is ever drawn below it, and some do sit on it
    let mut on_ground = false;
    for t in (0..3000).step_by(20) {
        let mut fb = Framebuffer::new(false);
        effects::crumbs_on(&mut fb, mouth, bounds, Some(ground), t);
        for y in 0..H as i32 {
            for x in 0..W as i32 {
                if fb.get(x, y) != 0 {
                    assert!(y < ground, "a crumb at ({x}, {y}) is under the ground at {t} ms");
                    on_ground |= y >= ground - 4;
                }
            }
        }
    }
    assert!(on_ground, "they land");
    // a ground above the mouth is none (the feet cannot be over the mouth): they fall as without one
    let draw = |g: Option<i32>| {
        let mut fb = Framebuffer::new(false);
        effects::crumbs_on(&mut fb, mouth, bounds, g, 900);
        fb.pixels().to_vec()
    };
    assert!(draw(Some(100)) == draw(None));
}

#[test]
fn the_stars_circle_the_head_of_the_file_and_stay_inside_the_box() {
    let bounds = Rect::new(143, 118, 201, 237);
    let lit = |head: Option<(i32, i32)>, t: u64| {
        let mut fb = Framebuffer::new(false);
        effects::stars_at(&mut fb, bounds, head, t);
        let pts: Vec<(i32, i32)> = (0..H as i32).flat_map(|y| (0..W as i32).map(move |x| (x, y))).filter(|&(x, y)| fb.get(x, y) != 0).collect();
        pts
    };
    let mean = |p: &[(i32, i32)]| (p.iter().map(|q| q.0).sum::<i32>() / p.len().max(1) as i32, p.iter().map(|q| q.1).sum::<i32>() / p.len().max(1) as i32);
    let high = lit(Some((240, 190)), 800);
    let low = lit(Some((240, 300)), 800);
    assert!(high.len() > 20 && low.len() > 20);
    assert!(mean(&low).1 > mean(&high).1 + 60, "the stars follow the head ({:?} against {:?})", mean(&high), mean(&low));
    // no head: the same as the old call
    let (mut a, mut b) = (Framebuffer::new(false), Framebuffer::new(false));
    effects::stars(&mut a, bounds, 800);
    effects::stars_at(&mut b, bounds, None, 800);
    assert!(a.pixels() == b.pixels());
    // a head outside the box, in a corner, on the edge: the stars are kept in the box
    for head in [(0, 0), (466, 466), (143, 118), (343, 354), (240, 0)] {
        for t in (0..effects::STARS_MS).step_by(100) {
            for (x, y) in lit(Some(head), t) {
                assert!(bounds.contains(x, y), "{head:?}: ({x}, {y}) at {t} ms");
            }
        }
    }
}

#[test]
fn the_shield_of_the_file_sits_where_and_as_big_as_it_says() {
    let card = cards_with_meta("MGM1\nshield 120 60 50 70\n");
    // the bounding box of the light edge of the shield, held up at its widest
    let bbox = |r: &Rig, cards: &MemAssets| {
        let fb = r.render_at(0, cards);
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for y in 0..H as i32 {
            for x in 0..W as i32 {
                if fb.get(x, y) == effects::SHIELD_EDGE {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
        }
        assert!(x1 >= x0, "no shield drawn");
        (x0, y0, x1, y1)
    };
    let (mut plain, blow) = fight_with_blow(1, |s| s.defended, 600);
    assert!(blow.defended);
    let (a0, b0, a1, b1) = bbox(&plain, assets());
    // the placeholder's shield: 72 x 92 around the old center
    assert!((a1 - a0 - 72).abs() < 10 && (b1 - b0 - 92).abs() < 10, "{:?}", (a1 - a0, b1 - b0));
    plain.app.refresh_creature_meta(&card);
    let (x0, y0, x1, y1) = bbox(&plain, &card);
    let (cx, cy) = (PLAYER_FRAME.x + 120 + 25, PLAYER_FRAME.y + 60 + 35);
    assert!(((x0 + x1) / 2 - cx).abs() <= 4 && ((y0 + y1) / 2 - cy).abs() <= 4, "the center is ({}, {}), not ({cx}, {cy})", (x0 + x1) / 2, (y0 + y1) / 2);
    assert!((x1 - x0 - 50).abs() < 10 && (y1 - y0 - 70).abs() < 10, "{:?}", (x1 - x0, y1 - y0));
}

#[test]
fn a_critical_hit_on_the_murloc_bursts_at_the_middle_of_its_measured_body() {
    let card = cards_with_meta("MGM1\nbody 20 20 40 40\n");
    let (mut r, blow) = fight_with_blow(0, |s| s.critical && s.attacker == murlocgotchi_core::Side::Enemy, 100);
    assert!(blow.critical);
    r.app.refresh_creature_meta(&card);
    let fb = r.render_at(0, &card);
    // the yellow rays around the middle of the body: the box of the lit pixels is centered on it
    let pts: Vec<(i32, i32)> = (0..H as i32).flat_map(|y| (0..W as i32).map(move |x| (x, y))).filter(|&(x, y)| fb.get(x, y) == BURST_YELLOW).collect();
    assert!(pts.len() > 20);
    let (mx, my) = (pts.iter().map(|p| p.0).sum::<i32>() / pts.len() as i32, pts.iter().map(|p| p.1).sum::<i32>() / pts.len() as i32);
    let (cx, cy) = (PLAYER_FRAME.x + 40, PLAYER_FRAME.y + 40);
    assert!((mx - cx).abs() < 8 && (my - cy).abs() < 8, "({mx}, {my}) against ({cx}, {cy})");
}

#[test]
fn a_creature_of_the_importer_before_the_new_lines_draws_like_the_placeholder_numbers_for_them() {
    // only the three lines of the first version: the new effects keep their old places
    let old = cards_with_meta("MGM1\nmouth 100 130\nbody 60 60 100 100\nanim 30 0 201 240\n");
    let mut r = Rig::start_hatched(0);
    r.app.refresh_creature_meta(&old);
    let m = *r.app.creature_meta();
    assert_eq!((m.feet, m.head, m.head_sleep, m.head_sick, m.shield, m.slots), (None, None, None, None, None, None));
    assert_eq!(effects::sleep_z_anchor(&m), (CREATURE.x + 185, CREATURE.y + 110));
    assert_eq!(effects::heart_spot(&m, Pose::Idle, r.app.creature_anim_box(), 0).x, CREATURE.x + 160);
    // and the whole thing still draws
    assert!(partial_matches_full(&mut r, &old, 10) <= 10);
}
