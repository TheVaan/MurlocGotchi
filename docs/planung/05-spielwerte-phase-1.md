# Spielwerte Phase 1 (Entwurf zur Abnahme, Stand 2026-11-26)

Aufgabe 1 aus `docs/auftraege/phase-1-mvp.md`. **Zur Abnahme durch den Auftraggeber; vor der Abnahme beginnt keine weitere Aufgabe.**

Quelle für alle Werte mit „TP“ ist TamaPoke (github.com/thevaan/TamaPoke, MIT), `README.md` („Game manual“), `CLAUDE.md` (Abschnitt „The three drain paths“) und `pet.cpp` / `pet.h` (Funktionen `tick`, `syncClock`, `feedBerry`, `feedCandy`, `play`, `playResult`, `clean`, `caress`, `eggTap`, `canEvolveNow`, `applyAutoSleep`). „neu“ heißt: in TamaPoke nicht vorhanden oder hier bewusst geändert. Alle Zeiten in Spielminuten = Echtminuten.

## 1. Zeit und Wachstum
| Wert | Festlegung | Quelle |
|---|---|---|
| Spieltakt | 1 Tick pro Minute (`PET_TICK_MS` = 60 000 ms) | TP |
| Level | **abgelöst in Phase 2** (`10-spielwerte-phase-2.md`): das Level kommt aus Erfahrungspunkten (100 je Level, Zeit gibt 1 Punkt je 15 Minuten). Phase 1 war: +1 Level pro Stunde Alter, Obergrenze 100 | TP |
| Ei | schlüpft nach **3× Antippen** oder spätestens nach **3 Minuten** Alter (auch offline) | TP |
| Phasen in Phase 1 | Ei → Baby-Murloc → Murloc. Spezialisierungen kommen in Phase 2 | `03-features-und-assets.md` |
| Entwicklung Baby → Murloc | Angebot ab **Level 16 + Anzahl Pflegefehler** und wenn **alle vier Bedürfnisse ≥ 40**; **nie automatisch**, der Spieler tippt eine Taste („Entwickeln“). „Form behalten“ möglich, Angebot kommt beim nächsten Level wieder. Nicht im Schlaf, nicht offline (liegt nach dem Einschalten bereit) | TP (`canEvolveNow`, Level 16 wie bei TP-Basisformen) |
| Pflegefehler (Slip-up) | ein Bedürfnis fällt auf **≤ 10**, danach 60 Minuten Sperre, damit derselbe Fehler nicht jede Minute zählt; jeder Fehler verschiebt die Entwicklung um **+1 Level** | TP |
| Weglaufen / Abschied / Enden | **entfallen in Phase 1** (kommen in Phase 3). Totale Vernachlässigung (alle Bedürfnisse 0) wird weiter gezählt und gespeichert (`neglect_ticks`, Obergrenze 60), hat aber keine Folge | TP, in Phase 1 abgeschaltet |

## 2. Die vier Bedürfnisse (0–100)
Start: **Hunger (FOOD) 80, Freude (JOY) 80, Energie (ENE) 80, Hygiene (HYG) 100**. Bezeichner im Code: `food`, `joy`, `energy`, `hygiene`.

**Pro Minute, wach** (Reihenfolge wie in TP `tick()`):
| Bedürfnis | Änderung pro Minute | Bemerkung |
|---|---|---|
| FOOD | −2 | |
| ENE | −1 | **−1 zusätzlich** bei Übergewicht (`weight` > 50) |
| HYG | −1 − 4 × Kot | Kot 0–3 auf dem Bildschirm |
| JOY | −1 | **−2 zusätzlich** bei FOOD < 30, **−2 zusätzlich** bei HYG < 30 (die Werte nach dem Abzug dieser Minute) |

- **Kot:** pro Minute **15 %** Wahrscheinlichkeit, wenn FOOD > 40 und weniger als 3 Kothaufen liegen; Obergrenze **3**. Im Schlaf kein Kot (TP)
- **Gewicht** (`weight`, 0–100, Start 0): alle 3 Minuten −1 (auch im Schlaf), Leckerei +12, Spielen verbrennt es (siehe 3) (TP)

**Pro Minute, schlafend** (Ruhe; TP):
| Bedürfnis | Änderung | Untergrenze |
|---|---|---|
| ENE | **+6** | – |
| FOOD | −1 in jeder 2. Minute (`Alter` gerade) | **30** |
| JOY | −1 in jeder 2. Minute | **35** |
| HYG | −1 in jeder 3. Minute | **45** |

Schlaf: kein Kot, keine Pflegefehler, kein Entwickeln. Die Untergrenzen verhindern, dass ein Murloc über Nacht ausgehungert wird.

