//! CO5300 AMOLED controller: init sequence, command encoding and window setup.
//!
//! The transport (QSPI half-duplex quad + DMA) is chip specific and lives in
//! `firmware`; this module only produces the command stream. Init sequence is
//! ported from Arduino_GFX `Arduino_CO5300.cpp` (see docs/HARDWARE.md, credits).
//! UNVERIFIED on hardware: check against the board in the spike.

pub const WIDTH: u16 = 466;
pub const HEIGHT: u16 = 466;
/// Column offset of the visible area (Arduino_GFX: `Arduino_CO5300(bus, RST, 0, 466, 466, 6, 0, 0, 0)`).
pub const COL_OFFSET: u16 = 6;
pub const ROW_OFFSET: u16 = 0;

pub const CMD_SLEEP_OUT: u8 = 0x11;
pub const CMD_DISPLAY_OFF: u8 = 0x28;
pub const CMD_DISPLAY_ON: u8 = 0x29;
pub const CMD_CASET: u8 = 0x2A;
pub const CMD_RASET: u8 = 0x2B;
pub const CMD_RAMWR: u8 = 0x2C;
pub const CMD_TEON: u8 = 0x35;
pub const CMD_COLMOD: u8 = 0x3A;
pub const CMD_BRIGHTNESS: u8 = 0x51;
pub const CMD_CTRL_DISPLAY: u8 = 0x53;
pub const CMD_SPI_MODE: u8 = 0xC4;

/// One init step: command, parameters, delay in ms afterwards.
pub struct InitStep {
    pub cmd: u8,
    pub params: &'static [u8],
    pub delay_ms: u16,
}

pub const INIT_SEQUENCE: &[InitStep] = &[
    InitStep { cmd: CMD_SLEEP_OUT, params: &[], delay_ms: 120 },
    InitStep { cmd: CMD_SPI_MODE, params: &[0x80], delay_ms: 0 }, // enable QSPI pixel path
    InitStep { cmd: CMD_COLMOD, params: &[0x55], delay_ms: 0 },   // RGB565
    InitStep { cmd: CMD_TEON, params: &[0x00], delay_ms: 0 },
    InitStep { cmd: CMD_CTRL_DISPLAY, params: &[0x20], delay_ms: 10 },
    InitStep { cmd: CMD_BRIGHTNESS, params: &[0x00], delay_ms: 0 },
    InitStep { cmd: CMD_DISPLAY_ON, params: &[], delay_ms: 10 },
    InitStep { cmd: CMD_BRIGHTNESS, params: &[0xD0], delay_ms: 0 },
];

/// QSPI command header: the 32-bit word sent before the command byte
/// (`0x02` = write, then `00 cmd 00`); pixel data uses quad lines (`0x32`).
pub const fn qspi_cmd_word(cmd: u8) -> [u8; 4] {
    [0x02, 0x00, cmd, 0x00]
}
pub const QSPI_PIXEL_OPCODE: u8 = 0x32;

/// Parameters for CASET/RASET covering the inclusive range `a..=b` in logical
/// (visible) coordinates; the panel offset is applied here.
pub const fn window_params(a: u16, b: u16, offset: u16) -> [u8; 4] {
    let (a, b) = (a + offset, b + offset);
    [(a >> 8) as u8, a as u8, (b >> 8) as u8, b as u8]
}

pub const fn brightness_params(level: u8) -> [u8; 1] {
    [level]
}

/// The brightness to use when dimming: `percent` of `level`, but never fully dark for a level
/// above 0 (the panel must stay readable).
pub const fn dimmed_level(level: u8, percent: u8) -> u8 {
    let v = (level as u16 * percent as u16 / 100) as u8;
    if level > 0 && v == 0 {
        1
    } else {
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimmed_level_is_a_share_of_the_level_and_never_zero_unless_the_level_is() {
        assert_eq!(dimmed_level(0xD0, 25), 52);
        assert_eq!(dimmed_level(255, 25), 63);
        assert_eq!(dimmed_level(255, 100), 255);
        assert_eq!(dimmed_level(2, 25), 1);
        assert_eq!(dimmed_level(0, 25), 0);
    }

    #[test]
    fn window_applies_column_offset() {
        assert_eq!(window_params(0, 465, COL_OFFSET), [0, 6, 0x01, 0xD7]);
        assert_eq!(window_params(0, 465, ROW_OFFSET), [0, 0, 0x01, 0xD1]);
    }

    #[test]
    fn init_starts_with_sleep_out_and_turns_display_on() {
        assert_eq!(INIT_SEQUENCE[0].cmd, CMD_SLEEP_OUT);
        assert!(INIT_SEQUENCE.iter().any(|s| s.cmd == CMD_DISPLAY_ON));
    }

    #[test]
    fn cmd_word() {
        assert_eq!(qspi_cmd_word(CMD_RAMWR), [0x02, 0x00, 0x2C, 0x00]);
    }
}
