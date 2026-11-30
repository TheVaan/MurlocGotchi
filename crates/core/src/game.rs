//! The state of one murloc and the passing of time.
//!
//! Time comes in as UTC seconds (the RTC chip). [`Game::advance`] works out how many whole minutes
//! have passed since the last call and applies them one by one, either with the live rules
//! (the device is running) or the offline rules (it was off or asleep, see [`Catchup`]).
use crate::attributes::{self, Attribute};
use crate::rng::Rng;
use crate::specialization::{Offer, Specialization};
use crate::values::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Egg,
    Baby,
    Murloc,
}

/// The six starting areas; they only choose the background.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    ElwynnForest,
    DunMorogh,
    Teldrassil,
    Durotar,
    Mulgore,
    Tirisfal,
}

impl Area {
    pub const ALL: [Area; 6] = [
        Area::ElwynnForest,
        Area::DunMorogh,
        Area::Teldrassil,
        Area::Durotar,
        Area::Mulgore,
        Area::Tirisfal,
    ];
}

/// Who put the murloc to sleep (decides who may wake it, used by the night sleep and the actions).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SleepOrigin {
    None,
    /// The night rule (screen off in the night window).
    Auto,
    /// The player, with the light button; stays until the player says otherwise.
    Player,
}

/// The four needs, 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Needs {
    pub food: u8,
    pub joy: u8,
    pub energy: u8,
    pub hygiene: u8,
}

impl Needs {
    pub const START: Needs = Needs {
        food: START_FOOD,
        joy: START_JOY,
        energy: START_ENERGY,
        hygiene: START_HYGIENE,
    };

    pub fn lowest(&self) -> u8 {
        self.food.min(self.joy).min(self.energy).min(self.hygiene)
    }

    pub fn all_zero(&self) -> bool {
        self.food == 0 && self.joy == 0 && self.energy == 0 && self.hygiene == 0
    }
}

/// How the elapsed time is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Catchup {
    /// The device was running: every minute with the full live rules (a need may reach zero).
    Live,
    /// The device was off or in light sleep: needs only fall to a floor, no care mistakes, no
    /// weight burning, at least [`OFFLINE_MIN_MINUTES`] at a time, at most [`OFFLINE_MAX_MINUTES`].
    Offline,
}

/// What happened during one [`Game::advance`], for sounds and messages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Advance {
    /// Whole minutes applied.
    pub minutes: u32,
    pub hatched: bool,
    pub leveled_up: bool,
    /// New care mistakes.
    pub slip_ups: u32,
    /// The clock was behind the last reference; nothing was applied and the reference was reset.
    pub time_went_back: bool,
}

