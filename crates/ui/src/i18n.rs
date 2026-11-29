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
    SetBrightness,
    SetVolume,
    SetSound,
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
    UsbDone,
    UsbFailed,
    /// The menu row and title of the screen with the attributes, and the names of the attributes.
    MenuStats,
    AttrStrength,
    AttrAgility,
    AttrStamina,
    AttrIntellect,
    AttrSpirit,
    /// The choice of a specialization: its title, "later" and the three names.
    SpecTitle,
    SpecLater,
    SpecWarrior,
    SpecTidehunter,
    SpecOracle,
    /// The list of mini games and its entries.
    Games,
    GameFishing,
    /// The result of the fishing game: the number of fish caught.
    Caught,
    /// The notice at the start: the saved game is from a newer version (lines split by `\n`).
    NewerTitle,
    NewerBody,
    NewerPlay,
    NewerErase,
    /// The question before the old save is erased.
    EraseTitle,
    EraseBody,
    EraseYes,
    EraseNo,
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
        Key::SetBrightness => if de { "Helligkeit" } else { "Brightness" },
        Key::SetVolume => if de { "Lautstärke" } else { "Volume" },
        Key::SetSound => if de { "Ton" } else { "Sound" },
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
        Key::UsbDone => if de { "Fertig!" } else { "Done!" },
        Key::UsbFailed => if de { "Fehler" } else { "Error" },
        Key::MenuStats => if de { "Werte" } else { "Stats" },
        Key::AttrStrength => if de { "Stärke" } else { "Strength" },
        Key::AttrAgility => if de { "Beweglichkeit" } else { "Agility" },
        Key::AttrStamina => if de { "Ausdauer" } else { "Stamina" },
        Key::AttrIntellect => if de { "Intelligenz" } else { "Intellect" },
        Key::AttrSpirit => if de { "Willenskraft" } else { "Spirit" },
        Key::SpecTitle => if de { "Spezialisierung" } else { "Specialize" },
        Key::SpecLater => if de { "Später" } else { "Later" },
        Key::SpecWarrior => if de { "Krieger" } else { "Warrior" },
        Key::SpecTidehunter => if de { "Gezeitenjäger" } else { "Tidehunter" },
        Key::SpecOracle => if de { "Orakel" } else { "Oracle" },
        Key::Games => if de { "Spiele" } else { "Games" },
        Key::GameFishing => if de { "Fische fangen" } else { "Catch fish" },
        Key::Caught => if de { "Gefangen" } else { "Caught" },
        Key::NewerTitle => if de { "Neuer Spielstand" } else { "Newer save" },
        Key::NewerBody => if de { "Auf dem Gerät liegt ein\nSpielstand einer neueren\nVersion des Spiels." } else { "The device holds a save\nfrom a newer version\nof the game." },
        Key::NewerPlay => if de { "Ohne Speichern spielen" } else { "Play without saving" },
        Key::NewerErase => if de { "Alten Stand löschen" } else { "Erase the old save" },
        Key::EraseTitle => if de { "Wirklich löschen?" } else { "Really erase?" },
        Key::EraseBody => if de { "Der alte Spielstand ist\ndann für immer weg." } else { "The old save will be\ngone for good." },
        Key::EraseYes => if de { "Ja, löschen" } else { "Yes, erase" },
        Key::EraseNo => if de { "Abbrechen" } else { "Cancel" },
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
