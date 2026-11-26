//! PCF85063 RTC (I2C 0x51).
use embedded_hal::i2c::I2c;

pub const ADDR: u8 = 0x51;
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
    fn bcd() {
        assert_eq!(bin_to_bcd(59), 0x59);
        assert_eq!(bcd_to_bin(0x23), 23);
    }
}
