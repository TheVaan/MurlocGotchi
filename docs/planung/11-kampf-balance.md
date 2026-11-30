# Kampf-Balance und Fortschritt (Stand 2026-11-30, Branch `feat/battle-balance`)

Dieses Dokument ergänzt `10-spielwerte-phase-2.md` (Abschnitt 6 und „Kampf: Umsetzung und Messwerte“) und **gilt dort, wo es abweicht**. Alle Zahlen stammen aus Tests, die man selbst laufen lassen kann (Abschnitt 10); „neu (Vorschlag)“ heißt wie in den anderen Dokumenten: der Auftraggeber muss es noch abnehmen. Was hier **nicht** geprüft ist (Board, echte Spielleistung), steht in Abschnitt 9.

## 1. Kurzfassung

| Frage | Entscheidung | Zahl |
|---|---|---|
| Gegner trivial durch Training | Gegner gehen bis **Stufe 100**, haben ein **Training nach Stufenkurve** (5 Punkte je Stufe bis 75) und **folgen der Stärke des Murlocs** zu 80 % (Mittel aus Stärke und 2 × Ausdauer); jeder sechste Gegner ist ein **Champion** (+3 % auf alle Werte, doppelte Erfahrung, Flucht kostet nichts) | Siegquote bei „üblichem“ Training im Mittel **60 %**, Untrainierte ab Stufe 8 höchstens 11 % |
| Verteidigen lohnt nie | **Wache:** halber Schaden **und** ein Gegenschlag mit **60 %** der eigenen Stärke; danach **zwei Runden Wartezeit** (in dieser Zeit halbiert Verteidigen nur, ohne Gegenschlag und ohne eigenen Schlag) | im Rhythmus Wache, Angriff, Angriff **+12 Punkte** Siegquote (63 → 75 %), Dauer-Verteidigen verliert immer (0 %), Verteidigen aus Panik meistens (12 bis 27 %) |
| Sieg als Pflege | **ja**, die Niederlage nicht | Bindung +2 und der Tagesbonus +4 wie bei den Spielen |
| Verdienst je Minute und Energie | Spiele kosten mehr Energie (Schlagsack 24, Fische 25, Runen 25, Meditation 15), ein Spiel braucht mindestens **15 Energie**, ein müder Murloc bekommt weniger (Abschnitt 6) | alle Spiele **0,3 bis 0,4 Trainingspunkte je Energie**, Kämpfe 0,2 Punkte und **1,15 Erfahrung** je Energie |
| Fortschritt | Training zu 90 % voll nach **2 bis 13 Tagen**, Level 100 nach **16 bis 61 Tagen**, je nach Spielweise | 3 bis 5 Stunden aktives Spielen bis Level 100 |
| Kampflänge | Zugstärke von 40 auf **60** | 4 bis 9 Runden je Kampf auf allen Stufen |

## 2. Warum die erste Fassung nicht trug

Gemessen (Abschnitt 4): Die Siegquote ist eine **sehr steile Funktion der Werte**. Ein Kämpfer ist etwa **Stärke × Ausdauer²** wert (Schaden und Lebenskraft hängen beide an der Ausdauer), die Würfel sind eng (Streuung 217 bis 255, Krit 1 von 16) und ein Kampf dauert wenige Runden. Zehn Prozent Unterschied in den Werten verschieben einen Fall von 0 auf 100 %. Dazu kommt, dass das Training (bis 100 Punkte je Attribut) die Werte der ersten Stufen **um ein Vielfaches** übertrifft: ein Murloc der Stufe 10 hat ohne Training 22, mit vollem Training 111.

Folgerungen, die die Entscheidungen tragen:

1. Mit **festen** Gegnern ist jeder Murloc, der ein wenig mehr oder weniger trainiert hat als der Autor annahm, entweder im Vorteil bei 100 % oder chancenlos (in der ersten Rechnung mit Stufenkurve allein lagen zwischen „0 %“ und „100 %“ nur etwa 10 Trainingspunkte). Die Spielertypen aus Abschnitt 6 haben auf derselben Stufe (um 10) 35 bis 65 Trainingspunkte, also bis zu 30 Punkte Abstand.
2. Das Level sagt kaum etwas über die Stärke: das Training liefert den Hauptanteil der Werte, und Training und Level hängen nur lose zusammen (Spiele geben Erfahrung = Trainingsgewinn, Kämpfe und die Zeit geben Erfahrung ohne gleich viel Training).
3. Deshalb **folgt der Gegner dem Murloc** (Abschnitt 3). Das hält jeden Kampf offen, ohne das Training wertlos zu machen: wer mehr als die Kurve trainiert hat, bekommt einen Vorsprung von einigen Prozent (und gewinnt mehr), wer weniger hat, verliert (Tabelle in Abschnitt 4).

