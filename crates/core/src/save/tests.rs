use super::*;
use crate::game::Catchup;
use crate::rng::Rng;

const T0: u64 = 1_800_000_000;
const PAYLOAD_AT: usize = HEADER_LEN;

struct Fixed(u32);
impl Rng for Fixed {
    fn below(&mut self, n: u32) -> u32 {
        self.0.min(n - 1)
    }
}

fn sample() -> SaveData {
    let mut g = Game::new(T0, Area::Tirisfal);
    g.advance(T0 + 180, Catchup::Live, &mut Fixed(1));
    g.advance(T0 + 180 + 3 * 3600, Catchup::Live, &mut Fixed(99));
    g.feed(1).unwrap();
    g.caress().unwrap();
    g.set_timezone(-330).unwrap();
    g.screen_off = true;
    // every attribute different, so a mix-up of the fields would show
    g.potential = [8, 12, 20, 25, 31];
    g.training = [3, 0, 40, 77, 100];
    g.specialization = Some(crate::specialization::Specialization::Tidehunter);
    g.specialization_declined_level = 12;
    SaveData {
        game: g,
        settings: Settings { language: Language::En, brightness: 90, volume: 35, sound_on: false },
    }
}

fn encoded(d: &SaveData, seq: u32) -> Vec<u8> {
    let mut buf = [0u8; MAX_RECORD_LEN];
    let n = encode(d, seq, &mut buf).unwrap();
    buf[..n].to_vec()
}

/// Change a payload byte (or any byte) and make the CRC right again, so the record is intact but
/// holds a value the game cannot have.
fn reseal(mut rec: Vec<u8>) -> Vec<u8> {
    let n = rec.len();
    let crc = crc32(&rec[..n - CRC_LEN]);
    rec[n - CRC_LEN..].copy_from_slice(&crc.to_le_bytes());
    rec
}

// ---- CRC ----

#[test]
fn crc32_matches_the_standard_check_value() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(crc32(b""), 0);
}

// ---- roundtrip ----

#[test]
fn a_record_reads_back_exactly_with_its_sequence_number() {
    let d = sample();
    let rec = encoded(&d, 42);
    assert!(rec.len() <= MAX_RECORD_LEN);
    let (back, seq) = decode(&rec).unwrap();
    assert_eq!(back, d);
    assert_eq!(seq, 42);
}

#[test]
fn every_stage_origin_area_and_language_survives_the_roundtrip() {
    for stage in [Stage::Egg, Stage::Baby, Stage::Murloc] {
        for origin in [SleepOrigin::None, SleepOrigin::Auto, SleepOrigin::Player] {
            for (i, area) in Area::ALL.iter().enumerate() {
                let mut d = sample();
                d.game.stage = stage;
                d.game.sleep_origin = origin;
                d.game.area = *area;
                d.game.sleeping = i % 2 == 0;
                d.settings.language = if i % 2 == 0 { Language::De } else { Language::En };
                let (back, _) = decode(&encoded(&d, 1)).unwrap();
                assert_eq!(back, d);
            }
        }
    }
}

#[test]
fn extreme_values_survive() {
    let mut d = sample();
    d.game.age_min = u32::MAX;
    d.game.xp = u32::MAX;
    d.game.care_mistakes = u32::MAX;
    d.game.last_unix = u64::MAX;
    d.game.streak = u16::MAX;
    d.game.tz_offset_min = 840;
    d.game.needs = Needs { food: 100, joy: 0, energy: 100, hygiene: 0 };
    let (back, _) = decode(&encoded(&d, u32::MAX)).unwrap();
    assert_eq!(back, d);
}

#[test]
fn a_loaded_game_goes_on_exactly_like_the_original() {
    let d = sample();
    let (back, _) = decode(&encoded(&d, 7)).unwrap();
    let (mut a, mut b) = (d.game, back.game);
    let later = a.last_unix + 5 * 3600;
    let ra = a.advance(later, Catchup::Live, &mut Fixed(99));
    let rb = b.advance(later, Catchup::Live, &mut Fixed(99));
    assert_eq!(ra, rb);
    assert_eq!(a, b);
}