**Wach ohne Untergrenze:** Im Gerätebetrieb gibt es wach keine Untergrenze, ein Bedürfnis kann 0 erreichen (TP, bewusst). Erst „Bildschirm aus in der Nacht“ greift (siehe 4).

## 3. Aktionen
Füttern, Spielen und Streicheln sind im Ei und im Schlaf **abgelehnt**. Baden ist in TP immer erlaubt (auch im Schlaf); der Entwurf übernimmt das, lehnt es aber im Ei ab (neu). Ei antippen gilt nur im Ei, Schlafen/Aufwecken nie im Ei. Jeder Wert wird auf 0–100 begrenzt.
| Aktion | Wirkung | Quelle |
|---|---|---|
| **Fisch / Muschel / Seetang** (3 Futtersorten) | FOOD **+25** | TP (Beere) |
| … die **versteckte Lieblingssorte** (beim Schlüpfen zufällig gewählt) | FOOD **+35**, JOY **+10**, Herz-Anzeige, Bindung +2, Sorte wird als „entdeckt“ gespeichert und im Profil gezeigt | TP |
| **Leckerei** (Süßes) | FOOD +10, JOY +12, `weight` **+12** | TP (Bonbon) |
| **Spielen** (Minispiel „Fische fangen“, Punktzahl `score` = gefangene Fische) | JOY **+5 + 2 pro Punkt, höchstens +35 insgesamt** (ab 16 Punkten +35); ENE **−(10 + score/2)** bis höchstens auf 5; FOOD **−5** bis höchstens auf 5; `weight` **− 2 × score**; Herz ab 5 Punkten; Bindung +2. Vorzeitiges Verlassen behält das Erspielte. **Trainiert nichts** (Training kommt in Phase 2) | TP (`playResult` ohne den DEF-Trainingsanteil) |
| **Spielen, einfache Form** (Rückfall, solange das Minispiel fehlt) | JOY +25, ENE −10, FOOD −5, Bindung +2 | TP (`play`) |
| **Baden/Säubern** | Kot 0, HYG **100**, Bindung +1 | TP (`clean`) |
| **Streicheln** (auf den Murloc tippen) | JOY **+5**, Herz, Bindung +1 | TP (`caress`) |
| **Schlafen / Aufwecken** (Lichttaste) | schaltet den Schlaf um; ein vom Spieler eingeschlafener Murloc bleibt im Schlaf, bis der Spieler ihn weckt | TP |
| **Ei antippen** | zählt bis 3, dann Schlüpfen (würfelt Hautfarbe und Lieblingssorte, Alter bleibt 3 min) | TP, Hautfarbe neu |

**Überfüttern (neu, aus dem Auftrag):** Füttern und Leckerei werden **abgelehnt, wenn FOOD schon 100 ist** (TP würde nur auf 100 begrenzen). Darunter wird wie in TP auf 100 begrenzt, es gibt also keine „fast voll“-Sperre.

**Bindung** (`bond`, 0–100) und **Pflege-Serie** (`streak`) werden schon in Phase 1 mitgezählt und gespeichert, aber **nicht angezeigt** (Anzeige und Wirkung in Phase 3): Aktionsgewinne wie oben, **Tagesobergrenze 20** Punkte durch Aktionen, **−1 pro Pflegefehler** (nie unter 1), **+4 beim ersten Pflegen eines neuen Tages**, Serie +1 pro aufeinanderfolgendem Tag (Lücke → 1). Quelle TP (`addBond`, `registerCare`); so gehen später keine Daten verloren.