## 3. Gegner (Punkt 1)

### Aufbau eines Gegners (`core::enemies`)

1. **Stufe:** die des Murlocs −1, ±0 oder +1 (gleich wahrscheinlich), begrenzt auf 1 bis 100.
2. **Art:** gleichmäßig unter den Arten, die auf der Stufe vorkommen. Boar ab 1, Kobold 1 bis 30 (der schwache, nur auf der unteren Hälfte), Crab ab 2, Wolf ab 3, Spider ab 5; jede Stufe hat mindestens zwei Arten.
3. **Grundwert (plain):** Formel des Spielers, `10 + Stufe + 16 × Stufe / 100 + Training`, Veranlagung 16 wie TP „leicht“, mit dem **Training der Kurve** `min(75, 5 × (Stufe − 1))`.
4. **Folgen:** `Grundwert = Kurve × 20 % + Mittel × 80 %` mit `Mittel = (Stärke + 2 × Ausdauer) / 3` des Murlocs **zu Beginn des Kampfes**, nicht unter dem Wert der Stufe ganz ohne Training. Ausdauer zählt doppelt, weil sie Lebenskraft und Abwehr ist; die Beweglichkeit des Murlocs zählt nicht (sie entscheidet nur, wer zuerst schlägt).
5. **Profil** der Art (Prozent je Attribut), dann beim Champion `× 103 %`, abgerundet. Lebenskraft = Ausdauer-Wert.

Die Kurve ist **der übliche Trainingsstand auf der Stufe**: die gespielten Typen haben auf Stufe 3 etwa 18 Punkte, auf Stufe 10 etwa 35 bis 65 und sind ab Stufe 25 am Limit (nur der Kämpfer, der sein Training aus Siegen bekommt, erst um Stufe 50; Tabelle in Abschnitt 6). 5 Punkte je Stufe und die Grenze 75 (unter den Limits 77 bis 100) stehen als `ENEMY_TRAINING_TENTHS_PER_LEVEL` und `ENEMY_TRAINING_MAX` in `values.rs`.

### Profile (neu, überarbeitet)

Die alten Profile (Abschnitt „Kampf“ in Dokument 10) waren für Stufen 1 bis 10 ohne Training gesucht; mit größeren Werten rundet die Ganzzahl weniger, und die Unterschiede der Arten schlagen voll durch (Kobold und Wolf 99 %, Krabbe 10 %). Neu gesucht mit `tune_profiles` (ignorierter Test) für den Murloc im üblichen Stand:

| Art | Stufen | Stärke / Beweglichkeit / Ausdauer in % (vorher) | Wesen | Siegquote im Mittel |
|---|---|---|---|---|
| Boar | 1 bis 100 | 100 / 85 / 104 (100 / 85 / 110) | zäh, langsam | 62 % |
| Wolf | 3 bis 100 | 102 / 115 / 94 (110 / 115 / 88) | schnell, mittlere Schläge | 60 % |
| Kobold | 1 bis 30 | 104 / 100 / 94 (100 / 100 / 88) | der schwache | 87 % |
| Crab | 2 bis 100 | 98 / 70 / 106 (90 / 70 / 120) | langsam, viel Ausdauer | 59 % |
| Spider | 5 bis 100 | 126 / 122 / 84 (140 / 120 / 81) | schnell, härtester Schlag, wenig Ausdauer | 54 % |

(Mittel über die Stufen 5, 10, …, 100 mit Veranlagung 18, 20 und 22 im üblichen Trainingsstand, 3000 Kämpfe je Fall, „immer Angriff“.) Einzelne Stufen streuen um ±20 Punkte (Ganzzahl-Rundung der Werte), nur das Mittel ist verlässlich; die Tests prüfen Bänder: Kobold 72 bis 95 %, alle anderen 40 bis 85 %.

### Champion (neu, Vorschlag)

Jeder **sechste** Gegner ist ein Champion: **+3 %** auf alle Werte, **doppelte Erfahrung** beim Sieg (40 statt 20), sonst dieselben Belohnungen und Kosten; die Niederlage kostet nicht mehr. Der Kampfbildschirm schreibt einen Stern vor den Namen. Gemessen bei üblichem Training: **42 %** Siegquote gegen einen Champion gegenüber 70 % gegen einen normalen Gegner (Mittel über die Stufen 10, 20, 30, 50, 100). Fliehen bleibt ohne Kosten, wer das Risiko scheut, geht also einfach weg (siehe offene Fragen).

