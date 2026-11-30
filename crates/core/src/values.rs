//! Game numbers (`docs/planung/05-spielwerte-phase-1.md`). TP = TamaPoke, the reference.

/// Experience points per level: the level is `1 + xp / XP_PER_LEVEL` (`docs/planung/10-spielwerte-phase-2.md`).
pub const XP_PER_LEVEL: u32 = 100;
/// Time alone gives [`XP_PER_TIME`] point every this many minutes of age after hatching, so a
/// murloc that neither trains nor fights needs about a day per level.
pub const XP_TIME_MINUTES: u32 = 15;
pub const XP_PER_TIME: u32 = 1;
pub const MAX_LEVEL: u8 = 100;

// Specialization (`docs/planung/10-spielwerte-phase-2.md`, section 4).
/// The level at which a murloc may specialize; each care mistake since evolving adds one level.
pub const SPECIALIZATION_LEVEL: u32 = 10;
/// The two attributes of the chosen specialization get this flat bonus on their value.
pub const SPECIALIZATION_BONUS: u16 = 10;
/// Specializations within this many percent of the strongest pair sum are offered as a choice.
pub const SPECIALIZATION_CHOICE_PERCENT: u32 = 10;

// Attributes (`docs/planung/10-spielwerte-phase-2.md`, section 3).
pub const ATTRIBUTE_COUNT: usize = 5;
/// The base every attribute value starts from (our own; TP takes it from a species table).
pub const ATTRIBUTE_BASE: u16 = 10;
/// The potential is rolled in `POTENTIAL_MIN..=POTENTIAL_MAX` (TP `rollIV`: 8 + 0..23, at most 31).
pub const POTENTIAL_MIN: u8 = 8;
pub const POTENTIAL_MAX: u8 = 31;
pub const POTENTIAL_SPAN: u32 = 24;
/// A potential nobody rolled (an egg); TP's default.
pub const POTENTIAL_DEFAULT: u8 = 16;
/// Training cap of an attribute: `TRAINING_CAP_BASE + TRAINING_CAP_SPAN * potential / 31` (TP `trMaxFor`).
pub const TRAINING_CAP_BASE: u32 = 70;
pub const TRAINING_CAP_SPAN: u32 = 30;
/// Stamina trains by itself, one point per this many minutes of age, while the murloc sleeps or
/// every need is at least [`STAMINA_MIN_NEED`] (TP `defTick`).
pub const STAMINA_TRAIN_MINUTES: u32 = 60;
pub const STAMINA_MIN_NEED: u8 = 40;
/// The care bonus of the next roll is the bond divided by this (TP `careBonus`; the streak joins in phase 3).
pub const BOND_PER_BONUS_POINT: u8 = 25;
/// An egg hatches by itself at this age in minutes (TP).
pub const EGG_HATCH_MINUTES: u32 = 3;
pub const EGG_TAPS_TO_HATCH: u8 = 3;

/// Level at which a baby may evolve; each care mistake adds one level (TP `canEvolveNow`). The
/// specialization comes at level 10, so the baby stage ends earlier than in TP (16).
pub const EVOLVE_LEVEL: u32 = 5;
/// Every need must be at least this high to evolve.
pub const EVOLVE_MIN_NEED: u8 = 40;

pub const START_FOOD: u8 = 80;
pub const START_JOY: u8 = 80;
pub const START_ENERGY: u8 = 80;
pub const START_HYGIENE: u8 = 100;

// Awake, per minute.
pub const FOOD_DRAIN: u8 = 2;
pub const ENERGY_DRAIN: u8 = 1;
pub const OVERWEIGHT_LIMIT: u8 = 50;
pub const HYGIENE_DRAIN: u8 = 1;
pub const HYGIENE_DRAIN_PER_POOP: u8 = 4;
pub const JOY_DRAIN: u8 = 1;
pub const JOY_EXTRA_DRAIN: u8 = 2;
/// Joy drains faster while food or hygiene is below this.
pub const JOY_LOW_LIMIT: u8 = 30;

pub const MAX_POOPS: u8 = 3;
/// Percent chance per minute, only while food is above [`POOP_MIN_FOOD`].
pub const POOP_CHANCE_PERCENT: u32 = 15;
pub const POOP_MIN_FOOD: u8 = 40;

/// One weight point is burnt every this many minutes (by age), awake and asleep.
pub const WEIGHT_BURN_EVERY: u32 = 3;

