# Arbeitsauftrag Phase 1: MVP (Pflege-Spiel mit Platzhaltern)

**Für:** Sonnet-Agent(s). **Ziel:** Ein spielbares Pflege-Spiel auf dem Board: Gebiet wählen, Ei ausbrüten, Murloc pflegen, wachsen lassen, speichern, Einstellungen, mit **eigenen Platzhalter-Assets**. Die Spiellogik läuft zuerst und vollständig auf dem PC (Unit-Tests, Desktop-Simulator), danach wird sie in die Firmware eingebunden. Kämpfe, Attribute, Trainingsspiele und Spezialisierung sind **nicht** Teil dieser Phase (Phase 2).

Pflichtlektüre vorab:
- `CLAUDE.md` (Git-, Asset- und Sprachregeln)
- `docs/planung/02-entscheidungen-tech-stack.md` und `03-features-und-assets.md` (Spielablauf, „Übernehmen aus TamaPoke“, Priorisierung)
- `docs/HANDOVER.md` und `docs/HARDWARE.md` (was Phase 0 gebaut und gemessen hat, inklusive der Fallen)
- TamaPoke (github.com/thevaan/TamaPoke, MIT): README „Game manual“ und `CLAUDE.md`, für die **Spielwerte** (Drain-Raten, Kot, Slip-ups, Level pro Stunde, Schlaf-Untergrenzen, Lieblingsspeise). Nichts erfinden, was dort schon festgelegt ist

## Ergebnis aus Phase 0, das hier gilt
- **Variante A (esp-hal, blockierend, eine Hauptschleife mit festem 30-fps-Raster)** ist gesetzt. Embassy wird nicht eingeführt, außer eine Aufgabe unten zeigt nachweislich, dass es nötig ist (dann begründen und mit dem Auftraggeber abstimmen)
- Zeichenbudget: bei 30 fps bleiben ≈ 2,5 ms Reserve pro Bild. Nur geänderte Rechtecke senden (`flush_rect`), keine Vollbild-Flushes im Normalbetrieb. Tierchen-Animation mit **12 fps** ist von der SD-Karte machbar (86 % Auslastung beim Streaming, 40 % mit Preload); Hintergründe und Icons gehören in den PSRAM
- Audio: nur kurze Effekte (Rechteck-Sequenzer `hw-drivers::tone`). Es gibt noch **Knarzen am Tonende unter hoher CPU-Last** (ungeklärt); Effekte deshalb kurz halten und nicht neben schwerer Zeichenarbeit starten
- Strom: PWR kurz = Leichtschlaf (Naps von 100 ms, dazwischen Taste und Touch abfragen), PWR 3 s = Aus (PMU-Abschaltung), PWR drücken = an. Die Logik steht in `hw-drivers::power_button` und in `Demo::Sleep`; sie ist **zu übernehmen**, das Wischen in den Schlaf entfällt. Die Stromaufnahme ist unmessbar geblieben
- Zeit kommt vom RTC-Chip PCF85063 (UTC-Sekunden), **nie** vom Schlaf-Timer (läuft 10 % zu schnell)
- Toolchain: WSL2 + usbipd (Aufbau in `docs/HARDWARE.md`). Nach jedem Leichtschlaf-Test muss RESET gedrückt werden, bevor geflasht wird

## Rahmen
- Branches pro Block (`feat/core-…`, `feat/sim-…`, `feat/firmware-…`), kleine Commits, PR nach `main`; Regeln in `CLAUDE.md`
- **Keine Blizzard-Dateien.** Alle Grafiken und Töne in dieser Phase sind **selbst generiert** (Skript oder von Hand), Platzhalter-Murloc darf ein einfacher gezeichneter Fisch-Frosch aus Formen sein
- Spiellogik in `crates/core` (no_std, **ohne Zeit- und Zufallsquelle**: beides kommt als Parameter bzw. Trait, damit die Tests deterministisch sind), mit Unit-Tests auf dem PC
- Text auf dem Gerät: Deutsch und Englisch (Tabelle mit Schlüsseln, keine Strings im Logik-Code)
- Code und Kommentare Englisch, Planungs- und Übergabedokumente in `docs/` Deutsch

## Architektur (Vorschlag, bei Abweichung begründen)
```
/crates/core        Spiellogik: Zustand, Tick, Aktionen, Wachstum, Save-Format. no_std
/crates/ui          Zeichnen: Szenen, Sprites, Schrift, Layout in einen RGB565-Puffer. no_std
/crates/sim         Desktop-Simulator (std, SDL2) für core + ui, mit Screenshot-Modus
/crates/hw-drivers  bleibt wie in Phase 0
/firmware           Hauptschleife, Treiber-Glue, Audio, Speicher, Strom
```
- `ui` benutzt `hw-drivers::sprite` und `clock::draw_number`-artige Bausteine; der Renderer ist **derselbe Code** in Simulator und Firmware (nur der Framebuffer unterscheidet sich)
- `core` kennt keine Pixel, `ui` keine Spielregeln; die Firmware verbindet beide