## 4. Messwerte der Kämpfe

Immer „immer Angriff“, Veranlagung 20 (alle fünf Attribute gleich), Training gleich auf allen Attributen, 3000 Kämpfe je Art und Stufe; die Zahl ist das Mittel über die Arten der Stufe. `cargo test -p murlocgotchi-core balance_table -- --ignored --nocapture` druckt die Tabelle.

| Stufe | übliches Training | Siegquote dabei | Training 0 | 10 | 20 | 40 | 60 | 80 | 89 (Limit) | Champion bei 89 | Runden |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0 | 69 | 69 | 89 | 88 | 98 | 100 | 100 | 100 | 99 | 3,6 |
| 3 | 10 | 61 | 24 | 61 | 89 | 93 | 97 | 100 | 100 | 98 | 5,4 |
| 5 | 20 | 71 | 3 | 38 | 71 | 93 | 100 | 100 | 100 | 100 | 6,0 |
| 8 | 35 | 43 | 0 | 3 | 14 | 68 | 96 | 100 | 100 | 99 | 7,3 |
| 10 | 45 | 63 | 0 | 1 | 13 | 39 | 94 | 99 | 99 | 98 | 7,9 |
| 15 | 70 | 73 | 0 | 0 | 1 | 12 | 54 | 79 | 79 | 74 | 8,7 |
| 20 | 75 | 62 | 0 | 0 | 0 | 6 | 35 | 68 | 80 | 43 | 8,2 |
| 30 | 75 | 77 | 0 | 0 | 1 | 8 | 47 | 73 | 83 | 71 | 6,6 |
| 50 | 75 | 50 | 0 | 3 | 13 | 21 | 55 | 44 | 74 | 57 | 5,1 |
| 75 | 75 | 30 | 8 | 7 | 14 | 19 | 50 | 48 | 78 | 70 | 4,4 |
| 100 | 75 | 73 | 11 | 12 | 24 | 21 | 53 | 70 | 58 | 30 | 4,1 |

Was man daraus liest:
- **Üblicher Stand: Mittel 60 %** (Stufen 5 bis 100), jede einzelne Stufe zwischen 30 und 82 %. Das Band 55 bis 75 % aus dem Auftrag gilt für das Mittel, nicht für jede Stufe (Rundung, siehe Abschnitt 3).
- **Untrainiert verliert:** ab Stufe 8 höchstens 11 % (Veranlagung 20, Training 0: unter 1 % auf Stufe 8 bis 50, 8 bis 11 % auf Stufe 75 bis 100; der Test erlaubt 30). Das erste Kämpfen auf Stufe 1 bis 3 ist absichtlich leicht.
- **Mehr Training gewinnt mehr**, ohne dass der Kampf zum Spaziergang wird: auf Stufe 20 bis 100 gewinnt ein Murloc am Trainingslimit 58 bis 83 %. Ein Murloc, der auf Stufe 8 bis 10 schon am Limit ist (doppelt so viel Training wie üblich), gewinnt 99 %: das ist gewollt (Vorsprung), der Gegner folgt nur zu 80 %.
- **Veranlagung** und **Spezialisierung** zählen für die Siegquote kaum, weil der Gegner den Werten folgt (Stufe 30 am Limit: Veranlagung 8 gewinnt 76 %, 20: 83 %, 31: 85 %; Stufe 100: 72, 58, 61 %, das ist Rundungsrauschen). Siehe offene Frage 4.
- **Rundenzahl** 4 bis 9 (bei üblichem Training, Mittel über die Arten): auf den mittleren Stufen am längsten (das Training macht dort einen großen Teil der Werte, der Schaden wächst nur mit der Stufe), auf Stufe 100 etwa vier. Mit Zugstärke 40 waren es 5 bis 12 Runden (3,3 Sekunden je Runde auf dem Schirm: auf den mittleren Stufen bis 40 Sekunden); mit 60 sind es etwa 14 bis 30 Sekunden. 40 ist unsere eigene Zahl („neu“ in Dokument 10), die TP-Formel bleibt unberührt.

## 5. Verteidigen: die Wache (Punkt 2)

### Regel (neu, Vorschlag)

