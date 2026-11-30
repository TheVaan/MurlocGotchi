//! The screen of the fight: the enemy at the top right, the murloc at the bottom left, a bar of
//! hit points under each, the numbers of the blows and, when it is the player's turn, the three
//! choices; when the fight is over the result.
//!
//! The pictures of a fighter come in slots (`spr/<name><slot>.mgi`; for the murloc `b0`, `a1`..., for
//! an enemy `e0`..`e4`). A slot that is not on the card falls back to another one (see the
//! constants below), so a creature that only has its idle, eat, play, sad and sleep pictures can
//! fight as well.
use super::{button, button_colored, effective_skin, Renderer, BUTTON_PAD, WHITE};
use crate::assets::{anim_info, Assets};
use crate::creature_meta::CreatureMeta;
use crate::effects;
use crate::fb::{fill_circle, rgb565, Framebuffer};
use crate::fight::{FightView, Phase};
use crate::i18n::{attribute_name, enemy_name, tr, Key};
use crate::layout::*;
use crate::text::draw_label;
use alloc::format;
use murlocgotchi_core::{BattleOutcome, EnemyKind, Game, Language, Side, Stage};

const TRACK: u16 = rgb565(30, 34, 50);
const GOOD: u16 = rgb565(90, 210, 110);
const WARN: u16 = rgb565(240, 200, 60);
const BAD: u16 = rgb565(230, 80, 70);
const GOLD: u16 = rgb565(250, 215, 80);

/// The slots to try, first to last, for what a fighter does.
const IDLE: &[&str] = &["idle"];
const OWN_ATTACK: &[&str] = &["attack", "play"];
const OWN_HURT: &[&str] = &["hurt", "sad"];
const OWN_DEFEND: &[&str] = &["defend", "idle"];
const OWN_WON: &[&str] = &["play", "idle"];
const OWN_LOST: &[&str] = &["defeat", "sleep"];
const ENEMY_ATTACK: &[&str] = &["attack", "idle"];
const ENEMY_HURT: &[&str] = &["hurt", "idle"];
const ENEMY_LOST: &[&str] = &["defeat", "hurt", "idle"];

/// What a fighter shows: the slots to try, since when, and whether the animation repeats (the
/// idle does; a blow plays once and stays on its last picture).
#[derive(Debug, Clone, Copy)]
struct Show {
    slots: &'static [&'static str],
    start: u64,
    looping: bool,
}

impl Show {
    const fn idle() -> Self {
        Show { slots: IDLE, start: 0, looping: true }
    }

    const fn once(slots: &'static [&'static str], start: u64) -> Self {
        Show { slots, start, looping: false }
    }
}

/// What the murloc and the enemy show at `now_ms` (murloc, enemy).
fn shows(v: &FightView, now_ms: u64) -> (Show, Show) {
    match v.phase() {
        Phase::Choose => (Show::idle(), Show::idle()),
        Phase::Showing { .. } => match v.current_strike(now_ms) {
            Some((_, strike, into)) => {
                let start = now_ms.saturating_sub(into);
                match (strike.attacker, strike.defended) {
                    (Side::Player, _) => (Show::once(OWN_ATTACK, start), Show::once(ENEMY_HURT, start)),
                    (Side::Enemy, true) => (Show::once(OWN_DEFEND, start), Show::once(ENEMY_ATTACK, start)),
                    (Side::Enemy, false) => (Show::once(OWN_HURT, start), Show::once(ENEMY_ATTACK, start)),
                }
            }
            None => (Show::idle(), Show::idle()),
        },
        Phase::Result { since_ms } => match v.outcome() {
            Some(BattleOutcome::Victory) => (Show { slots: OWN_WON, start: since_ms, looping: true }, Show::once(ENEMY_LOST, since_ms)),
            Some(BattleOutcome::Defeat) => (Show::once(OWN_LOST, since_ms), Show::idle()),
            _ => (Show::idle(), Show::idle()),
        },
    }
}