## 4. Schlaf und Nacht
| Wert | Festlegung | Quelle |
|---|---|---|
| Nachtfenster | **00:00 bis 06:00 Ortszeit** (`NIGHT_START` 0, `NIGHT_END` 6); die Prüfung muss mit und ohne Mitternachtsübergang funktionieren | TP |
| Automatischer Nachtschlaf | Murloc schläft ein, wenn **der Bildschirm aus ist UND Nachtfenster** gilt; jede Minute neu geprüft (um 23:00 hingestellt → schläft um Mitternacht ein) | TP |
| Aufwachen | **nicht automatisch um 6 Uhr**; er schläft, bis der Bildschirm wieder an ist (er wacht, wenn der Spieler aufwacht). Nur was der Nachtschlaf eingeschaltet hat, wird davon geweckt; per Lichttaste eingeschlafene bleiben | TP |
| „Bildschirm aus“ auf dem Gerät | **PWR kurz** (Leichtschlaf, Abfrage-Naps, siehe `HARDWARE.md`). Wecken per PWR oder Antippen. Während des Leichtschlafs läuft das Spiel **nicht** weiter, die Nachholrechnung macht beim Aufwachen aus der RTC-Differenz weiter (wie nach „Aus“) | neu (Gerät) |
| Nachholen mit „Bildschirm aus“ | Beim Nachholen (`Catchup::Offline`) gilt die Nachtregel Minute für Minute weiter, **wenn `screen_off` gesetzt war**: wer um 23:00 in den Leichtschlaf geht, schläft ab Mitternacht (Ruhe-Regeln) und nicht mit Untergrenze 15. Die Firmware muss dafür vor dem Leichtschlaf **und vor „Aus“** `set_screen_off(true)` aufrufen und beim Wecken `set_screen_off(false)` (Aufgabe 8/10) | neu (Gerät) |
| Uhr nie gestellt | RTC gilt als gestellt, wenn der Oszillator-Stopp-Flag aus ist und die Zeit plausibel ist (`pcf85063`-Prüfung aus Phase 0); sonst **kein Nachtschlaf** und ein Hinweis beim ersten Start | TP (sicherer Ausfall), Prüfung neu |
| Gebiets-Hintergrund Tag/Nacht | **Tag 06:00–20:00, Nacht sonst** (Ortszeit); schlafend erzwingt Nacht. Eine Dämmerungs-Stufe gibt es in Phase 1 nicht | neu (TP hat vier Stufen) |

## 5. Zeit, Offline, Speichern
| Wert | Festlegung | Quelle |
|---|---|---|
| Zeitquelle | RTC-Chip PCF85063, UTC-Sekunden; Ortszeit = UTC + Zeitzonenversatz (Einstellung, **15-Minuten-Schritte, −12 h bis +14 h**, keine automatische Sommerzeit) | TP, Zeitzone neu |
| Zeit rückwärts | springt die RTC unter den gespeicherten Zeitpunkt, wird **nichts nachgerechnet** und der Bezugspunkt neu gesetzt | neu |
| Offline-Nachholen | seit dem letzten Speichern in Minuten (ab **2 Minuten**), **höchstens 14 Tage**; Alter zählt voll mit | TP (`syncClock`) |
| … Rechnung wach (aus, nicht schlafend) | pro Minute FOOD −2, ENE −1, HYG −1, JOY −1, jeweils **nur bis zur Untergrenze 15**; Kot: `+ Minuten / 240` bis höchstens 3 (nicht, wenn schlafend) | TP |
| … Rechnung schlafend | wie Abschnitt 2 (Ruhe mit Untergrenzen 30/35/45) | TP |
| … Ei | schlüpft in der Abwesenheit, sobald das Alter 3 Minuten erreicht | TP |
| … Entwicklung | wird offline **nicht** angewandt, liegt beim Einschalten bereit | TP |
| Speicherzeitpunkte | **alle 5 Minuten** (nur markieren, in der Hauptschleife dann schreiben, **nicht** mitten in einer Animation), vor jedem Leichtschlaf, vor „Aus“, nach Aktionen mit bleibender Wirkung (Füttern, Baden, Schlüpfen, Entwickeln, Einstellungen) | TP (`pendingSave`, 5 Ticks) |

## 6. Gebiete, Haut, Eigenheiten des Murlocs (alles neu)
| Wert | Festlegung |
|---|---|
| Gebiete | genau 6: Wald von Elwynn, Dun Morogh, Teldrassil, Durotar, Mulgore, Tirisfal (Skyborn ausgeschlossen); wirkt nur auf den Hintergrund; jederzeit in den Einstellungen änderbar |
| Hautfarbe | beim Schlüpfen gleichverteilt aus den vorhandenen Farben (Platzhalter: 2), bleibt für das ganze Leben |
| Lieblingssorte | beim Schlüpfen gleichverteilt aus den 3 Sorten |
| Namen der Sorten (Platzhalter, rein beschreibend, ohne Markennamen) | Fisch, Muschel, Seetang; Leckerei: Süßer Kuchen |
| Startgebiet | wird beim ersten Start gewählt, bevor das Ei erscheint (Spielablauf aus `03-features-und-assets.md`) |

## 7. Einstellungen und Anzeige
Einstellungen (alle im Speicherformat, Aufgabe 5): Sprache (DE/EN), Helligkeit, Lautstärke, Ton an/aus, Zeitzone, Gebiet, Zeit stellen.

Neu (nicht in TP, **Vorschlag**): Der Bildschirm wird nach **30 s ohne Berührung** auf **25 % Helligkeit** gedimmt (Burn-in-Schutz und Strom), ein Tippen stellt die Helligkeit zurück und zählt dabei nicht als Aktion. Ein automatisches Ausschalten gibt es nicht; Aus ist immer PWR (kurz oder 3 s).