#[test]
fn a_buffer_that_is_too_small_is_refused_without_panicking() {
    let d = sample();
    let len = encoded(&d, 1).len();
    for size in 0..len {
        let mut buf = vec![0u8; size];
        assert_eq!(encode(&d, 1, &mut buf), Err(EncodeError::BufferTooSmall), "size {size}");
    }
    let mut buf = vec![0u8; len];
    assert_eq!(encode(&d, 1, &mut buf), Ok(len));
}

#[test]
fn a_slot_longer_than_the_record_reads_fine() {
    let d = sample();
    let mut slot = vec![0xFFu8; 4096]; // a flash sector, erased
    let rec = encoded(&d, 3);
    slot[..rec.len()].copy_from_slice(&rec);
    assert_eq!(decode(&slot).unwrap().0, d);
}

// ---- damage ----

#[test]
fn every_truncated_record_is_refused() {
    let rec = encoded(&sample(), 1);
    for len in 0..rec.len() {
        assert!(decode(&rec[..len]).is_err(), "length {len}");
    }
}

#[test]
fn every_single_bit_flip_is_detected() {
    let rec = encoded(&sample(), 1);
    for i in 0..rec.len() {
        for bit in 0..8 {
            let mut damaged = rec.clone();
            damaged[i] ^= 1 << bit;
            assert!(decode(&damaged).is_err(), "byte {i} bit {bit}");
        }
    }
}

#[test]
fn an_intact_record_with_impossible_values_is_refused() {
    let base = encoded(&sample(), 1);
    // (payload offset, bad value); the age is bytes 2 to 5, the experience points 6 to 9, the
    // potentials 10 to 14 and the training points 15 to 19
    let cases = [
        (0, 9),   // stage
        (1, 9),   // area
        (10, 7),  // potential below 8
        (11, 32), // potential above 31
        (15, 78), // training above the cap of potential 8 (77)
        (16, 82), // above the cap of potential 12 (81)
        (19, 101), // above the cap of potential 31 (100)
        (20, 101), // food
        (24, 101), // weight
        (25, 4),  // poops
        (26, 2),  // sleeping is a bool
        (27, 7),  // sleep origin
        (29, 3),  // favourite food
        (31, 3),  // egg taps
        (38, 101), // bond
        (60, 9),  // language
        (62, 101), // volume
        (64, 4),  // specialization (0 to 3)
        (65, 101), // level of the put-off
    ];
    for (offset, value) in cases {
        let mut rec = base.clone();
        rec[PAYLOAD_AT + offset] = value;
        assert_eq!(decode(&reseal(rec)), Err(DecodeError::Invalid), "offset {offset}");
    }
    // A time zone that is not a step of 15 minutes.
    let mut rec = base.clone();
    rec[PAYLOAD_AT + 50..PAYLOAD_AT + 52].copy_from_slice(&10i16.to_le_bytes());
    assert_eq!(decode(&reseal(rec)), Err(DecodeError::Invalid));
}

#[test]
fn a_payload_with_missing_or_extra_bytes_is_refused_even_with_a_good_crc() {
    let base = encoded(&sample(), 1);
    // One byte too many: grow the payload and its length field.
    let mut longer = base[..base.len() - CRC_LEN].to_vec();
    longer.push(0);
    let new_len = (longer.len() - HEADER_LEN) as u16;
    longer[HEADER_LEN - 2..HEADER_LEN].copy_from_slice(&new_len.to_le_bytes());
    longer.extend_from_slice(&[0; CRC_LEN]);
    assert_eq!(decode(&reseal(longer)), Err(DecodeError::Invalid));
    // One byte too few.
    let mut shorter = base[..base.len() - CRC_LEN - 1].to_vec();
    let new_len = (shorter.len() - HEADER_LEN) as u16;
    shorter[HEADER_LEN - 2..HEADER_LEN].copy_from_slice(&new_len.to_le_bytes());
    shorter.extend_from_slice(&[0; CRC_LEN]);
    assert_eq!(decode(&reseal(shorter)), Err(DecodeError::Invalid));
}