// Asleep, per minute.
pub const SLEEP_ENERGY_GAIN: u8 = 6;
pub const SLEEP_FOOD_FLOOR: u8 = 30;
pub const SLEEP_JOY_FLOOR: u8 = 35;
pub const SLEEP_HYGIENE_FLOOR: u8 = 45;

/// A need at or below this is a care mistake.
pub const MISTAKE_LIMIT: u8 = 10;
/// A mistake counts once per this many minutes.
pub const MISTAKE_COOLDOWN: u8 = 60;
/// Minutes with every need at zero are counted up to this.
pub const NEGLECT_LIMIT: u8 = 60;
/// A murloc is unwell (the stunned look, see `Game::is_sick`) while a need is at the bottom
/// ([`MISTAKE_LIMIT`]) and it has made this many care mistakes, or after this many minutes with
/// every need at zero. Nothing is stored for it: it follows from the needs and the mistakes.
pub const SICK_MISTAKES: u32 = 3;
pub const SICK_NEGLECT_MINUTES: u8 = 30;

// Catching up after the device was off or asleep.
/// Less than this many minutes is left for the next call.
pub const OFFLINE_MIN_MINUTES: u32 = 2;
pub const OFFLINE_MAX_MINUTES: u32 = 14 * 24 * 60;
/// Awake needs do not drop below this while the device was off.
pub const OFFLINE_FLOOR: u8 = 15;
/// One poop per this many offline minutes (awake only).
pub const OFFLINE_POOP_MINUTES: u32 = 240;

/// The night window in local hours: from `NIGHT_START_HOUR` (inclusive) to `NIGHT_END_HOUR`
/// (exclusive). May cross midnight (start above end) or not.
pub const NIGHT_START_HOUR: u8 = 0;
pub const NIGHT_END_HOUR: u8 = 6;
/// The background shows day from this local hour (inclusive) to the next one (exclusive).
pub const DAY_START_HOUR: u8 = 6;
pub const DAY_END_HOUR: u8 = 20;
/// Time zone offsets: steps of 15 minutes from -12 h to +14 h.
pub const TZ_MIN_MINUTES: i16 = -12 * 60;
pub const TZ_MAX_MINUTES: i16 = 14 * 60;
pub const TZ_STEP_MINUTES: i16 = 15;

/// Skin colors a game can have: the six of the retail game. The importer gives each color a fixed
/// number, the same for the baby and the grown-up: blue 0, green 1, orange 2, pink 3, purple 4,
/// white 5 (the grown-up of a pink baby is the game's "purple", the one of a purple baby its
/// "dark purple"). Which ones are on the SD card decides which can hatch (see
/// [`crate::Game::skin_pool`]). Pool bits and saved skins beyond the count are ignored or clamped.
pub const SKIN_COUNT: u8 = 6;
/// Every skin set: the pool of a device that has not looked at the card.
pub const SKIN_POOL_ALL: u8 = (1 << SKIN_COUNT) - 1;
pub const FOOD_KINDS: u8 = 3;

// Actions (TP `feedBerry`, `feedCandy`, `play`, `playResult`, `clean`, `caress`).
pub const FOOD_GAIN: u8 = 25;
pub const FAVORITE_FOOD_GAIN: u8 = 35;
pub const FAVORITE_JOY_GAIN: u8 = 10;
pub const FAVORITE_BOND_GAIN: u8 = 2;
pub const CANDY_FOOD_GAIN: u8 = 10;
pub const CANDY_JOY_GAIN: u8 = 12;
pub const CANDY_WEIGHT_GAIN: u8 = 12;
/// The simple form of playing (no mini game).
pub const PLAY_JOY_GAIN: u8 = 25;
pub const PLAY_ENERGY_COST: u8 = 10;
pub const PLAY_FOOD_COST: u8 = 5;
pub const PLAY_BOND_GAIN: u8 = 2;
/// Training games never drain energy or food below this (the costs are in `actions::training`).
pub const PLAY_GAME_FLOOR: u8 = 5;
pub const CLEAN_BOND_GAIN: u8 = 1;
pub const CARESS_JOY_GAIN: u8 = 5;
pub const CARESS_BOND_GAIN: u8 = 1;

/// Bond points that actions can add per day.
pub const BOND_DAILY_CAP: u8 = 20;
/// Bond for the first care of a new day.
pub const BOND_DAILY_BONUS: u8 = 4;