/// The whole state of the game, one murloc. Fields are public so the UI can read them and the
/// save format can store them; change them through the methods, which keep the rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub stage: Stage,
    pub area: Area,
    /// Age in minutes, counted from the egg; also while asleep and offline. It is the clock for
    /// the egg, the weight and the sleep drain; the level comes from [`Game::xp`].
    pub age_min: u32,
    /// Experience points: time gives them very slowly, training and fights give most of them.
    pub xp: u32,
    /// The potential of each attribute (index = [`Attribute::index`]), rolled at hatching:
    /// `POTENTIAL_MIN..=POTENTIAL_MAX`. It sets the training cap.
    pub potential: [u8; ATTRIBUTE_COUNT],
    /// Training points of each attribute, at most [`Game::training_cap`].
    pub training: [u8; ATTRIBUTE_COUNT],
    pub needs: Needs,
    /// 0 to 100; candy adds, playing and time burn it; above [`OVERWEIGHT_LIMIT`] energy drains faster.
    pub weight: u8,
    pub poops: u8,
    pub sleeping: bool,
    pub sleep_origin: SleepOrigin,
    /// Skin colour, rolled at hatching, `0..SKIN_COUNT`.
    pub skin: u8,
    /// The skins that may hatch, one bit each (bit 0 = skin 0). Not saved: the host sets it from
    /// the files on the SD card ([`Game::set_skin_pool`]), so a device with only some colors
    /// installed hatches only those. An empty pool counts as skin 0.
    pub skin_pool: u8,
    /// The skin was rolled already (when the egg was made, see [`Game::choose_skin`]): hatching
    /// keeps it. Not saved; an egg that is loaded counts as chosen.
    pub skin_chosen: bool,
    /// Favourite food, rolled at hatching, `0..FOOD_KINDS`.
    pub favorite_food: u8,
    pub favorite_known: bool,
    pub egg_taps: u8,
    pub care_mistakes: u32,
    pub mistake_cooldown: u8,
    /// Minutes with every need at zero, up to [`NEGLECT_LIMIT`].
    pub neglect_ticks: u8,
    /// 0 to 100, counted now and shown in phase 3.
    pub bond: u8,
    /// Bond points added by actions today (capped).
    pub bond_today: u8,
    /// Days in a row with care, and the best run (counted now, shown in phase 3).
    pub streak: u16,
    pub best_streak: u16,
    /// The day (days since 1970, UTC) of the last care; 0 = never.
    pub last_care_day: u32,
    /// Level at which the evolution was declined; it is offered again at the next level.
    pub evolution_declined_level: u8,
    /// The chosen specialization (from level 10, see [`Game::specialization_offer`]).
    pub specialization: Option<Specialization>,
    /// Level at which the specialization was put off; it is offered again at the next level.
    pub specialization_declined_level: u8,
    /// The screen is off (PWR short press, or the device is off); with the night window this puts
    /// the murloc to sleep.
    pub screen_off: bool,
    /// Local time = UTC + this many minutes, in steps of 15 (see [`crate::time::valid_timezone`]).
    pub tz_offset_min: i16,
    /// The time up to which the minutes have been applied (UTC seconds); 0 = no reference yet.
    pub last_unix: u64,
}

impl Game {
    /// A new game: an egg in `area`, time counted from `now_unix`.
    pub fn new(now_unix: u64, area: Area) -> Self {
        Self {
            stage: Stage::Egg,
            area,
            age_min: 0,
            xp: 0,
            potential: [POTENTIAL_DEFAULT; ATTRIBUTE_COUNT],
            training: [0; ATTRIBUTE_COUNT],
            needs: Needs::START,
            weight: 0,
            poops: 0,
            sleeping: false,
            sleep_origin: SleepOrigin::None,
            skin: 0,
            skin_pool: SKIN_POOL_ALL,
            skin_chosen: false,
            favorite_food: 0,
            favorite_known: false,
            egg_taps: 0,
            care_mistakes: 0,
            mistake_cooldown: 0,
            neglect_ticks: 0,
            bond: 0,
            bond_today: 0,
            streak: 0,
            best_streak: 0,
            last_care_day: 0,
            evolution_declined_level: 0,
            specialization: None,
            specialization_declined_level: 0,
            screen_off: false,
            tz_offset_min: 0,
            last_unix: now_unix,
        }
    }

    /// 1 at hatching, +1 per [`XP_PER_LEVEL`] experience points, at most [`MAX_LEVEL`].
    pub fn level(&self) -> u8 {
        let l = 1 + self.xp / XP_PER_LEVEL;
        l.min(MAX_LEVEL as u32) as u8
    }

    /// The care bonus of the potential roll: the bond over 25 (0 to 4; the streak joins in phase 3).
    pub fn care_bonus(&self) -> u8 {
        self.bond / BOND_PER_BONUS_POINT
    }

    /// The most training points `attribute` can take.
    pub fn training_cap(&self, attribute: Attribute) -> u8 {
        attributes::training_cap(self.potential[attribute.index()])
    }