- **Verteidigen** (der Knopf heißt weiter „Block“ / „Guard“): der Gegner schlägt in jedem Fall **zuerst** und macht **halben Schaden** (mindestens 1). Steht der Murloc danach noch, **schlägt er zurück** mit **60 %** eines normalen Schlages (eigene Stärke, eigene Würfel: Krit und Streuung wie sonst, mindestens 1).
- Danach **wartet die Wache zwei Runden**: Verteidigen in dieser Zeit halbiert den Schlag nur, **ohne Gegenschlag und ohne eigenen Schlag** (die alte Regel). Jede Runde (Angriff oder Verteidigen ohne Gegenschlag) zählt die Wartezeit um eins herunter; Fliehen berührt sie nicht.
- Im Bericht (`TurnReport`) steht der Gegenschlag als zweiter Schlag mit `counter = true`; der Bildschirm spielt ihn wie jeden eigenen Schlag. Der Knopf „Block“ ist **grün**, solange die Wache bereit ist (`Battle::guard_ready`), sonst normal.

### Warum 60 % und zwei Runden (gemessen)

Mittel der Siegquote über vier Fälle (Stufe 10 / 20 / 50 / 100, Murloc etwas über der Kurve; die Zahlen in Klammern sind die Einzelfälle), Spieler wacht, sobald die Wache bereit ist, „sonst Angriff“; „immer Angriff“ gewinnt in diesen Fällen im Mittel **63,3 %**:

| Gegenschlag / Wartezeit | Wache sobald bereit | Wache, außer wenn der Schlag den Gegner erledigt |
|---|---|---|
| 50 % / 1 | 55,5 | 64,1 |
| 50 % / 2 | 61,7 | 64,2 |
| **60 % / 2 (gewählt)** | **75,3** | **75,5** |
| 60 % / 3 | 72,6 | 73,1 |
| 70 % / 2 | 82,2 | 83,1 |
| 70 % / 3 | 79,2 | 77,4 |
| 80 % / 3 | 83,5 | 82,0 |
| 100 % / 3 | 90,8 | 91,7 |

- **50 % ist nur ein halb so schneller Austausch** (gleiches Verhältnis Schaden zu Schaden, mehr Zufall): bringt nichts, auch nicht mit klugem Einsatz.
- **Ab 70 % ist die Wache überlegen**: +19 Punkte und mehr, jeder Spieler wacht, sobald es geht: keine Wahl mehr.
- **60 % mit zwei Runden Wartezeit** gibt **+12 Punkte** für den, der im Rhythmus Wache, Angriff, Angriff spielt, und genau dann am meisten, wenn der Kampf eng ist. Die Entscheidung bleibt echt: den **Schlag, der den Gegner erledigt**, verschenkt man nicht an eine Wache (der Spieler, der dort angreift, ist mindestens so gut, Zeile rechts), und **Verteidigen aus Panik bei wenig Lebenskraft** (`DefendBelow(40)`) verliert (12 bis 27 % statt 54 bis 70 %), weil die Wache dann meist noch wartet. **Dauer-Verteidigen** verliert immer (0 %), hält aber keinen Kampf an: der Schlag des Gegners macht immer mindestens 1 (Test), die Wache schlägt jede dritte Runde zurück.
- Der Kampf wird mit der Wache etwas länger: 7,9 / 7,7 / 5,7 / 4,2 Runden (Angriff) gegen 9,5 / 9,2 / 6,5 / 5,0 (Rhythmus).
- Wer die Wache **nutzt**, gewinnt im üblichen Stand **bis zu 80 %**: das liegt über dem Band von 55 bis 75 %. Die Ziele aus dem Auftrag beziehen sich auf „immer Angriff“; Geschicklichkeit darf belohnt werden. Soll die Spitze niedriger liegen, ist der einfachste Hebel `ENEMY_ADAPT_PERCENT` (oder die Gegner 1 bis 2 Prozent stärker).

## 6. Fortschritt: Erträge, Energie, Zeit (Punkte 4 und 5)

### Befund der ersten Fassung

- **Energie war keine Bremse.** Spiele kosteten Energie „nicht unter 5“: ein Murloc mit 5 Energie spielte unbegrenzt weiter, ohne dass etwas verbraucht wurde. Alle 445 Trainingspunkte (5 Attribute × 89) hätte man in rund **40 Minuten** gesammelt (55 Spiele zu je 8 Punkten und 40 Sekunden).
- Gleichzeitig verdiente der Kampf je Energie mit 0,2 Trainingspunkten und 1,15 Erfahrung je Energie wenig im Vergleich mit den Spielen (0,6 bis 1,2 Punkte je Energie bei einem typischen Ergebnis); die Quellen waren weder untereinander noch zur Zeit (4 Erfahrung je Stunde) im Verhältnis.

### Regel (neu, Vorschlag)

