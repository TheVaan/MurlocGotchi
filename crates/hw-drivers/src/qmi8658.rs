//! QMI8658 6-axis IMU (I2C 0x6B on this board), accelerometer only.
//!
//! Register map from the QMI8658 datasheet as used by SensorLib; **verified on the board by
//! the chip id and by the resting magnitude being about 1 g**, see `docs/HARDWARE.md`.
use embedded_hal::delay::DelayNs;
use embedded_hal::i2c::I2c;

pub const ADDR: u8 = 0x6B;
/// Value of the WHO_AM_I register.
pub const WHO_AM_I_VALUE: u8 = 0x05;

const REG_WHO_AM_I: u8 = 0x00;
const REG_CTRL1: u8 = 0x02;
const REG_CTRL2: u8 = 0x03;
const REG_CTRL7: u8 = 0x08;
const REG_STATUS0: u8 = 0x2D;
const REG_AX_L: u8 = 0x35;
const REG_RESET: u8 = 0x60;

/// Soft-reset command for [`REG_RESET`].
const RESET_CMD: u8 = 0xB0;
/// CTRL1: register address auto-increment on, little-endian data.
const CTRL1_VALUE: u8 = 0x40;
/// CTRL2: accelerometer range +-4 g (bits 6:4 = 001), output rate code 0110 (bits 3:0), which is
/// 125 Hz according to the datasheet table as remembered. **Measured on the board: about 58
/// samples per second whatever the code (0x13, 0x15 and 0x16 tried); the cause is not known.**
/// That is plenty for shake detection.
const CTRL2_VALUE: u8 = 0x16;
/// CTRL7: enable the accelerometer.
const CTRL7_ACCEL_ON: u8 = 0x01;
/// STATUS0 bit 0: new accelerometer data available.
const STATUS0_ACCEL_READY: u8 = 0x01;

/// LSB per g at +-4 g.
pub const LSB_PER_G: i32 = 8192;
/// Nominal output data rate configured by [`Qmi8658::init`] (the effective rate measured on the
/// board is about 58 Hz, see [`CTRL2_VALUE`]).
pub const NOMINAL_RATE_HZ: u32 = 125;

#[derive(Debug, PartialEq, Eq)]
pub enum Error<E> {
    I2c(E),
    /// The WHO_AM_I register returned something else than [`WHO_AM_I_VALUE`].
    WrongChip(u8),
}

impl<E> From<E> for Error<E> {
    fn from(e: E) -> Self {
        Error::I2c(e)
    }
}

/// Raw accelerometer sample to milli-g (+-4 g range).
pub fn accel_to_mg(raw: [i16; 3]) -> [i32; 3] {
    raw.map(|v| v as i32 * 1000 / LSB_PER_G)
}

pub struct Qmi8658<I2C> {
    i2c: I2C,
}

impl<I2C: I2c> Qmi8658<I2C> {
    pub fn new(i2c: I2C) -> Self {
        Self { i2c }
    }

    pub fn release(self) -> I2C {
        self.i2c
    }

    fn read(&mut self, reg: u8) -> Result<u8, I2C::Error> {
        let mut b = [0];
        self.i2c.write_read(ADDR, &[reg], &mut b)?;
        Ok(b[0])
    }

    fn write(&mut self, reg: u8, value: u8) -> Result<(), I2C::Error> {
        self.i2c.write(ADDR, &[reg, value])
    }

    pub fn who_am_i(&mut self) -> Result<u8, I2C::Error> {
        self.read(REG_WHO_AM_I)
    }

    /// Check the chip id, reset, and start the accelerometer (+-4 g, 125 Hz).
    pub fn init(&mut self, delay: &mut impl DelayNs) -> Result<(), Error<I2C::Error>> {
        let id = self.who_am_i()?;
        if id != WHO_AM_I_VALUE {
            return Err(Error::WrongChip(id));
        }
        self.write(REG_RESET, RESET_CMD)?;
        delay.delay_ms(15);
        self.write(REG_CTRL1, CTRL1_VALUE)?;
        self.write(REG_CTRL2, CTRL2_VALUE)?;
        self.write(REG_CTRL7, CTRL7_ACCEL_ON)?;
        // The first sample is ready after a few output periods.
        delay.delay_ms(20);
        Ok(())
    }

    /// The newest accelerometer sample, or `None` if no new one is ready yet.
    pub fn read_accel(&mut self) -> Result<Option<[i16; 3]>, I2C::Error> {
        if self.read(REG_STATUS0)? & STATUS0_ACCEL_READY == 0 {
            return Ok(None);
        }
        let mut b = [0u8; 6];
        self.i2c.write_read(ADDR, &[REG_AX_L], &mut b)?;
        Ok(Some([
            i16::from_le_bytes([b[0], b[1]]),
            i16::from_le_bytes([b[2], b[3]]),
            i16::from_le_bytes([b[4], b[5]]),
        ]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_hal_mock::eh1::delay::NoopDelay;
    use embedded_hal_mock::eh1::i2c::{Mock, Transaction as T};

    #[test]
    fn init_checks_the_chip_then_configures_the_accelerometer() {
        let exp = [
            T::write_read(ADDR, vec![REG_WHO_AM_I], vec![WHO_AM_I_VALUE]),
            T::write(ADDR, vec![REG_RESET, RESET_CMD]),
            T::write(ADDR, vec![REG_CTRL1, 0x40]),
            T::write(ADDR, vec![REG_CTRL2, CTRL2_VALUE]),
            T::write(ADDR, vec![REG_CTRL7, 0x01]),
        ];
        let mut i2c = Mock::new(&exp);
        Qmi8658::new(i2c.clone()).init(&mut NoopDelay::new()).unwrap();
        i2c.done();
    }

    #[test]
    fn init_refuses_a_wrong_chip_and_writes_nothing() {
        let exp = [T::write_read(ADDR, vec![REG_WHO_AM_I], vec![0x12])];
        let mut i2c = Mock::new(&exp);
        let r = Qmi8658::new(i2c.clone()).init(&mut NoopDelay::new());
        assert_eq!(r, Err(Error::WrongChip(0x12)));
        i2c.done();
    }

    #[test]
    fn read_accel_waits_for_the_ready_flag() {
        let exp = [T::write_read(ADDR, vec![REG_STATUS0], vec![0x00])];
        let mut i2c = Mock::new(&exp);
        assert_eq!(Qmi8658::new(i2c.clone()).read_accel().unwrap(), None);
        i2c.done();
    }

    #[test]
    fn read_accel_decodes_little_endian_samples() {
        // x = 0x0102, y = -2 (0xFFFE), z = 8192 (1 g).
        let exp = [
            T::write_read(ADDR, vec![REG_STATUS0], vec![0x01]),
            T::write_read(ADDR, vec![REG_AX_L], vec![0x02, 0x01, 0xFE, 0xFF, 0x00, 0x20]),
        ];
        let mut i2c = Mock::new(&exp);
        let s = Qmi8658::new(i2c.clone()).read_accel().unwrap().unwrap();
        assert_eq!(s, [0x0102, -2, 8192]);
        i2c.done();
    }

    #[test]
    fn conversion_to_milli_g() {
        assert_eq!(accel_to_mg([0, 0, 8192]), [0, 0, 1000]);
        assert_eq!(accel_to_mg([4096, -4096, 0]), [500, -500, 0]);
        assert_eq!(accel_to_mg([i16::MAX, i16::MIN, 0])[0], 3999);
    }
}
