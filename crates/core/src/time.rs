//! Local time from UTC seconds and the time zone setting, and the day/night windows.
use crate::values::*;

/// A time zone offset is valid in steps of 15 minutes from -12 h to +14 h.
pub fn valid_timezone(offset_min: i16) -> bool {
    (TZ_MIN_MINUTES..=TZ_MAX_MINUTES).contains(&offset_min) && offset_min % TZ_STEP_MINUTES == 0
}

/// Minutes since local midnight (0..1440) for a UTC time and an offset.
pub fn local_minute_of_day(unix: u64, offset_min: i16) -> u32 {
    let local = unix as i64 + i64::from(offset_min) * 60;
    (local.rem_euclid(86_400) / 60) as u32
}

/// The local hour, 0 to 23.
pub fn local_hour(unix: u64, offset_min: i16) -> u8 {
    (local_minute_of_day(unix, offset_min) / 60) as u8
}

/// Whether `hour` lies in the window `[start, end)`; a window with start above end crosses
/// midnight, and start equal to end is an empty window.
pub fn hour_in_window(hour: u8, start: u8, end: u8) -> bool {
    if start < end {
        hour >= start && hour < end
    } else if start > end {
        hour >= start || hour < end
    } else {
        false
    }
}

/// Night by the clock: the window in which a murloc with the screen off goes to sleep.
/// With no clock (`unix` = 0) there is no night.
pub fn is_night(unix: u64, offset_min: i16) -> bool {
    unix != 0 && hour_in_window(local_hour(unix, offset_min), NIGHT_START_HOUR, NIGHT_END_HOUR)
}

/// Whether the area background shows day (06:00 to 20:00 local) rather than night.
pub fn is_daytime(unix: u64, offset_min: i16) -> bool {
    hour_in_window(local_hour(unix, offset_min), DAY_START_HOUR, DAY_END_HOUR)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A UTC midnight.
    const MIDNIGHT: u64 = 20_000 * 86_400;

    fn at(hour: u64, minute: u64) -> u64 {
        MIDNIGHT + hour * 3600 + minute * 60
    }

    #[test]
    fn local_hour_follows_the_offset_across_midnight() {
        assert_eq!(local_hour(at(22, 30), 0), 22);
        assert_eq!(local_hour(at(22, 30), 120), 0); // +2 h
        assert_eq!(local_hour(at(1, 0), -120), 23); // -2 h wraps to the day before
        assert_eq!(local_hour(at(12, 0), 14 * 60), 2);
        assert_eq!(local_hour(at(12, 0), -12 * 60), 0);
    }

    #[test]
    fn quarter_hour_offsets_move_the_minutes() {
        assert_eq!(local_minute_of_day(at(10, 0), 330), 15 * 60 + 30); // +5:30
        assert_eq!(local_minute_of_day(at(10, 0), 345), 15 * 60 + 45); // +5:45
        assert_eq!(local_minute_of_day(at(0, 0), -15), 23 * 60 + 45);
    }

    #[test]
    fn the_night_window_is_midnight_to_six() {
        assert!(is_night(at(0, 0), 0));
        assert!(is_night(at(5, 59), 0));
        assert!(!is_night(at(6, 0), 0));
        assert!(!is_night(at(12, 0), 0));
        assert!(!is_night(at(23, 59), 0));
    }

    #[test]
    fn the_night_follows_the_time_zone() {
        // 22:30 UTC is 00:30 in UTC+2: night there, not at UTC.
        assert!(is_night(at(22, 30), 120));
        assert!(!is_night(at(22, 30), 0));
        // 05:30 UTC is 23:30 the evening before in UTC-6: not night.
        assert!(!is_night(at(5, 30), -360));
    }

    #[test]
    fn there_is_no_night_without_a_clock() {
        assert!(!is_night(0, 0));
    }

    #[test]
    fn windows_work_with_and_without_a_midnight_crossing() {
        // Plain window (00-06): the case that once put everything to sleep when it was written
        // as "hour >= start || hour < end".
        assert!(hour_in_window(3, 0, 6));
        assert!(!hour_in_window(12, 0, 6));
        // Crossing midnight (22-06).
        assert!(hour_in_window(23, 22, 6));
        assert!(hour_in_window(2, 22, 6));
        assert!(!hour_in_window(12, 22, 6));
        assert!(!hour_in_window(6, 22, 6));
        // Empty window.
        assert!(!hour_in_window(0, 5, 5));
    }

    #[test]
    fn the_background_is_day_from_6_to_20() {
        assert!(!is_daytime(at(5, 59), 0));
        assert!(is_daytime(at(6, 0), 0));
        assert!(is_daytime(at(19, 59), 0));
        assert!(!is_daytime(at(20, 0), 0));
        assert!(!is_daytime(at(3, 0), 0));
    }

    #[test]
    fn only_steps_of_15_minutes_between_minus_12_and_plus_14_hours_are_valid() {
        assert!(valid_timezone(0));
        assert!(valid_timezone(60));
        assert!(valid_timezone(345));
        assert!(valid_timezone(-720));
        assert!(valid_timezone(840));
        assert!(!valid_timezone(-735));
        assert!(!valid_timezone(855));
        assert!(!valid_timezone(10));
        assert!(!valid_timezone(i16::MIN));
    }
}