| Größe | alt | neu |
|---|---|---|
| Energiekosten Schlagsack / Fische / Runen / Meditation | 12 / 10 / 10 / 5 | **24 / 25 / 25 / 15** |
| ein Spiel starten (`Game::can_play`) | nur wach, kein Ei | zusätzlich **Energie ≥ 15** (`ActionError::TooTired`, der Bildschirm macht den Fehlerton) |
| Ergebnis bei wenig Energie | voll, Energie wird nur bis 5 gesenkt | **das Ergebnis schrumpft** im Verhältnis `(Energie − 5) / Kosten`, wenn weniger als die Kosten über der Untergrenze 5 sind (Energie 20 bei einem Schlagsack für 24: 15/24 des Gewinns; Energie 5: nichts, aber auch keine Kosten) |
| Kampf | Energie ≥ 20, Sieg −10, Niederlage −20 insgesamt | unverändert |
| Zugstärke | 40 | 60 (Abschnitt 4) |

Die Verhältnisse nach der Änderung (typisches Ergebnis: 30 Treffer, 9 Fische, 5 Runden, 12 Takte; Bildschirm- und Menüzeit wie in den Spielen mit 10 bis 15 Sekunden gerechnet; Kampf bei 68 % Siegquote, 6,5 Runden zu 3,3 Sekunden):

| Quelle | Energie | Sekunden | Training | Erfahrung | Training je Energie | Erfahrung je Energie | Training je Minute | Erfahrung je Minute |
|---|---|---|---|---|---|---|---|---|
| Schlagsack | 24 | 22 | 7 | 7 | 0,29 | 0,29 | 19 | 19 |
| Fische fangen | 25 | 32 | 9 | 9 | 0,36 | 0,36 | 17 | 17 |
| Runen-Memory | 25 | 37 | 10 | 10 | 0,40 | 0,40 | 16 | 16 |
| Meditation | 15 | 27 | 6 | 6 | 0,40 | 0,40 | 13 | 13 |
| Kampf (68 % Siege) | 13,2 | 29 | 2,7 | 15 | 0,21 | 1,15 | 5,5 | 31 |
| Zeit | 0 | – | 0 | 4 je Stunde, 96 je Tag | – | – | – | – |

- Die vier Spiele liegen jetzt innerhalb von 40 % beieinander (vorher Faktor 2), die Meditation hat bei ihrem Höchstwert 7 (nicht 18) etwa dieselbe Rendite je Energie wie die anderen bei einem normalen Ergebnis. **Meditation gibt höchstens 7 Punkte je Spiel** (15 Schläge, `Schläge / 2`), kostet aber auch nur 15 Energie; es bleibt bei der Formel aus Dokument 10 (Antwort auf die offene Zeile in der Übergabe).
- Spiele sind zum Trainieren 1,4- bis 1,9-mal so ergiebig wie Kämpfe und sicher; Kämpfe sind für die **Erfahrung** drei- bis viermal so ergiebig, tragen die Stufen und kosten 29 Sekunden. So haben beide eine Aufgabe.
- Ein Sieg ist **0,2 Stufen** wert (20 von 100 Erfahrungspunkten), ein Tag Zeit knapp eine Stufe (96): ohne Spielen braucht Level 100 gut 100 Tage, mit Spielen 2 bis 9 Wochen.

### Der Spielstand über Tage (Bot-Simulation, `battle/economy.rs`)

Ein Bot spielt das echte `Game` über 150 Tage (Fütterung, Bad, Streicheln, Trainingsspiele, Kämpfe, Entwickeln, Spezialisieren zum Krieger, Lichtknopf), mit denselben sechs Veranlagungen für jede Spielweise. Aktive Zeit = Sekunden, in denen der Bot etwas drückt (Spiel 22 bis 37 Sekunden, Kampf 8 Sekunden + 3,3 je Runde, Pflege 2 bis 4 Sekunden je Handgriff). Jede Sitzung dauert höchstens 20 Minuten und endet, wenn die Energie nicht mehr reicht (Kampf < 20, Spiel < 15).

| Spielweise | Besuche am Tag | Lichtknopf beim Gehen | Anteil Kämpfe |
|---|---|---|---|
| Gelegentlich (casual) | 1 (7:30) | nein | die Hälfte |
| Regelmäßig (regular) | 3 (7:30, 12:30, 19:00) | ja | die Hälfte |
| Eifrig (eager) | 8 (alle zwei Stunden von 8 bis 22 Uhr) | ja | die Hälfte |
| Kämpfer (fighter) | wie regelmäßig | ja | alle |
| Trainierer (trainer) | wie regelmäßig | ja | keiner |

