//! ES8311 audio codec (I2C 0x18): playback-only init for 16 kHz, 16-bit, I2S slave.
//!
//! The sequence is ported from TamaPoke `audio.cpp` (MIT), which took it from the Espressif
//! esp-bsp driver and **verified it on this board**. Two details are essential, without them
//! the codec answers on I2C but stays silent:
//! - the internal clock is derived from BCLK (`reg01 = 0xBF`, no external MCLK needed);
//! - the internal reference that feeds the DAC is enabled (`reg44 = 0x58`).
//!
//! I2S must already be running (BCLK/WS present) when [`Es8311::init`] is called.
use embedded_hal::i2c::I2c;

pub const ADDR: u8 = 0x18;
/// Sample rate the init sequence is written for.
pub const SAMPLE_RATE: u32 = 16_000;

const REG_DAC_MUTE: u8 = 0x31;
const REG_DAC_VOLUME: u8 = 0x32;
/// DAC volume register value for roughly 0 dB.
pub const VOLUME_0DB: u8 = 0xBF;

/// One step of the init sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Write `value` to `reg`.
    Write(u8, u8),
    /// Read `reg`, keep the bits in `keep`, set the bits in `set`, write it back.
    Modify { reg: u8, keep: u8, set: u8 },
}

use Step::{Modify, Write};

/// Init sequence: open, clock/sample configuration, I2S format, DAC start, unmute.
pub const INIT: &[Step] = &[
    // open(): power up (the first write after reset needs a repeat)
    Write(0x0D, 0xFA),
    Write(0x44, 0x08),
    Write(0x44, 0x08),
    Write(0x01, 0x30),
    Write(0x02, 0x00),
    Write(0x03, 0x10),
    Write(0x16, 0x24),
    Write(0x04, 0x10),
    Write(0x05, 0x00),
    Write(0x0B, 0x00),
    Write(0x0C, 0x00),
    Write(0x10, 0x1F),
    Write(0x11, 0x7F),
    // reset the clock block, slave mode
    Write(0x00, 0x80),
    Write(0x00, 0x80),
    // clock source = BCLK (no external MCLK)
    Write(0x01, 0xBF),
    // SCLK not inverted
    Modify { reg: 0x06, keep: !0x20, set: 0x00 },
    Write(0x13, 0x10),
    Write(0x1B, 0x0A),
    Write(0x1C, 0x6A),
    // internal reference feeding the DAC
    Write(0x44, 0x58),
    // config_sample(): digital MCLK = 8 x BCLK, LRCK divider 256, BCLK divider 4
    Write(0x02, 0x18),
    Write(0x05, 0x00),
    Write(0x03, 0x10),
    Write(0x04, 0x20),
    Modify { reg: 0x07, keep: 0xC0, set: 0x00 },
    Write(0x08, 0xFF),
    Modify { reg: 0x06, keep: 0xE0, set: 0x03 },
    // I2S format, 16 bit, in and out
    Write(0x09, 0x0C),
    Write(0x0A, 0x0C),
    // start(): DAC as slave
    Write(0x00, 0x80),
    Write(0x01, 0xBF),
    Write(0x09, 0x0C),
    Write(0x0A, 0x0C),
    Write(0x17, 0xBF),
    Write(0x0E, 0x02),
    Write(0x12, 0x00),
    Write(0x14, 0x1A),
    Write(0x0D, 0x01),
    Write(0x15, 0x40),
    Write(0x37, 0x08),
    Write(0x45, 0x00),
    // volume about 0 dB and unmute
    Write(REG_DAC_VOLUME, VOLUME_0DB),
    Modify { reg: REG_DAC_MUTE, keep: 0x9F, set: 0x00 },
];

pub struct Es8311<I2C> {
    i2c: I2C,
}

impl<I2C: I2c> Es8311<I2C> {
    pub fn new(i2c: I2C) -> Self {
        Self { i2c }
    }

    pub fn release(self) -> I2C {
        self.i2c
    }

    /// True if the codec acknowledges its address.
    pub fn probe(&mut self) -> bool {
        self.i2c.write(ADDR, &[]).is_ok()
    }

