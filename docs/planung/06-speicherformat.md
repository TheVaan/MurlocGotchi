# Speicherformat (Phase 1, Stand 2026-11-26)

Aufgabe 5 aus `docs/auftraege/phase-1-mvp.md`; Code in `crates/core/src/save.rs` (Format, Lesen, Schreiben, Slot-Wahl) und `settings.rs`.

## Was gespeichert wird
- **Der Murloc** (`Game`): Phase, Gebiet, Alter, **Erfahrung** (ab Version 2), **Veranlagung und Training der fünf Attribute** (ab Version 3), vier Bedürfnisse, Gewicht, Kot, Schlaf (Zustand und Ursache), Hautfarbe, Lieblingssorte (und ob entdeckt), Ei-Tipper, Pflegefehler samt Sperrzeit, Vernachlässigung, Bindung, Serie, abgelehnte Entwicklung, **Bildschirm aus**, **Zeitzone** und der **Zeitbezug** (`last_unix`, bis wohin die Minuten schon gerechnet sind)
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
- Der Ring hat **beliebig viele Slots** (`load_best(&[&[u8]])`, `next_write(latest, slot_count)`); die Firmware benutzt 16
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
**Stand:** Die Version ist 3 (2: Erfahrung `xp` nach dem Alter; 3: danach fünf Veranlagungen und fünf Trainingswerte, je ein Byte; geprüft wird Veranlagung 8 bis 31 und Training höchstens das Limit der Veranlagung). Es gibt **keinen Leser für Version 1 und 2** und keine Umwandlung: Es existierten keine Spielstände, der Auftraggeber beginnt neu. Ein Eintrag einer älteren Version ergibt `OlderVersion(v)`, das Gerät startet ein neues Spiel (ein Test sichert das ab). Jede weitere Änderung der Felder in Phase 2 hebt die Version an, ohne Umwandlung, solange es keine Spielstände gibt, die man behalten will. Der Test `a_newer_version_is_refused_clearly_and_an_older_one_too` prüft das Verhalten an den Grenzen.

