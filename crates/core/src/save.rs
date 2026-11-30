//! The save format: one record per slot, two slots written in turn.
//!
//! Record layout (little endian):
//!
//! | bytes | field |
//! |---|---|
//! | 4 | magic `MGSV` |
//! | 2 | format version |
//! | 4 | sequence number (rises by 1 with every save) |
//! | 2 | payload length |
//! | n | payload (the game and the settings, see `write_payload`) |
//! | 4 | CRC-32 (IEEE) of everything before it |
//!
//! The device owns a ring of slots (flash sectors; at least two). A save goes to the slot after the
//! one that holds the latest good record, with the next sequence number, so a power loss in the
//! middle of a write can only damage the slot being written: the others are intact and
//! [`load_best`] picks the newest of them. Reading takes the valid record with the highest
//! sequence number. A ring of many slots spreads the wear of frequent saving.
//!
//! Versions: [`FORMAT_VERSION`] is the current one. To change the payload, bump the version, keep
//! the old reader as `read_payload_vN` and convert in [`decode`] (migration); a record with a
//! newer version than this firmware knows is refused (never overwritten) with
//! [`LoadError::NewerVersion`].
use crate::game::{Area, Game, Needs, SleepOrigin, Stage};
use crate::settings::{Language, Settings};
use crate::time::valid_timezone;
use crate::values::*;

pub const MAGIC: [u8; 4] = *b"MGSV";
pub const FORMAT_VERSION: u16 = 4;
const HEADER_LEN: usize = 12;
const CRC_LEN: usize = 4;
/// A buffer of this size holds any record of the current version.
pub const MAX_RECORD_LEN: usize = 128;

/// Everything that is saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveData {
    pub game: Game,
    pub settings: Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    BufferTooSmall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    TooShort,
    BadMagic,
    BadCrc,
    /// The record is intact but written by a newer firmware.
    NewerVersion(u16),
    /// The record is intact but its version is older than any this firmware can read.
    OlderVersion(u16),
    /// Length field and record do not fit together.
    BadLength,
    /// The payload holds values the game cannot have (the CRC was fine).
    Invalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    /// Both slots are erased: a new game.
    Empty,
    /// No slot holds a good record.
    Corrupt,
    /// A slot holds a record from a newer firmware; nothing is loaded and nothing must be written.
    NewerVersion(u16),
    /// Only records from versions that can no longer be read exist.
    OlderVersion(u16),
}

impl LoadError {
    /// True if the flash holds something that is not a plain "never saved": the host must not
    /// start a new game over it unasked and must not write until the player agrees (a notice
    /// offers "play without saving" or "erase"). Only [`LoadError::Empty`] is a safe new game.
    pub fn keeps_old_save(self) -> bool {
        !matches!(self, LoadError::Empty)
    }

    /// True if the notice should say "newer version"; false if the old save is of an older
    /// version or damaged (the firmware cannot tell those apart for the player any better).
    pub fn is_newer_version(self) -> bool {
        matches!(self, LoadError::NewerVersion(_))
    }
}

/// A record that was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    pub data: SaveData,
    pub seq: u32,
    /// The slot (0 or 1) it came from.
    pub slot: usize,
}

// ---- CRC-32 ----

/// CRC-32 (IEEE 802.3, the one of zlib and PNG).
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

// ---- byte helpers ----

struct Writer<'a> {
    buf: &'a mut [u8],
    pos: usize,
    overflow: bool,
}

