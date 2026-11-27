//! The texts of the game in German and English. The font has capitals only, so all texts are
//! written the way they should read; the renderer shows them in capitals.
use murlocgotchi_core::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    ChooseArea,
    Ok,
    TapEgg,
    Baby,
    Murloc,
    Level,
    MenuSetClock,
    MenuSettings,
    MenuClose,
    SetLanguage,
    SetBrightness,
    SetVolume,
    SetSound,
    SetTimeZone,
    SetArea,
    Back,
    On,
    Off,
    LanguageName,
    Feed,
    ClockYear,
    ClockMonth,
    ClockDay,
    ClockHour,
    ClockMinute,
    ClockZone,
    UsbTitle,
    UsbKeepPlugged,
    UsbDone,
    UsbRestarting,
    UsbFailed,
}

pub fn tr(lang: Language, key: Key) -> &'static str {
    let de = lang == Language::De;
    match key {
        Key::ChooseArea => if de { "Gebiet wählen" } else { "Choose area" },
        Key::Ok => "OK",
        Key::TapEgg => if de { "Tippe das Ei!" } else { "Tap the egg!" },
        Key::Baby => "Baby",
        Key::Murloc => "Murloc",
        Key::Level => if de { "Stufe" } else { "Level" },
        Key::MenuSetClock => if de { "Uhr stellen" } else { "Set clock" },
        Key::MenuSettings => if de { "Einstellungen" } else { "Settings" },
        Key::MenuClose => if de { "Schließen" } else { "Close" },
        Key::SetLanguage => if de { "Sprache" } else { "Language" },
        Key::SetBrightness => if de { "Helligkeit" } else { "Brightness" },
        Key::SetVolume => if de { "Lautstärke" } else { "Volume" },
        Key::SetSound => if de { "Ton" } else { "Sound" },
        Key::SetTimeZone => if de { "Zeitzone" } else { "Time zone" },
        Key::SetArea => if de { "Gebiet" } else { "Area" },
        Key::Back => if de { "Zurück" } else { "Back" },
        Key::On => if de { "An" } else { "On" },
        Key::Off => if de { "Aus" } else { "Off" },
        Key::LanguageName => if de { "Deutsch" } else { "English" },
        Key::Feed => if de { "Füttern" } else { "Feed" },
        Key::ClockYear => if de { "Jahr" } else { "Year" },
        Key::ClockMonth => if de { "Monat" } else { "Month" },
        Key::ClockDay => if de { "Tag" } else { "Day" },
        Key::ClockHour => if de { "Std" } else { "Hour" },
        Key::ClockMinute => "Min",
        Key::ClockZone => if de { "Zeitzone" } else { "Time zone" },
        Key::UsbTitle => if de { "USB-Übertragung" } else { "USB transfer" },
        Key::UsbKeepPlugged => if de { "Nicht trennen!" } else { "Do not unplug!" },
        Key::UsbDone => if de { "Fertig!" } else { "Done!" },
        Key::UsbRestarting => if de { "Neustart..." } else { "Restarting..." },
        Key::UsbFailed => if de { "Fehler" } else { "Error" },
    }
}

/// The name of an area (neutral names, no game names).
pub fn area_name(lang: Language, index: u8) -> &'static str {
    let de = lang == Language::De;
    match index {
        0 => if de { "Wald" } else { "Forest" },
        1 => if de { "Schnee" } else { "Snow" },
        2 => if de { "Mondwald" } else { "Moonwood" },
        3 => if de { "Wüste" } else { "Desert" },
        4 => if de { "Prärie" } else { "Prairie" },
        _ => if de { "Gruft" } else { "Crypt" },
    }
}
