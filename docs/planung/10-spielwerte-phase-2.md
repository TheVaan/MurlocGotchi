# Spielwerte Phase 2 (abgenommen vom Auftraggeber am 2026-11-29; Block 6 „Kampf“ ist vorläufig und wird mit Block C fest)

Wie Dokument 05: „TP“ = aus TamaPoke belegt, „neu“ = eigener Vorschlag, den der Auftraggeber abnehmen muss. Quelle: `thevaan/TamaPoke`, Branch `main`, Commit `6cd0466` (Dateien `pet.h`, `pet.cpp`, `battle.cpp`, `trainers.h`, `TamaPoke.ino`; Zeilen in Klammern). MIT-Lizenz, Quellenangabe in den Credits. Die Formeln `calcStat`, `rollIV`, `careBonus`, `trMaxFor` und die Kampfformel wurden gegen den Quelltext geprüft.

**Entscheidungen der ersten Runde (2026-11-29):** Anzeige der Attribute als Zahl (keine Sterne); Basis 10 und Paarbonus +10 in Ordnung; **Erfahrungspunkte statt Level nach Zeit** (Zeit gibt nur sehr langsam Erfahrung); **Spezialisierung ab Stufe 10**; Runen-Memory und Meditation in Ordnung; **kein Umstieg alter Spielstände** (es gibt noch keine, der Auftraggeber beginnt neu); Kampf ohne Ausweichen und Mana, Verteidigen halbiert den Schaden, in Ordnung; Kampf kostet Energie und gibt Bindung, eine **Niederlage kostet zusätzlich Energie und Hygiene**. Offen sind nur die mit **E8 bis E10** markierten neuen Punkte unten.

## 1. Wo TamaPoke von der Planung (03) abweicht
| Planung (03) | TamaPoke | Folge |
|---|---|---|
| Veranlagung 1 bis 5 Sterne | **IV von 8 bis 31**, keine Sterne | IV wird wie bei TP gewürfelt; angezeigt wird das **Trainingslimit** als Zahl (siehe 3) |
| 5 Attribute | **4 Werte** (ATK, DEF, SPE, VIT) | Wir behalten 5 Attribute, die Formeln sind dieselben |
| Gesamt-Obergrenze fürs Training | nur ein **Limit je Wert**, abhängig vom IV (`pet.h` 279) | Limit je Attribut, kein Gesamtlimit |
| Mana, Krit-Wert, Ausweichen, Verteidigen, Fluchtwurf | **gibt es nicht**: Krit ist ein fester Wurf (1 von 16), Treffer ist Eigenschaft des Zuges | gestrichen oder „neu“ (siehe 6) |
| Level nach Zeit (TP, Phase 1) | `Level = 1 + Alter/60 Minuten` (`pet.h` 13), **keine Erfahrungspunkte** | **neu:** Erfahrungspunkte (siehe 2), ersetzt die Zeitregel aus Dokument 05 |
| Spezialisierung nach Attributen | **gibt es nicht** (nur Zufall bei Evoli) | komplett „neu“ (siehe 4) |
| Kampf kostet Energie, gibt Bindung | im **Code** weder noch (nur die Doku behauptet es) | „neu“ (siehe 6) |

## 2. Erfahrung und Level (neu)
| Größe | Regel |
|---|---|
| Erfahrung `xp` | neues Feld im Spielstand; **Level = min(100, 1 + xp / 100)** (100 Erfahrungspunkte je Level, linear) |
| Zeit | **+1 Erfahrungspunkt je 15 Minuten** (4 je Stunde), zählt auch im Schlaf und offline wie das Alter; ein Murloc ohne Training und Kampf braucht rund **einen Tag je Level** (25 Stunden). Im Ei gibt es keine Erfahrung |
| Training | Erfahrung = Trainingsgewinn des Spiels (0 bis 18) |
| Kampf | Sieg **+20**, Niederlage **+5** |
| Pflege (Füttern, Baden …) | keine Erfahrung, nur die Zeit |
| Alter `age_min` | bleibt als Uhr für Ei, Gewicht und Kot; das Level hängt nicht mehr daran |

Entwicklungsstufen (jeweils auch: alle Bedürfnisse ≥ 40, nie automatisch, „Form behalten“ möglich, jeder Pflegefehler schiebt das Angebot um +1 Level, wie Phase 1 und TP `pet.cpp` 962):
- Ei → Baby: unverändert (3 Antipper oder Zeit).
- **Baby → Murloc: ab Level 5** (**E8**; in Phase 1 war es Level 16 nach Zeit, das passt nicht mehr zu einer Spezialisierung bei 10).
- **Spezialisierung: ab Level 10** (Wunsch des Auftraggebers, wie die Talentpunkte in WoW).
Ohne Training und Kampf wäre Level 5 nach rund 4 Tagen, Level 10 nach rund 9 Tagen erreicht, mit Training und Kämpfen deutlich früher.

