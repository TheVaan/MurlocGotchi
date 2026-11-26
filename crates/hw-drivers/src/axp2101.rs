//! Minimal AXP2101 PMU driver: BLDO1 (display rail), battery, charge/USB state, PWR button IRQ.
use embedded_hal::i2c::I2c;

pub const ADDR: u8 = 0x34;
/// Value of the chip-ID register on an AXP2101.
pub const EXPECTED_CHIP_ID: u8 = 0x4A;
const REG_COMMON_CONFIG: u8 = 0x10; // bit0 = soft power off
const REG_PWRON_STATUS: u8 = 0x20;
const REG_PWROFF_STATUS: u8 = 0x21;
const REG_STATUS1: u8 = 0x00; // bit5 = VBUS good, bit3 = battery present
const REG_CHIP_ID: u8 = 0x03;
const REG_STATUS2: u8 = 0x01; // bits 6:5 = charge direction (01 charging)
const REG_LDO_ONOFF0: u8 = 0x90; // bit4 = BLDO1
const REG_BLDO1_VOLT: u8 = 0x96; // (mV - 500) / 100
const REG_IRQ_EN1: u8 = 0x41; // bit3 PKEY short, bit2 PKEY long
const REG_IRQ_STATUS1: u8 = 0x49;
const REG_BAT_PERCENT: u8 = 0xA4;

const IRQ_PKEY_SHORT: u8 = 1 << 3;
const IRQ_PKEY_LONG: u8 = 1 << 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonEvent {
    Short,
    Long,
}

pub struct Axp2101<I2C> {
    i2c: I2C,
}

impl<I2C: I2c> Axp2101<I2C> {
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

    fn modify(&mut self, reg: u8, f: impl FnOnce(u8) -> u8) -> Result<(), I2C::Error> {
        let v = self.read(reg)?;
        self.i2c.write(ADDR, &[reg, f(v)])
    }

    /// Turn the whole board off: all power channels are switched off (COMMON_CONFIG bit 0, as in
    /// XPowersLib `shutdown()`). The PWR button switches it on again, in hardware. With USB
    /// power present the PMU may come straight back.
    pub fn shutdown(&mut self) -> Result<(), I2C::Error> {
        self.modify(REG_COMMON_CONFIG, |v| v | 1)
    }

    /// Raw PWRON_STATUS (0x20): which source switched the PMU on at the last start.
    pub fn power_on_source(&mut self) -> Result<u8, I2C::Error> {
        self.read(REG_PWRON_STATUS)
    }

    /// Raw PWROFF_STATUS (0x21): which source switched the PMU off at the last shutdown.
    pub fn power_off_source(&mut self) -> Result<u8, I2C::Error> {
        self.read(REG_PWROFF_STATUS)
    }

    /// Raw register read, for diagnostics (e.g. watching the interrupt status registers).
    pub fn raw_read(&mut self, reg: u8) -> Result<u8, I2C::Error> {
        self.read(reg)
    }

    /// Raw register write, for diagnostics. Writing 1 bits to the interrupt status registers
    /// (0x48..0x4A) clears them.
    pub fn raw_write(&mut self, reg: u8, value: u8) -> Result<(), I2C::Error> {
        self.i2c.write(ADDR, &[reg, value])
    }

    /// Display power: must run BEFORE display init (OLED VDD hangs on BLDO1).
    pub fn enable_display_rail(&mut self, millivolts: u16) -> Result<(), I2C::Error> {
        let sel = (millivolts.clamp(500, 3500) - 500) / 100;
        self.i2c.write(ADDR, &[REG_BLDO1_VOLT, sel as u8])?;
        self.modify(REG_LDO_ONOFF0, |v| v | 1 << 4)
    }

    pub fn disable_display_rail(&mut self) -> Result<(), I2C::Error> {
        self.modify(REG_LDO_ONOFF0, |v| v & !(1 << 4))
    }

    /// Enable the PWR button IRQs and clear anything pending.
    pub fn enable_button_irq(&mut self) -> Result<(), I2C::Error> {
        self.modify(REG_IRQ_EN1, |v| v | IRQ_PKEY_SHORT | IRQ_PKEY_LONG)?;
        self.i2c.write(ADDR, &[REG_IRQ_STATUS1, 0xFF])
    }

    /// Poll (and clear) a pending PWR button event.
    pub fn poll_button(&mut self) -> Result<Option<ButtonEvent>, I2C::Error> {
        let s = self.read(REG_IRQ_STATUS1)?;
        let ev = decode_button(s);
        if s & (IRQ_PKEY_SHORT | IRQ_PKEY_LONG) != 0 {
            self.i2c
                .write(ADDR, &[REG_IRQ_STATUS1, s & (IRQ_PKEY_SHORT | IRQ_PKEY_LONG)])?;
        }
        Ok(ev)
    }

    pub fn battery_percent(&mut self) -> Result<u8, I2C::Error> {
        Ok(self.read(REG_BAT_PERCENT)?.min(100))
    }

    pub fn usb_present(&mut self) -> Result<bool, I2C::Error> {
        Ok(self.read(REG_STATUS1)? & (1 << 5) != 0)
    }