## Aufgaben & Abnahmekriterien
| # | Aufgabe | Abnahme |
|---|---|---|
| 1 | **Spielwerte festlegen:** Tabelle aus dem TamaPoke-Manual übernehmen und anpassen: Bedürfnisse (Hunger, Freude, Energie, Hygiene) mit Drain pro Stunde, Kot und Slip-ups, Futtersorten und Lieblingsspeise, Wachstum (Level pro Stunde), Schlaf-Untergrenzen, Offline-Obergrenze. Als `docs/planung/05-spielwerte-phase-1.md` ablegen | Dokument liegt vor, jeder Wert mit Quelle (TamaPoke-Stelle oder „neu“) und kurzer Begründung; Auftraggeber nimmt ab, **bevor** Aufgabe 2 beginnt |
| 2 | **`core`: Zustand und Tick.** Struktur `Game` mit Bedürfnissen, Alter/Level, Phase (Ei, Baby, Murloc), Hautfarbe, Gebiet, Kot, Schlaf, Streichel-Zähler; `tick(now_unix)` rechnet beliebig lange Zeiträume nach (auch Offline) und ist ohne Wanduhr testbar | Tests: Drain über 1 h/24 h/Offline-Obergrenze stimmt mit der Tabelle, Zeit läuft nicht rückwärts (RTC-Sprung zurück wird abgefangen), Grenzen 0–100 gehalten |
| 3 | **`core`: Aktionen.** Füttern (3 Sorten + Leckerei, Lieblingsspeise versteckt), Spielen, Säubern, Streicheln, Schlafen/Aufwecken, Ei antippen (3×) oder abwarten; Schlüpfen würfelt die Hautfarbe | Tests je Aktion mit Zufallsquelle als Parameter; Überfüttern, Aktion bei Schlaf, Aktion im Ei werden korrekt abgelehnt |
| 4 | **`core`: Nachtschlaf und Gebiete.** Automatischer Nachtschlaf (0–6 Uhr Ortszeit), Gebietswahl mit den 6 Gebieten (nur Hintergrund und Tag/Nacht), Zeitzone als Einstellung | Tests für Tag/Nacht-Grenzen und Zeitzonen-Versatz |
| 5 | **`core`: Speicherformat.** Serialisierung mit Versionsnummer und CRC, Migration bei neuer Version (überholt 2026-11-30: keine Migration, siehe `docs/planung/06-speicherformat.md`), Einstellungen (Sprache, Helligkeit, Lautstärke, Zeitzone, Gebiet) im selben Format. Zwei Slots wechselnd, damit ein Abbruch beim Schreiben nie alles zerstört | Tests: Roundtrip, beschädigte Daten (Bit-Flip, abgeschnitten) → letzter guter Stand, unbekannte Version → klare Ablehnung |
| 6 | **Platzhalter-Assets** (selbst generiert, ein Skript im Repo, das sie erzeugt): Hintergründe der 6 Gebiete in Tag/Nacht, Murloc Baby/erwachsen je 2 Hautfarben mit den Aktionen (Leerlauf, Essen, Spielen, Schlafen, traurig, Schlüpfen), Ei, Kot, Icons für Bedürfnisse und Aktionen, Menü-Schrift (DE/EN-Zeichensatz), kurze Töne je Aktion | Dateien liegen im Format aus `crates/assets-format` (dort Format und Decoder, mit Tests, zuerst unkomprimiert, Transparenz-RLE als eigener Schritt nachziehen); **keine Blizzard-Inhalte** |
| 7 | **`ui` und Simulator.** Szenen: Gebietswahl, Ei, Hauptansicht mit Bedürfnisbalken und Aktionsleiste, Menü, Einstellungen; Eingabe als Tap und Wischen (wie `hw-drivers::gesture`). Simulator mit SDL2-Fenster und **Screenshot-Modus** (headless, PNG pro Szene und Spielstand aus einem Skript) | Alle Szenen als PNG prüfbar; ein Spieldurchlauf (Gebiet wählen → Ei → Schlüpfen → 24 h simuliert → Füttern/Säubern) läuft im Simulator durch. Windows blockiert selbst gebaute Binaries: den Simulator in WSL bauen und per WSLg anzeigen oder nur den Screenshot-Modus nutzen |
| 8 | **Firmware: Hauptschleife.** `core` + `ui` auf dem Board: Zeichnen nur geänderter Rechtecke, Touch, Töne, Helligkeit; Uhrzeit vom PCF85063; **Zeit stellen** beim ersten Start (Dialog) und in den Einstellungen | Auf dem Board: Spieldurchlauf wie im Simulator, Bild flüssig, kein Flackern, Zeit überlebt Reset und Aus |
| 9 | **Firmware: Speichern.** Zustand periodisch (z. B. alle 5 min und vor jedem Schlaf/Aus) in den Flash-Speicher schreiben (eigene Partition, zwei Slots; **nicht** auf die SD-Karte, die nur Assets enthält); Offline-Fortschritt nach dem Einschalten per RTC | Auf dem Board: Gerät ausschalten (PWR 3 s), 10 min warten, einschalten → Bedürfnisse und Alter haben sich um die Offline-Zeit verändert; Strom ziehen mitten im Schreiben (Test mit Reset) zerstört den Spielstand nicht |
| 10 | **Firmware: Strom.** PWR-Verfahren aus Phase 0 übernehmen (kurz = Leichtschlaf, 3 s = Aus, drücken = an), Nachtschlaf mit Display aus, Burn-in-Schutz (leichtes Verschieben der Szene bzw. Dimmen bei Stillstand) | Auf dem Board: alle drei Strom-Zustände wie in Phase 0 bestätigt, Nachtschlaf schaltet das Display zur eingestellten Zeit ab und weckt per Tippen; **Stromaufnahme grob messen**, falls ein Messgerät vorhanden ist, sonst als offen vermerken |
| 11 | **Assets von SD:** Hintergründe, Sprites, Icons und Töne aus Dateien statt eingebaut laden; fehlende Dateien → eingebauter Platzhalter, das Spiel läuft immer | Auf dem Board: Karte ziehen/leer/gefüllt, Spiel startet in allen Fällen; Animation 12 fps ohne verpasste Bilder |
| 12 | **Installer (nur Firmware):** Web-Seite, die die Firmware per Web Serial flasht (z. B. mit `esp-web-tools`) und Platzhalter-Assets auf die SD-Karte legt oder als ZIP anbietet. Der **Asset-Importer** (glTF, wow.export) ist Phase 1b und nicht Teil dieser Aufgabe | Frisches Board lässt sich vom Browser aus flashen, Anleitung in `docs/` |

