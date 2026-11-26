//! CST9217 touch controller (I2C 0x5A) report parsing and coordinate mapping.
//!
//! Read protocol (SensorLib): write 16-bit register 0xD000, read 10 bytes, then
//! acknowledge by writing 0xAB to 0xD000. Read ONLY after INT (GPIO 11) fired.
use embedded_hal::i2c::I2c;

pub const ADDR: u8 = 0x5A;
pub const WIDTH: u16 = 466;
pub const HEIGHT: u16 = 466;
const REG_DATA: [u8; 2] = [0xD0, 0x00];
const ACK_MARK: u8 = 0xAB;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub x: u16,
    pub y: u16,
}

/// Parse a 10-byte report. Returns the first finger, already mirrored in X and Y
/// (the panel is mounted rotated by 180 degrees).
pub fn parse(report: &[u8; 10]) -> Option<Point> {
    if report[6] != ACK_MARK {
        return None;
    }
    let count = report[5] & 0x7F;
    if count == 0 || count > 5 {
        return None;
    }
    if report[0] & 0x0F != 0x06 {
        return None; // not "pressed"
    }
    let x = ((report[1] as u16) << 4) | (report[3] as u16 >> 4);
    let y = ((report[2] as u16) << 4) | (report[3] as u16 & 0x0F);
    if x >= WIDTH || y >= HEIGHT {
        return None;
    }
    Some(Point { x: WIDTH - 1 - x, y: HEIGHT - 1 - y })
}

pub struct Cst9217<I2C> {
    i2c: I2C,
}

impl<I2C: I2c> Cst9217<I2C> {
    pub fn new(i2c: I2C) -> Self {
        Self { i2c }
    }

    /// Call when INT is low. Returns the current touch point, if any.
    pub fn read_point(&mut self) -> Result<Option<Point>, I2C::Error> {
        let mut buf = [0u8; 10];
        self.i2c.write_read(ADDR, &REG_DATA, &mut buf)?;
        self.i2c.write(ADDR, &[REG_DATA[0], REG_DATA[1], ACK_MARK])?;
        Ok(parse(&buf))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(x: u16, y: u16) -> [u8; 10] {
        [0x06, (x >> 4) as u8, (y >> 4) as u8, ((x & 0xF) << 4 | (y & 0xF)) as u8, 0, 1, ACK_MARK, 0, 0, 0]
    }

    #[test]
    fn mirrors_both_axes() {
        assert_eq!(parse(&report(0, 0)), Some(Point { x: 465, y: 465 }));
        assert_eq!(parse(&report(100, 200)), Some(Point { x: 365, y: 265 }));
    }

    #[test]
    fn rejects_bad_reports() {
        let mut r = report(10, 10);
        r[6] = 0;
        assert_eq!(parse(&r), None);
        let mut r = report(10, 10);
        r[5] = 0;
        assert_eq!(parse(&r), None);
        assert_eq!(parse(&report(500, 10)), None);
    }
}
