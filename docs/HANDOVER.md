# Übergabe Phase 0 (Stand 2026-11-26, nach erstem Lauf auf dem Board)

## Wichtigster Hinweis
Die erste Sitzung lief ohne Board. Die zweite lief auf einem Windows-PC mit WSL2 + usbipd (Aufbau siehe `docs/HARDWARE.md`, Abschnitt „Entwicklung unter Windows“). **Aufgabe 1 und 2 sind auf dem Board abgenommen**, alles andere ist weiter offen. Die Entscheidung A (esp-hal + Embassy) vs. B (esp-idf-svc) ist **nicht** getroffen; sie hängt an Aufgabe 4 (CO5300 über QSPI + DMA).

## Erledigt
- Cargo-Workspace: `crates/core`, `crates/assets-format` (Platzhalter), `crates/hw-drivers`; `firmware/` liegt bewusst außerhalb des Workspaces (eigene Toolchain)
- `crates/hw-drivers` (no_std, `embedded-hal` 1.0, 16 Unit-Tests auf dem PC grün, clippy sauber):
  - `axp2101`: BLDO1 an/aus, Akku-%, Laden, USB, PWR-Taster, `BatteryCache` (2 s)
  - `co5300`: Init-Sequenz, QSPI-Befehlswort, Fensterberechnung mit Spaltenoffset 6, Helligkeit
  - `cst9217`: Report-Parser, X/Y-Spiegelung; `gesture`: Tap/Wisch
  - `pcf85063`: BCD-Zeit lesen/setzen, Oszillator-Stopp-Flag
  - `sprite`: Alpha-Blit RGB565 mit Clipping, generiertes Test-Sprite
- `firmware/` baut mit esp-hal 1.0 (die Versionen aus dem Gedächtnis passten) und **läuft auf dem Board**:
  - Aufgabe 1 (Boot, USB-Log): Zeilen kommen vollständig an
  - Aufgabe 2 (PSRAM): 434 312 Byte (466×466×2) Framebuffer als `Vec<u16>` in PSRAM allokiert
  - Aufgabe 3 (AXP2101): I2C0 (GPIO 15/14, 400 kHz) als Shared-Bus (`RefCell` + `embedded-hal-bus`), Bus-Scan, BLDO1 3,3 V an, Akku-%, USB, Laden, PWR-Kurzdruck laufen auf dem Board (Details und Lücken in HARDWARE.md). Das Log zeigt pro Sekunde `I2C found`, `PMU id/rail/irq` und `PMU bat/usb/chg/short/long`
- Board bestätigt: ESP32-S3 (Rev. v0.2), 16 MB Flash, 40-MHz-Quarz, MAC `28:84:85:8d:75:80`
- `docs/HARDWARE.md` (Pins, Adressen, Init-Reihenfolge, Stolperfallen inkl. WSL-Setup)

## Offen (Reihenfolge laut Auftrag)
1. Aufgaben 4–12: CO5300 über QSPI+DMA (kritisch für die Entscheidung), Touch-INT, RTC, ES8311+I2S, SD, IMU, Sleep. Als Nächstes Aufgabe 4: Das Display ist der wichtigste offene Prüfstein
2. Alle Register/Befehle in `hw-drivers` gegen das Board prüfen (in HARDWARE.md als [ungeprüft] markiert), insbesondere CO5300-Init, AXP2101-Register, CST9217-Frameformat
3. Messwerte nachtragen: fps (Ziel ≥ 20), SD-Durchsatz, Stromaufnahme
4. Einmalige Boot-Meldungen sieht man über USB/IP nicht, weil der Host erst nach dem Reset und der Neu-Enumerierung mitliest (so beobachtet, Ursache nicht weiter geprüft). Für Diagnosen eine Zeile in der Schleife wiederholen

## Messwerte
Keine (fps, SD-Durchsatz, Strom). Einzig gemessen: Framebuffer 434 312 Byte in PSRAM.

## Empfehlung zur Variante
Noch keine. Vorschlag: Aufgabe 4 zuerst mit esp-hal (SPI2 quad + DMA) probieren; scheitert das nach angemessenem Aufwand, auf esp-idf-svc mit `esp_lcd_co5300` wechseln und hier begründen. `hw-drivers` bleibt in beiden Varianten nutzbar.

## Arbeitsumgebung (Windows)
- Toolchain in WSL2 (Ubuntu), `~/export-esp.sh` wird über `.bashrc` geladen
- Flash: `cargo build --release` im Ordner `firmware/`, dann `espflash flash --chip esp32s3 --port /dev/ttyACM0 --after watchdog-reset <elf>`; ein reiner `cargo run` startet über usbipd nicht zuverlässig (Reset-Problem, siehe HARDWARE.md)
- Git-Befehle unter Windows ausführen (WSL-Git sieht wegen CRLF fast alle Dateien als geändert)