## 3. Attribute, Veranlagung, Werte
| Größe | Regel | Quelle |
|---|---|---|
| Attribute | Stärke, Beweglichkeit, Ausdauer, Intelligenz, Willenskraft | Planung 03 |
| Veranlagung (intern `potential`) je Attribut | beim Schlüpfen gewürfelt: `min(31, 8 + zufällig(0..23) + Bonus/2)`, nie unter 8 | TP `rollIV` (`pet.cpp` 810) |
| Bonus des Wurfs | `min(Serie,30)/3 + Bindung/25`; **in Phase 2 zählt nur die Bindung**, ein neues Spiel würfelt mit 0 (die Serie kommt mit Phase 3) | TP `careBonus` (`pet.cpp` 515) |
| Wert eines Attributs | `Basis + Level + Veranlagung × Level / 100 + Training` (ganzzahlig) | TP `calcStat` (`pet.cpp` 583) |
| Basis | **10** für alle fünf (Platzhalter, TP nimmt Werte aus der Art-Tabelle) | neu, vom Auftraggeber in Ordnung befunden |
| Trainingslimit je Attribut | `70 + 30 × Veranlagung / 31` (77 bis 100) | TP `trMaxFor` (`pet.h` 279) |
| **Anzeige** | je Attribut der **Wert** groß und darunter **Training x / Limit** (zum Beispiel 45 / 89). Das Limit liegt immer zwischen 77 und 100 und zeigt die Veranlagung als Zahl, ohne dass eine eigene Skala nötig ist. Der rohe IV bleibt im Detail | neu (statt Sterne) |
| Ausdauer | kein Trainingsspiel; **passiv** +1 Training je 60 Minuten, wenn der Murloc schläft oder wach ist und alle Bedürfnisse ≥ 40 sind, bis zum Limit (bei TP trainiert so die DEF; VIT ist dort fest `+10`) | TP `defTick` (`pet.cpp` 333), Zuordnung neu |
| Lebenspunkte | = Wert der Ausdauer | TP (Kampf-HP = `vitStat`, `battle.cpp` 19), Zuordnung neu |

Beispiel: Level 16, Veranlagung 20: ohne Training 10 + 16 + 3 = 29, mit vollem Training (Limit 89) 118; bei Level 100: 219.

## 4. Spezialisierung (neu)
- **Angebot:** ab **Level 10** (+ Pflegefehler), alle Bedürfnisse ≥ 40, nie automatisch; „Form behalten“ möglich, das Angebot kommt beim nächsten Level erneut.
- **Welche:** höchste Paarsumme der Attributwerte (mit Training): Krieger = Stärke + Ausdauer, Gezeitenjäger = Beweglichkeit + Stärke, Orakel = Intelligenz + Willenskraft. Liegen zwei innerhalb von 10 %, darf der Spieler wählen.
- **Nach der Wahl:** die beiden Paar-Attribute bekommen **+10** auf den Wert (flach, wie die Basis).
- Hinweis: Bei Level 10 ist das Training der Hauptanteil der Werte (Basis 10 + Level 10 + 2 + Training); die Wahl hängt also fast nur davon ab, was man trainiert hat. Das ist gewollt.

## 5. Training und Spiele
Kein Tageslimit; begrenzt durch das Limit, die Energie und den Bindungs-Tagescap (wie Phase 1). Der Gewinn wird auf das Limit geklemmt. Nach dem Spiel: Bindung `+2 + Gewinn/6` (TP `pet.cpp` 1116 ff.) und **Erfahrung = Gewinn**.

| Spiel | Attribut | Gewinn | Kosten | Quelle |
|---|---|---|---|---|
| Schlagsack, 10 s | Stärke | `min(18, Treffer/4)` | Energie −12 (nicht unter 5), Hunger −5 (nicht unter 5), Freude +6, Gewicht −Treffer/3 | TP `trainStrength` (`pet.cpp` 1116) |
| **Fische fangen** (bestehend, 20 s oder 3 Fehler) | **Beweglichkeit** (**E9**) | `min(18, Fische)` | Energie −10, Hunger −4, **Freude +4** (statt bisher bis +35), Gewicht −2 × Fische (wie bisher) | Kosten TP `trainSpeed` (`pet.cpp` 1092), Gewinn neu |
| Runen-Memory | Intelligenz | `min(18, 2 × geschaffte Runden)` (neun Runden = Höchstwert) | wie „Fische fangen“ | neu |
| Meditation, 15 s | Willenskraft | `min(18, Treffer im Rhythmus/2)` | Energie −5, Hunger −3, Freude +4 | neu |