    /// The value of `attribute` now: base + level + potential * level / 100 + training.
    pub fn attribute_value(&self, attribute: Attribute) -> u16 {
        let i = attribute.index();
        let bonus = match self.specialization {
            Some(s) if s.boosts(attribute) => SPECIALIZATION_BONUS,
            _ => 0,
        };
        attributes::value(self.potential[i], self.level(), self.training[i], bonus)
    }

    /// The hit points of a fight: the value of stamina.
    pub fn max_hp(&self) -> u16 {
        self.attribute_value(Attribute::Stamina)
    }

    /// Add training points to `attribute`, up to its cap. Returns the points that really went in
    /// (0 for an egg or at the cap).
    pub fn add_training(&mut self, attribute: Attribute, points: u8) -> u8 {
        if self.is_egg() {
            return 0;
        }
        let i = attribute.index();
        let room = self.training_cap(attribute).saturating_sub(self.training[i]);
        let gain = points.min(room);
        self.training[i] += gain;
        gain
    }

    /// The passive training of stamina, one point per hour of age (see [`STAMINA_TRAIN_MINUTES`]),
    /// while the murloc sleeps or, awake, has every need at [`STAMINA_MIN_NEED`] or more.
    fn train_stamina_by_rest(&mut self) {
        if self.is_egg() || self.age_min % STAMINA_TRAIN_MINUTES != 0 {
            return;
        }
        if self.sleeping || self.needs.lowest() >= STAMINA_MIN_NEED {
            self.add_training(Attribute::Stamina, 1);
        }
    }

    /// Give experience points. Returns whether the level rose. Nothing for an egg.
    pub fn add_xp(&mut self, points: u32) -> bool {
        if self.is_egg() {
            return false;
        }
        let before = self.level();
        self.xp = self.xp.saturating_add(points);
        self.level() != before
    }

    /// One minute older: the age counts, and after hatching every [`XP_TIME_MINUTES`] minutes of
    /// age the time gives one experience point. Reports a rise of the level.
    fn age_one_minute(&mut self, report: &mut Advance) {
        self.age_min += 1;
        if !self.is_egg() && self.age_min % XP_TIME_MINUTES == 0 && self.add_xp(XP_PER_TIME) {
            report.leveled_up = true;
        }
    }

    pub fn is_egg(&self) -> bool {
        self.stage == Stage::Egg
    }

    /// The murloc is unwell: awake, a need is at the bottom ([`MISTAKE_LIMIT`]) and it has been
    /// neglected before: [`SICK_MISTAKES`] care mistakes, or every need at zero for
    /// [`SICK_NEGLECT_MINUTES`] minutes. Derived from the needs and the mistakes, nothing is
    /// saved: it ends the moment every need is above the limit again (and a sleeping murloc is
    /// never shown as unwell). It only shows (the stunned look of the UI); it takes nothing away.
    pub fn is_sick(&self) -> bool {
        if self.is_egg() || self.sleeping {
            return false;
        }
        self.needs.lowest() <= MISTAKE_LIMIT && (self.care_mistakes >= SICK_MISTAKES || self.neglect_ticks >= SICK_NEGLECT_MINUTES)
    }

    /// The baby may evolve now: old enough (a level more per care mistake), every need at 40 or
    /// more, awake.
    pub fn can_evolve(&self) -> bool {
        self.stage == Stage::Baby
            && !self.sleeping
            && u32::from(self.level()) >= EVOLVE_LEVEL + self.care_mistakes
            && self.needs.lowest() >= EVOLVE_MIN_NEED
    }

    /// Whether the "evolve" button is shown: possible, and not declined at this level.
    pub fn evolution_offered(&self) -> bool {
        self.can_evolve() && self.level() > self.evolution_declined_level
    }

    /// Evolve (a tap by the player, never automatic). False if it is not possible now.
    pub fn evolve(&mut self) -> bool {
        if !self.can_evolve() {
            return false;
        }
        self.stage = Stage::Murloc;
        // a new stage, a clean slate: the mistakes now count for the specialization
        self.care_mistakes = 0;
        true
    }

