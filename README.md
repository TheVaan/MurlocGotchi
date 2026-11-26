# MurlocGotchi

Ein selbstgebautes Tamagotchi im Warcraft-Stil: Ein Murloc schlüpft aus dem Ei, will gefüttert, trainiert, gesäubert und bespielt werden und kämpft gegen wilde Kreaturen. Die Hardware ist ein Waveshare ESP32-S3-Touch-AMOLED-1.75 (466×466, rund) in einem 3D-gedruckten Ruhestein-Gehäuse.

Inspiriert von [TamaPoke](https://github.com/socquique/TamaPoke) (MIT); die Firmware ist ein Neubau in Rust.

> **Inoffizielles, nicht-kommerzielles Fanprojekt.** Nicht mit Blizzard Entertainment verbunden. Dieses Repository enthält **keine** Spieldateien. Wer Original-Grafiken möchte, exportiert sie aus der eigenen Spielinstallation und importiert sie lokal; ohne Import läuft das Spiel mit eigenen Platzhalter-Grafiken.

## Status

Planungsphase abgeschlossen, Phase 0 (Hardware-Spike in Rust) steht an. Siehe [`docs/`](docs/).

| Bereich | Dokument |
|---|---|
| Entscheidungen, Hardware, Tech-Stack | [`docs/planung/02-entscheidungen-tech-stack.md`](docs/planung/02-entscheidungen-tech-stack.md) |
| Spielumfang, Attribute, Kämpfe, Asset-Import | [`docs/planung/03-features-und-assets.md`](docs/planung/03-features-und-assets.md) |
| Ergebnisse Client-/Export-Check | [`docs/planung/04-client-check.md`](docs/planung/04-client-check.md) |
| Arbeitsauftrag Phase 0 | [`docs/auftraege/phase-0-hardware-spike.md`](docs/auftraege/phase-0-hardware-spike.md) |

## Struktur (geplant)

```
crates/core           Spiellogik (no_std, auf dem PC testbar)
crates/assets-format  Sprite-/Sound-Format, gemeinsam für Firmware und Importer
firmware/             ESP32-S3-Firmware (Rust)
sim/                  Desktop-Simulator (nur Entwicklung)
importer/             Web-App: Firmware flashen + Assets importieren
tools/render-poc/     Machbarkeitstest: Sprites aus wow.export-glTF rendern
case/                 Gehäuse (Ruhestein)
docs/                 Planung, Arbeitsaufträge, Übergaben
```

## Lizenz

Code: MIT. Spielinhalte von Warcraft/World of Warcraft © Blizzard Entertainment, nicht Teil dieses Repositorys.
