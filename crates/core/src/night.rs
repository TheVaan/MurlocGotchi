//! The night sleep, the time zone and the area setting.
//!
//! Rule (TamaPoke): the murloc goes to sleep when the screen is off AND it is night. Nothing wakes
//! it at 06:00; it wakes when the screen comes back on, and only if the night rule put it to
//! sleep. A murloc sent to bed (or woken) with the light button keeps what the player chose until
//! the night is over.
use crate::game::{Area, Game, SleepOrigin};
use crate::time;

/// The time zone offset is not in steps of 15 minutes between -12 h and +14 h.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTimezone;

impl Game {
    /// The night rule for the time `now_unix`. Called every minute by the time keeping.
    pub(crate) fn apply_auto_sleep(&mut self, now_unix: u64) {
        if self.is_egg() {
            return;
        }
        let night = time::is_night(now_unix, self.tz_offset_min);
        if self.screen_off && night && !self.sleeping && self.sleep_origin != SleepOrigin::Player {
            self.sleeping = true;
            self.sleep_origin = SleepOrigin::Auto;
        }
        // A new day: the choice of the player no longer overrules the night rule.
        if !night && self.sleep_origin == SleepOrigin::Player {
            self.sleep_origin = SleepOrigin::None;
        }
    }

    /// The screen went off (`true`) or on (`false`). Turning it on wakes a murloc that only the
    /// night rule had put to sleep; turning it off at night puts it to sleep right away.
    pub fn set_screen_off(&mut self, off: bool) {
        self.screen_off = off;
        if !off && self.sleeping && self.sleep_origin == SleepOrigin::Auto {
            self.sleeping = false;
            self.sleep_origin = SleepOrigin::None;
        }
        self.apply_auto_sleep(self.last_unix);
    }

    /// Set the time zone (minutes east of UTC, steps of 15 from -12 h to +14 h).
    pub fn set_timezone(&mut self, offset_min: i16) -> Result<(), InvalidTimezone> {
        if !time::valid_timezone(offset_min) {
            return Err(InvalidTimezone);
        }
        self.tz_offset_min = offset_min;
        Ok(())
    }

    /// Change the area; it only changes the background.
    pub fn set_area(&mut self, area: Area) {
        self.area = area;
    }

    /// Local hour for the current time.
    pub fn local_hour(&self, now_unix: u64) -> u8 {
        time::local_hour(now_unix, self.tz_offset_min)
    }

    /// Whether the background shows night: at night by the clock (20:00 to 06:00 local) or
    /// whenever the murloc sleeps.
    pub fn background_is_night(&self, now_unix: u64) -> bool {
        self.sleeping || !time::is_daytime(now_unix, self.tz_offset_min)
    }
}

impl Area {
    /// Position in [`Area::ALL`] (also the number stored in the save).
    pub fn index(self) -> u8 {
        Area::ALL.iter().position(|a| *a == self).unwrap_or(0) as u8
    }

    pub fn from_index(i: u8) -> Option<Area> {
        Area::ALL.get(usize::from(i)).copied()
    }
}

#[cfg(test)]
mod tests;