    pub fn battery_present(&mut self) -> Result<bool, I2C::Error> {
        Ok(self.read(REG_STATUS1)? & (1 << 3) != 0)
    }

    /// Raw chip-ID register; the AXP2101 reports 0x4A.
    pub fn chip_id(&mut self) -> Result<u8, I2C::Error> {
        self.read(REG_CHIP_ID)
    }

    pub fn is_charging(&mut self) -> Result<bool, I2C::Error> {
        Ok((self.read(REG_STATUS2)? >> 5) & 0b11 == 0b01)
    }
}

pub fn decode_button(irq_status: u8) -> Option<ButtonEvent> {
    if irq_status & IRQ_PKEY_LONG != 0 {
        Some(ButtonEvent::Long)
    } else if irq_status & IRQ_PKEY_SHORT != 0 {
        Some(ButtonEvent::Short)
    } else {
        None
    }
}

/// Caches battery readings: querying more often than ~2 s makes the display flicker.
pub struct BatteryCache {
    value: u8,
    last_ms: Option<u64>,
}

impl BatteryCache {
    pub const MAX_AGE_MS: u64 = 2000;
    pub const fn new() -> Self {
        Self { value: 0, last_ms: None }
    }
    pub fn get<E>(
        &mut self,
        now_ms: u64,
        read: impl FnOnce() -> Result<u8, E>,
    ) -> Result<u8, E> {
        match self.last_ms {
            Some(t) if now_ms.saturating_sub(t) < Self::MAX_AGE_MS => Ok(self.value),
            _ => {
                self.value = read()?;
                self.last_ms = Some(now_ms);
                Ok(self.value)
            }
        }
    }
}

impl Default for BatteryCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_hal_mock::eh1::i2c::{Mock, Transaction as T};

    #[test]
    fn display_rail_sets_3v3_then_enables() {
        let exp = [
            T::write(ADDR, vec![REG_BLDO1_VOLT, 28]),
            T::write_read(ADDR, vec![REG_LDO_ONOFF0], vec![0x01]),
            T::write(ADDR, vec![REG_LDO_ONOFF0, 0x11]),
        ];
        let mut i2c = Mock::new(&exp);
        Axp2101::new(i2c.clone()).enable_display_rail(3300).unwrap();
        i2c.done();
    }

    #[test]
    fn button_decoding_prefers_long() {
        assert_eq!(decode_button(0), None);
        assert_eq!(decode_button(1 << 3), Some(ButtonEvent::Short));
        assert_eq!(decode_button(1 << 3 | 1 << 2), Some(ButtonEvent::Long));
    }

    #[test]
    fn charging_and_usb_flags() {
        let exp = [
            T::write_read(ADDR, vec![REG_STATUS2], vec![0b0010_0000]),
            T::write_read(ADDR, vec![REG_STATUS1], vec![0b0010_0000]),
        ];
        let mut i2c = Mock::new(&exp);
        let mut p = Axp2101::new(i2c.clone());
        assert!(p.is_charging().unwrap());
        assert!(p.usb_present().unwrap());
        i2c.done();
    }

    #[test]
    fn battery_present_and_chip_id() {
        let exp = [
            T::write_read(ADDR, vec![REG_STATUS1], vec![0b0000_1000]),
            T::write_read(ADDR, vec![REG_STATUS1], vec![0b0010_0000]),
            T::write_read(ADDR, vec![REG_CHIP_ID], vec![EXPECTED_CHIP_ID]),
        ];
        let mut i2c = Mock::new(&exp);
        let mut p = Axp2101::new(i2c.clone());
        assert!(p.battery_present().unwrap());
        assert!(!p.battery_present().unwrap());
        assert_eq!(p.chip_id().unwrap(), EXPECTED_CHIP_ID);
        i2c.done();
    }

    #[test]
    fn shutdown_sets_bit_0_and_keeps_the_other_bits() {
        let exp = [
            T::write_read(ADDR, vec![REG_COMMON_CONFIG], vec![0b0010_0100]),
            T::write(ADDR, vec![REG_COMMON_CONFIG, 0b0010_0101]),
        ];
        let mut i2c = Mock::new(&exp);
        Axp2101::new(i2c.clone()).shutdown().unwrap();
        i2c.done();
    }

    #[test]
    fn power_sources_are_read_from_0x20_and_0x21() {
        let exp = [
            T::write_read(ADDR, vec![0x20], vec![0x01]),
            T::write_read(ADDR, vec![0x21], vec![0x40]),
        ];
        let mut i2c = Mock::new(&exp);
        let mut p = Axp2101::new(i2c.clone());
        assert_eq!(p.power_on_source().unwrap(), 0x01);
        assert_eq!(p.power_off_source().unwrap(), 0x40);
        i2c.done();
    }

    #[test]
    fn battery_cache_limits_reads() {
        let mut c = BatteryCache::new();
        let mut n = 0;
        for t in [0u64, 500, 1999, 2000, 2500] {
            c.get::<()>(t, || {
                n += 1;
                Ok(50)
            })
            .unwrap();
        }
        assert_eq!(n, 2);
    }
}