## Umsetzung in der Firmware (Aufgabe 9, geprüft am 2026-11-27)
- **Partition:** `firmware/partitions.csv` legt hinter der App (ab `0x400000`) die Datenpartition `mgsave` mit 64 KB an: **16 Sektoren zu 4 KB als Ring**. Geflasht wird mit `espflash flash --partition-table partitions.csv …` (das Skript `mg-flash.sh` tut das); ein neues Programm lässt den Spielstand unberührt. Die Firmware findet die Partition über die Partitionstabelle im Flash (`esp-bootloader-esp-idf`), mit Rückfall auf den festen Offset, falls sie mit der Standardtabelle geflasht wurde. Der Untertyp heißt `undefined`, weil die Bibliothek keine eigenen Untertypen kennt
- **Zugriff:** `firmware/src/store.rs` mit `esp-storage` 0.8 (löschen und schreiben über `NorFlash`, der Eintrag wird auf 128 Byte aufgefüllt), danach **Lesen und Vergleichen** des gerade geschriebenen Eintrags
- **Wann gespeichert wird:** 10 Sekunden nach einer Änderung (mehrere Aktionen hintereinander werden ein Schreibvorgang), mindestens alle 5 Minuten, **vor „Bildschirm aus“** und **vor dem Ausschalten** (PWR 3 s); nicht, während ein Ton läuft. Beim Ausschalten wird vorher `set_screen_off(true)` gesetzt, damit die Nachtregel beim Nachholen weiterläuft
- **Beim Start:** Der neueste gültige Eintrag wird geladen, die Zeit seitdem mit den Regeln für ein ausgeschaltetes Gerät nachgeholt (`App::resume`, RTC läuft weiter), danach gilt der Bildschirm als an. Kein Eintrag, kaputt oder nicht lesbar: neues Spiel mit Gebietswahl. **Eintrag einer neueren Version:** Es wird nichts geladen und nichts geschrieben, damit der Spielstand nicht überschrieben wird. Auf dem Display kommt nach der Sprachwahl (die Einstellungen des neueren Eintrags sind nicht lesbar) eine Meldung mit zwei Wegen: **„Ohne Speichern spielen“** (neues Spiel im Speicher, der alte Spielstand bleibt im Flash und die Meldung kommt beim nächsten Start wieder) oder **„Alten Stand löschen“**. Das Löschen fragt noch einmal nach („Wirklich löschen?“; „Ja, löschen“ liegt dort oben und „Abbrechen“ unten, damit ein zweiter Tipp an dieselbe Stelle nicht aus Versehen löscht). Bei „Ja“ löscht die Firmware alle Sektoren des Rings (`Store::erase_all`, etwa eine Sekunde) und das neue Spiel wird ab da normal gespeichert (`Scene::NewerSave`, `Event::EraseSave`)
- **Gemessen:** Ein Speichern (Löschen, Schreiben, Zurücklesen) dauert **etwa 2,2 ms**, also kein spürbarer Hänger. Verschleiß: 16 Sektoren, höchstens ein Speichern alle 10 Sekunden bei Aktionen und alle 5 Minuten sonst; bei 288 Speichern pro Tag im Ruhezustand sind das etwa 6 500 Löschvorgänge pro Sektor und Jahr, bei 100 000 erlaubten also gut 15 Jahre (der Wert 100 000 ist aus dem Gedächtnis, im Datenblatt prüfen)
- **Geprüft am Board:** Spiel anlegen, Neustart (das Spiel geht mit Murloc weiter), 3 s Aus, **10 Minuten warten**, wieder an: die Bedürfnisse sind in der Zeit gesunken, die Stufe ist erhalten. Der Neustart verliert nur, was seit dem letzten Speichern passiert ist (z. B. ein Kothaufen, der wenige Sekunden vor dem Neustart erschien)
- **Selbsttest für Stromverlust beim Schreiben** (`SAVE_SELFTEST` in `game.rs`, im Normalbetrieb aus): löscht den nächsten Sektor und schreibt nur einen Teil eines Eintrags hinein (Abbruch nach 0, 4, 12, 40, 56 und 64 von 66 Byte), liest den ganzen Ring neu und prüft, dass der vorherige Spielstand unversehrt gefunden wird. Ergebnis auf dem Board: **6 von 6 Abbrüchen überstanden**. Das stellt einen Stromverlust auf dem echten Flash nach; ein wirkliches Abziehen der Stromversorgung mitten im 2-ms-Fenster wurde nicht versucht (die Host-Tests schneiden das Schreiben an jedem Byte ab)

## Offen für die Firmware (war Aufgabe 9, jetzt erledigt bis auf das Folgende)
- ~~Eine Meldung auf dem Display, wenn ein Spielstand einer neueren Version gefunden wurde~~ (gebaut, siehe „Beim Start“; am Board noch nicht geprüft)
- Ein Hinweis in der Oberfläche, dass gespeichert wurde, ist nicht nötig
- Wo die zwei Sektoren liegen (eigene Partition in `firmware/partitions`), und wann geschrieben wird (alle 5 Minuten, vor Leichtschlaf und Aus, nach bleibenden Aktionen)
- Flash-Schreiben blockiert die Hauptschleife kurz (Sektor löschen dauert zig Millisekunden): nicht mitten in einer Animation schreiben
- **Verschleiß (nachrechnen, bevor Aufgabe 9 fertig ist):** Alle 5 Minuten speichern sind 288 Speichervorgänge pro Tag, also etwa 105 000 pro Jahr. Auf zwei Sektoren verteilt sind das gut 52 000 Löschzyklen pro Sektor und Jahr. NOR-Flash wird üblicherweise mit etwa 100 000 Löschzyklen pro Sektor angegeben (Wert aus dem Gedächtnis, im Datenblatt des verbauten Flash-Chips prüfen). Zwei Sektoren würden also **nur knapp zwei Jahre** halten. Der Spielstand ändert sich jede Minute, „nur bei Änderung speichern“ spart deshalb nichts. Ausweg: die Slots als **Ring aus mehr Sektoren** (z. B. 16 Sektoren = 64 KB, dann etwa 15 Jahre) und/oder seltener speichern (z. B. alle 30 Minuten und bei Aktionen). Der Code kennt bisher genau zwei Slots (`SLOTS`, `next_write` rechnet modulo `SLOTS`) und müsste dafür auf eine einstellbare Zahl verallgemeinert werden; die Auswahl „höchste Folgenummer“ bleibt dieselbe