#[test]
fn garbage_and_erased_flash_are_refused() {
    assert_eq!(decode(&[0xFF; 4096]), Err(DecodeError::BadMagic));
    assert_eq!(decode(&[0; 4096]), Err(DecodeError::BadMagic));
    assert_eq!(decode(&[]), Err(DecodeError::TooShort));
    let mut fake = vec![0u8; 200];
    fake[..4].copy_from_slice(&MAGIC);
    fake[10..12].copy_from_slice(&60000u16.to_le_bytes());
    assert_eq!(decode(&fake), Err(DecodeError::BadLength));
}

// ---- versions ----

#[test]
fn a_newer_version_is_refused_clearly_and_an_older_one_too() {
    let mut rec = encoded(&sample(), 1);
    rec[4..6].copy_from_slice(&(FORMAT_VERSION + 1).to_le_bytes());
    assert_eq!(decode(&reseal(rec)), Err(DecodeError::NewerVersion(FORMAT_VERSION + 1)));
    let mut rec = encoded(&sample(), 1);
    rec[4..6].copy_from_slice(&0u16.to_le_bytes());
    assert_eq!(decode(&reseal(rec)), Err(DecodeError::OlderVersion(0)));
}

/// A record of an older version, made from a current one by cutting out what that version did not
/// have: the specialization (2 bytes at the end) from 4, the potential and training (10 bytes after
/// the experience) from 3 and the experience (4 bytes after the age) from 2.
fn legacy(d: &SaveData, version: u16) -> Vec<u8> {
    let rec = encoded(d, 9);
    let mut payload = rec[HEADER_LEN..rec.len() - CRC_LEN].to_vec();
    if version < 4 {
        payload.truncate(payload.len() - 2);
    }
    if version < 3 {
        payload.drain(10..20);
    }
    if version < 2 {
        payload.drain(6..10);
    }
    let mut out = rec[..HEADER_LEN].to_vec();
    out[4..6].copy_from_slice(&version.to_le_bytes());
    out[HEADER_LEN - 2..HEADER_LEN].copy_from_slice(&(payload.len() as u16).to_le_bytes());
    out.extend_from_slice(&payload);
    out.extend_from_slice(&[0; CRC_LEN]);
    reseal(out)
}

#[test]
fn a_save_of_an_older_version_is_read_and_keeps_what_it_had() {
    let current = sample();
    for version in 1..FORMAT_VERSION {
        let (data, seq) = decode(&legacy(&current, version)).unwrap_or_else(|e| panic!("version {version}: {e:?}"));
        assert_eq!(seq, 9);
        let (g, c) = (&data.game, &current.game);
        assert_eq!((g.stage, g.area, g.age_min, g.needs, g.bond, g.streak, g.tz_offset_min, g.last_unix), (c.stage, c.area, c.age_min, c.needs, c.bond, c.streak, c.tz_offset_min, c.last_unix), "version {version}");
        assert_eq!((g.skin, g.favorite_food, g.care_mistakes, g.screen_off), (c.skin, c.favorite_food, c.care_mistakes, c.screen_off));
        assert_eq!(data.settings, current.settings);
        if version >= 2 {
            assert_eq!(g.xp, c.xp, "version {version} has the experience");
        } else {
            assert_eq!(g.xp, c.age_min / 15, "version 1 had none: the time gives it");
        }
        if version >= 3 {
            assert_eq!((g.potential, g.training), (c.potential, c.training), "version {version}");
        } else {
            assert!(g.potential.iter().all(|p| (POTENTIAL_MIN..=POTENTIAL_MAX).contains(p)), "rolled");
            assert_eq!(g.training, [0; ATTRIBUTE_COUNT]);
            assert_eq!(decode(&legacy(&current, version)).unwrap().0.game.potential, g.potential, "the same record gives the same numbers");
        }
        assert_eq!((g.specialization, g.specialization_declined_level), (None, 0), "no version before 4 had one");
    }
    // version 4 itself keeps its specialization
    assert_eq!(decode(&legacy(&current, 4)).unwrap().0, current);
    // an old record cut short or with extra bytes is damaged, not guessed at
    let mut short = legacy(&current, 2);
    short.truncate(short.len() - 6);
    let payload_len = (short.len() - HEADER_LEN - CRC_LEN) as u16;
    short[HEADER_LEN - 2..HEADER_LEN].copy_from_slice(&payload_len.to_le_bytes());
    assert_eq!(decode(&reseal(short)), Err(DecodeError::Invalid));
}

