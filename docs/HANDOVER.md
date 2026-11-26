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
  - Aufgabe 4 (CO5300): QSPI + DMA mit esp-hal läuft. Testbild (8 Farbbalken, Grauverlauf, Kreis am Rand, Kreuz, wanderndes Quadrat) ist auf dem Panel korrekt, Spaltenoffset 6 stimmt. **Gemessen: 40 MHz, Flush 24 ms, ≈ 36 fps (Ziel ≥ 20).** Details und die Falle mit 80 MHz in HARDWARE.md. Code in `firmware/src/display.rs` (`Display`: `init`, `write_cmd`, `flush`, `set_brightness`, `display_on`, `fill_rect`, `circle_outline`)
  - Aufgabe 5 (Helligkeit, Aus/An): Dimmen per `0x51` (Dreieckswelle) sichtbar, PWR-Kurzdruck schaltet das Display aus und an (`0x28`/`0x29`, Bild kommt unverändert zurück), PWR-Langdruck (≈ 2 s) schaltet die Welle ein/aus. Alle Taster-Zähler im Log stimmen mit den Bedienungen überein
  - Aufgabe 6 (Sprite-Blitting): Ein generiertes 240×240-Sprite mit 8 Frames und weichem Alpha-Rand springt über einen vorgerenderten Hintergrund (`firmware/src/scene.rs`), Dirty-Rect-Flush gegen Tearing. Auf dem Panel flüssig, ohne Spuren und ohne sichtbares Tearing, Farben korrekt. **Gemessen: 30,0 fps (festes Raster), Zeichnen 21,6 ms (Restore 9,9 + Blit 11,7), Flush 9,1 ms, Arbeit pro Bild 30,8 ms von 33,3 ms, 0 überzogene Frames.** Wichtigster Hebel war der CPU-Takt (240 MHz). **Nicht erfüllt:** die Zielgröße ~31 KB pro Frame aus dem Render-Test, denn die Frames liegen hier unkomprimiert im PSRAM (172 KB je Frame inkl. Alpha); die Transparenz-RLE in `crates/assets-format` ist noch nicht gebaut
  - Aufgabe 7 (Touch CST9217): INT-Flanken per GPIO-Interrupt gezählt, gelesen wird nur nach einer Flanke. Paint-Test (`firmware/src/touch.rs`, `TOUCH_TEST` in `main.rs`): Punkte an der richtigen Stelle in allen vier Quadranten, Strich folgt dem Finger, Gesten Tap und Wisch in alle vier Richtungen erkannt (Endstand: 5 Taps, je 1 Wisch pro Richtung, 153 Flanken = 153 Lesevorgänge, 0 Fehler). Zwei Fallen mit Ursache und Lösung in HARDWARE.md (Lesen nur nach Flanke, I2C-Software-Timeout)
  - Aufgabe 8 (RTC PCF85063): Lesen und Setzen laufen, die Zeit überlebt einen MCU-Reset (RTC − Host-Uhr vorher −245 s, nachher −245 s). Uhr-Demo mit Siebensegmentziffern (`firmware/src/clock.rs`, `DEMO` in `main.rs`): Uhrzeit, Datum, Wochentag; Wischen und PWR-Langdruck stellen die Zeit. `hw-drivers::pcf85063` kann jetzt Unix-Zeit umrechnen, Zeiten verschieben und auf Plausibilität prüfen (7 neue Tests). Die RTC hielt zu Beginn einen falschen, aber gültigen Wert; ihre absolute Zeit steht aktuell ≈ 4 min falsch (Langdruck korrigiert das)
  - Aufgabe 9 (ES8311 + I2S): Codec-Init (aus TamaPoke) und I2S-Ausgabe laufen, Töne kommen sauber aus dem Lautsprecher, im Leerlauf völlig ruhig. Jingle beim Start, Piep bei Tipper, zwei Töne bei Wisch, Verstärker (GPIO 46) nur bei Bedarf an. Neu in `hw-drivers`: `es8311` (Init-Tabelle, Lautstärke, Mute) und `tone` (Rechteck-Sequenzer mit Rampen), zusammen 11 neue Tests. Firmware: `firmware/src/audio.rs` mit zirkulärem DMA. Zwei Fallen mit Ursache und Lösung in HARDWARE.md: der Verstärker braucht ca. 100 ms zum Hochlaufen, und esp-hal meldet DMA-Platz nur in ganzen Deskriptoren
  - Aufgabe 10 (microSD): Die Karte läuft im SPI-Modus auf SPI3 mit `embedded-sdmmc 0.10`. Datei schreiben, lesen und vergleichen sowie Verzeichnis auflisten funktionieren (`firmware/src/sd.rs`, Selbsttest einmal beim Start, Ergebnis im Statuslog). **Gemessen: Lesen 606 / 828 / 912 / 1016 KB/s bei 10 / 20 / 26 / 40 MHz, Schreiben 261 KB/s bei 20 MHz** (alle Daten korrekt). Die Karte ist CPU-gebunden; Details und Folgerung für das Sprite-Streaming in HARDWARE.md. Auf der Karte liegt jetzt `MG_TEST.TXT` (54 Byte)
