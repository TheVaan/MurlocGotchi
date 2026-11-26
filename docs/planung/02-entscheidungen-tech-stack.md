# Entscheidungen & Tech-Stack (Stand 2026-11-26)

## Getroffene Entscheidungen
- Gehäuse: **Ruhestein** (stehend, Display ersetzt die Rune)
- Firmware: **Neubau von Grund auf in Rust**. TamaPoke (Fork: github.com/thevaan/TamaPoke, MIT) dient als Vorlage und Wissensquelle, besonders `CLAUDE.md`, `HANDOVER.md`, README-„Game manual“ und `pin_config.h`
- **Kein Browser-Spiel.** Für die Entwicklung gibt es einen Desktop-Simulator (SDL), analog zu TamaPokes `tools/emu`. Er ist ein reines Entwicklerwerkzeug und wird nicht ausgeliefert
- **Mikrofon wird nicht verwendet** (ES7210 bleibt uninitialisiert)
- Assets: Der Nutzer exportiert mit **wow.export** (bestehendes Tool). Wir liefern nur einen **einfachen Importer**, siehe `03-features-und-assets.md`. Repo und Firmware enthalten nur eigene Platzhalter-Assets
- Repository: github.com/TheVaan/MurlocGotchi, Hauptbranch `main`, Conventional Commits (Regeln in `CLAUDE.md`)

## Hardware
- Board ESP32-S3-Touch-AMOLED-1.75: Ø 48,96 mm, Bautiefe 10,4 mm, 3× M2-Löcher, 44 g, Taster PWR + BOOT seitlich, USB-C
- Chips und Pins (aus TamaPoke `pin_config.h`, auf dem Board verifiziert):
  - Display CO5300 über QSPI: SDIO0–3 = GPIO 4/5/6/7, SCLK 38, CS 12, RST 39, 80 MHz
  - Touch CST9217, I2C 0x5A: SDA 15, SCL 14, INT 11, RST 40
  - Audio-Codec ES8311 (I2C 0x18) über I2S: MCLK 42 (nicht 16!), BCLK 9, WS 45, DOUT 8, DIN 10, Verstärker-Enable (PA) 46
  - SD: CLK 2, CMD 1, DATA 3, CS 41
  - AXP2101 (PMU, PWR-Taster, Akku; BLDO1 = Display-Versorgung), PCF85063 (RTC), QMI8658 (IMU), TCA9554 (IO-Expander)
  - ESP32-S3R8: 8 MB PSRAM (OPI), 16 MB Flash
- Framebuffer 466×466×16 bit ≈ 434 KB im PSRAM (wie TamaPoke)
- Akku 34 × 51 × 8 mm, Lautsprecher 31 × 20 × 8 mm (8 Ω, 2 W)

## Gehäuse (Ruhestein)
- Referenz-STL von MakerWorld: **stehender Stein** 63,6 B × 55 T × 79,7 H mm, flache Standfläche, Spiral-Rune vorne mit ca. Ø 40 mm. Nur als Inspiration nutzen (Lizenz des Originals beachten) und ein eigenes Modell bauen
- Das Gerät **steht** auf dem Tisch, das Display sitzt vorne leicht nach hinten geneigt (ca. 10–15°)
- Display Ø 49 mm in 64 mm Breite lässt nur ca. 7 mm Rand. Darum auf ca. **72 × 60 × 88 mm** skalieren, damit ein Rune-artiger Rahmenring um das Display passt
- Innenraum: Board vorne; Akku hochkant dahinter; Lautsprecher unten, abstrahlend nach unten oder hinten über ein Gitter
- Teilung: Frontschale mit Display-Rahmen und Rückschale, Heat-Inserts M2/M3; Board an den 3× M2-Löchern verschraubt
- Aussparungen: USB-C (Position am Board messen), PWR-Tasterverlängerung, BOOT über ein Loch zugänglich, SD-Karte durch Öffnen des Rückdeckels
- Optional: Rune-Rahmen zweifarbig (AMS), Stein in PETG matt grau

## Rust-Stack
| Variante | Beschreibung |
|---|---|
| **A: esp-hal + Embassy (no_std, async)** | Bevorzugt. CO5300- und CST9217-Treiber selbst schreiben, mit dem Init-Ablauf aus Arduino_GFX/SensorLib als Vorlage |
| **B: esp-idf-svc (std)** | Fallback, falls QSPI oder DMA unter esp-hal blockiert; dann C-Komponenten (esp_lcd_co5300, ES8311) über Bindings |

### Crates
- `core` (no_std): Spiellogik, Stats, Zeit, Evolution, Kampf, Save-Format. Unit-Tests auf dem PC
- `assets-format` (no_std): Format und Decoder für Sprites, Hintergründe, Icons und Sounds
- `firmware`: Treiber, Renderer, Audio, Power, SD, serielles PUT-Protokoll
- `sim` (std): Desktop-Simulator, der `core` + Renderer mit SDL ausführt; Screenshot-Modus für Tests
- `importer`: Web-App (TypeScript + three.js), siehe Dokument 03

### Phase-0-Spike (entscheidet zwischen A und B)
Siehe `docs/auftraege/phase-0-hardware-spike.md`.

## Rechtliche Leitplanken (kein Rechtsrat)
- Keine Blizzard-Dateien in Repo, Release oder Importer; der Import läuft ausschließlich lokal beim Nutzer (Vorbilder: devilutionX, OpenMW)
- Neutraler Projektname, keine Logos, Hinweis „inoffizielles Fanprojekt“, keine Monetarisierung
- Ruhestein-Gehäuse nur privat; für eine Veröffentlichung eine generische Steinform