    /// The murloc may specialize now: a murloc, not specialized, awake, old enough (a level more
    /// per care mistake since evolving) and every need at 40 or more.
    pub fn can_specialize(&self) -> bool {
        self.stage == Stage::Murloc
            && self.specialization.is_none()
            && !self.sleeping
            && u32::from(self.level()) >= SPECIALIZATION_LEVEL + self.care_mistakes
            && self.needs.lowest() >= EVOLVE_MIN_NEED
    }

    /// The specializations offered now, strongest pair first: those within
    /// [`SPECIALIZATION_CHOICE_PERCENT`] percent of the best pair sum. `None` when it is not time,
    /// or when the player put it off at this level ("later").
    pub fn specialization_offer(&self) -> Option<Offer> {
        if !self.can_specialize() || self.level() <= self.specialization_declined_level {
            return None;
        }
        let sum = |s: Specialization| {
            let (a, b) = s.pair();
            u32::from(self.attribute_value(a)) + u32::from(self.attribute_value(b))
        };
        let mut ranked = Specialization::ALL;
        // strongest first; equal sums keep the order of the list (the index breaks the tie)
        ranked.sort_unstable_by_key(|&s| (core::cmp::Reverse(sum(s)), s.index()));
        let best = sum(ranked[0]);
        let mut choices = [None; 3];
        for (slot, s) in choices.iter_mut().zip(ranked) {
            if sum(s) * 100 >= best * (100 - SPECIALIZATION_CHOICE_PERCENT) {
                *slot = Some(s);
            }
        }
        Some(Offer::new(choices))
    }

    /// Choose a specialization (a tap by the player). False if it is not offered now.
    pub fn specialize(&mut self, choice: Specialization) -> bool {
        match self.specialization_offer() {
            Some(offer) if offer.contains(choice) => {
                self.specialization = Some(choice);
                true
            }
            _ => false,
        }
    }

    /// "Later": the offer comes back at the next level.
    pub fn decline_specialization(&mut self) {
        self.specialization_declined_level = self.level();
    }

    /// "Keep form": the offer comes back at the next level.
    pub fn decline_evolution(&mut self) {
        self.evolution_declined_level = self.level();
    }

    /// Tell the game which skins are available (one bit each); it takes effect at the next hatching.
    pub fn set_skin_pool(&mut self, pool: u8) {
        self.skin_pool = pool;
    }

    /// Roll the skin now, from the pool, instead of at hatching. The device does this when the egg
    /// is made, so it knows which pictures the baby needs and can load them while the egg is
    /// being tapped (the sprites of a real creature are big).
    pub fn choose_skin<R: Rng + ?Sized>(&mut self, rng: &mut R) {
        self.skin = self.roll_skin(rng);
        self.skin_chosen = true;
    }

    /// One of the skins in the pool, evenly; skin 0 when the pool is empty.
    fn roll_skin<R: Rng + ?Sized>(&self, rng: &mut R) -> u8 {
        let allowed = |i: u8| i < SKIN_COUNT && self.skin_pool & (1 << i) != 0;
        let count = (0..SKIN_COUNT).filter(|&i| allowed(i)).count() as u32;
        if count == 0 {
            return 0;
        }
        let nth = rng.below(count) as usize;
        (0..SKIN_COUNT).filter(|&i| allowed(i)).nth(nth).unwrap_or(0)
    }

    /// Hatch: the egg becomes a baby; skin and favourite food are rolled, needs stay as they are.
    pub(crate) fn hatch<R: Rng + ?Sized>(&mut self, rng: &mut R) {
        self.stage = Stage::Baby;
        self.egg_taps = 0;
        if !self.skin_chosen {
            self.skin = self.roll_skin(rng);
        }
        self.favorite_food = rng.below(u32::from(FOOD_KINDS)) as u8;
        self.favorite_known = false;
        // the potential is rolled before the bond starts over, so a well loved last one counts
        let bonus = self.care_bonus();
        for p in &mut self.potential {
            *p = attributes::roll_potential(rng, bonus);
        }
        self.training = [0; ATTRIBUTE_COUNT];
        self.bond = 0;
        self.bond_today = 0;
        self.sleeping = false;
        self.sleep_origin = SleepOrigin::None;
    }

