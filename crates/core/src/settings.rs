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

impl Settings {
    /// The darkest panel value that can still be read: what 0 % stands for (the panel is not
    /// switched off, so the screen can still be found and the setting changed back).
    pub const MIN_BRIGHTNESS: u8 = 4;

    /// The panel value (0 to 255) for a brightness in percent (0 to 100).
    pub const fn brightness_from_percent(percent: u8) -> u8 {
        if percent == 0 {
            return Self::MIN_BRIGHTNESS;
        }
        let p = if percent > 100 { 100 } else { percent };
        let raw = (p as u16 * 255 + 50) / 100;
        if raw <= Self::MIN_BRIGHTNESS as u16 {
            Self::MIN_BRIGHTNESS + 1
        } else {
            raw as u8
        }
    }

    /// The brightness in percent (0 to 100) of a panel value (0 to 255); the darkest level counts
    /// as 0.
    pub const fn brightness_percent(raw: u8) -> u8 {
        if raw <= Self::MIN_BRIGHTNESS {
            0
        } else {
            ((raw as u16 * 100 + 127) / 255) as u8
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self { language: Language::De, brightness: 0xD0, volume: 70, sound_on: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_in_percent_goes_to_the_panel_value_and_back() {
        for p in (0..=100).step_by(10) {
            assert_eq!(Settings::brightness_percent(Settings::brightness_from_percent(p)), p, "{p} %");
        }
        assert_eq!(Settings::brightness_from_percent(100), 255);
        assert_eq!(Settings::brightness_from_percent(255), 255, "more than 100 counts as 100");
        // never black: 0 % is still a value the panel shows
        assert!(Settings::brightness_from_percent(0) > 0);
        // the more percent, the brighter, and a stored default shows as a sensible percentage
        let mut last = 0;
        for p in 0..=100 {
            let raw = Settings::brightness_from_percent(p);
            assert!(raw >= last, "{p} %");
            last = raw;
        }
        assert_eq!(Settings::brightness_percent(Settings::default().brightness), 82);
        assert_eq!(Settings::brightness_percent(255), 100);
        assert_eq!(Settings::brightness_percent(0), 0);
    }
}