Tag (aktive Minuten bis dahin) des ersten Erreichens, Mittel über sechs Murlocs:

| | Stufe 5 | Stufe 10 | Stufe 20 | Stufe 30 | Stufe 50 | Stufe 75 | Stufe 100 | Training zu 90 % |
|---|---|---|---|---|---|---|---|---|
| casual | 4 (10) | 7 (21) | 13 (45) | 19 (63) | 30 (94) | 46 (132) | **61 (168)** | **13 (45)** |
| regular | 2 (12) | 3 (29) | 6 (63) | 9 (90) | 16 (141) | 24 (200) | **32 (257)** | **4 (44)** |
| eager | 1 (14) | 2 (31) | 3 (68) | 5 (101) | 8 (166) | 12 (239) | **16 (311)** | **2 (40)** |
| fighter | 2 (11) | 3 (34) | 6 (86) | 10 (122) | 14 (170) | 20 (223) | **27 (275)** | **10 (128)** |
| trainer | 3 (16) | 6 (35) | 11 (64) | 17 (93) | 28 (153) | 42 (230) | **56 (304)** | **4 (25)** |

Am Tag: casual 3,2 Kämpfe (68 % Siege), 2,1 Spiele, 2,5 Minuten; regular 9,7 (70 %), 6,1, 7 Minuten; eager 25 (66 %), 16, 18 Minuten; fighter 19 (69 %), 0, 8 Minuten; trainer 0, 12, 5 Minuten. Siegquote des Bots über alle Stufen: 66 bis 70 % (jede Strecke der Stufen zwischen 39 und 87 %, Kämpfer auf den Stufen 6 bis 20 am niedrigsten, weil Siege das Training zufällig verteilen).

Zum Vergleich der Stand **vor** der Änderung (alte Kosten, nur die Schwelle von 10 Energie): casual 90 % Training am Tag 8, Level 100 am Tag 54; regular Tag 3 / Tag 29; eager Tag 2 / Tag 13; fighter Tag 6 / Tag 22; trainer Tag 3 / Tag 35.

**Zielband (Vorschlag, die Tests prüfen es als Bänder):**
- Stufe 10 (Spezialisierung): nach 2 bis 9 Tagen, nie am ersten Tag.
- Training zu 90 % voll: gelegentlich 8 bis 20 Tage, regelmäßig 3 bis 8, eifrig 2 bis 5, Kämpfer 6 bis 16, Trainierer 3 bis 8 Tage; immer mindestens zwei Tage.
- Stufe 100: gelegentlich 45 bis 85 Tage, regelmäßig 22 bis 50, eifrig 11 bis 26, Kämpfer 18 bis 40, Trainierer 40 bis 75; das sind **2,5 bis 7,5 Stunden aktives Spielen**.
- Siegquote des Bots in jeder Strecke der Stufen (ab 80 Kämpfen): 35 bis 95 %, im Ganzen 60 bis 80 %.
- Erfahrung in der ersten Woche: mehr als doppelt so viel wie allein durch die Zeit, die Zeit aber noch mindestens 10 % davon (gemessen etwa 30 %).

**Wichtigster Befund:** das **Training ist nach Tagen voll** (regelmäßig am Tag 4), die **Stufen laufen danach weiter** (Wert bei Stufe 100 mit Veranlagung 20: 10 + 100 + 20 + 89 = 219, davon 55 % durch die Stufe). „Stunden, nicht Minuten, nicht Monate“ gilt für die Stufen (3 bis 5 Stunden aktiv, 2 bis 9 Wochen Kalender); das Training ist in Tagen fertig. Wer es langsamer will, hat die Hebel in Abschnitt 8.

## 7. Sieg als Pflege (Punkt 3)

**Entscheidung: ein Sieg zählt als Pflege des Tages, eine Niederlage nicht.**