- **Fische fangen:** Es ist ein Reaktionsspiel (Fisch antippen, bevor er weg ist) und ersetzt damit den **Reaktionstest** von TP, den wir deshalb nicht bauen. Der Haken: Bisher war es das einzige „Spielen“ und gab viel Freude auf einmal. Künftig kommt Freude aus Streicheln, Leckerei und den kleinen +4 der Spiele; **bei der Abnahme im Simulator (20-Stunden-Test) prüfen, ob die Freude noch reicht** (Gegenmittel: Streicheln stärker machen). Der Herz-Effekt ab 5 Punkten bleibt.
- Die Liste hinter dem Controller bekommt damit **vier Spiele und „Zurück“**: das passt mit niedrigeren Zeilen (44 statt 54 px hoch, Abstand 52), sie bleiben im runden Bild; ab dem fünften Spiel wird geblättert.

## 6. Kampf, schlanke Version (vorläufig, wird mit Block C fest)
| Punkt | Regel | Quelle |
|---|---|---|
| Zugreihenfolge | höhere Beweglichkeit zuerst, bei Gleichstand Münzwurf | TP `battleMovesFirst` (`battle.cpp` 92) |
| Schaden | `(2×Level/5 + 2) × Zugstärke × A / D / 50 + 2`, bei Krit ×2, dann × Streuung (217 bis 255)/255, mindestens 1 | TP `battleDamage` (`battle.cpp` 61), ohne Typen und STAB |
| Zugstärke | fest **40** (TP hat eine Zugtabelle, hier gibt es nur „Angriff“) | neu |
| A und D | Angreifer: Stärke; Verteidiger: Ausdauer (Zauber mit Intelligenz und Willenskraft kommen mit den Fähigkeiten) | neu |
| Krit | 1 von 16, Faktor 2, **nicht** wertabhängig | TP (`battle.cpp` 190) |
| Verteidigen | halbiert den Schaden dieser Runde | neu |
| Ausweichen, Mana | **vorerst nicht** | gestrichen |
| Gegner | Level-Staffel, Veranlagung für alle Werte 16 (TP „leicht“, `trainers.h` 256), Profil je Typ | TP-Wert, Profile neu |
| **Sieg** | Trainingspunkte `3 + zufällig(0..2)` auf ein zufälliges Attribut unter dem Limit (TP „leicht“, `TamaPoke.ino` 3635); Erfahrung +20; **Bindung +2**; **Energie −10** | Punkte TP, Rest neu |
| **Niederlage** | Erfahrung +5; **Energie −20** (−10 wie beim Sieg, −10 zusätzlich); **Hygiene −5**; keine Bindung (**E10**); kein Tod, keine Wertverluste | neu (TP: keine Strafe) |
| Fliehen | beendet den Kampf ohne Belohnung und ohne Kosten | TP (`TamaPoke.ino` 4022) |

## 7. Speicherformat (damals v2, heute Version 1)
Neue Felder: Erfahrung `xp`, Veranlagung und Training je fünf Attribute, Spezialisierung (keine / Krieger / Gezeitenjäger / Orakel). `FORMAT_VERSION` 2. **Keine Umstellung von v1:** ein Stand der Version 1 wird nicht gelesen, das Gerät startet ein neues Spiel (ein Test sichert das ab). Beim Flashen reicht das; wer sicher gehen will, setzt im Dialog das Häkchen „Erase device“. Siehe `06-speicherformat.md`. **Überholt am 2026-11-30:** Die Versionsnummer ist wieder 1 (das Layout dieser Felder, Byte für Byte), es gibt keinen Migrationscode und keine Leser für ältere Versionen; ein Stand mit einer anderen Version wird nie überschrieben, das Gerät zeigt die Meldung.

## Abnahme
E8 (Stufen 5 und 10), E9 (Fische fangen als Beweglichkeitstraining) und E10 (Erfahrungszahlen, Niederlage ohne Bindung) hat der Auftraggeber am 2026-11-29 bestätigt. Änderungen an Zahlen laufen weiter über den Simulator (20-Stunden-Durchlauf) und werden hier nachgetragen.

## Kampf: Umsetzung und Messwerte (Plan C1 und C2, Stand 2026-11-29)
Umgesetzt in `crates/core` (`enemies.rs`, `battle.rs`, `actions.rs`; Kampfzahlen in `values.rs`). Kein Bildschirm, kein Speicherformat: ein Kampf wird nicht gespeichert, nur sein Ergebnis wirkt auf das Spiel. Alle Formeln aus Abschnitt 6 sind unverändert übernommen; **neu (Vorschlag)** ist alles, was hier so gekennzeichnet ist, und muss der Auftraggeber noch abnehmen.