## 8. Eigene Kleinigkeiten, die sich aus dem Gerät ergeben
- **Anzeige der Bedürfnisse:** vier Balken oder Ringe in der Hauptansicht, ein Bedürfnis **≤ 30** blinkt, **≤ 10** zusätzlich mit Ton (Quelle: eigene Wahl, orientiert an den 30er-Schwellen für JOY)
- **Stimmung** (`mood`): schlafend, traurig (niedrigstes Bedürfnis < 30), glücklich (alle ≥ 60), sonst normal; steuert die Animation (Leerlauf, traurig, Schlafen)
- **Zufall und Zeit** in `core` immer als Parameter (siehe Auftrag), damit alle Zahlen oben in Unit-Tests über Stunden und Tage geprüft werden können

## Offene Entscheidungen für den Auftraggeber
1. **Entwicklung schon in Phase 1?** Der Entwurf nimmt Baby → Murloc mit rein (Level 16 und alle Bedürfnisse ≥ 40, wie TP). Alternative: Phase 1 hat nur Ei und Baby, Entwicklung kommt mit den Spezialisierungen in Phase 2. *Empfehlung:* mit rein, es ist wenig Aufwand und das Spiel hat sonst kein Ziel.
2. **Weglaufen/Abschied in Phase 1?** Der Entwurf lässt sie weg (Phase 3), der Murloc kann also nicht verloren gehen, auch wenn alles auf 0 steht. *Empfehlung:* so lassen, das Pflege-Gefühl kommt über die Anzeige und die langsame Entwicklung.
3. **Dimmen nach 30 s auf 25 %** (Abschnitt 7) und **Tag 06–20 Uhr**: reine Vorschläge, bitte bestätigen oder ändern.
4. **Minispiel „Fische fangen“:** im Auftrag steht kein eigener Punkt dafür. *Empfehlung:* zuerst die einfache Form (JOY +25), das Minispiel danach als zusätzliche Aufgabe nach Aufgabe 10, wenn Zeit bleibt. **Gebaut** (siehe unten, Ablauf); die einfache Form bleibt in `core` (`Game::play`), die Oberfläche nutzt sie nicht mehr.

## Minispiel „Fische fangen“: Ablauf (eigener Entwurf, Spielwerte siehe Abschnitt 3)
- Das Spielen-Symbol (ein Controller) öffnet die Liste der Spiele, darin startet „Fische fangen“ das Spiel (abgelehnt im Ei und im Schlaf, wie vorher: schon das Symbol öffnet die Liste dann nicht). Erst am Ende wird `play_result(score)` angewendet, **einmal**; beim Verlassen mit Wisch nach unten sofort (das Erspielte bleibt, auch bei 0 Punkten).
- **Ein Fisch zugleich** springt aus dem Wasser (Linie y = 396), steigt 130 bis 290 px und fällt zurück. Tippen im Radius **56 px** um die Mitte fängt ihn (+1 Punkt, Herz an der Stelle). Taucht er wieder ein, ist das ein **Fehlversuch** (Ton „sad“); ein Tipp daneben kostet nichts.
- **Ende:** nach **20 s** Spielzeit oder bei **3 Fehlversuchen**, was zuerst eintritt (wie bei TP). Danach zeigt der Bildschirm das Ergebnis, ein Tipp (frühestens nach 0,8 s) oder 6 s später geht es zurück zum Murloc, der die Spielen-Animation zeigt (Herz ab 5 Punkten).
- **Tempo:** pro gefangenem Fisch 5 % schneller, bis 10 Punkte (1,5-faches Tempo). Nach einem Fang kommt der nächste Fisch nach 0,35 s, nach einem Fehlversuch nach 0,7 s.
- **Zeit** läuft in festen Schritten von 16 ms (gleiche Eingaben = gleiches Spiel); eine Lücke über 0,5 s (Bildschirm aus, Schlaf) wird nicht nachgespielt. Fällt der Murloc mitten im Spiel in den Nachtschlaf, endet das Spiel ohne Wirkung.
- **Zeichnen:** wegen der Geschwindigkeit nur der kleine Bereich um den Fisch (alt und neu), die Anzeige (Punkte, Zeitbalken, Fehlversuche) nur wenn sie sich ändert; im Mittel unter 5 % der Fläche, 30 Bilder pro Sekunde (`App::animation_interval_ms`). Der Fisch ist vorerst das Bild `food0`, die Töne sind die vorhandenen („menu“, „play“, „sad“, „favorite“); eigene Bilder und Töne später.