#[test]
fn a_skin_beyond_the_six_colors_is_clamped_to_the_last_one() {
    let mut rec = encoded(&sample(), 9);
    rec[PAYLOAD_AT + 28] = 7;
    let (data, _) = decode(&reseal(rec)).unwrap();
    assert_eq!(data.game.skin, SKIN_COUNT - 1);
}

#[test]
fn a_newer_record_in_either_slot_stops_loading_so_it_is_never_overwritten() {
    let good = encoded(&sample(), 5);
    let mut newer = encoded(&sample(), 9);
    newer[4..6].copy_from_slice(&7u16.to_le_bytes());
    let newer = reseal(newer);
    assert_eq!(load_best(&[&good, &newer]), Err(LoadError::NewerVersion(7)));
    assert_eq!(load_best(&[&newer, &good]), Err(LoadError::NewerVersion(7)));
}

#[test]
fn an_old_unreadable_version_next_to_a_good_record_does_not_matter() {
    let good = encoded(&sample(), 5);
    let mut old = encoded(&sample(), 4);
    old[4..6].copy_from_slice(&0u16.to_le_bytes());
    let old = reseal(old);
    assert_eq!(load_best(&[&old, &good]).unwrap().slot, 1);
    assert_eq!(load_best(&[&old, &old]), Err(LoadError::OlderVersion(0)));
}

#[test]
fn only_a_never_saved_device_may_start_a_new_game_without_asking() {
    // The version-bump bug: a save of an older version made the device start a new game and
    // overwrite the old save without a word.
    let mut old = encoded(&sample(), 4);
    old[4..6].copy_from_slice(&0u16.to_le_bytes());
    let old = reseal(old);
    let erased = vec![0xFFu8; 4096];
    let err = load_best(&[&old, &erased]).unwrap_err();
    assert_eq!(err, LoadError::OlderVersion(0));
    assert!(err.keeps_old_save());
    assert!(!err.is_newer_version());

    let mut newer = encoded(&sample(), 4);
    newer[4..6].copy_from_slice(&(FORMAT_VERSION + 1).to_le_bytes());
    let err = load_best(&[&reseal(newer), &erased]).unwrap_err();
    assert!(err.keeps_old_save() && err.is_newer_version());

    let mut broken = encoded(&sample(), 4);
    broken[20] ^= 0x10;
    let err = load_best(&[&broken, &erased]).unwrap_err();
    assert_eq!(err, LoadError::Corrupt);
    assert!(err.keeps_old_save() && !err.is_newer_version());

    let err = load_best(&[&erased, &erased]).unwrap_err();
    assert_eq!(err, LoadError::Empty);
    assert!(!err.keeps_old_save());
}

// ---- choosing a slot ----

#[test]
fn two_erased_slots_mean_a_new_game() {
    let erased = vec![0xFFu8; 4096];
    assert_eq!(load_best(&[&erased, &erased]), Err(LoadError::Empty));
}