### Ablauf eines Kampfes
- `Battle::new(&Game, Enemy)` nimmt Stufe, Stärke, Beweglichkeit und Ausdauer des Murlocs **zum Zeitpunkt des Kampfbeginns**; beide Seiten starten mit voller Lebenskraft (Ausdauer-Wert). Der Murloc hat im Spiel keinen Namen, `enemy_name()` liefert den Namen des Gegners.
- `battle.turn(BattleAction, &mut rng) -> TurnReport`: Angriff, Verteidigen oder Fliehen. Der Bericht nennt bis zu zwei Schläge in der Reihenfolge, in der sie fielen (wer, wie viel, Krit, verteidigt), die Lebenskraft beider Seiten und den Ausgang (Sieg, Niederlage, Flucht).
- Die **Reihenfolge wird jede Runde neu bestimmt** (TP `battleMovesFirst`): höhere Beweglichkeit zuerst, bei Gleichstand Münzwurf. Fällt der Gegner durch den ersten Schlag, schlägt er nicht mehr zurück.
- **Verteidigen** gibt den eigenen Schlag dieser Runde auf und halbiert den Schaden, den der Gegner macht (mindestens 1). **Fliehen** beendet den Kampf sofort ohne Schlag, ohne Belohnung und ohne Kosten (der Gegner schlägt nicht mehr). Der Gegner greift immer an.
- Der Schaden ist `(2×Stufe/5 + 2) × 40 × A / D / 50 + 2` in ganzzahliger Rechnung, bei Krit (1 von 16) ×2, dann × (217 + 0..38) / 255, mindestens 1. Reihenfolge der Würfel pro Schlag: erst Krit, dann Streuung; der Münzwurf nur bei Gleichstand.

### Gegner (C1)
Wert eines Attributs = `Basis 10 + Stufe + 16 × Stufe / 100` (Veranlagung 16, Training 0, wie die Formel des Spielers) × Profil / 100, abgerundet; Lebenskraft = Ausdauer-Wert. Intelligenz und Willenskraft zählen im Kampf noch nicht und stehen bei 100 %. Die Namen sind neutrale englische Wörter.

| Art | Stufen (neu, Vorschlag) | Stärke / Beweglichkeit / Ausdauer in % (neu, Vorschlag) | Beispiel Stufe 5 (St / Bw / Au) | Wesen |
|---|---|---|---|---|
| Boar (Keiler) | 1 bis 7 | 100 / 85 / 110 | 15 / 12 / 16 | zäh, etwas langsam |
| Wolf | 3 bis 10 | 110 / 115 / 88 | 16 / 17 / 13 | schnell, schlägt gut, wenig Ausdauer |
| Kobold | 1 bis 5 | 100 / 100 / 88 | 15 / 15 / 13 | der schwache; mit dem Keiler der häufige auf den unteren Stufen |
| Crab (Krabbe) | 2 bis 8 | 90 / 70 / 120 | 13 / 10 / 18 | langsam, viel Ausdauer, schwache Schläge |
| Spider (Spinne) | 5 bis 10 | 140 / 120 / 81 | 21 / 18 / 12 | schnell, schlägt am härtesten, die wenigste Ausdauer |

- **Auswahl** (`Enemy::pick(Spielerstufe, rng)`, neu, Vorschlag): Stufe des Gegners = Stufe des Spielers −1, ±0 oder +1 (gleich wahrscheinlich), begrenzt auf 1 bis 10; die Art wird gleichmäßig unter den Arten gewürfelt, die auf dieser Stufe vorkommen. Jede Stufe 1 bis 10 hat mindestens zwei Arten (Stufe 1: Keiler, Kobold; Stufe 10: Wolf, Spinne). Ein Murloc der Stufe 10 trifft Stufe 9 oder 10, ab Stufe 11 immer Stufe 10.
- **Profile (neu, Vorschlag) und was ich geändert habe:** die erste Fassung (zum Beispiel Spinne 125 / 125 / 50, Krabbe 80 / 70 / 150) gab sinnlose Quoten (Krabbe 4 %, Spinne 100 %), weil ein Kämpfer ungefähr **Stärke × Ausdauer²** wert ist (Schaden und Lebenskraft hängen beide an der Ausdauer). Die Zahlen oben stammen aus einer Suche (`tune_profiles`, ein ignorierter Test in `battle/balance.rs`): je Art das Verhältnis Stärke zu Ausdauer, bei dem ein ungeübter Murloc mit Veranlagung 20 auf jeder Stufe, auf der die Art vorkommt, etwa die Hälfte bis drei Viertel gewinnt (Kobold: vier Fünftel); die Beweglichkeit folgt dem Wesen (schnell über 100, langsam darunter) und ändert nur, wer zuerst schlägt. Die Formeln aus Abschnitt 6 blieben dabei unberührt.

### Voraussetzung und Ergebnis (C4, `Game::can_fight`, `Game::finish_fight`)
- **`can_fight`** (neu, Vorschlag): nicht im Ei, nicht im Schlaf und **Energie mindestens 20** (Fehler `TooTired` darunter). Grund: eine Niederlage kostet 20, so wird die Energie nie abgeschnitten, und ein Murloc ohne Kraft schickt der Spieler nicht in den Kampf. Wie `can_play` für den Bildschirm gedacht, damit er den Kampf gar nicht erst anbietet.
- **`finish_fight(Ausgang, rng) -> Result<FightReward, ActionError>`** (Ei und Schlaf werden abgelehnt, die Energie wird nicht noch einmal geprüft):

