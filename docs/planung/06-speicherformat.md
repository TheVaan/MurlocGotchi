# Speicherformat (Phase 1, Stand 2026-11-26; Version seit 2026-11-30 wieder 1, siehe „Stand der Version“)

Aufgabe 5 aus `docs/auftraege/phase-1-mvp.md`; Code in `crates/core/src/save.rs` (Format, Lesen, Schreiben, Slot-Wahl) und `settings.rs`.

## Was gespeichert wird
- **Der Murloc** (`Game`): Phase, Gebiet, Alter, **Erfahrung**, **Veranlagung und Training der fünf Attribute**, **Spezialisierung** (und das abgelehnte Angebot), vier Bedürfnisse, Gewicht, Kot, Schlaf (Zustand und Ursache), Hautfarbe, Lieblingssorte (und ob entdeckt), Ei-Tipper, Pflegefehler samt Sperrzeit, Vernachlässigung, Bindung, Serie, abgelehnte Entwicklung, **Bildschirm aus**, **Zeitzone** und der **Zeitbezug** (`last_unix`, bis wohin die Minuten schon gerechnet sind)
- **Einstellungen** (`Settings`): Sprache (DE/EN), Helligkeit (0–255), Lautstärke (0–100), Ton an/aus. Zeitzone und Gebiet liegen im Murloc, weil die Regeln sie brauchen
- Nicht gespeichert: Zufallszustand (die Firmware setzt ihn beim Start aus der Uhrzeit), alles, was nur gezeichnet wird

## Ein Eintrag (Little Endian)
| Bytes | Feld |
|---|---|
| 4 | Kennung `MGSV` |
| 2 | Formatversion (aktuell 1) |
| 4 | Folgenummer, steigt bei jedem Speichern um 1 |
| 2 | Länge der Nutzdaten |
| n | Nutzdaten (derzeit 66 Byte, Reihenfolge in `write_payload`) |
| 4 | CRC-32 (IEEE, wie zlib) über alles davor |

Ein Eintrag ist derzeit 82 Byte lang; `MAX_RECORD_LEN` = 128 reicht für alle Versionen bis auf Weiteres. Die Slots dürfen größer sein (ein Flash-Sektor), gelesen wird nur, was die Längenangabe nennt.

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
| Eintrag ist intakt, aber seine Version ist **größer als 1** (eine spätere Firmware, **auch Version 4 aus der Zeit vor dem Zurücksetzen der Nummer**) | `NewerVersion(v)`: es wird **nichts geladen und nichts geschrieben**, damit der Stand nicht überschrieben wird; das Gerät zeigt die Meldung `Scene::NewerSave` |
| nur Einträge mit Version **kleiner als 1** (also 0) | `OlderVersion(v)`: ebenfalls nichts laden, nichts schreiben |
| Eintrag intakt (CRC stimmt), aber unmögliche Werte (Phase 9, Hunger 101, Zeitzone ohne 15-Minuten-Schritt, Bool 2 …) | wird abgelehnt, **nie** geladen |

Das Prüfen läuft in der Reihenfolge Länge, Kennung, CRC, Version, Nutzdaten. Jeder einzelne Bitfehler im Eintrag wird erkannt (Test über alle Bits).

## Stand der Version (Beschluss vom 2026-11-30)
Das Layout ist **Version 1** (`FORMAT_VERSION = 1`). Es gibt keine fremden oder alten Spielstände, und es wird nie einen geben, der in eine neuere Version getragen werden müsste. Darum gibt es **keinen Migrationscode**: `decode` liest genau diese eine Version (`read_payload(payload)`), alles andere wird abgelehnt (`NewerVersion` für Versionen über 1, `OlderVersion` für 0) und von `load_best` als „nicht meins“ behandelt: nichts laden, nichts überschreiben, Meldung auf dem Gerät (`LoadError::keeps_old_save()`, `Store::writable`, `Scene::NewerSave`). Das ist die **Sicherung**, sie bleibt.

Das Layout ist dasselbe, das vorher als Version 4 geführt wurde (Erfahrung nach dem Alter, danach fünf Veranlagungen und fünf Trainingswerte, am Ende Spezialisierung und das abgelehnte Angebot; geprüft wird unter anderem Veranlagung 8 bis 31, Training höchstens das Limit der Veranlagung, Skin unter 6). **Ein Gerät mit dem alten Spielstand (Version 4) zeigt nach dem Flashen die Meldung und spielt erst nach dem Löschen** („Alten Stand löschen“ mit Rückfrage, oder „Erase device“ im Installer). Ein Test baut einen Eintrag mit Versionsbyte 4 und prüft, dass er weder geladen noch überschrieben wird.

**Wenn sich das Layout später ändert:** `FORMAT_VERSION` erhöhen, das neue `write_payload` schreiben, und **neu entscheiden**, ob ein alter Stand getragen werden muss. Falls ja, den alten Leser als eigene Funktion behalten und in `decode` umwandeln; falls nein, nichts weiter (die Sicherung fängt den alten Stand ab). Der Test `a_version_other_than_1_is_refused_clearly_whichever_way_it_differs` prüft das Verhalten an den Grenzen.

*Verlauf:* Phase 1 hatte Version 1; die Phase 2 hob sie auf 2, 3 und 4 (Erfahrung, Attribute, Spezialisierung), anfangs ohne Leser für ältere Versionen, dann mit Lesern für 1 bis 3 (2026-11-30, `feat/experience-and-level`). Diese Leser sind wieder entfernt.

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
