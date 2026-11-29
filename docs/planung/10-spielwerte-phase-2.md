# Spielwerte Phase 2 (ENTWURF zur Abnahme, Stand 2026-11-29)

Wie Dokument 05: „TP“ = aus TamaPoke belegt, „neu“ = eigener Vorschlag, den der Auftraggeber abnehmen muss. Quelle: `thevaan/TamaPoke`, Branch `main`, Commit `6cd0466` (Dateien `pet.h`, `pet.cpp`, `battle.cpp`, `trainers.h`, `TamaPoke.ino`; Zeilen in Klammern). MIT-Lizenz, Quellenangabe in den Credits. Die Formeln `calcStat`, `rollIV`, `careBonus`, `trMaxFor` und die Kampfformel wurden gegen den Quelltext geprüft.

## 1. Wo TamaPoke von der Planung (03) abweicht
| Planung (03) | TamaPoke | Folge |
|---|---|---|
| Veranlagung 1 bis 5 Sterne | **IV von 8 bis 31**, keine Sterne | Wir würfeln den IV wie TP; die Sterne sind nur eine **Anzeige** (neu, siehe 2) |
| 5 Attribute | **4 Werte** (ATK, DEF, SPE, VIT); SPA und SPD sind abgeleitet | Wir behalten 5 Attribute (Planung), die Formeln sind dieselben |
| Gesamt-Obergrenze fürs Training | nur ein **Cap je Wert**, abhängig vom IV (`pet.h` 279) | Cap je Attribut, kein Gesamt-Cap |
| Mana, Krit-Wert, Ausweichen, Verteidigen, Fluchtwurf, XP | **gibt es nicht**: Krit ist ein fester Wurf (1 von 16), Treffer ist Eigenschaft des Zuges, Kampfmenü hat nur Kämpfen, Wechseln, Fliehen | Für die schlanke Kampfversion gestrichen oder als „neu“ gekennzeichnet (siehe 4) |
| Spezialisierung nach Attributen | **gibt es nicht**: keine wertabhängige Wahl der Form (nur Zufall bei Evoli) | komplett „neu“ (siehe 3) |
| Kampf kostet Energie, gibt Bindung | im **Code** weder noch (README und `CLAUDE.md` behaupten die Energiekosten, der Code tut es nicht) | beides „neu“ (siehe 4) |

## 2. Attribute, Veranlagung, Werte
| Größe | Regel | Quelle |
|---|---|---|
| Attribute | Stärke, Beweglichkeit, Ausdauer, Intelligenz, Willenskraft | Planung 03 |
| Veranlagung `potential` je Attribut | beim Schlüpfen gewürfelt: `min(31, 8 + zufällig(0..23) + bonus/2)`, nie unter 8 | TP `rollIV` (`pet.cpp` 810) |
| Bonus des Wurfs | `min(Serie,30)/3 + Bindung/25` (0 bis 14, wirkt als +0 bis +7); **in Phase 2 zählt nur die Bindung** (die Serie gibt es erst in Phase 3, siehe Dokument 03); ein neues Spiel würfelt mit Bonus 0 | TP `careBonus` (`pet.cpp` 515) |
| Sterne (nur Anzeige) | `(potential − 8) / 5 + 1`: 8 bis 12 = 1, 13 bis 17 = 2, 18 bis 22 = 3, 23 bis 27 = 4, 28 bis 31 = 5 | neu |
| Wert eines Attributs | `Basis + Level + potential × Level / 100 + Training` (ganzzahlig) | TP `calcStat` (`pet.cpp` 583) |
| Basis | **10** für alle fünf (Platzhalter; TP nimmt Basiswerte aus der Art-Tabelle, die für Murlocs nicht passen) | neu |
| Trainingscap je Attribut | `70 + 30 × potential / 31` (77 bis 100) | TP `trMaxFor` (`pet.h` 279) |
| Ausdauer | kein Trainingsspiel; **passiv** +1 je 60 Minuten, wenn der Murloc schläft oder wach ist und alle Bedürfnisse ≥ 40 sind, bis zum Cap (bei TP trainiert so die DEF; der Wert für Lebenspunkte VIT ist dort fest `+10`) | TP `defTick` (`pet.cpp` 333), Zuordnung neu |
| Lebenspunkte | = Wert der Ausdauer | TP (Kampf-HP = `vitStat`, `battle.cpp` 19), Zuordnung neu |

## 3. Training
Kein Tageslimit; begrenzt wird durch das Cap, die Energie und den Bindungs-Tagescap (wie Phase 1). Jeder Gewinn wird auf das Cap geklemmt. Nach dem Training: Bindung `+2 + Gewinn/6` (TP `pet.cpp` 1116 ff.).