impl Renderer {
    /// The whole fight screen.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn battle(&mut self, meta: &CreatureMeta, v: &FightView, g: &Game, fb: &mut Framebuffer, assets: &dyn Assets, lang: Language, now_unix: u64, now_ms: u64) {
        self.background(fb, assets, g, now_unix);
        fb.dim(3, 4);
        let battle = v.battle();
        let (own, enemy) = shows(v, now_ms);

        let stage = if g.stage == Stage::Baby { 'b' } else { 'a' };
        let own_base = format!("{stage}{}", effective_skin(assets, stage, g.skin));
        let kind = battle.enemy().kind;
        let enemy_base = format!("e{}", EnemyKind::ALL.iter().position(|k| *k == kind).unwrap_or(0));
        // the blow that shows: a critical one shakes whoever is struck
        let blow = v.current_strike(now_ms).map(|(_, strike, into)| (strike, into));
        let shake = blow.filter(|(s, _)| s.critical).map_or(0, |(_, into)| effects::shake(into));
        let moved = |frame: Rect, dx: i32| Rect::new(frame.x + dx, frame.y, frame.w, frame.h);
        let (own_dx, enemy_dx) = if blow.is_some_and(|(s, _)| s.attacker == Side::Player) { (0, shake) } else { (shake, 0) };
        self.fighter(fb, assets, &own_base, own, now_ms, moved(PLAYER_FRAME, own_dx), rgb565(70, 160, 215));
        self.fighter(fb, assets, &enemy_base, enemy, now_ms, moved(ENEMY_FRAME, enemy_dx), rgb565(170, 90, 70));
        if let Some((strike, into)) = blow {
            // the shield of a murloc that defends, the burst of a critical hit
            if strike.attacker == Side::Enemy && strike.defended {
                match meta.shield_in(PLAYER_FRAME) {
                    Some((center, size)) => effects::shield_at(fb, center, size, into),
                    None => effects::shield(fb, PLAYER_FRAME, into),
                }
            }
            if strike.critical {
                // the middle of the body of the murloc, as measured; the middle of the picture of an enemy
                let (cx, cy) = match (strike.attacker, meta.body) {
                    (Side::Enemy, Some(b)) => (PLAYER_FRAME.x + b.x + b.w / 2, PLAYER_FRAME.y + b.y + b.h / 2),
                    (Side::Enemy, None) => (PLAYER_FRAME.center_x(), PLAYER_FRAME.y + PLAYER_FRAME.h * 7 / 10),
                    (Side::Player, _) => (ENEMY_FRAME.center_x(), ENEMY_FRAME.y + ENEMY_FRAME.h * 7 / 10),
                };
                effects::burst(fb, cx, cy, into);
            }
        }

        // the names and the bars
        // a champion carries a star
        let star = if battle.enemy().champion { "* " } else { "" };
        let name = format!("{star}{} {}", enemy_name(lang, kind), battle.enemy().level);
        draw_label(fb, 280, 46, &name, 2, WHITE);
        let (player_hp, enemy_hp) = v.shown_hp(now_ms);
        hp_bar(fb, ENEMY_BAR, enemy_hp, battle.enemy_max_hp());
        hp_bar(fb, PLAYER_BAR, player_hp, battle.player_max_hp());
        draw_label(fb, ENEMY_BAR.center_x(), ENEMY_BAR.y + 16, &format!("{enemy_hp}/{}", battle.enemy_max_hp()), 2, WHITE);
        draw_label(fb, PLAYER_BAR.center_x(), PLAYER_BAR.y + 16, &format!("{player_hp}/{}", battle.player_max_hp()), 2, WHITE);