// Fights (`docs/planung/10-spielwerte-phase-2.md`, section 6; TP `battle.cpp`; the changes and the
// reasons for them are in `docs/planung/11-kampf-balance.md`).
/// The strongest enemy level: the enemies grow with the murloc to the end of the levels.
pub const ENEMY_MAX_LEVEL: u8 = MAX_LEVEL;
/// Every enemy has this potential in each attribute (TP "easy" trainers, `trainers.h`).
pub const ENEMY_POTENTIAL: u8 = 16;
/// The power of the one attack there is (TP has a move table; 60 and not 40 so that a fight lasts
/// four to nine turns on every level: the level factor of the damage grows slower than the values).
pub const BATTLE_MOVE_POWER: u32 = 60;
/// One strike in this many is a critical hit (TP `battle.cpp`), doing double damage.
pub const CRIT_ONE_IN: u32 = 16;
/// The damage is multiplied by `(SPREAD_MIN + 0..SPREAD_SPAN) / SPREAD_DIVISOR` (TP: 217 to 255).
pub const SPREAD_MIN: u32 = 217;
pub const SPREAD_SPAN: u32 = 39;
pub const SPREAD_DIVISOR: u32 = 255;

// Enemies. The training an enemy has "at the usual pace of play" grows with its level; its
// strength then follows the murloc's (`enemies::Enemy::for_game`).
/// Training points of an enemy per level above level 1, in tenths (5 points a level) ...
pub const ENEMY_TRAINING_TENTHS_PER_LEVEL: u32 = 50;
/// ... up to this many (a murloc that plays at the usual pace is at its caps from level 20 on).
pub const ENEMY_TRAINING_MAX: u8 = 75;
/// How far the strength of an enemy follows the murloc's instead of the curve of the level, in
/// percent: 0 = only the curve, 100 = the murloc's own value (weighted mean of strength and
/// stamina). The win rate is a steep function of the strength, so a fixed curve would be
/// hopeless for a murloc that trained a little less and a walkover for one that trained more.
pub const ENEMY_ADAPT_PERCENT: u32 = 80;
/// The kobold, the weak one, only appears up to this level.
pub const KOBOLD_MAX_LEVEL: u8 = 30;
/// One enemy in this many is a champion, with [`CHAMPION_PERCENT`] of the attribute values; a
/// victory over it gives [`CHAMPION_XP_FACTOR`] times the experience. Running away costs nothing.
pub const CHAMPION_ONE_IN: u32 = 6;
pub const CHAMPION_PERCENT: u32 = 103;
pub const CHAMPION_XP_FACTOR: u32 = 2;

// The guard (the Defend choice). The enemy's blow is halved; if the murloc still stands it
// strikes back with this percent of a normal blow, and the guard then has to wait: a Defend in
// the next `GUARD_WAIT_TURNS` turns only halves the blow (no counter, no strike of its own).
pub const GUARD_COUNTER_PERCENT: u32 = 60;
pub const GUARD_WAIT_TURNS: u8 = 2;

// The result of a fight.
/// A fight needs at least this much energy: a defeat costs 20, so the murloc is not sent into a
/// fight it cannot pay for. Our own.
pub const FIGHT_MIN_ENERGY: u8 = 20;
/// Victory: training points `WIN_TRAINING_BASE + 0..WIN_TRAINING_SPAN` (TP "easy"), experience,
/// bond (through the daily cap) and energy. A victory counts as care of the day.
pub const WIN_TRAINING_BASE: u32 = 3;
pub const WIN_TRAINING_SPAN: u32 = 3;
pub const WIN_XP: u32 = 20;
pub const WIN_BOND_GAIN: u8 = 2;
pub const WIN_ENERGY_COST: u8 = 10;
/// Defeat: some experience, 20 energy in all (the victory's 10 and 10 more), hygiene, no bond,
/// no care of the day.
pub const DEFEAT_XP: u32 = 5;
pub const DEFEAT_ENERGY_COST: u8 = 20;
pub const DEFEAT_HYGIENE_COST: u8 = 5;
/// A training game needs at least this much energy to start: the floor of 5 that a game leaves
/// plus 10. With less energy than the game costs above the floor, the result shrinks in the
/// same ratio (`actions::training`).
pub const PLAY_MIN_ENERGY: u8 = 15;
