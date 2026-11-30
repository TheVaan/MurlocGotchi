//! The texts of the game in German and English. The font has capitals only, so all texts are
//! written the way they should read; the renderer shows them in capitals.
use murlocgotchi_core::{Attribute, Language};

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
    GameBag,
    GameRunes,
    GameMeditation,
    /// The result of the fishing game: the number of fish caught.
    Caught,
    /// The results of the other training games: hits on the bag, rounds of the rune game, taps on the beat.
    Hits,
    Rounds,
    OnBeat,
    /// The line under the results: experience, and "maximum" for an attribute that cannot train further.
    Experience,
    AtMax,
    /// What the player is to do (the bag, the beat, the rune game in its stages).
    HintBag,
    HintBeat,
    RuneWatch,
    RuneRepeat,
    RuneRight,
    RuneWrong,
    /// The notice at the start: the saved game is from a newer version (lines split by `\n`).
    NewerTitle,
    NewerBody,
    NewerPlay,
    NewerErase,
    /// The same notice for a save of an older version or a damaged one.
    UnreadableTitle,
    UnreadableBody,
    /// The question before the old save is erased.
    EraseTitle,
    EraseBody,
    EraseYes,
    EraseNo,
    /// The fight: the three choices, the result titles, "critical" and "level up".
    FightAttack,
    FightDefend,
    FightFlee,
    FightWon,
    FightLost,
    FightCritical,
    FightLevelUp,
    /// Why a game or a fight was refused: too little energy, or asleep.
    HintTooTired,
    HintAsleep,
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
        Key::GameBag => if de { "Schlagsack" } else { "Punch bag" },
        Key::GameRunes => if de { "Runen-Memory" } else { "Rune memory" },
        Key::GameMeditation => "Meditation",
        Key::Caught => if de { "Gefangen" } else { "Caught" },
        Key::Hits => if de { "Treffer" } else { "Hits" },
        Key::Rounds => if de { "Runden" } else { "Rounds" },
        Key::OnBeat => if de { "Im Takt" } else { "On the beat" },
        Key::Experience => if de { "Erfahrung" } else { "Experience" },
        Key::AtMax => "Maximum",
        Key::HintBag => if de { "Tippe den Sack!" } else { "Tap the bag!" },
        Key::HintBeat => if de { "Tippe im Takt!" } else { "Tap on the beat!" },
        Key::RuneWatch => if de { "Schau zu" } else { "Watch" },
        Key::RuneRepeat => if de { "Du bist dran" } else { "Your turn" },
        Key::RuneRight => if de { "Richtig!" } else { "Right!" },
        Key::RuneWrong => if de { "Falsch!" } else { "Wrong!" },
        Key::NewerTitle => if de { "Neuer Spielstand" } else { "Newer save" },
        Key::NewerBody => if de { "Auf dem Gerät liegt ein\nSpielstand einer neueren\nVersion des Spiels." } else { "The device holds a save\nfrom a newer version\nof the game." },
        Key::NewerPlay => if de { "Ohne Speichern spielen" } else { "Play without saving" },
        Key::NewerErase => if de { "Alten Stand löschen" } else { "Erase the old save" },
        Key::UnreadableTitle => if de { "Alter Spielstand" } else { "Old save" },
        Key::UnreadableBody => if de { "Der Spielstand auf dem\nGerät ist nicht mehr\nlesbar (alt oder defekt)." } else { "The save on the device\ncannot be read any more\n(old version or damaged)." },
        Key::EraseTitle => if de { "Wirklich löschen?" } else { "Really erase?" },
        Key::EraseBody => if de { "Der alte Spielstand ist\ndann für immer weg." } else { "The old save will be\ngone for good." },
        Key::EraseYes => if de { "Ja, löschen" } else { "Yes, erase" },
        Key::EraseNo => if de { "Abbrechen" } else { "Cancel" },
        Key::FightAttack => if de { "Schlag" } else { "Hit" },
        Key::FightDefend => if de { "Block" } else { "Guard" },
        Key::FightFlee => if de { "Flucht" } else { "Run" },
        Key::FightWon => if de { "Sieg!" } else { "Victory!" },
        Key::FightLost => if de { "Niederlage" } else { "Defeat" },
        Key::FightCritical => if de { "Treffer!" } else { "Critical!" },
        Key::FightLevelUp => if de { "Stufe hoch!" } else { "Level up!" },
        Key::HintTooTired => if de { "Zu müde!" } else { "Too tired!" },
        Key::HintAsleep => if de { "Er schläft!" } else { "Asleep!" },
    }
}

/// The name of an enemy kind.
pub fn enemy_name(lang: Language, kind: murlocgotchi_core::EnemyKind) -> &'static str {
    use murlocgotchi_core::EnemyKind;
    let de = lang == Language::De;
    match kind {
        EnemyKind::Boar => if de { "Keiler" } else { "Boar" },
        EnemyKind::Wolf => "Wolf",
        EnemyKind::Kobold => "Kobold",
        EnemyKind::Crab => if de { "Krabbe" } else { "Crab" },
        EnemyKind::Spider => if de { "Spinne" } else { "Spider" },
    }
}

/// The name of an attribute.
pub fn attribute_name(lang: Language, attribute: Attribute) -> &'static str {
    let de = lang == Language::De;
    match attribute {
        Attribute::Strength => if de { "Stärke" } else { "Strength" },
        Attribute::Agility => if de { "Beweglichkeit" } else { "Agility" },
        Attribute::Stamina => if de { "Ausdauer" } else { "Stamina" },
        Attribute::Intellect => if de { "Intelligenz" } else { "Intellect" },
        Attribute::Spirit => if de { "Willenskraft" } else { "Spirit" },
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
