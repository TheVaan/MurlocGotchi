//! Hardware-independent drivers for the Waveshare ESP32-S3-Touch-AMOLED-1.75.
//!
//! Everything here is generic over `embedded-hal` 1.0 traits so it can be unit
//! tested on the host. Chip-specific glue (QSPI/DMA, I2S, SD) lives in `firmware`.
//! Register maps follow the TamaPoke reference (MIT), Arduino_GFX and SensorLib.
#![cfg_attr(not(test), no_std)]

pub mod axp2101;
pub mod co5300;
pub mod cst9217;
pub mod es8311;
pub mod gesture;
pub mod pcf85063;
pub mod power_button;
pub mod qmi8658;
pub mod shake;
pub mod sprite;
pub mod tca9554;
pub mod tone;