        match v.phase() {
            Phase::Choose => {
                button(fb, fight_choice(0), tr(lang, Key::FightAttack), 2);
                // the guard that strikes back is green; one that is still waiting only blocks
                if battle.guard_ready() {
                    button_colored(fb, fight_choice(1), tr(lang, Key::FightDefend), 2, BUTTON_PAD, rgb565(34, 96, 60), rgb565(110, 220, 150));
                } else {
                    button(fb, fight_choice(1), tr(lang, Key::FightDefend), 2);
                }
                button(fb, fight_choice(2), tr(lang, Key::FightFlee), 2);
            }
            Phase::Showing { .. } => {
                // the number of the blow rises from the one that was struck
                if let Some((_, strike, into)) = v.current_strike(now_ms) {
                    let rise = (into / 12).min(50) as i32;
                    let (x, y, color) = match strike.attacker {
                        Side::Player => (ENEMY_FRAME.center_x(), ENEMY_FRAME.y + 70 - rise, GOLD),
                        Side::Enemy => (PLAYER_FRAME.x + 120, PLAYER_FRAME.y + 80 - rise, BAD),
                    };
                    draw_label(fb, x, y, &format!("-{}", strike.damage), if strike.critical { 5 } else { 4 }, color);
                    if strike.critical {
                        draw_label(fb, x, y + 48, tr(lang, Key::FightCritical), 2, color);
                    }
                }
            }
            Phase::Result { .. } => self.fight_result(v, fb, lang),
        }
    }

    /// One fighter: the first slot of `show` that the card has (its picture drawn from the frame
    /// `at`), or a plain circle when the card has none.
    #[allow(clippy::too_many_arguments)]
    fn fighter(&mut self, fb: &mut Framebuffer, assets: &dyn Assets, base: &str, show: Show, now_ms: u64, at: Rect, fallback: u16) {
        let path = show.slots.iter().map(|slot| format!("spr/{base}{slot}.mgi")).find(|p| assets.exists(p));
        if let Some(path) = path {
            let (frames, fps) = anim_info(assets, &path).unwrap_or((1, 6));
            let frames = u64::from(frames.max(1));
            let n = now_ms.saturating_sub(show.start) * u64::from(fps) / 1000;
            let frame = if show.looping { n % frames } else { n.min(frames - 1) };
            if self.drawer.draw(fb, assets, &path, frame as u16, at.x, at.y) {
                return;
            }
        }
        fill_circle(fb, at.x + at.w / 2, at.y + at.h * 2 / 3, at.w / 5, fallback);
    }

    /// The result over the dimmed fight: how it ended and what the murloc got for it.
    fn fight_result(&mut self, v: &FightView, fb: &mut Framebuffer, lang: Language) {
        fb.dim(2, 5);
        let won = v.outcome() == Some(BattleOutcome::Victory);
        draw_label(fb, CENTER_X, 120, tr(lang, if won { Key::FightWon } else { Key::FightLost }), 4, if won { GOOD } else { BAD });
        let Some(r) = v.reward() else { return };
        if let (Some(attribute), true) = (r.trained, r.training > 0) {
            draw_label(fb, CENTER_X, 200, &format!("+{} {}", r.training, attribute_name(lang, attribute)), 3, GOOD);
        }
        draw_label(fb, CENTER_X, 250, &format!("{} +{}", tr(lang, Key::Experience), r.xp), 3, WHITE);
        if r.leveled_up {
            draw_label(fb, CENTER_X, 300, tr(lang, Key::FightLevelUp), 3, GOLD);
        }
    }
}

/// A bar of hit points: green above half, yellow above a quarter, red below.
fn hp_bar(fb: &mut Framebuffer, bar: Rect, hp: u16, max: u16) {
    fb.fill_rect(bar.x, bar.y, bar.w, bar.h, TRACK);
    let max = i32::from(max.max(1));
    let hp = i32::from(hp).min(max);
    let color = match hp * 100 / max {
        51..=100 => GOOD,
        26..=50 => WARN,
        _ => BAD,
    };
    fb.fill_rect(bar.x, bar.y, bar.w * hp / max, bar.h, color);
    fb.rect_outline(bar.x - 1, bar.y - 1, bar.w + 2, bar.h + 2, 1, rgb565(10, 12, 24));
}