- Ein Sieg ruft `register_care` auf: die erste Pflege eines Tages gibt **+4 Bindung** (Tagesbonus) und führt die Serie, dazu kommt **+2 Bindung** für den Sieg selbst (Tagescap 20 für Bindung aus Handlungen wie bei den anderen Aktionen).
- Begründung: ein Spiel (`Game::train`) tut es ebenfalls, und der Kampf ist eine Zuwendung wie ein Spiel (der Murloc wird beschäftigt, gewinnt Erfahrung, ist ausgelastet); eine Niederlage kostet Energie und Sauberkeit und ist keine Zuwendung (keine Bindung, kein Tagesbonus, die Serie läuft nicht weiter).
- Dokument 10, Abschnitt 6, nennt in der Tabelle nur „Bindung +2“; der Tagesbonus kommt hinzu. Das steht jetzt hier und in `actions.rs` (`finish_fight` und ein Test: `a_victory_counts_as_care_and_a_defeat_does_not…`).
- **Risiko:** ein Spieler, der nur kämpft und nie füttert, hält die Serie am Leben. Die Serie zählt erst in Phase 3 (Veranlagungs-Bonus beim Schlüpfen: nur die Bindung); wenn die Serie dann strenger sein soll, ist es eine Zeile (`register_care` aus `settle_fight` nehmen oder an die Bedürfnisse knüpfen).

## 8. Alle Zahlen und ihre Hebel (`values.rs`)

| Zahl | Wert (vorher) | wirkt auf |
|---|---|---|
| `BATTLE_MOVE_POWER` | 60 (40) | Länge des Kampfes |
| `ENEMY_MAX_LEVEL` | 100 (10) | Stufen der Gegner |
| `ENEMY_TRAINING_TENTHS_PER_LEVEL`, `ENEMY_TRAINING_MAX` | 50 (5 Punkte je Stufe), 75 (neu: vorher kein Training) | die Kurve der Gegner (nur Anfang und Ende; dazwischen folgt der Gegner dem Murloc) |
| `ENEMY_ADAPT_PERCENT` | 80 | wie stark der Gegner dem Murloc folgt: 0 = feste Kurve, 100 = Spiegel |
| `KOBOLD_MAX_LEVEL` | 30 | der schwache Gegner nur auf der unteren Hälfte |
| `CHAMPION_ONE_IN`, `CHAMPION_PERCENT`, `CHAMPION_XP_FACTOR` | 6, 103, 2 | Champions |
| `GUARD_COUNTER_PERCENT`, `GUARD_WAIT_TURNS` | 60, 2 | die Wache |
| Kosten der Spiele (`Training::costs`) | 24, 25, 25, 15 (12, 10, 10, 5) | Tempo des Trainings |
| `PLAY_MIN_ENERGY` | 15 | ein Spiel starten |
| `WIN_XP`, `DEFEAT_XP`, `WIN_ENERGY_COST`, `DEFEAT_ENERGY_COST`, `WIN_TRAINING_*`, `FIGHT_MIN_ENERGY`, `XP_PER_LEVEL`, `XP_TIME_MINUTES` | 20, 5, 10, 20, 3 + 0..2, 20, 100, 15 | **unverändert** |

**Hebel für ein langsameres Training:** höhere Spielkosten, weniger Trainingspunkte je Sieg (`WIN_TRAINING_BASE` 3 auf 1 oder 2), niedrigere Gewinne der Spiele (Formeln in Dokument 10, Abschnitt 5), eine längere Wartezeit der Energie beim Schlafen (`SLEEP_ENERGY_GAIN` 6 ist ein Wert aus Phase 1) oder niedrigere Limits (`TRAINING_CAP_*`). Für längere Stufen: `XP_PER_LEVEL` oder weniger Erfahrung je Sieg.

## 9. Offene Fragen an den Auftraggeber

