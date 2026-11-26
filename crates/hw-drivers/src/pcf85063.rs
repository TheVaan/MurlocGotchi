//! PCF85063 RTC (I2C 0x51).
use embedded_hal::i2c::I2c;

pub const ADDR: u8 = 0x51;
const REG_RAM_BYTE: u8 = 0x03;
const REG_SECONDS: u8 = 0x04;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    /// Full year, 2000..=2099.
    pub year: u16,
    pub month: u8,
    pub day: u8,
    /// 0 = Sunday.
    pub weekday: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl DateTime {
    /// True if every field is inside its calendar range (year 2000..=2099). A freshly powered
    /// RTC or a read glitch usually fails this.
    pub fn is_plausible(&self) -> bool {
        (2000..=2099).contains(&self.year)
            && (1..=12).contains(&self.month)
            && (1..=days_in_month(self.year, self.month)).contains(&self.day)
            && self.weekday < 7
            && self.hour < 24
            && self.minute < 60
            && self.second < 60
    }

    /// Seconds since 1970-01-01 00:00:00 (no leap seconds, no time zone handling).
    pub fn to_unix(&self) -> u64 {
        let days = days_from_civil(self.year as i64, self.month as i64, self.day as i64);
        (days * 86_400
            + self.hour as i64 * 3_600
            + self.minute as i64 * 60
            + self.second as i64)
            .max(0) as u64
    }

    /// Inverse of [`DateTime::to_unix`] (valid for 1970..=2099). Weekday: 0 = Sunday.
    pub fn from_unix(secs: u64) -> DateTime {
        let days = (secs / 86_400) as i64;
        let rem = (secs % 86_400) as u32;
        let (year, month, day) = civil_from_days(days);
        DateTime {
            year: year as u16,
            month: month as u8,
            day: day as u8,
            // 1970-01-01 was a Thursday (4).
            weekday: ((days + 4).rem_euclid(7)) as u8,
            hour: (rem / 3_600) as u8,
            minute: (rem % 3_600 / 60) as u8,
            second: (rem % 60) as u8,
        }
    }

    /// This time moved by `delta` seconds (negative = earlier), clamped at the Unix epoch.
    pub fn shifted(&self, delta: i64) -> DateTime {
        DateTime::from_unix((self.to_unix() as i64 + delta).max(0) as u64)
    }
}

fn is_leap(year: u16) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days since 1970-01-01 for a proleptic Gregorian date (H. Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y, m, d)
}

pub fn bcd_to_bin(v: u8) -> u8 {
    (v >> 4) * 10 + (v & 0x0F)
}
pub fn bin_to_bcd(v: u8) -> u8 {
    (v / 10) << 4 | (v % 10)
}

pub fn decode(raw: &[u8; 7]) -> DateTime {
    DateTime {
        second: bcd_to_bin(raw[0] & 0x7F),
        minute: bcd_to_bin(raw[1] & 0x7F),
        hour: bcd_to_bin(raw[2] & 0x3F),
        day: bcd_to_bin(raw[3] & 0x3F),
        weekday: raw[4] & 0x07,
        month: bcd_to_bin(raw[5] & 0x1F),
        year: 2000 + bcd_to_bin(raw[6]) as u16,
    }
}

pub fn encode(dt: &DateTime) -> [u8; 7] {
    [
        bin_to_bcd(dt.second),
        bin_to_bcd(dt.minute),
        bin_to_bcd(dt.hour),
        bin_to_bcd(dt.day),
        dt.weekday & 7,
        bin_to_bcd(dt.month),
        bin_to_bcd((dt.year.saturating_sub(2000) % 100) as u8),
    ]
}

pub struct Pcf85063<I2C> {
    i2c: I2C,
}

impl<I2C: I2c> Pcf85063<I2C> {
    pub fn new(i2c: I2C) -> Self {
        Self { i2c }
    }

    /// The chip's one byte of general-purpose RAM (register 0x03). It keeps its value as long as
    /// the chip is powered, so it shows whether the RTC supply survived a power-off.
    pub fn read_ram_byte(&mut self) -> Result<u8, I2C::Error> {
        let mut b = [0];
        self.i2c.write_read(ADDR, &[REG_RAM_BYTE], &mut b)?;
        Ok(b[0])
    }