| Ausgang | Wirkung |
|---|---|
| Sieg | Trainingspunkte `3 + zufällig(0..=2)` auf ein zufälliges Attribut **unter seinem Limit** (alle am Limit: 0 Punkte, der Rest gilt trotzdem; die Punkte werden auf das Limit gekappt); Erfahrung +20; Bindung +2 über denselben Helfer und Tagescap (20) wie die anderen Aktionen; Energie −10 (nicht unter 0); **zählt als Pflege des Tages** (`register_care`: erste Pflege eines Tages gibt +4 Bindung und führt die Serie, wie `play_result`) (**neu, Vorschlag**, steht so nicht in Abschnitt 6) |
| Niederlage | Erfahrung +5; Energie −20 insgesamt; Hygiene −5 (beide nicht unter 0); keine Bindung, keine Pflege des Tages; kein Tod, keine Wertverluste |
| Flucht | nichts |

Die Würfelreihenfolge beim Sieg: erst das Attribut (unter den offenen), dann die Zusatzpunkte. Bedürfnisse bleiben in 0 bis 100.

### Messwerte (C2, Balancing als Test)
`cargo test -p murlocgotchi-core balance_table -- --nocapture` druckt die Tabellen; die Prüfungen stehen in `crates/core/src/battle/balance.rs`. Je Fall 4000 Kämpfe mit festen `XorShift32`-Reihen, Spielweise „immer Angriff“, Spieler mit gleicher Veranlagung in allen Attributen. „Training 25 %“ heißt ein Viertel des Limits je Attribut. Angaben: Siegquote in Prozent (durchschnittliche Rundenzahl).

**Gleiche Stufe, ohne Training** (ein Strich: die Art kommt auf dieser Stufe nicht vor; auf Stufe 1 hat die Veranlagung noch keinen Einfluss, daher eine Zeile):

| Spieler | Boar | Wolf | Kobold | Crab | Spider |
|---|---|---|---|---|---|
| Stufe 1, alle Veranlagungen | 67,5 % (5,2) | - | 78,5 % (4,4) | - | - |
| Stufe 5, Veranlagung 8 | 85,8 % (3,7) | 21,4 % (3,5) | 54,2 % (3,5) | 20,8 % (4,7) | 10,8 % (2,8) |
| Stufe 5, Veranlagung 20 und 31 | 85,8 % (3,7) | 21,4 % (3,5) | 87,6 % (3,5) | 68,7 % (5,2) | 79,2 % (2,8) |
| Stufe 10, Veranlagung 8 | - | 73,9 % (3,0) | - | - | 16,6 % (2,8) |
| Stufe 10, Veranlagung 20 | - | 74,1 % (3,0) | - | - | 80,1 % (2,8) |
| Stufe 10, Veranlagung 31 | - | 99,0 % (2,9) | - | - | 84,1 % (2,9) |

**Mittel über alle Fälle** (Stufen 1 bis 10 mit jeder Art, die dort vorkommt, 33 Fälle gleicher Stufe):

| Fall | Siegquote Ø | davon ohne Kobold / Kobold | Runden Ø | längster Kampf |
|---|---|---|---|---|
| gleiche Stufe, Veranlagung 8, Training 0 | 46,2 % | 40,6 % / 77,6 % | 4,0 | 6 |
| gleiche Stufe, Veranlagung 20, Training 0 | 64,9 % | 61,4 % / 84,2 % | 4,1 | 6 |
| gleiche Stufe, Veranlagung 31, Training 0 | 74,3 % | 72,2 % / 86,3 % | 4,0 | 7 |
| gleiche Stufe, Veranlagung 20, Training 25 % | 100 % | 100 % / 100 % | 2,3 | 4 |
| gleiche Stufe, Veranlagung 20, Training 50 % | 100 % | 100 % / 100 % | 1,6 | 3 |
| gleiche Stufe, Veranlagung 20, Training 100 % | 100 % | 100 % / 100 % | 1,2 | 2 |
| Gegner 1 Stufe niedriger, Veranlagung 20, Training 0 | 92,6 % | 91,2 % / 100 % | 3,6 | 6 |
| Gegner 1 Stufe höher, Veranlagung 20, Training 0 | 23,1 % | 20,9 % / 37,8 % | 4,0 | 6 |
| Gegner 3 Stufen höher, Veranlagung 20, Training 0 | 0,1 % | 0,1 % / 0,0 % | 3,0 | 4 |

**Einzelne Fälle, Veranlagung 20, Training 0, gleiche Stufe** (Siegquote je Spielerstufe, die Streuung kommt von der Ganzzahl-Rundung, siehe unten):
- Boar: Stufe 1: 69, 2: 37, 3: 75, 4: 82, 5: 85, 6: 76, 7: 81
- Wolf: 3: 72, 4: 81, 5: 23, 6: 72, 7: 81, 8: 21, 9: 15, 10: 74
- Kobold: 1: 79, 2: 87, 3: 79, 4: 90, 5: 86
- Crab: 2: 26, 3: 74, 4: 32, 5: 69, 6: 35, 7: 24, 8: 22
- Spider: 5: 78, 6: 84, 7: 85, 8: 79, 9: 85, 10: 81