impl<'a> Writer<'a> {
    fn put(&mut self, bytes: &[u8]) {
        match self.buf.get_mut(self.pos..self.pos + bytes.len()) {
            Some(dst) => dst.copy_from_slice(bytes),
            None => self.overflow = true,
        }
        self.pos += bytes.len();
    }
    fn u8(&mut self, v: u8) {
        self.put(&[v]);
    }
    fn bool(&mut self, v: bool) {
        self.u8(u8::from(v));
    }
    fn u16(&mut self, v: u16) {
        self.put(&v.to_le_bytes());
    }
    fn i16(&mut self, v: i16) {
        self.put(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.put(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.put(&v.to_le_bytes());
    }
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.buf.get(self.pos..self.pos.checked_add(n)?)?;
        self.pos += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn bool(&mut self) -> Option<bool> {
        match self.u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn i16(&mut self) -> Option<i16> {
        Some(i16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
}

fn stage_index(s: Stage) -> u8 {
    match s {
        Stage::Egg => 0,
        Stage::Baby => 1,
        Stage::Murloc => 2,
    }
}

fn stage_from(i: u8) -> Option<Stage> {
    match i {
        0 => Some(Stage::Egg),
        1 => Some(Stage::Baby),
        2 => Some(Stage::Murloc),
        _ => None,
    }
}

fn origin_index(o: SleepOrigin) -> u8 {
    match o {
        SleepOrigin::None => 0,
        SleepOrigin::Auto => 1,
        SleepOrigin::Player => 2,
    }
}

fn origin_from(i: u8) -> Option<SleepOrigin> {
    match i {
        0 => Some(SleepOrigin::None),
        1 => Some(SleepOrigin::Auto),
        2 => Some(SleepOrigin::Player),
        _ => None,
    }
}

// ---- payload, version 4 (1 had no experience points, 2 no attributes, 3 no specialization; there are no saves to migrate) ----

fn write_payload(w: &mut Writer, d: &SaveData) {
    let g = &d.game;
    w.u8(stage_index(g.stage));
    w.u8(g.area.index());
    w.u32(g.age_min);
    w.u32(g.xp);
    for v in g.potential.iter().chain(g.training.iter()) {
        w.u8(*v);
    }
    w.u8(g.needs.food);
    w.u8(g.needs.joy);
    w.u8(g.needs.energy);
    w.u8(g.needs.hygiene);
    w.u8(g.weight);
    w.u8(g.poops);
    w.bool(g.sleeping);
    w.u8(origin_index(g.sleep_origin));
    w.u8(g.skin);
    w.u8(g.favorite_food);
    w.bool(g.favorite_known);
    w.u8(g.egg_taps);
    w.u32(g.care_mistakes);
    w.u8(g.mistake_cooldown);
    w.u8(g.neglect_ticks);
    w.u8(g.bond);
    w.u8(g.bond_today);
    w.u16(g.streak);
    w.u16(g.best_streak);
    w.u32(g.last_care_day);
    w.u8(g.evolution_declined_level);
    w.bool(g.screen_off);
    w.i16(g.tz_offset_min);
    w.u64(g.last_unix);
    let s = &d.settings;
    w.u8(s.language.index());
    w.u8(s.brightness);
    w.u8(s.volume);
    w.bool(s.sound_on);
    // (added in version 4, at the end so that the older offsets stay)
    w.u8(g.specialization.map_or(0, |s| s.index() + 1));
    w.u8(g.specialization_declined_level);
}

/// Read a payload of version 1 to 4 (the current one); `None` if it is cut short or holds values
/// the game cannot have. Each version only added fields to the one before (version 2 the
/// experience points after the age, version 3 the potential and training of the attributes after
/// them, version 4 the specialization at the end), so one reader serves all: what an old record
/// lacks is made up as the game would have had it.
fn read_payload(payload: &[u8], version: u16) -> Option<SaveData> {
    let mut r = Reader { buf: payload, pos: 0 };
    let stage = stage_from(r.u8()?)?;
    let area = Area::from_index(r.u8()?)?;
    let age_min = r.u32()?;
    // version 1 had no experience: the time alone gives it (one point per 15 minutes)
    let xp = if version >= 2 { r.u32()? } else { age_min / 15 };
    let mut potential = [0u8; ATTRIBUTE_COUNT];
    let mut training = [0u8; ATTRIBUTE_COUNT];
    if version >= 3 {
        for v in potential.iter_mut().chain(training.iter_mut()) {
            *v = r.u8()?;
        }
    }
    let needs = Needs { food: r.u8()?, joy: r.u8()?, energy: r.u8()?, hygiene: r.u8()? };
    let weight = r.u8()?;
    let poops = r.u8()?;
    let sleeping = r.bool()?;
    let sleep_origin = origin_from(r.u8()?)?;
    let skin = r.u8()?;
    let favorite_food = r.u8()?;
    let favorite_known = r.bool()?;
    let egg_taps = r.u8()?;
    let care_mistakes = r.u32()?;
    let mistake_cooldown = r.u8()?;
    let neglect_ticks = r.u8()?;
    let bond = r.u8()?;
    let bond_today = r.u8()?;
    let streak = r.u16()?;
    let best_streak = r.u16()?;
    let last_care_day = r.u32()?;
    let evolution_declined_level = r.u8()?;
    let screen_off = r.bool()?;
    let tz_offset_min = r.i16()?;
    let last_unix = r.u64()?;
    let language = Language::from_index(r.u8()?)?;
    let brightness = r.u8()?;
    let volume = r.u8()?;
    let sound_on = r.bool()?;
    let (specialization_code, specialization_declined_level) = if version >= 4 { (r.u8()?, r.u8()?) } else { (0, 0) };
    if r.pos != payload.len() {
        return None; // trailing bytes: not a payload of this version
    }
    if version < 3 {
        // an older murloc has no potential yet: roll it now, from the save itself, so that the same
        // record always gives the same numbers (nothing is trained, so nothing is lost)
        let mut dice = crate::rng::XorShift32::new(age_min ^ (last_unix as u32) ^ 0x5EED);
        for p in potential.iter_mut() {
            *p = crate::attributes::roll_potential(&mut dice, 0);
        }
    }

    let sane = needs.food <= 100
        && needs.joy <= 100
        && needs.energy <= 100
        && needs.hygiene <= 100
        && weight <= 100
        && poops <= MAX_POOPS
        && favorite_food < FOOD_KINDS
        && egg_taps < EGG_TAPS_TO_HATCH
        && bond <= 100
        && bond_today <= BOND_DAILY_CAP + 4
        && evolution_declined_level <= MAX_LEVEL
        && neglect_ticks <= NEGLECT_LIMIT
        && valid_timezone(tz_offset_min)
        && volume <= 100
        && specialization_code <= 3
        && specialization_declined_level <= MAX_LEVEL
        && potential.iter().all(|p| (POTENTIAL_MIN..=POTENTIAL_MAX).contains(p))
        && potential.iter().zip(training.iter()).all(|(p, t)| *t <= crate::attributes::training_cap(*p));
    if !sane {
        return None;
    }
    Some(SaveData {
        game: Game {
            stage,
            area,
            age_min,
            xp,
            potential,
            training,
            needs,
            weight,
            poops,
            sleeping,
            sleep_origin,
            skin: skin.min(SKIN_COUNT - 1), // a save of the old eight colors must not leave the six
            skin_pool: SKIN_POOL_ALL,
            skin_chosen: false,
            favorite_food,
            favorite_known,
            egg_taps,
            care_mistakes,
            mistake_cooldown,
            neglect_ticks,
            bond,
            bond_today,
            streak,
            best_streak,
            last_care_day,
            evolution_declined_level,
            specialization: specialization_code.checked_sub(1).and_then(crate::specialization::Specialization::from_index),
            specialization_declined_level,
            screen_off,
            tz_offset_min,
            last_unix,
        },
        settings: Settings { language, brightness, volume, sound_on },
    })
}

// ---- records ----

/// Write one record into `out`; returns its length (at most [`MAX_RECORD_LEN`]).
pub fn encode(data: &SaveData, seq: u32, out: &mut [u8]) -> Result<usize, EncodeError> {
    let mut w = Writer { buf: out, pos: 0, overflow: false };
    w.put(&MAGIC);
    w.u16(FORMAT_VERSION);
    w.u32(seq);
    w.u16(0); // payload length, filled in below
    let payload_start = w.pos;
    write_payload(&mut w, data);
    let payload_len = w.pos - payload_start;
    if w.overflow || w.pos + CRC_LEN > w.buf.len() {
        return Err(EncodeError::BufferTooSmall);
    }
    w.buf[HEADER_LEN - 2..HEADER_LEN].copy_from_slice(&(payload_len as u16).to_le_bytes());
    let crc = crc32(&w.buf[..w.pos]);
    w.put(&crc.to_le_bytes());
    if w.overflow {
        return Err(EncodeError::BufferTooSmall);
    }
    Ok(w.pos)
}

/// Read one record: the data and its sequence number. The slot may be longer than the record
/// (flash sectors are); only the part the length field names is looked at.
pub fn decode(slot: &[u8]) -> Result<(SaveData, u32), DecodeError> {
    if slot.len() < HEADER_LEN + CRC_LEN {
        return Err(DecodeError::TooShort);
    }
    if slot[..4] != MAGIC {
        return Err(DecodeError::BadMagic);
    }
    let payload_len = usize::from(u16::from_le_bytes([slot[10], slot[11]]));
    let total = HEADER_LEN + payload_len + CRC_LEN;
    if total > slot.len() {
        return Err(DecodeError::BadLength);
    }
    let stored_crc = u32::from_le_bytes(slot[total - CRC_LEN..total].try_into().unwrap());
    if crc32(&slot[..total - CRC_LEN]) != stored_crc {
        return Err(DecodeError::BadCrc);
    }
    let version = u16::from_le_bytes([slot[4], slot[5]]);
    let seq = u32::from_le_bytes([slot[6], slot[7], slot[8], slot[9]]);
    let payload = &slot[HEADER_LEN..HEADER_LEN + payload_len];
    // Migration: one reader per version, all producing the current `SaveData`.
    let data = match version {
        1..=FORMAT_VERSION => read_payload(payload, version).ok_or(DecodeError::Invalid)?,
        v if v > FORMAT_VERSION => return Err(DecodeError::NewerVersion(v)),
        v => return Err(DecodeError::OlderVersion(v)),
    };
    Ok((data, seq))
}

/// Whether `a` was written after `b` (sequence numbers may wrap around).
fn is_newer(a: u32, b: u32) -> bool {
    a.wrapping_sub(b) as i32 > 0
}

/// Pick the state to continue with from the slots (any number, two or more; the device uses a
/// ring of sectors).
///
/// The valid record with the highest sequence number wins; a damaged slot is ignored. If a slot
/// holds an intact record of a NEWER format, nothing is loaded ([`LoadError::NewerVersion`]), so
/// the caller can refuse to start and must not write over it.
pub fn load_best(slots: &[&[u8]]) -> Result<Loaded, LoadError> {
    for s in slots {
        if let Err(DecodeError::NewerVersion(v)) = decode(s) {
            return Err(LoadError::NewerVersion(v));
        }
    }
    let mut best: Option<Loaded> = None;
    for (slot, bytes) in slots.iter().enumerate() {
        if let Ok((data, seq)) = decode(bytes) {
            let better = match &best {
                None => true,
                Some(b) => is_newer(seq, b.seq),
            };
            if better {
                best = Some(Loaded { data, seq, slot });
            }
        }
    }
    if let Some(b) = best {
        return Ok(b);
    }
    if slots.iter().all(|s| s.iter().all(|&b| b == 0xFF)) {
        return Err(LoadError::Empty);
    }
    for s in slots {
        if let Err(DecodeError::OlderVersion(v)) = decode(s) {
            return Err(LoadError::OlderVersion(v));
        }
    }
    Err(LoadError::Corrupt)
}

/// Where the next save goes in a ring of `slot_count` slots: the slot after the one that holds
/// the latest good record, with the next sequence number. With nothing loaded (a new game, or no
/// good record at all) it is slot 0 with sequence 1.
pub fn next_write(latest: Option<&Loaded>, slot_count: usize) -> (usize, u32) {
    match latest {
        None => (0, 1),
        Some(l) => ((l.slot + 1) % slot_count.max(1), l.seq.wrapping_add(1)),
    }
}

#[cfg(test)]
mod tests;
