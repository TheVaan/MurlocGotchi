# Spielwerte Phase 2 (ENTWURF zur Abnahme, Stand 2026-11-29, nach der ersten Runde)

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

## 7. Speicherformat v2
Neue Felder: Erfahrung `xp`, Veranlagung und Training je fünf Attribute, Spezialisierung (keine / Krieger / Gezeitenjäger / Orakel). `FORMAT_VERSION` 2. **Keine Umstellung von v1:** ein Stand der Version 1 wird nicht gelesen, das Gerät startet ein neues Spiel (ein Test sichert das ab). Beim Flashen reicht das; wer sicher gehen will, setzt im Dialog das Häkchen „Erase device“. Siehe `06-speicherformat.md`.

## Noch zu bestätigen
- **E8 Stufen:** Baby → Murloc ab **Level 5**, Spezialisierung ab **Level 10**. Passt das, oder soll der Baby-Abschnitt länger dauern (zum Beispiel Level 6 oder 8)?
- **E9 Fische fangen als Beweglichkeitstraining** mit den neuen, kleineren Freude-Werten (Empfehlung). Alternative: Spiel streichen und als reinen Test ansehen, dann muss ein Reaktionstest nach TP gebaut werden.
- **E10 Niederlage gibt keine Bindung** (Sieg +2), und Erfahrung 5 statt 20. Und die XP-Zahlen insgesamt: 100 je Level, 4 je Stunde, Training = Gewinn.
