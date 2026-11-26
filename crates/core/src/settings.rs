//! The settings that belong to the device and not to the murloc. The time zone and the area are
//! part of [`crate::Game`] (the rules use them) and are saved with it.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    De,
    En,
}

impl Language {
    pub fn index(self) -> u8 {
        match self {
            Language::De => 0,
            Language::En => 1,
        }
    }

    pub fn from_index(i: u8) -> Option<Language> {
        match i {
            0 => Some(Language::De),
            1 => Some(Language::En),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub language: Language,
    /// Panel brightness, 0 to 255 (the value for the display command 0x51).
    pub brightness: u8,
    /// Volume in percent, 0 to 100.
    pub volume: u8,
    /// Sound on or off (the volume is kept while it is off).
    pub sound_on: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { language: Language::De, brightness: 0xD0, volume: 70, sound_on: true }
    }
}