**Verteidigen** (Veranlagung 20, Training 0, gleiche Stufe; „immer Angriff“ gegen „Verteidigen, solange unter 40 % Lebenskraft, sonst Angriff“, andere Würfelreihe als oben):

| Stufe | Boar | Wolf | Kobold | Crab | Spider |
|---|---|---|---|---|---|
| 1 | 67,8 % → 3,1 % | - | 77,8 % → 24,9 % | - | - |
| 5 | 86,3 % → 15,1 % | 20,8 % → 20,9 % | 86,9 % → 21,8 % | 68,9 % → 1,5 % | 78,1 % → 11,2 % |
| 10 | - | 75,9 % → 75,2 % | - | - | 80,7 % → 35,0 % |

**Geprüft wird (alles Tests):** der Mittelwert der Siegquote ohne Kobold liegt für Veranlagung 20 ohne Training bei 45 bis 75 % (gemessen 61), der des Kobolds bei 70 bis 95 % (gemessen 84), jeder Einzelfall zwischen 10 und 95 %; Veranlagung 8 < 20 < 31 im Mittel (46 < 65 < 74); Training 25 % schon über 20 Punkte mehr, 50 % und 100 % mindestens 99 %; Gegner 3 Stufen höher im Mittel höchstens 5 % und in keinem Fall über 15 %; eine Stufe tiefer klar mehr, eine höher klar weniger; ein Kampf ohne Training dauert im Mittel 2,5 bis 8 Runden und nie über 15; Verteidigen gewinnt nicht mehr Kämpfe als Angriff und hält keinen Kampf an (Schaden mindestens 1, ein Dauer-Verteidiger verliert langsam); der Pool von `Enemy::pick` gibt einem Murloc mit Veranlagung 20 ohne Training 40 bis 75 % Siege.

### Befunde und offene Fragen (neu, zur Entscheidung)
1. **Die Siegquote ist eine steile Stufe der Werte.** Ein Attribut ist auf diesen Stufen eine Zahl von 11 bis 23, ein Punkt sind 5 bis 9 %, ein Kämpfer ist etwa Stärke × Ausdauer² wert, die Würfel sind eng (Streuung 217 bis 255, Krit 1 von 16) und ein Kampf dauert drei bis fünf Runden. Ein Punkt mehr oder weniger verschiebt einen Fall von 20 auf 80 %. Deshalb gilt das Zielband für den **Mittelwert**, einzelne Stufen und Arten streuen (Wolf Stufe 9: 15 %, Boar Stufe 5: 85 %). Das ist eine Folge der festen Formeln, nicht der Profile; glatter wird es nur mit größeren Zahlen (zum Beispiel Basis 20 statt 10) oder breiteren Würfeln.
2. **Training macht die Gegner dieser Fassung bedeutungslos.** Training gibt bis zu 100 Punkte je Attribut, die Gegner (Veranlagung 16, Training 0, TP „leicht“) haben auf Stufe 10 nur 21. Schon **ein Viertel des Limits** gewinnt 100 % der Kämpfe in 2 Runden, 50 % und mehr in einer bis zwei. Wirklich gefordert wird nur ein Murloc mit wenig Training; das trifft vor allem die Stufen 1 bis 5. Vorschlag für die nächste Runde: Gegner bekommen mit der Stufe ein „Gegner-Training“ (zum Beispiel 2 Punkte je Stufe auf alle Attribute) oder die Stufen gehen über 10 hinaus. Ich habe das **nicht** eingebaut, weil Abschnitt 6 „Veranlagung 16, Training 0“ festlegt.
3. **Verteidigen lohnt sich nie** (Tabelle oben): wer die eigene Runde hergibt, um einen Schlag zu halbieren, verliert mehr als er rettet. Es ist zugelassen, hält aber nichts an, wie verlangt. Ein Grund, es zu wählen, braucht etwas Zusätzliches (zum Beispiel: der nächste Schlag +50 %, oder Verteidigen schlägt trotzdem mit halber Stärke zu). Bitte entscheiden, ob das mit den Fähigkeiten kommt oder jetzt.
4. **Bindung und Serie beim Sieg:** der Sieg ruft `register_care` auf (Tagesbonus +4 Bindung, Serie), weil er wie Spielen eine Zuwendung ist. Abschnitt 6 nennt nur +2. Wenn ein Sieg nicht als Pflege zählen soll, ist es eine Zeile.
5. **Lebenskraft pro Kampf:** der Murloc startet jeden Kampf mit voller Ausdauer (nichts wird gemerkt); mit Heilung zwischen Kämpfen oder Verletzungen wäre das ein eigener Auftrag.
6. **Nicht geprüft:** der Kampfausgang auf dem Board und im Simulator (es gibt noch keinen Bildschirm, C3), das Gefühl der Kampflänge am Gerät, Siegquoten für andere Spielweisen als „immer Angriff“ und „Verteidigen unter 40 %“, ungleiche Veranlagungen je Attribut (die Tests nehmen für alle fünf dieselbe).