| Spiel | Attribut | Gewinn | Kosten | Quelle |
|---|---|---|---|---|
| Schlagsack, 10 s | Stärke | `min(18, Treffer/4)` | Energie −12 (nicht unter 5), Hunger −5 (nicht unter 5), Freude +6, Gewicht −Treffer/3 | TP `trainStrength` |
| Reaktionstest, 15 s, Zielfenster `max(380, 1100 − Treffer×32)` ms | Beweglichkeit | `min(18, Treffer/2)` | Energie −10, Hunger −4, Freude +4, Gewicht −Treffer/2 | TP `trainSpeed` (`pet.cpp` 1092) |
| Runen-Memory | Intelligenz | `min(18, 2 × geschaffte Runden)` (neun Runden = Höchstwert) | wie Reaktionstest | **neu** |
| Meditation, 15 s | Willenskraft | `min(18, Treffer im Rhythmus/2)` | Energie −5, Hunger −3, Freude +4 | **neu** |
| „Fische fangen“ | **trainiert nichts** (Beschluss Phase 1; bei TP trainiert das Ballspiel die DEF) | – | – | Abweichung bewusst |

## 4. Spezialisierung (Vorschlag, alles neu)
- **Angebot:** Level ≥ **32** + Pflegefehler und alle Bedürfnisse ≥ 40; nie automatisch, der Spieler tippt; „Form behalten“ möglich, das Angebot kommt beim nächsten Level erneut (Muster wie Baby → Murloc, Phase 1). 32 ist der Wert für zweite Entwicklungen bei TP (32 bis 36, README 201).
- **Welche:** höchste Paarsumme der Attributwerte (mit Training): Krieger = Stärke + Ausdauer, Gezeitenjäger = Beweglichkeit + Stärke, Orakel = Intelligenz + Willenskraft. Liegen zwei innerhalb von 10 %, darf der Spieler wählen.
- **Nach der Wahl:** die beiden Paar-Attribute bekommen **+10** auf den Wert (flach, wie die Basis).

## 5. Kampf, schlanke Version (vorläufig, wird mit Block C fest)
| Punkt | Regel | Quelle |
|---|---|---|
| Zugreihenfolge | höhere Beweglichkeit zuerst, bei Gleichstand Münzwurf | TP `battleMovesFirst` (`battle.cpp` 92) |
| Schaden | `(2×Level/5 + 2) × Stärke_Zug × A / D / 50 + 2`, bei Krit ×2, dann × Streuung (217 bis 255)/255, mindestens 1 | TP `battleDamage` (`battle.cpp` 61), ohne Typen und STAB |
| Zugstärke | fest **40** (TP hat eine Zugtabelle, hier gibt es nur „Angriff“) | neu |
| A und D | Angreifer: Stärke; Verteidiger: Ausdauer (Zauber mit Intelligenz und Willenskraft kommen mit den Fähigkeiten) | neu |
| Krit | 1 von 16, Faktor 2, **nicht** wertabhängig | TP (`battle.cpp` 190) |
| Verteidigen | halbiert den Schaden dieser Runde | neu (TP hat es nicht) |
| Ausweichen, Mana | **vorerst nicht** | gestrichen |
| Gegner | Level-Staffel, Veranlagung für alle Werte 16 (TP „leicht“, `trainers.h` 256), Profil je Typ | TP-Wert, Profile neu |
| Sieg | Trainingspunkte `3 + zufällig(0..2)` auf ein zufälliges Attribut unter dem Cap (TP „leicht“, `TamaPoke.ino` 3635); **Bindung +2** und **Energie −10** | Punkte TP, Rest neu |
| Niederlage | **keine Strafe** (kein Tod, keine Wertverluste) | TP (`TamaPoke.ino` 3645) |
| Fliehen | beendet den Kampf ohne Belohnung | TP (`TamaPoke.ino` 4022) |

## 6. Speicherformat v2
Neue Felder: Veranlagung und Training je fünf Attribute, Spezialisierung (keine / Krieger / Gezeitenjäger / Orakel). `FORMAT_VERSION` 2; Spielstände v1 werden beim Laden umgestellt (siehe Entscheidung E5). Siehe `06-speicherformat.md`.

## Entscheidungen für den Auftraggeber (mit Empfehlung)
- **E1 Sterne:** Sterne als Anzeige des IV (Tabelle oben) oder rohe Zahlen wie TP? *Empfehlung:* Sterne, mit Zahl im Detailbildschirm.
- **E2 Basis 10 und Paarbonus +10:** passt die Größenordnung (Level 16, Veranlagung 20, ohne Training: Basis 10 + 16 + 3 = 29; mit vollem Training, Cap 89: 118; bei Level 100: 219)? *Empfehlung:* so beginnen, im Simulator nachsehen und anpassen.
- **E3 Spezialisierungslevel 32** (bei TP 32 bis 36 für zweite Formen) und **Paarbonus**: einverstanden?
- **E4 Neue Trainingsspiele:** Runen-Memory und Meditation sind ohne TP-Vorlage; die Gewinnformeln oben sind Vorschläge.
- **E5 Bestehende Spielstände (v1):** Veranlagung beim Laden würfeln (Bonus aus der Bindung) oder zurücksetzen? *Empfehlung:* würfeln, damit niemand sein Tier verliert.
- **E6 Kampf ohne Ausweichen und Mana, Verteidigen halbiert den Schaden:** einverstanden für die erste Version?
- **E7 Kampf kostet Energie −10 und gibt Bindung +2** (bei TP steht das nur in der Doku): einverstanden?