    /// Take `now_unix` as the new time reference without applying any time (the clock was set).
    pub fn set_time_reference(&mut self, now_unix: u64) {
        self.last_unix = now_unix;
    }

    /// Apply the time that has passed since the last call, up to `now_unix` (UTC seconds).
    pub fn advance<R: Rng + ?Sized>(&mut self, now_unix: u64, mode: Catchup, rng: &mut R) -> Advance {
        let mut report = Advance::default();
        if self.last_unix == 0 {
            // No reference yet (clock was not set when the game was made): start counting now.
            self.last_unix = now_unix;
            return report;
        }
        if now_unix < self.last_unix {
            // The clock jumped back (clock set, battery fault): nothing to apply, restart from here.
            self.last_unix = now_unix;
            report.time_went_back = true;
            return report;
        }
        let mut minutes = ((now_unix - self.last_unix) / 60).min(u64::from(u32::MAX)) as u32;
        match mode {
            Catchup::Live => {
                minutes = minutes.min(OFFLINE_MAX_MINUTES);
                self.last_unix = if minutes == OFFLINE_MAX_MINUTES { now_unix } else { self.last_unix + u64::from(minutes) * 60 };
                let end = self.last_unix;
                for i in 0..minutes {
                    let t = end - u64::from(minutes - 1 - i) * 60;
                    self.tick_minute(t, rng, &mut report);
                }
            }
            Catchup::Offline => {
                if minutes < OFFLINE_MIN_MINUTES {
                    // Too little to bother; the minutes stay counted for the next call.
                    return report;
                }
                minutes = minutes.min(OFFLINE_MAX_MINUTES);
                self.last_unix = now_unix;
                self.offline_minutes(now_unix, minutes, rng, &mut report);
            }
        }
        report.minutes = minutes;
        report
    }

    /// One minute with the live rules (TP `tick`).
    fn tick_minute<R: Rng + ?Sized>(&mut self, minute_unix: u64, rng: &mut R, report: &mut Advance) {
        self.age_one_minute(report);

        if self.is_egg() {
            if self.age_min >= EGG_HATCH_MINUTES {
                self.hatch(rng);
                report.hatched = true;
            }
            return;
        }

        self.apply_auto_sleep(minute_unix);

        let n = &mut self.needs;
        if self.sleeping {
            // Rest: energy comes back, the others fall slowly to a floor. No poop, no mistakes.
            n.energy = (n.energy + SLEEP_ENERGY_GAIN).min(100);
            if self.weight > 0 && self.age_min % WEIGHT_BURN_EVERY == 0 {
                self.weight -= 1;
            }
            self.sleep_drain();
            self.train_stamina_by_rest();
            return;
        }

        n.food = n.food.saturating_sub(FOOD_DRAIN);
        n.energy = n.energy.saturating_sub(ENERGY_DRAIN);
        if n.food > POOP_MIN_FOOD
            && self.poops < MAX_POOPS
            && rng.below(100) < POOP_CHANCE_PERCENT
        {
            self.poops += 1;
        }
        n.hygiene = n.hygiene.saturating_sub(HYGIENE_DRAIN + HYGIENE_DRAIN_PER_POOP * self.poops);
        if self.weight > OVERWEIGHT_LIMIT {
            n.energy = n.energy.saturating_sub(ENERGY_DRAIN);
        }
        if self.weight > 0 && self.age_min % WEIGHT_BURN_EVERY == 0 {
            self.weight -= 1;
        }
        let mut joy_drain = JOY_DRAIN;
        if n.food < JOY_LOW_LIMIT {
            joy_drain += JOY_EXTRA_DRAIN;
        }
        if n.hygiene < JOY_LOW_LIMIT {
            joy_drain += JOY_EXTRA_DRAIN;
        }
        n.joy = n.joy.saturating_sub(joy_drain);

        // A need at the bottom is a care mistake, counted once per cooldown; it cools the bond.
        self.mistake_cooldown = self.mistake_cooldown.saturating_sub(1);
        if self.needs.lowest() <= MISTAKE_LIMIT && self.mistake_cooldown == 0 {
            self.care_mistakes += 1;
            self.mistake_cooldown = MISTAKE_COOLDOWN;
            if self.bond > 1 {
                self.bond -= 1;
            }
            report.slip_ups += 1;
        }

        if self.needs.all_zero() {
            self.neglect_ticks = (self.neglect_ticks + 1).min(NEGLECT_LIMIT);
        } else {
            self.neglect_ticks = 0;
        }
        self.train_stamina_by_rest();
    }