    fn read(&mut self, reg: u8) -> Result<u8, I2C::Error> {
        let mut b = [0];
        self.i2c.write_read(ADDR, &[reg], &mut b)?;
        Ok(b[0])
    }

    /// Run the full init sequence (see [`INIT`]).
    pub fn init(&mut self) -> Result<(), I2C::Error> {
        for step in INIT {
            match *step {
                Write(reg, value) => self.i2c.write(ADDR, &[reg, value])?,
                Modify { reg, keep, set } => {
                    let v = (self.read(reg)? & keep) | set;
                    self.i2c.write(ADDR, &[reg, v])?;
                }
            }
        }
        Ok(())
    }

    /// DAC volume register: 0x00 = -95.5 dB ... 0xBF = 0 dB ... 0xFF = +32 dB.
    pub fn set_volume(&mut self, raw: u8) -> Result<(), I2C::Error> {
        self.i2c.write(ADDR, &[REG_DAC_VOLUME, raw])
    }

    /// Mute or unmute the DAC output (bits 6:5 of reg 0x31).
    pub fn mute(&mut self, mute: bool) -> Result<(), I2C::Error> {
        let v = self.read(REG_DAC_MUTE)?;
        let v = if mute { v | 0x60 } else { v & 0x9F };
        self.i2c.write(ADDR, &[REG_DAC_MUTE, v])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_hal_mock::eh1::i2c::{Mock, Transaction as T};

    /// The transactions the init sequence must produce when every read returns `read_value`.
    fn expected(read_value: u8) -> Vec<T> {
        let mut v = Vec::new();
        for step in INIT {
            match *step {
                Write(reg, value) => v.push(T::write(ADDR, vec![reg, value])),
                Modify { reg, keep, set } => {
                    v.push(T::write_read(ADDR, vec![reg], vec![read_value]));
                    v.push(T::write(ADDR, vec![reg, (read_value & keep) | set]));
                }
            }
        }
        v
    }

    #[test]
    fn init_issues_every_step_in_order() {
        let exp = expected(0xFF);
        let mut i2c = Mock::new(&exp);
        Es8311::new(i2c.clone()).init().unwrap();
        i2c.done();
    }

    #[test]
    fn init_applies_masks_to_the_value_read() {
        // Whatever the chip returns, the masked value is what gets written back.
        let exp = expected(0x00);
        let mut i2c = Mock::new(&exp);
        Es8311::new(i2c.clone()).init().unwrap();
        i2c.done();
    }

    #[test]
    fn init_has_the_two_steps_that_make_it_audible() {
        // Without BCLK as clock source and the DAC reference the codec is silent.
        let clock_from_bclk = INIT.iter().filter(|s| **s == Write(0x01, 0xBF)).count();
        assert!(clock_from_bclk >= 1);
        assert!(INIT.contains(&Write(0x44, 0x58)));
        // The reference may only be enabled after the clock source is set.
        let pos = |s: Step| INIT.iter().position(|x| *x == s).unwrap();
        assert!(pos(Write(0x01, 0xBF)) < pos(Write(0x44, 0x58)));
    }

    #[test]
    fn init_ends_with_volume_then_unmute() {
        let n = INIT.len();
        assert_eq!(INIT[n - 2], Write(REG_DAC_VOLUME, VOLUME_0DB));
        assert_eq!(INIT[n - 1], Modify { reg: REG_DAC_MUTE, keep: 0x9F, set: 0x00 });
    }

    #[test]
    fn mute_sets_and_clears_bits_6_5() {
        let exp = [
            T::write_read(ADDR, vec![REG_DAC_MUTE], vec![0x00]),
            T::write(ADDR, vec![REG_DAC_MUTE, 0x60]),
            T::write_read(ADDR, vec![REG_DAC_MUTE], vec![0xFF]),
            T::write(ADDR, vec![REG_DAC_MUTE, 0x9F]),
        ];
        let mut i2c = Mock::new(&exp);
        let mut c = Es8311::new(i2c.clone());
        c.mute(true).unwrap();
        c.mute(false).unwrap();
        i2c.done();
    }
}