- Board bestätigt: ESP32-S3 (Rev. v0.2), 16 MB Flash, 40-MHz-Quarz, MAC `28:84:85:8d:75:80`
- `docs/HARDWARE.md` (Pins, Adressen, Init-Reihenfolge, Stolperfallen inkl. WSL-Setup)

## Offen (Reihenfolge laut Auftrag)
0. Die Firmware läuft auf festem 30-fps-Raster (`FRAME_US`) mit Log alle 10 s. Reserve pro Bild nur ≈ 2,5 ms: Für das echte Spiel Zeichenarbeit senken (Sprite-RLE statt Alpha-Array, nur Sprite-Rechteck statt Union alt/neu restaurieren, Hintergrund bei statischen Szenen weglassen)
1. Aufgaben 11–12: IMU, Sleep. SD: schnelleres Lesen (SPI mit DMA, Mehrblock-Lesen) und das Verhalten bei gezogener Karte und exFAT sind offen. Audio: Der erste Ton nach längerer Ruhe kommt wegen des Verstärker-Hochlaufs ca. 150 ms nach dem Auslöser; ein Lautstärke-Regler und Wiedergabe von Samples (statt Rechteck) fehlen noch. `AUDIO_ENABLED` in `main.rs` schaltet das Audio zum Debuggen ab. Mit `DEMO` in `main.rs` lässt sich zwischen Sprite-Szene (Aufgabe 6), Touch-Paint (7) und Uhr (8) wählen. Offen aus Aufgabe 6: Transparenz-RLE in `crates/assets-format` (Zielgröße ≈ 31 KB pro Frame)
2. Alle Register/Befehle in `hw-drivers` gegen das Board prüfen (in HARDWARE.md als [ungeprüft] markiert), insbesondere CO5300-Init, AXP2101-Register, CST9217-Frameformat
3. Messwerte nachtragen: Stromaufnahme (fps und SD-Durchsatz sind gemessen)
4. Einmalige Boot-Meldungen sieht man über USB/IP nicht, weil der Host erst nach dem Reset und der Neu-Enumerierung mitliest (so beobachtet, Ursache nicht weiter geprüft). Für Diagnosen eine Zeile in der Schleife wiederholen

## Messwerte
- Framebuffer 434 312 Byte in PSRAM
- Display: Vollbild-Flush 24,0 ms bei 40 MHz QSPI, ≈ 36 fps ungebremst inklusive Zeichnen und PMU-Abfrage (bei 80 MHz würden es 60 fps, aber das Bild ist dort verfälscht). Mit festem Raster 30,0 fps, größter Bildabstand 33,3 ms, 0 überzogene Frames in 10 s (Arbeit pro Bild 27,9 ms). Sichtbar bleiben kurzes Tearing alle ~6 s und ein Hänger pro Log-Zeile
- microSD (SPI-Modus, 1 MiB sequenziell, mit CRC): Lesen 606 / 828 / 912 / 1016 KB/s bei 10 / 20 / 26 / 40 MHz, Schreiben 261 KB/s bei 20 MHz; die CPU ist der Engpass (blockierendes SPI)
- Audio: 16 kHz exakt, 0 DMA-Fehler; Verstärker-Hochlauf ca. 100 ms
- Noch offen: Stromaufnahme

## Empfehlung zur Variante
**Variante A (esp-hal) kann festgeschrieben werden.** Nach der Regel im Auftrag gilt: Laufen 1–10 mit esp-hal, wird diese Variante festgeschrieben. Das ist jetzt der Fall: Boot und USB-Log, PSRAM-Framebuffer, PMU, QSPI-Display mit DMA (30 fps im Raster, 36 fps ungebremst; Ziel ≥ 20), Helligkeit und Aus/An, Sprites mit Alpha, Touch mit INT-Gating, RTC, Audio über ES8311 und I2S, microSD. Es war kein Wechsel auf esp-idf-svc nötig, `esp_lcd_co5300` wurde nicht gebraucht. Grenzen, die man kennen sollte: Die SD-Karte liest im SPI-Modus nur rund 1 MB/s (CPU-gebunden, esp-hal hat keinen SDMMC-Host), und die Zeichenarbeit lässt pro Bild nur etwa 2,5 ms Reserve. **Embassy wurde bisher nicht ausprobiert:** Alles läuft blockierend in einer Hauptschleife mit festem Raster. Ob für das Spiel Embassy nötig ist (z. B. Hintergrund-DMA für SD-Streaming), ist offen und gehört in die Planung der nächsten Phase. `hw-drivers` bleibt in beiden Varianten nutzbar. Die Entscheidung selbst trifft der Auftraggeber.

## Arbeitsumgebung (Windows)
- Toolchain in WSL2 (Ubuntu), `~/export-esp.sh` wird über `.bashrc` geladen
- Flash: `cargo build --release` im Ordner `firmware/`, dann `espflash flash --chip esp32s3 --port /dev/ttyACM0 --after watchdog-reset <elf>`; ein reiner `cargo run` startet über usbipd nicht zuverlässig (Reset-Problem, siehe HARDWARE.md)
- Git-Befehle unter Windows ausführen (WSL-Git sieht wegen CRLF fast alle Dateien als geändert)