    /// The slow drain while asleep: every 2nd minute food and joy, every 3rd hygiene, to floors.
    fn sleep_drain(&mut self) {
        if self.age_min % 2 == 0 {
            self.needs.food = drop_to(self.needs.food, 1, SLEEP_FOOD_FLOOR);
            self.needs.joy = drop_to(self.needs.joy, 1, SLEEP_JOY_FLOOR);
        }
        if self.age_min % 3 == 0 {
            self.needs.hygiene = drop_to(self.needs.hygiene, 1, SLEEP_HYGIENE_FLOOR);
        }
    }

    /// The minutes while the device was off (TP `syncClock`): gentle, with a floor, no mistakes.
    fn offline_minutes<R: Rng + ?Sized>(&mut self, end_unix: u64, minutes: u32, rng: &mut R, report: &mut Advance) {
        let mut awake_minutes = 0u32;
        for i in 0..minutes {
            self.age_one_minute(report);
            if self.is_egg() {
                if self.age_min >= EGG_HATCH_MINUTES {
                    self.hatch(rng);
                    report.hatched = true;
                }
                continue;
            }
            if self.screen_off {
                // Asleep in light sleep or switched off with the screen off: the night rule
                // still puts it to bed at midnight, as it would have live.
                self.apply_auto_sleep(end_unix - u64::from(minutes - 1 - i) * 60);
            }
            if self.sleeping {
                self.needs.energy = (self.needs.energy + SLEEP_ENERGY_GAIN).min(100);
                self.sleep_drain();
                self.train_stamina_by_rest();
                continue;
            }
            awake_minutes += 1;
            let n = &mut self.needs;
            n.food = drop_to(n.food, FOOD_DRAIN, OFFLINE_FLOOR);
            n.energy = drop_to(n.energy, ENERGY_DRAIN, OFFLINE_FLOOR);
            n.hygiene = drop_to(n.hygiene, HYGIENE_DRAIN, OFFLINE_FLOOR);
            n.joy = drop_to(n.joy, JOY_DRAIN, OFFLINE_FLOOR);
            self.train_stamina_by_rest();
        }
        // Evolution is not applied offline: it waits for the player. Poop appears in awake minutes.
        if !self.is_egg() {
            let add = (awake_minutes / OFFLINE_POOP_MINUTES).min(u32::from(MAX_POOPS)) as u8;
            self.poops = (self.poops + add).min(MAX_POOPS);
        }
    }
}

/// Lower `v` by `d`, but never below `floor`; a value already at or below the floor is kept.
fn drop_to(v: u8, d: u8, floor: u8) -> u8 {
    if v <= floor {
        v
    } else if v - floor > d {
        v - d
    } else {
        floor
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
impl Game {
    /// For a test: try a specialization that is not in the offer.
    pub(crate) fn specialize_unoffered_for_test(&mut self) -> bool {
        // sleeping makes every offer vanish, so any choice is outside the offer
        let was = core::mem::replace(&mut self.sleeping, true);
        let ok = self.specialize(Specialization::Oracle);
        self.sleeping = was;
        ok
    }
}
