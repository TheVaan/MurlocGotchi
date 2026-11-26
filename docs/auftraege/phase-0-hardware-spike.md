# Arbeitsauftrag Phase 0: Hardware-Spike in Rust

**Für:** Sonnet-Agent(s). **Ziel:** Nachweisen, dass alle benötigten Hardware-Funktionen des Waveshare ESP32-S3-Touch-AMOLED-1.75 aus Rust heraus laufen, und festlegen, ob wir **esp-hal + Embassy (no_std)** verwenden oder auf **esp-idf-svc (std)** ausweichen.

Pflichtlektüre vorab: `CLAUDE.md` (Git- und Asset-Regeln) und `docs/planung/02-entscheidungen-tech-stack.md`. Referenzimplementierung in C++: github.com/thevaan/TamaPoke (MIT), vor allem `pin_config.h`, `TamaPoke.ino` (setup), `rtcbat.cpp`, `audio.cpp`, `sdmon.cpp`, `CLAUDE.md`. Hardware-Doku: docs.waveshare.com/ESP32-S3-Touch-AMOLED-1.75.

## Rahmen
- Entwickler-Rechner: Mac (zsh, VS Code). Toolchain: `espup` (Xtensa-Rust), `espflash`, Projektvorlage über `esp-generate`
- Repo-Struktur (Cargo-Workspace) direkt anlegen, auch wenn Phase 0 nur `firmware` füllt:
  ```
  /crates/core           (leer, no_std, Platzhalter)
  /crates/assets-format  (leer, no_std, Platzhalter)
  /firmware              (Spike)
  /docs                  (HANDOVER.md, HARDWARE.md)
  ```
- Branch `feat/phase-0-hardware-spike`, Conventional Commits, PR nach `main`
- **Keine Blizzard-Dateien im Repo.** Test-Grafiken generiert oder selbst erstellt
- Mikrofon (ES7210) wird **nicht** verwendet
- Lizenz: MIT; TamaPoke in den Credits nennen, wenn Init-Sequenzen übernommen werden

## Bekannte Stolperfallen (aus TamaPoke, auf dem Board verifiziert)
1. **Display-Stromversorgung:** Das Panel (OLED VDD) hängt am **BLDO1-Rail des AXP2101**. Es muss **vor** dem Display-Init auf 3,3 V gesetzt und eingeschaltet werden, sonst bleibt der Bildschirm nach einem PMU-Reset schwarz
2. **CO5300:** QSPI mit 80 MHz (bei Bildfehlern 40 MHz testen); 466×466; **Spalten-Offset 6** (Arduino_GFX: `Arduino_CO5300(bus, RST, 0, 466, 466, 6, 0, 0, 0)`). Init-Sequenz aus Arduino_GFX `Arduino_CO5300.cpp` portieren. Vollbild-Framebuffer RGB565 = 434 KB → **PSRAM (OPI)**
3. **I2C-Bus (SDA 15, SCL 14)** wird von Touch (0x5A), AXP2101, PCF85063, ES8311 (0x18), QMI8658 und TCA9554 geteilt → Shared-Bus (z. B. `embedded-hal-bus`), Timeout ca. 50 ms
4. **CST9217-Touch:** Init schlägt beim ersten Mal manchmal fehl → bis zu 3 Versuche mit 150 ms Pause. Nach dem Lesen der ID bleibt der Chip im Kommandomodus → **Hardware-Reset (TP_RESET 40) nach dem Init**. Koordinaten **X und Y spiegeln** (Panel ist um 180° gedreht). Lesen nur, wenn **INT (GPIO 11, active-low)** ausgelöst hat, sonst hängt der Bus, wenn der Touch schläft
5. **ES8311:** MCLK ist **GPIO 42** (nicht 16). Init-Sequenz aus `audio.cpp` (ursprünglich aus Espressif esp-bsp). Verstärker-Enable PA = GPIO 46
6. **AXP2101:** PWR-Taster über IRQ (kurz/lang); Akkustand höchstens alle ~2 s abfragen (Cache), sonst flackert die Anzeige

## Aufgaben & Abnahmekriterien
| # | Aufgabe | Abnahme |
|---|---|---|
| 1 | Projekt-Setup, Workspace, Flash-Skript (`cargo run` → espflash + Monitor) | Build und Flash auf dem Mac mit einem Befehl, Log über USB-CDC |
| 2 | PSRAM aktivieren, Heap im PSRAM | 434-KB-Framebuffer lässt sich allozieren |
| 3 | AXP2101-Treiber (minimal): BLDO1 an, Akku-%, Laden ja/nein, USB ja/nein, PWR-Taster-IRQ | Werte im Log plausibel; Kurzdruck wird erkannt |
| 4 | CO5300-Treiber über QSPI (half-duplex quad, DMA) | Testbild (Farbbalken + Kreis am Rand → Offset prüfen); **Vollbild-Flush ≥ 20 fps**, fps im Log |
| 5 | Helligkeit (CO5300-Befehl) + Display aus/an | Dimmen sichtbar, Display aus/an per PWR-Kurzdruck |
| 6 | Sprite-Blitting mit Alpha (RGB565 + Alpha bzw. Transparenz-RLE) auf Hintergrund, animiert | Ein generiertes Test-Sprite (240×240, 8 Frames) läuft flüssig; Zielgröße aus dem Render-Test: ~31 KB pro Frame |
| 7 | CST9217-Touch mit INT-Gating | Tippen zeichnet einen Punkt an der richtigen Stelle (alle 4 Quadranten); Wischgeste erkannt |
| 8 | PCF85063 RTC lesen und setzen | Zeit überlebt einen Reset |
| 9 | ES8311 + I2S | Piepton bzw. kurzer Jingle aus generierter PCM; PA an/aus |
| 10 | microSD (SPI- oder SDMMC-Modus, FAT) | Datei schreiben, lesen, auflisten; Lesedurchsatz für Sprite-Streaming messen |
| 11 | QMI8658 (optional) | Schütteln wird im Log erkannt |
| 12 | Light-Sleep/Deep-Sleep mit Aufwachen per PWR oder Touch | Aufwachen funktioniert, Stromaufnahme grob notiert |

## Entscheidungsregel
- Laufen 1–10 mit **esp-hal + Embassy**: Diese Variante wird festgeschrieben
- Blockiert insbesondere Punkt 4 (QSPI/DMA/fps) nach angemessenem Aufwand: Wechsel auf **esp-idf-svc** und Nutzung der C-Komponente `esp_lcd_co5300` (bzw. ES8311 aus der ESP Component Registry). Begründung dokumentieren

## Abgabe
- Lauffähiger Spike im Repo, kleine Commits
- `docs/HARDWARE.md`: alle Pins, Adressen, Init-Reihenfolge und Stolperfallen (aktualisierte Version der Liste oben)
- `docs/HANDOVER.md`: Stand, gemessene fps, SD-Durchsatz und Stromwerte, offene Punkte, Empfehlung zur Variante
- Kurze Demo-Firmware: Testbild → animiertes Sprite → Touch-Punkte → Ton beim Tippen
