//! TCA9554 I/O expander (I2C 0x20), input side only.
//!
//! On this board the expander carries the PWR button and the PMU interrupt line to the ESP32:
//! the ESP32 can only see them by reading the input port over I2C (neither goes to a free ESP32
//! pin, so a button press cannot wake the chip from a sleep in which it runs no code).
//! Measured on the board (see `docs/HARDWARE.md`): idle `0xEF`, button held `0xFF`, button held
//! while the PMU interrupt is pending `0xDF`, button released with the interrupt pending `0xCF`.
use embedded_hal::i2c::I2c;

pub const ADDR: u8 = 0x20;
const REG_INPUT: u8 = 0x00;
/// EXIO4: 1 while the PWR button is pressed.
pub const PWR_KEY_BIT: u8 = 4;
/// EXIO5: the PMU interrupt line, 0 while an interrupt is pending.
pub const PMU_IRQ_BIT: u8 = 5;

/// True if the input port value says the PWR button is pressed.
pub const fn pwr_pressed(input: u8) -> bool {
    input & (1 << PWR_KEY_BIT) != 0
}

/// True if the input port value says the PMU interrupt line is low (an interrupt is pending).
pub const fn pmu_irq_asserted(input: u8) -> bool {
    input & (1 << PMU_IRQ_BIT) == 0
}

pub struct Tca9554<I2C> {
    i2c: I2C,
}

impl<I2C: I2c> Tca9554<I2C> {
    pub fn new(i2c: I2C) -> Self {
        Self { i2c }
    }

    /// Read the input port (all eight pins).
    pub fn read_input(&mut self) -> Result<u8, I2C::Error> {
        let mut b = [0];
        self.i2c.write_read(ADDR, &[REG_INPUT], &mut b)?;
        Ok(b[0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_hal_mock::eh1::i2c::{Mock, Transaction as T};

    #[test]
    fn values_measured_on_the_board_decode_as_observed() {
        // idle, pressed, pressed with interrupt, released with interrupt
        assert_eq!([0xEF, 0xFF, 0xDF, 0xCF].map(pwr_pressed), [false, true, true, false]);
        assert_eq!([0xEF, 0xFF, 0xDF, 0xCF].map(pmu_irq_asserted), [false, false, true, true]);
    }

    #[test]
    fn read_input_reads_register_0() {
        let exp = [T::write_read(ADDR, vec![0x00], vec![0xDF])];
        let mut i2c = Mock::new(&exp);
        assert_eq!(Tca9554::new(i2c.clone()).read_input().unwrap(), 0xDF);
        i2c.done();
    }
}