    pub fn write_ram_byte(&mut self, value: u8) -> Result<(), I2C::Error> {
        self.i2c.write(ADDR, &[REG_RAM_BYTE, value])
    }

    /// Returns `None` if the oscillator-stop flag is set (time invalid).
    pub fn read(&mut self) -> Result<Option<DateTime>, I2C::Error> {
        let mut raw = [0u8; 7];
        self.i2c.write_read(ADDR, &[REG_SECONDS], &mut raw)?;
        if raw[0] & 0x80 != 0 {
            return Ok(None);
        }
        Ok(Some(decode(&raw)))
    }

    /// Writing seconds with bit7 = 0 clears the oscillator-stop flag.
    pub fn set(&mut self, dt: &DateTime) -> Result<(), I2C::Error> {
        let r = encode(dt);
        let buf = [REG_SECONDS, r[0], r[1], r[2], r[3], r[4], r[5], r[6]];
        self.i2c.write(ADDR, &buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let dt = DateTime { year: 2026, month: 11, day: 26, weekday: 4, hour: 13, minute: 7, second: 59 };
        assert_eq!(decode(&encode(&dt)), dt);
    }

    #[test]
    fn unix_conversion_known_values() {
        let epoch = DateTime::from_unix(0);
        assert_eq!(
            epoch,
            DateTime { year: 1970, month: 1, day: 1, weekday: 4, hour: 0, minute: 0, second: 0 }
        );
        // 2026-11-26 was a Thursday.
        let d = DateTime { year: 2026, month: 11, day: 26, weekday: 4, hour: 0, minute: 0, second: 0 };
        assert_eq!(d.to_unix(), 1_795_651_200);
        assert_eq!(DateTime::from_unix(1_795_651_200), d);
        // Leap day.
        let leap = DateTime { year: 2024, month: 2, day: 29, weekday: 4, hour: 23, minute: 59, second: 59 };
        assert_eq!(DateTime::from_unix(leap.to_unix()), leap);
    }

    #[test]
    fn unix_roundtrip_over_many_days() {
        // Every ~13 hours for 80 years: conversion and weekday never disagree.
        let mut t = 946_684_800u64; // 2000-01-01
        while t < 4_102_444_800 {
            let dt = DateTime::from_unix(t);
            assert!(dt.is_plausible(), "{dt:?}");
            assert_eq!(dt.to_unix(), t);
            t += 47_017;
        }
    }

    #[test]
    fn shifted_crosses_boundaries() {
        let d = DateTime { year: 2026, month: 12, day: 31, weekday: 4, hour: 23, minute: 59, second: 30 };
        let n = d.shifted(60);
        assert_eq!((n.year, n.month, n.day, n.hour, n.minute, n.second), (2027, 1, 1, 0, 0, 30));
        assert_eq!(n.weekday, 5);
        assert_eq!(n.shifted(-60), d);
    }

    #[test]
    fn plausibility_rejects_garbage() {
        let ok = DateTime { year: 2026, month: 2, day: 28, weekday: 6, hour: 12, minute: 0, second: 0 };
        assert!(ok.is_plausible());
        assert!(!DateTime { day: 29, ..ok }.is_plausible()); // 2026 is not a leap year
        assert!(!DateTime { month: 13, ..ok }.is_plausible());
        assert!(!DateTime { hour: 24, ..ok }.is_plausible());
        assert!(!DateTime { year: 1999, ..ok }.is_plausible());
    }

    #[test]
    fn ram_byte_roundtrip_uses_register_3() {
        use embedded_hal_mock::eh1::i2c::{Mock, Transaction as T};
        let exp = [
            T::write(ADDR, vec![0x03, 0xA5]),
            T::write_read(ADDR, vec![0x03], vec![0xA5]),
        ];
        let mut i2c = Mock::new(&exp);
        let mut rtc = Pcf85063::new(i2c.clone());
        rtc.write_ram_byte(0xA5).unwrap();
        assert_eq!(rtc.read_ram_byte().unwrap(), 0xA5);
        i2c.done();
    }

    #[test]
    fn bcd() {
        assert_eq!(bin_to_bcd(59), 0x59);
        assert_eq!(bcd_to_bin(0x23), 23);
    }
}