#[test]
fn slots_without_any_good_record_are_corrupt_not_empty() {
    let erased = vec![0xFFu8; 4096];
    let zeros = vec![0u8; 4096];
    assert_eq!(load_best(&[&zeros, &erased]), Err(LoadError::Corrupt));
    let mut rec = encoded(&sample(), 1);
    rec[20] ^= 0x10;
    assert_eq!(load_best(&[&rec, &erased]), Err(LoadError::Corrupt));
}

#[test]
fn the_record_with_the_higher_sequence_number_wins_in_either_slot() {
    let mut a = sample();
    let mut b = sample();
    a.game.age_min = 100;
    b.game.age_min = 200;
    let (ra, rb) = (encoded(&a, 10), encoded(&b, 11));
    let l = load_best(&[&ra, &rb]).unwrap();
    assert_eq!((l.slot, l.seq, l.data.game.age_min), (1, 11, 200));
    let l = load_best(&[&rb, &ra]).unwrap();
    assert_eq!((l.slot, l.seq, l.data.game.age_min), (0, 11, 200));
}

#[test]
fn a_damaged_newer_slot_falls_back_to_the_older_one() {
    let mut a = sample();
    a.game.age_min = 100;
    let ra = encoded(&a, 10);
    let mut rb = encoded(&sample(), 11);
    let last = rb.len() - 1;
    rb[last] ^= 1;
    let l = load_best(&[&ra, &rb]).unwrap();
    assert_eq!((l.slot, l.data.game.age_min), (0, 100));
}

#[test]
fn the_sequence_number_may_wrap_around() {
    let mut old = sample();
    old.game.age_min = 1;
    let mut new = sample();
    new.game.age_min = 2;
    let (r_old, r_new) = (encoded(&old, u32::MAX), encoded(&new, 0));
    assert_eq!(load_best(&[&r_old, &r_new]).unwrap().data.game.age_min, 2);
    assert_eq!(load_best(&[&r_new, &r_old]).unwrap().data.game.age_min, 2);
}

#[test]
fn the_next_save_goes_to_the_other_slot_with_the_next_number() {
    assert_eq!(next_write(None, 2), (0, 1));
    let d = sample();
    let l0 = Loaded { data: d.clone(), seq: 5, slot: 0 };
    let l1 = Loaded { data: d.clone(), seq: 6, slot: 1 };
    assert_eq!(next_write(Some(&l0), 2), (1, 6));
    assert_eq!(next_write(Some(&l1), 2), (0, 7));
    let wrap = Loaded { data: d, seq: u32::MAX, slot: 1 };
    assert_eq!(next_write(Some(&wrap), 2), (0, 0));
}

// ---- a power loss in the middle of a write never destroys the game ----

/// Two flash sectors; writing erases the target first, then programs the record, so an
/// interrupted write leaves the first `done` bytes of the new record and 0xFF after them.
struct Flash {
    slots: Vec<Vec<u8>>,
}

impl Flash {
    fn new() -> Self {
        Self::ring(2)
    }

    fn ring(n: usize) -> Self {
        Self { slots: vec![vec![0xFF; 256]; n] }
    }
    fn write_partial(&mut self, slot: usize, rec: &[u8], done: usize) {
        self.slots[slot] = vec![0xFF; 256];
        self.slots[slot][..done].copy_from_slice(&rec[..done]);
    }
    fn load(&self) -> Result<Loaded, LoadError> {
        let refs: Vec<&[u8]> = self.slots.iter().map(|s| s.as_slice()).collect();
        load_best(&refs)
    }
}