## Trainingsspiele: Umsetzung (Schritt A3)
Stand 2026-11-29. Alle Werte aus Abschnitt 5 sind unverändert übernommen; was dort nicht steht und hier festgelegt wurde, ist mit **neu (Vorschlag)** markiert und braucht die Abnahme des Auftraggebers. Die Logik liegt getrennt von den Bildern: `crates/core/src/actions/training.rs` (Belohnung) und je Spiel eine Datei in `crates/ui/src` (`bag.rs`, `fishing.rs`, `runes.rs`, `meditation.rs`, gemeinsam: `training.rs`).

### Liste der Spiele
Vier Spiele und „Zurück“: Schlagsack, Fische fangen, Runen-Memory, Meditation (in dieser Reihenfolge). Die Zeilen sind 44 px hoch, der Abstand 52 px, die erste Zeile liegt bei y = 172, „Zurück“ endet bei y = 424; dort ist das runde Bild noch rund 266 px breit, die Zeile 250 px (ein Test prüft das). `GAME_SLOTS` ist 4; ein fünftes Spiel braucht das Blättern, das noch nicht gebaut ist.

### Belohnung in einer Stelle: `Game::train(Training, score)`
Ein Spiel gibt nur seine Punktzahl ab (Treffer, Fische, Runden, Schläge im Takt); `core` rechnet alles andere. Ein Ei oder ein schlafender Murloc wird abgelehnt und nichts ändert sich (wie `can_play`).

| Spiel | Attribut | Punktzahl | Gewinn | Energie | Hunger | Freude | Gewicht |
|---|---|---|---|---|---|---|---|
| Schlagsack | Stärke | Treffer | `min(18, Treffer/4)` | −12 | −5 | +6 | −Treffer/3 |
| Fische fangen | Beweglichkeit | Fische | `min(18, Fische)` | −10 | −4 | +4 | −2 × Fische |
| Runen-Memory | Intelligenz | geschaffte Runden | `min(18, 2 × Runden)` | −10 | −4 | +4 | 0 (**neu (Vorschlag)**) |
| Meditation | Willenskraft | Schläge im Rhythmus | `min(18, Schläge/2)` | −5 | −3 | +4 | 0 (**neu (Vorschlag)**) |

- Energie und Hunger sinken nicht unter 5 (ein Wert, der schon darunter liegt, bleibt); alle Bedürfnisse bleiben in 0 bis 100; das Gewicht nicht unter 0.
- Bindung `2 + Gewinn/6` (mit dem Tagescap von 20), Erfahrung = Gewinn (`add_xp`), Training `add_training(Attribut, Gewinn)` (klemmt am Limit). **neu (Vorschlag):** Bindung und Erfahrung zählen den **verdienten** Gewinn, auch wenn das Limit schon erreicht ist (nur der Trainingswert wird geklemmt); sonst gäbe ein Murloc am Limit keine Erfahrung mehr, und die Erfahrung ist die Hauptquelle der Stufen.
- Herz ab Gewinn 5 (bisher: ab 5 Fischen; für „Fische fangen“ dasselbe). **neu (Vorschlag):** für die anderen Spiele gilt dieselbe Schwelle.
- `Game::play_result` und die alten Freude-Werte (5 + 2 je Fisch, bis +35) sind weg; `Game::play` (fester Gewinn ohne Spiel) bleibt.
- Verlassen mit Wisch nach unten zählt das Erreichte, auch bei 0 (dann gibt es nur die Kosten). Wird der Murloc nachts ins Bett gelegt, endet das Spiel ohne Belohnung.
- Der Ergebnisbildschirm (alle vier): Überschrift, Punktzahl groß, „+N Attribut“ (N = wirklich trainiert; am Limit „Attribut Maximum“) und „Erfahrung +Gewinn“; ein Tipp oder Wisch beendet ihn erst nach 0,8 s (Schutz gegen den Tipp, der das Spiel beendet hat), sonst nach 6 s von selbst. Danach der Murloc mit der Spielen-Animation und, bei Gewinn ab 5, einem Herz.
- Töne nur mit vorhandenen Namen: „tap“, „menu“, „play“, „sad“, „favorite“, „caress“, „error“.