1. **Tempo des Trainings.** Voll nach 4 Tagen (regelmäßig), 13 (gelegentlich), 2 (eifrig): ist das richtig oder soll es Wochen dauern? Der Wert eines Murlocs wächst danach nur noch mit der Stufe (+1,2 je Stufe), das Spiel bleibt also nicht stehen. Hebel in Abschnitt 8.
2. **Stufen: 2 bis 9 Wochen bis Level 100.** Gelegentliche Spieler (2,5 Minuten am Tag) brauchen 61 Tage. Zu lang, zu kurz?
3. **Spezialisierung und Kampf.** Das Angebot nimmt die höchste Paarsumme: wer Spiele trainiert (Bot „eager“ und „trainer“), bekommt oft den **Orakel** (Intelligenz + Willenskraft), und der hat im Kampf **keinen Nutzen**, solange es keine Zauber gibt; der **Krieger** (+10 Stärke und Ausdauer) hilft im Kampf, wenn auch wenig (der Gegner folgt zu 80 % der Stärke, die Spezialisierung eingerechnet). Wird die Spezialisierung im Block C mit den Fähigkeiten gleichgezogen, oder soll das Angebot vom Kampf unabhängig gerechnet werden?
4. **Veranlagung im Kampf.** Weil der Gegner dem Murloc zu 80 % folgt, ändert eine hohe Veranlagung die Siegquote kaum (sie macht die Zahlen größer, aber der Gegner wächst mit). Gewollt? Alternative: der Gegner folgt nur dem **Training**, nicht der Veranlagung und der Spezialisierung (Veranlagung und Spezialisierung zählen dann voll, mit mehr Streuung zwischen den Murlocs).
5. **Freude.** Ein Spiel gibt +4 Freude für 15 bis 25 Energie; die Freude fällt eine Stufe je Minute. Im `four_days_of_good_care…`-Test musste der Spieler streicheln statt zu spielen, sonst fiel die Freude ab. Die Freude kommt jetzt fast nur aus Streicheln und Leckereien; das war im 20-Stunden-Test in Dokument 10 ein Prüfpunkt (Gegenmittel: Streicheln stärker oder Spiele +6 Freude).
6. **Champions.** Fliehen kostet nichts; wer einen Champion nicht will, geht. Soll Fliehen eine kleine Strafe haben (Energie −5)? Die Sterne und der Anteil (1 von 6, 42 % Siegquote, 40 Erfahrung) sind ein Vorschlag.
7. **Wache.** Name und Knopf bleiben „Block“ / „Guard“, grün wenn bereit; reicht das, oder soll die Wartezeit sichtbar sein (Zahl auf dem Knopf)? Ein Spieler, der auf eine wartende Wache tippt, verliert eine Runde (halber Schaden, kein Schlag); die Alternative „Knopf aus“ braucht eine kleine Änderung in `fight.rs`.
8. **Ein Spiel mit zu wenig Energie** wird mit dem Fehlerton und einem kurzen Hinweis („Zu müde!“, 1,8 s über dem Hauptbildschirm) abgelehnt; der Kampf-Knopf erscheint bei zu wenig Energie gar nicht erst, dort gibt es also keinen Hinweis. Und ein Murloc mit 15 bis 24 Energie darf ein Spiel für 24 spielen, bekommt aber entsprechend weniger (Abschnitt 6).
9. **Sieg als Pflege** (Abschnitt 7): ja oder nein?

## 10. Nicht geprüft, Grenzen

- **Nicht am Board und nicht im Simulator angesehen**: das Gefühl der Kampflänge (4 bis 9 Runden, 14 bis 30 Sekunden), der grüne Wache-Knopf, der Stern des Champions (nur kompiliert und durch die Tests des Bildschirms gelaufen), der Fehlerton bei zu wenig Energie.
- **Die Spielleistung ist angenommen**, nicht gemessen: 30 Treffer, 9 Fische, 5 Runden, 12 Takte. Spielt jemand besser oder schlechter, verschieben sich die Tage in Abschnitt 6 entsprechend.
- **Das Modell eines Spielers ist grob:** feste Besuche, feste Zeit je Handlung, kein Vergessen, Krieger-Wahl, „immer Angriff“ als Spielweise im Kampf. Es zeigt die Größenordnung, nicht den Tag.
- **Zufall und Rundung:** die Siegquote einer einzelnen Art auf einer einzelnen Stufe streut um ±20 Punkte; die Tests prüfen Mittel über Arten, Stufen und Veranlagungen (18, 20, 22).
- Keine Aussage über den Offline-Fall mit Aus-Zeiten über 14 Tage, über Heilung zwischen Kämpfen (der Murloc startet jeden Kampf voll) und über die Bildschirmzeit der Ergebnisanzeige.
- **Speicherformat unverändert** (damals Version 3, `FORMAT_VERSION` blieb; heute heißt das Layout Version 1): es gibt keine neuen Felder, die Gegner und die Wache werden nie gespeichert.

## 11. Nachlesen und Nachmessen

Alles in `crates/core/src/battle/` (Tests laufen mit `cargo test -p murlocgotchi-core`, die Tabellen mit `--ignored --nocapture`; im Release-Profil in Sekunden):

| Test | druckt |
|---|---|
| `balance_table` | Siegquote nach Stufe und Training, je Art, Veranlagung, Richtlinien der Wache (Abschnitt 4 und 5) |
| `explore_guard` | die Varianten von Gegenschlag und Wartezeit (Abschnitt 5) |
| `tune_profiles` | die Suche der Profile (Abschnitt 3) |
| `progression_table` | die Spielweisen über Tage (Abschnitt 6) |
| `source_table` | Verdienst je Energie und je Minute (Abschnitt 6) |

Die geprüften Bänder stehen in `balance.rs` (Kämpfe) und `economy.rs` (Tage und Stunden); wer eine Zahl in `values.rs` ändert, sieht dort, was er verschiebt.
