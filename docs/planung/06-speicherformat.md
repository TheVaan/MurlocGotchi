# Speicherformat (Phase 1, Stand 2026-11-26)

Aufgabe 5 aus `docs/auftraege/phase-1-mvp.md`; Code in `crates/core/src/save.rs` (Format, Lesen, Schreiben, Slot-Wahl) und `settings.rs`.

## Was gespeichert wird
- **Der Murloc** (`Game`): Phase, Gebiet, Alter, vier Bedürfnisse, Gewicht, Kot, Schlaf (Zustand und Ursache), Hautfarbe, Lieblingssorte (und ob entdeckt), Ei-Tipper, Pflegefehler samt Sperrzeit, Vernachlässigung, Bindung, Serie, abgelehnte Entwicklung, **Bildschirm aus**, **Zeitzone** und der **Zeitbezug** (`last_unix`, bis wohin die Minuten schon gerechnet sind)
- **Einstellungen** (`Settings`): Sprache (DE/EN), Helligkeit (0–255), Lautstärke (0–100), Ton an/aus. Zeitzone und Gebiet liegen im Murloc, weil die Regeln sie brauchen
- Nicht gespeichert: Zufallszustand (die Firmware setzt ihn beim Start aus der Uhrzeit), alles, was nur gezeichnet wird

## Ein Eintrag (Little Endian)
| Bytes | Feld |
|---|---|
| 4 | Kennung `MGSV` |
| 2 | Formatversion (aktuell 1) |
| 4 | Folgenummer, steigt bei jedem Speichern um 1 |
| 2 | Länge der Nutzdaten |
| n | Nutzdaten (derzeit 50 Byte, Reihenfolge in `write_payload`) |
| 4 | CRC-32 (IEEE, wie zlib) über alles davor |

Ein Eintrag ist derzeit 66 Byte lang; `MAX_RECORD_LEN` = 128 reicht für alle Versionen bis auf Weiteres. Die Slots dürfen größer sein (ein Flash-Sektor), gelesen wird nur, was die Längenangabe nennt.

## Zwei Slots im Wechsel
- Das Gerät hat **zwei Slots** (zwei Flash-Sektoren). Gespeichert wird in den Slot, der **nicht** den letzten guten Eintrag hält, mit der nächsten Folgenummer (`next_write`)
- Gelesen wird der **gültige Eintrag mit der höchsten Folgenummer** (`load_best`); ein beschädigter Slot wird übergangen. Die Folgenummer darf überlaufen (Vergleich mit `wrapping_sub`)
- Folge: Bricht der Strom mitten im Schreiben ab, kann nur der Slot kaputt sein, in den gerade geschrieben wurde; der andere ist unversehrt und hält den vorherigen Stand. Der Test schneidet das Schreiben an **jedem möglichen Byte** ab (Sektor erst gelöscht, dann programmiert) und prüft, dass danach immer der vorherige Stand geladen wird, nie ein halber oder zerstörter

## Was beim Lesen passiert
| Lage | Ergebnis |
|---|---|
| beide Slots gelöscht (alles `0xFF`) | `Empty`: neues Spiel |
| mindestens ein gültiger Eintrag | der mit der höheren Folgenummer |
| kein gültiger Eintrag (Bitfehler, abgeschnitten, Müll) | `Corrupt` |
| Eintrag ist intakt, aber **neuere Version** als die Firmware kennt | `NewerVersion(v)`: es wird **nichts geladen und nichts geschrieben**, damit der neuere Spielstand nicht überschrieben wird |
| nur Einträge in einer nicht mehr lesbaren **älteren Version** | `OlderVersion(v)` |
| Eintrag intakt (CRC stimmt), aber unmögliche Werte (Phase 9, Hunger 101, Zeitzone ohne 15-Minuten-Schritt, Bool 2 …) | wird abgelehnt, **nie** geladen |

Das Prüfen läuft in der Reihenfolge Länge, Kennung, CRC, Version, Nutzdaten. Jeder einzelne Bitfehler im Eintrag wird erkannt (Test über alle Bits).

## Neue Version einführen (Migration)
1. `FORMAT_VERSION` erhöhen, das neue `write_payload` schreiben
2. Das bisherige Lesen als `read_payload_v1` behalten und in `decode` einen Zweig `1 => umwandeln(read_payload_v1(..))` ergänzen, der den alten Stand in die neue Struktur überführt (neue Felder mit Vorgabewerten)
3. Test: ein mit der alten Version erzeugter Eintrag muss in der neuen Firmware laden
In Version 1 gibt es nur einen Leser; die Umwandlung ist damit vorbereitet, aber noch nicht gebraucht und noch nicht getestet. Der Test `a_newer_version_is_refused_clearly_and_an_older_one_too` prüft das Verhalten an den Grenzen.

## Offen für die Firmware (Aufgabe 9)
- Wo die zwei Sektoren liegen (eigene Partition in `firmware/partitions`), und wann geschrieben wird (alle 5 Minuten, vor Leichtschlaf und Aus, nach bleibenden Aktionen)
- Flash-Schreiben blockiert die Hauptschleife kurz (Sektor löschen dauert zig Millisekunden): nicht mitten in einer Animation schreiben
- **Verschleiß (nachrechnen, bevor Aufgabe 9 fertig ist):** Alle 5 Minuten speichern sind 288 Speichervorgänge pro Tag, also etwa 105 000 pro Jahr. Auf zwei Sektoren verteilt sind das gut 52 000 Löschzyklen pro Sektor und Jahr. NOR-Flash wird üblicherweise mit etwa 100 000 Löschzyklen pro Sektor angegeben (Wert aus dem Gedächtnis, im Datenblatt des verbauten Flash-Chips prüfen). Zwei Sektoren würden also **nur knapp zwei Jahre** halten. Der Spielstand ändert sich jede Minute, „nur bei Änderung speichern“ spart deshalb nichts. Ausweg: die Slots als **Ring aus mehr Sektoren** (z. B. 16 Sektoren = 64 KB, dann etwa 15 Jahre) und/oder seltener speichern (z. B. alle 30 Minuten und bei Aktionen). Der Code kennt bisher genau zwei Slots (`SLOTS`, `next_write` rechnet modulo `SLOTS`) und müsste dafür auf eine einstellbare Zahl verallgemeinert werden; die Auswahl „höchste Folgenummer“ bleibt dieselbe