### Schlagsack (Stärke)
Ein Sack hängt an einem Seil und schwingt hin und her; Tippen auf den Sack ist ein Treffer (Ton „tap“, der Sack blitzt kurz), ein Tipp daneben zählt nicht. 10 s (abgenommen). Kein Zufall: die Lage hängt nur von der gespielten Zeit ab.
- **neu (Vorschlag):** Schwingdauer hin und zurück 1,8 s, Ausschlag ±88 px (Pendelbahn, an den Enden etwas höher), Trefferradius 70 px um die Mitte des Sacks. Wer nur auf die Mitte hämmert, verliert die Enden (etwa 40 % der Zeit); wer dem Sack folgt, trifft jedes Mal. Grob geschätzt (am Board nicht probiert): 30 Treffer sind ein ordentliches Ergebnis (Gewinn 7); 72 Treffer für den Höchstwert 18 sind sehr schwer (gut 7 Treffer je Sekunde).
- Zeichnung: Halterung, Seil aus kleinen Quadraten, Sack aus Kreisen mit Zielscheibe; Neuzeichnen nur um Seil und Sack (im Test im Mittel unter einem Drittel des Bildes) alle 33 ms.

### Fische fangen (Beweglichkeit)
Wie bisher (20 s oder 3 entkommene Fische, ein Fisch auf einmal, wird mit den Fängen schneller); nur die Belohnung ist die neue Tabelle oben.

### Runen-Memory (Intelligenz)
Simon-Spiel: vier Runen in einem Quadrat aus 2 × 2 Kacheln leuchten nacheinander auf, der Spieler tippt sie in derselben Reihenfolge. Runde n zeigt die ersten n Runen einer Reihe von neun, die beim Start gewürfelt wird; mit jeder Runde kommt eine dazu. Neun Runden sind das Höchste (Gewinn 18); ein Fehler beendet das Spiel (Ton „sad“, die falsche und die richtige Rune zeigen 1,1 s), die geschafften Runden zählen. Eine geschaffte Runde gibt den Ton „play“, jede gezeigte und gedrückte Rune „tap“. Während der Reihe zählen Tipps nicht (und sind kein Fehler).
- **neu (Vorschlag):** die vier Zeichen (Kreis blau, Quadrat rot, Dreieck grün, Raute gelb; verschiedene Formen, damit die Farbe nicht allein trägt) mit den Grundformen des Bildes gezeichnet, keine neuen Dateien auf der Karte; Zeiten: 0,7 s Vorlauf, jede Rune 0,45 s hell und 0,18 s dunkel, 0,8 s Pause nach einer geschafften Runde, die getippte Rune leuchtet 0,22 s nach; 8 s ohne Tipp zählen als Fehler; Anzeige: oben die geschafften Runden und neun Punkte, darunter „Schau zu“, „Du bist dran“, „Richtig!“ oder „Falsch!“.
- Neuzeichnen nur, wenn sich etwas ändert (Kachelfeld, rund ein Drittel des Bildes), also einige Male je Sekunde statt je Bild; Abfrage alle 50 ms.

### Meditation (Willenskraft)
Ein Kreis atmet im Rhythmus (größter Kreis = Schlag), ein Ring aus Punkten zeigt die Größe; getippt wird, wenn der Kreis den Ring füllt. Ein Tipp im Fenster von ±250 ms um den Schlag (Vorgabe) ist ein Treffer im Rhythmus (Ton „caress“, der Ring wird grün); sonst wird der Ring rot (Ton „error“). 15 Schläge in 15 s (Vorgabe: etwa einer je Sekunde).
- **neu (Vorschlag):** Schlagabstand genau 1,0 s, der erste Schlag nach 1,0 s (der Spieler sieht den Kreis einmal atmen), das Spiel endet 0,25 s nach dem letzten Schlag (15,25 s); ein Schlag nimmt **einen** Treffer: ein zweiter Tipp am selben Schlag nimmt den Treffer wieder weg (sonst gewänne man durch Hämmern); nach einem Fehltipp werden Tipps 0,4 s lang ignoriert („Stolpern“). Wildes Hämmern bringt so höchstens 6 von 15 Schlägen; ein Tipp pro Schlag plus einer in der Mitte dazwischen schadet nicht.
- Wegen der Formel `Schläge/2` ist der **Höchstwert 7** (15 Schläge), nicht 18; das Spiel ist billig (Energie −5) und gibt dafür wenig. Ob das so gewollt ist, oder ob ein guter Treffer (±80 ms) doppelt zählen soll, ist offen.
- Zeichnung: ein Kreis aus drei Ringen und 28 Punkten als Ring; Neuzeichnen nur um den Kreis (im Test im Mittel unter einem Drittel des Bildes) alle 50 ms.

### Simulator
`press game-bag`, `game-fishing`, `game-runes`, `game-meditation`, `games-back` (Zeilen der Liste); `press bag` (die Mitte des Sacks, wo er gerade hängt), `press rune` (die Rune, die als Nächste dran ist; Fehler, wenn der Spieler nicht dran ist), `press rune-wrong` (eine andere), `press beat` (Tipp in die Mitte des Bildes); `expect scene bag|runes|meditation|fishing`. Szenarien `crates/sim/scenarios/bag.txt`, `runes.txt`, `meditation.txt` (mit je einem Test, der die Bilder zählt) und das bestehende `fishing.txt`.