## Reihenfolge und Abnahme
- Aufgaben 1 bis 5 brauchen das Board nicht und können am Stück laufen; **nach 1 hält der Agent an**, bis der Auftraggeber die Spielwerte abgenommen hat
- 6 und 7 danach; ab 8 wird auf dem Board getestet. Der Auftraggeber prüft am Board, der Agent sagt vorher, was genau zu beobachten ist (wie in Phase 0)
- Pro Aufgabe ein oder mehrere Commits, ein PR pro Block (Spiellogik, Assets, Simulator, Firmware, Installer)

## Nicht in dieser Phase
Kämpfe, Attribute, Veranlagung, Trainingsspiele, Spezialisierungen, Bestiarium (Phase 2); Erfolge, Enden, Streak/Bindung (Phase 3); LAN-Kämpfe (Phase 4); glTF-Importer und Rendering der echten Kreaturen (Phase 1b); kombinierte Phase-0-Demo-Firmware (übersprungen, durch Aufgabe 8 ersetzt)

## Offen aus Phase 0 (hier mit erledigen oder bewusst vertagen)
- **Audio-Knarzen** am Tonende unter CPU-Last: vor dem Ton-Teil der Firmware (Aufgabe 8) kurz klären, sonst Effekte nur im Leerlauf spielen
- **Stromaufnahme:** wach, Abfrage-Leichtschlaf, PMU aus; das Abfrage-Intervall (`SLEEP_POLL_MS`, 100 ms) gegen die Reaktionszeit abwägen
- **Transparenz-RLE** in `crates/assets-format` (Zielgröße ≈ 31 KB pro Frame statt 172 KB)
- SD: schnelleres Lesen (SPI mit DMA, Mehrblock) und exFAT-Verhalten, nur falls Aufgabe 11 es braucht

## Abgabe
- Lauffähiges Spiel auf dem Board und im Simulator, Unit-Tests für `core` und `assets-format` auf dem PC grün, clippy sauber
- `docs/planung/05-spielwerte-phase-1.md` (Spielwerte), `docs/HARDWARE.md` (neue Erkenntnisse), `docs/HANDOVER.md` (Stand, Messwerte, offene Punkte)
- Kurze Anleitung zum Flashen und Einrichten der SD-Karte in `docs/`