#[test]
fn a_write_interrupted_at_any_byte_keeps_the_previous_state() {
    let mut flash = Flash::new();
    let mut latest: Option<Loaded> = None;
    for step in 1..=6u32 {
        let mut d = sample();
        d.game.age_min = step * 100;
        let (slot, seq) = next_write(latest.as_ref(), flash.slots.len());
        let rec = encoded(&d, seq);

        // Cut the write at every possible point; the load afterwards is the previous state or,
        // when nothing was there yet, "nothing" -- never garbage and never a half new state.
        for done in 0..rec.len() {
            let mut torn = Flash { slots: flash.slots.clone() };
            torn.write_partial(slot, &rec, done);
            match (&latest, torn.load()) {
                (Some(prev), Ok(l)) => assert_eq!(l.data, prev.data, "step {step} cut at {done}"),
                (None, Err(LoadError::Empty | LoadError::Corrupt)) => {}
                (prev, got) => panic!("step {step} cut at {done}: {prev:?} vs {got:?}"),
            }
        }

        // The write that completes.
        flash.write_partial(slot, &rec, rec.len());
        let l = flash.load().unwrap();
        assert_eq!((l.data.game.age_min, l.seq, l.slot), (step * 100, step, slot));
        latest = Some(l);
    }
}

#[test]
fn a_new_game_can_be_saved_into_empty_flash_and_loaded_back() {
    let mut flash = Flash::new();
    assert_eq!(flash.load(), Err(LoadError::Empty));
    let d = sample();
    let (slot, seq) = next_write(None, 2);
    let rec = encoded(&d, seq);
    flash.write_partial(slot, &rec, rec.len());
    assert_eq!(flash.load().unwrap().data, d);
}

#[test]
fn a_ring_of_sixteen_slots_wears_evenly_and_survives_a_cut_write_at_any_point() {
    let mut flash = Flash::ring(16);
    let mut latest: Option<Loaded> = None;
    let mut writes = [0u32; 16];
    for step in 1..=100u32 {
        let mut d = sample();
        d.game.age_min = step;
        let (slot, seq) = next_write(latest.as_ref(), 16);
        writes[slot] += 1;
        let rec = encoded(&d, seq);
        // cut at a few points, including the very start and one byte short of the end
        for done in [0, 1, rec.len() / 2, rec.len() - 1] {
            // a cut that only leaves out bytes equal to the erased flash (0xFF) is no cut at all
            if rec[done..].iter().all(|&b| b == 0xFF) {
                continue;
            }
            let mut torn = Flash { slots: flash.slots.clone() };
            torn.write_partial(slot, &rec, done);
            match (&latest, torn.load()) {
                (Some(prev), Ok(l)) => assert_eq!(l.data, prev.data, "step {step} cut at {done}"),
                (None, Err(LoadError::Empty | LoadError::Corrupt)) => {}
                (prev, got) => panic!("step {step} cut at {done}: {prev:?} vs {got:?}"),
            }
        }
        flash.write_partial(slot, &rec, rec.len());
        let l = flash.load().unwrap();
        assert_eq!((l.data.game.age_min, l.seq, l.slot), (step, step, slot));
        latest = Some(l);
    }
    // 100 saves over 16 slots: every slot was written 6 or 7 times
    assert!(writes.iter().all(|&w| w == 6 || w == 7), "{writes:?}");
}

#[test]
fn after_a_damaged_slot_the_ring_goes_on_with_the_slot_after_the_good_one() {
    let mut flash = Flash::ring(4);
    let mut latest: Option<Loaded> = None;
    for step in 1..=3u32 {
        let mut d = sample();
        d.game.age_min = step;
        let (slot, seq) = next_write(latest.as_ref(), 4);
        let rec = encoded(&d, seq);
        flash.write_partial(slot, &rec, rec.len());
        latest = flash.load().ok();
    }
    // the newest slot (2) is destroyed: the state of slot 1 is loaded and the next save goes to
    // slot 2 again, with the number after the surviving record
    flash.slots[2][10] ^= 0xFF;
    let l = flash.load().unwrap();
    assert_eq!((l.slot, l.data.game.age_min, l.seq), (1, 2, 2));
    assert_eq!(next_write(Some(&l), 4), (2, 3));
}
