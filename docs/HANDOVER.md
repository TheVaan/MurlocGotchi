# Übergabe Phase 0 (Stand 2026-11-26)

## Wichtigster Hinweis
Diese Sitzung lief in einer Cloud-Umgebung **ohne Board, ohne Xtensa-Toolchain (espup) und ohne espflash**. Es konnte nichts auf dem Gerät gemessen oder ausprobiert werden. Die Abnahmekriterien des Auftrags sind deshalb **größtenteils offen**; die Entscheidung A (esp-hal + Embassy) vs. B (esp-idf-svc) ist **nicht** getroffen.

## Erledigt
- Cargo-Workspace: `crates/core`, `crates/assets-format` (Platzhalter), `crates/hw-drivers` (neu, siehe unten); `firmware/` liegt bewusst außerhalb des Workspaces (eigene Toolchain)
- `crates/hw-drivers` (no_std, `embedded-hal` 1.0, 16 Unit-Tests auf dem PC grün, clippy sauber):
  - `axp2101`: BLDO1 an/aus, Akku-%, Laden, USB, PWR-Taster, `BatteryCache` (2 s)
  - `co5300`: Init-Sequenz, QSPI-Befehlswort, Fensterberechnung mit Spaltenoffset 6, Helligkeit
  - `cst9217`: Report-Parser, X/Y-Spiegelung; `gesture`: Tap/Wisch
  - `pcf85063`: BCD-Zeit lesen/setzen, Oszillator-Stopp-Flag
  - `sprite`: Alpha-Blit RGB565 mit Clipping, generiertes Test-Sprite
- `firmware/`: Gerüst (Aufgabe 1/2): esp-hal 1.0, USB-Log, PSRAM-Heap, 434-KB-Framebuffer. **Nie gebaut**; Crate-Versionen und esp-hal-API müssen auf dem Mac geprüft und ggf. angepasst werden (`esp-generate` als Gegenprobe)
- `docs/HARDWARE.md`

## Offen (Reihenfolge laut Auftrag)
1. Auf dem Mac: `espup install`, `cargo install espflash esp-generate`, `cd firmware && cargo run` – Gerüst zum Laufen bringen
2. Aufgaben 3–12: I2C-Glue (Shared-Bus), CO5300 über QSPI+DMA (kritisch für die Entscheidung), Touch-INT, RTC, ES8311+I2S, SD, IMU, Sleep
3. Alle Register/Befehle in `hw-drivers` gegen das Board prüfen (in HARDWARE.md als [ungeprüft] markiert), insbesondere CO5300-Init, AXP2101-Register, CST9217-Frameformat
4. Messwerte nachtragen: fps (Ziel ≥ 20), SD-Durchsatz, Stromaufnahme

## Messwerte
Keine.

## Empfehlung zur Variante
Noch keine. Vorschlag: Aufgabe 4 zuerst mit esp-hal (SPI2 quad + DMA) probieren; scheitert das nach angemessenem Aufwand, auf esp-idf-svc mit `esp_lcd_co5300` wechseln und hier begründen. `hw-drivers` bleibt in beiden Varianten nutzbar.
