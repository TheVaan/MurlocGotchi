# Plan Phase 2 und 1b (Stand 2026-11-29)

Besprochen am 2026-11-29 nach dem Merge von PR #21. Grundlage ist `03-features-und-assets.md` (Attribute, Entwicklung, Kämpfe, Importer); dieses Dokument legt Reihenfolge, Zuschnitt und Entscheidungen fest und ersetzt dort, wo es abweicht (siehe „Entscheidungen“).

## Ausgangslage
- **Gebaut (Phase 1):** Pflege, Wachstum Baby → Murloc, Speichern, Minispiel „Fische fangen“ (Liste der Spiele hinter dem Controller), Akkuanzeige, Installer mit Kopieren per USB, Platzhalter-Assets.
- **Nicht vorhanden:** Attribute, Veranlagung, Training, Spezialisierungen, Kämpfe (`crates/core` kennt nichts davon); Umwandeln echter WoW-Modelle (nur der Machbarkeitstest `tools/render-poc/`).
- **Der WoW-MCP findet auf diesem Rechner keine Installation** (`WOW_INSTALL_PATH` fehlt). Zum Erkunden von Modellen, Animationen und Kreaturen-IDs wäre er nützlich; der Export selbst läuft weiter über `wow.export` beim Nutzer.

## Entscheidungen
1. **Reihenfolge:** Spiellogik (Block A) und ein kleiner Export-Spike (Block B) laufen **parallel**, Kämpfe (Block C) danach. Block A braucht keine echte Grafik, Block B hat das größte technische Risiko.
2. **Umwandler als Web-Importer** auf der Installer-Seite (wie geplant). Der Nutzer exportiert die Modelle **selbst mit `wow.export`** (glTF, Texturen als PNG, Sounds als OGG) und zieht den Ordner in die Seite. Das Rendern der Frames im Browser (three.js, offscreen) bleibt Pflicht; **entfällt:** die bedienbare Vorschau (Drehen, Abspielen). **Bleibt:** eine statische Miniatur je Slot (ein Idle-Bild) und eine Statusliste, damit ein falscher Bildausschnitt vor dem Kopieren auffällt.
3. **Gleiches Dateiformat in Rust und JS:** Der Encoder (RLE, RGB565, Töne) kommt nicht ein zweites Mal in JavaScript, sondern `crates/assets-format` wird nach **WebAssembly** gebaut und von der Seite benutzt. So bleiben die vorhandenen Tests maßgeblich.
4. **Erste Kampfversion schlank:** eine Gegnerstufe (1 bis 10), Angriff und Verteidigen, Sieg gibt Trainingspunkt und Bindung und kostet Energie. Fähigkeiten, Rare Spawns, Bestiarium und höhere Stufen folgen als eigene Pakete.
5. **Übertragung nur per USB** (Entscheidung vom 2026-11-29): Der Importer legt die fertigen Dateien im Speicher ab und schickt sie über das vorhandene Kopierverfahren (`usb-copy.js`), kein ZIP.
6. **Recht:** Alles Blizzard-Material bleibt lokal. Der Importer läuft im Browser des Nutzers, nichts wird hochgeladen, nichts landet im Repo (`input/`, `exports/` und `installer/dist/` sind ignoriert). Im Repo bleiben nur die eigenen Platzhalter.
7. **Werte werden nicht erfunden:** Formeln für abgeleitete Werte, Kampfschaden, Veranlagung und Training stehen in TamaPoke (`pet.cpp`); erst lesen und zitieren, dann eine Tabelle vorlegen und abnehmen lassen, wie in Phase 1 (Dokument 05).

## Block A: Attribute und Entwicklung (Phase 2a, `crates/core`, `crates/ui`)
| Schritt | Inhalt | Prüfung |
|---|---|---|
| A0 | **Spielwerte-Tabelle** `10-spielwerte-phase-2.md`: Attribute, Veranlagung, abgeleitete Werte (LP, Mana, Krit, Ausweichen), Training, Spezialisierung, aus TamaPoke belegt; vom Auftraggeber abnehmen lassen | Abnahme |
| A1 | **Erfahrung und Level:** neues Feld `xp`, Level aus Erfahrung (100 je Level), Zeit gibt 1 Punkt je 15 Minuten; Baby → Murloc ab Level 5 | Host-Tests, 20-Stunden-Durchlauf im Simulator |
| A1b | **Datenmodell und Speicherformat v2:** 5 Attribute, Veranlagung (IV 8 bis 31, beim Schlüpfen gewürfelt), Training, `xp`; `FORMAT_VERSION` auf 2, **keine Umstellung von v1** (es gibt keine Spielstände; ein v1-Eintrag wird nicht gelesen, das Gerät startet neu). **Stand 2026-11-30:** Die Nummern 2 bis 4 sind zurückgenommen, das Layout heißt wieder **Version 1** und es gibt keinen Migrationscode (`06-speicherformat.md`, „Stand der Version“); ein Gerät mit dem alten Stand zeigt die Meldung, bis er gelöscht ist. **Ab hier ist die Meldung „Spielstand neuerer Version“ erstmals echt gefragt:** ältere Firmware trifft auf v2 | Host-Tests, einmal am Board (neue Firmware gegen den Stand v1 im Flash) |
| A2 | **Abgeleitete Werte und Ausdauer passiv** (alle Bedürfnisse ≥ 60 und Schlaf) | Host-Tests |
| A3 | **Training:** vier Spiele in der Liste hinter dem Controller: Schlagsack (Stärke), **„Fische fangen“ wird das Beweglichkeitstraining** (kleinere Freude-Werte, ersetzt den Reaktionstest von TamaPoke), Runen-Memory (Intelligenz), Meditation (Willenskraft); die Liste bekommt dafür niedrigere Zeilen (Platz für 4 Spiele und „Zurück“), ab dem fünften Spiel wird geblättert; jedes Spiel ein eigener Commit, Logik wie `ui::fishing` getrennt testbar | Host-Tests, Simulator-Szenario, Board |
| A4 | **Fehlende Animationen und Zustände** der Kreaturen: Zuordnung der vorhandenen Clips, neue Slots (Essen, Schlafen, Krank, Schlüpfen, Kampf), Overlays, Hautfarben-Rückfall, Export des Erwachsenen; Einzelheiten unten | Importer-Prüfung, Simulator, Board |
| A5 | **Spezialisierung ab Level 10:** angeboten mit der höchsten Paarsumme, bei Abstand unter 10 % wählbar, „Form behalten“ | Host-Tests, Simulator |
| A6 | Attribut-Bildschirm: je Attribut der Wert und **Training x / Limit** (statt Sterne) | Simulator, Board |

Zurückgestellt: Würfe des nächsten Eis aus Pflege und Streak (braucht Enden und Abschied, Phase 3).

### A4 im Einzelnen: fehlende Animationen und Zustände

Anlass: Das Baby-Modell hat nur 26 Clips und davon keinen für Essen, Schlafen, Sitzen oder Brüllen; der Importer füllt bisher nur `idle`, `play` und `sad` (Stand der Untersuchung: 2026-11-29, ein Kontaktbogen aller 26 Clips wurde gerendert und angesehen). Beschlossen mit dem Auftraggeber am 2026-11-29: **offene Augen beim Schlafen sind vorerst in Ordnung**; **Hautfarbe 1 fällt auf Hautfarbe 0 zurück**, solange es keine eigenen Bilder dafür gibt (halbiert Kopierzeit und Speicher).

**Zuordnung (Baby-Murloc, aus dem Kontaktbogen):**
| Zustand | Clip | Bewertung |
|---|---|---|
| Leerlauf, Kampf-Leerlauf | Stand v0 (Varianten v1 bis v3 selten: Umsehen, Kratzen) | gut |
| Spielen, Freude, Sieg | EmoteDance | gut |
| Traurig, hungrig, vernachlässigt | Cower (fast statisch) | gut |
| Essen | Stand v3 (Mund öffnet sich, Kopf senkt sich) plus Futterflug der Oberfläche | brauchbar |
| Baden | SwimIdle (aufrecht) plus Blasen; Swim ist waagerecht und taugt nicht | brauchbar |
| **Schlafen** | **letztes Bild von Death** (liegt flach auf der Seite) oder Stun eingefroren (Kopf hängt), plus Zzz; Augen bleiben offen | brauchbar |
| Krank, benommen, betäubt | Stun plus Grünstich und Sterne | brauchbar |
| Schlüpfen | kein Clip: Stand, hochskaliert (0 bis 1,1), mit Schalenteilen | brauchbar, selbst gebaut |
| Entwicklung | EmoteDance plus weißer Blitz | brauchbar |
| Schlagsack | AttackUnarmed v1 (Hieb) | gut |
| Runen-Memory | SpellCast | brauchbar |
| Fische fangen, Reaktion | Walk oder Stand v2 | brauchbar |
| Meditation | nichts Passendes (Stand plus Leuchten) | schlecht, siehe offene Frage |
| Kampf: Angriff, Treffer, Zaubern | AttackUnarmed v0 und v1, CombatWound, SpellCast | gut |
| Kampf: Verteidigen | Cower als Schutzhaltung plus Schildsymbol | brauchbar |
| Kampf: K.o. | Death, letztes Bild gehalten | gut |
Nicht verwenden: die `PetBattle*`-Clips (sehen aus wie Kopien der Basis-Clips; die `.bin`-Größen sind gleich), Drown, Drowned, Run. Das Drehen des ganzen Modells ins Liegen sieht verdreht aus und ist keine Lösung.

**Schritte (je ein Commit, Reihenfolge wie angegeben):**
| Schritt | Inhalt | Prüfung |
|---|---|---|
| A4.1 | [Teilweise erledigt (2026-11-29): die stehenden Animationen teilen sich einen Ausschnitt, ein liegendes Tier behält die Skala und ruht auf derselben Bodenzeile (`importer.js`). Offen: die Metadaten je Kreatur (Fußanker, Mund, Maße) als Begleitdatei, zusammen mit B2.] **Zuschnitt je Slot mit gemeinsamer Skala und Fußanker**, als Metadaten je Kreatur (zusammen mit B2). Gemessen: ein gemeinsamer Zuschnitt über alle Clips schrumpft die Figur im Leerlauf auf etwa 65 bis 75 % (117 auf 75 Pixel je Einheit) | Importer-Prüfung, Simulator |
| A4.2 | [Erledigt (2026-11-29), anders als zuerst geplant (Beschluss des Auftraggebers: alle Farben nutzen, fehlende Farben fallen auf vorhandene zurück): bis zu 8 Hautfarben (`SKIN_COUNT`; seit 2026-11-30 genau 6, die Retail-Skins), das Gerät schlüpft nur Farben, die auf der Karte liegen, und zeichnet bei fehlender Farbe eine vorhandene; für den Erwachsenen gilt `GROWN_UP_FALLBACK` (rosa wird lila; seit der Retail-Umstellung 2026-11-30, vorher wurden rosa und lila grau). Offen: erst Leerlauf vorladen, den Rest bei Bedarf.] **Hautfarben-Rückfall und Vorladen:** die Firmware nimmt die Bilder der Hautfarbe 0, wenn die der Hautfarbe 1 fehlen; der Importer schreibt standardmäßig nur einen Satz; beim Start erst Leerlauf laden, den Rest bei Bedarf | Host-Tests, Board |
| A4.3 | [Teilweise erledigt (2026-11-29): `eat`, `sleep` und `hatch` für Baby und Erwachsenen (Schlüpfen nur Baby), die Slot-Arten `lying` und `grow` im Importer. Erledigt am 2026-11-30 (Branch `feat/importer-poses`): `stun` (Pose `Sick`, immer importiert), `evolve` (nur Erwachsener), die Optionen Zeitverdichtung und Rückwärts; Ping-Pong und `pingpong` in der Metadatei bleiben offen.] **Neue Slots im Importer:** `eat` (Stand v3), `sleep` (Death-Endbild, 1 bis 2 Bilder), `sick` (Stun), `hatch` (Stand skaliert), `evolve` (EmoteDance plus Blitz); Optionen je Slot: Haltebild (letztes Bild bleibt), Zeitverdichtung (zum Beispiel 10 Bilder statt 3,9 s), Rückwärts; dazu die Pose `Sick` in `ui` | Importer-Prüfung, Simulator |
| A4.4 | **Overlays und Tönen in der Oberfläche:** Zzz, Sterne, Krümel, Blasen, Schild als eigene Zeichnung über dem Murloc; Grünstich für „krank“; optional Hin-und-her-Abspielen (Ping-Pong) für den Leerlauf, das halbiert dessen Speicher | Host-Tests, Simulator, Board |
| A4.5 | **Kampf-Slots** `attack`, `hurt`, `defend`, `cast`, `defeat` (Death verdichtet, letztes Bild gehalten) und `stun` aus den Baby-Clips; Slot-Namen und Posen als Typen in `ui`, bis Block C Platzhalter | Host-Tests |
| A4.6 | **Trainings-Slots:** Schlagsack, Runen-Memory, Fische (siehe Tabelle) und die Meditation (vorerst Stand plus Leuchten) | Simulator |
| A4.7 | **Export des erwachsenen Murlocs** (am 2026-11-29 erledigt, siehe „Stand der Exporte“) und Neuzuordnung der Slots für den Erwachsenen | Importer-Prüfung, Board |
| A4.8 | **Ein Gegnermodell als Stichprobe** (zum Beispiel Wolf oder Keiler): welche der Clips Schlafen, Liegen, Essen, Angriff, Treffer gibt es? Danach eine Slot-Vorlage für Gegner | Importer-Prüfung |

**Bilder und Größe:** Ein Bild kostet rund 19 KB, das Kopieren läuft mit etwa 42 KB/s (0,45 s je Bild). Richtwerte je Slot: idle 4 bis 6 Bilder bei 5/s (mit Ping-Pong), eat 6 bei 6/s, play 8 bis 10 bei 10/s, sleep 1 bis 2, sad 2 bis 4 bei 4/s, hatch 8 bei 8/s, attack 8 bei 10/s, hurt 5 bei 10/s, defend 1 bis 2, cast 6 bei 8/s, defeat 10 bei 5/s. Das sind rund 34 Bilder (650 KB, etwa 15 s) für einen Baby-Satz, etwa 30 Bilder für einen Erwachsenen-Kampfsatz und etwa 26 für einen Gegner (6 Gegner: etwa 72 s). Gegner dürfen kleiner sein (160 × 160 braucht 44 % der Fläche), das hängt vom Kampfbild ab (Block C).

**Welche Clips der Nutzer beim Erwachsenen (und beim Gegner) suchen soll** (Quelle der Nummern: wowdev.wiki, M2/AnimationList; bestätigt sind nur Stand 0, Death 1, Stun 14 und Cower 225, **ob das Modell die anderen wirklich hat, ist ungeprüft**): EmoteEat 61, EmoteSleep 71, SleepDown 99, Sleep 100, SleepUp 101, SitGroundDown 96, SitGround 97, SitGroundUp 98, KneelStart 114, KneelLoop 115, KneelEnd 116, EmoteRoar 74, BattleRoar 55, Dead 6 (Liegeschleife nach Death), ShieldBlock 24, ParryUnarmed 20, Dodge 30, CombatCritical 10, ReadySpellDirected 51, SpellCastDirected 53, EmoteCry 77, EmoteLaugh 70. Ein zweiter Export des Baby-Murlocs bringt nichts, er enthält schon alle 26 Clips.

**Stand der Exporte (2026-11-29, `C:/Users/Janva/wow.export/creature/`, 12 Modelle, alle Clip-Namen aus den glTF-Dateien gelesen):**
- `murloc/babymurloc_murlocbaby<Farbe>`: **6 Farben** (blue, green, orange, pink, purple, white), jeweils dieselben 26 Clips wie oben.
- **Stand der ersten Untersuchung; seit 2026-11-30 ist Retail die Quelle** (Baby unverändert, Erwachsener `creature/murloc2/murloc2_<skin>` mit `blue`, `green`, `orange`, `purple`, `darkpurple`, `white` als die sechs genutzten Skins, siehe `docs/INSTALLATION.md`): `murloc/murloc_sahauginskin<Farbe>`: der **Erwachsene in 5 Farben** (Grundfarbe, blue, gray, orange, white), 32 Clips: Stand, ReadyUnarmed, Walk, Run, Sprint, Cower, Death, AttackUnarmed (2 Varianten), Attack1H/2H, AttackThrown, CombatCritical, CombatWound, StandWound, SpellCast, Special1H/2H/Unarmed, Stun, Swim, SwimIdle, HandsClosed, Hold/Load/ReadyThrown, Drown, Drowned. **Kein EmoteDance, kein Essen, Schlafen, Sitzen, Knien, Brüllen.**
- `murlocblueblack/murlocblueblack_3987167`: ein dunkles Murloc-Modell mit leuchtend blauen Zeichnungen, **51 Clips**, darunter mehrere Angriffe, EmoteDance, EmoteFlex, Jump, ChannelCast, ReadySpell, CustomSpell01 bis 04, Mount. Wofür es im Spiel taugt (zum Beispiel als Variante für eine Spezialisierung), ist noch nicht entschieden; ein Teil seiner Clips (Jump, Mount) vergrößert den Bildausschnitt stark.
- **Keines der 12 Modelle enthält SitGround, Sleep, EmoteEat, Kneel oder Roar.** Ein Murloc-Modell hat diese Clips also nicht (NPC-Modelle enthalten nur, was sie brauchen); ein weiterer Export desselben Modells ändert daran nichts. Folge: die Meditation bleibt **Stand plus Leuchten** (kein Export von SitGround nötig).

**Zuordnung für den Erwachsenen** (aus dem Kontaktbogen): Leerlauf = Stand (kaum bewegt); Spielen/Freude = SpecialUnarmed (ein Sprung; EmoteDance fehlt); Traurig/Krank = Stun (gebeugt, statisch), **nicht** Cower (beim Erwachsenen ein hastiges Laufen); Schlafen und K.o. = letztes Bild von Death (liegt); Treffer = CombatWound oder StandWound; Angriff = AttackUnarmed, Attack1H, CombatCritical; Zaubern = SpellCast; Kampf-Leerlauf = ReadyUnarmed.

**Auch mit mehr Exporten offen:** geschlossene Augen (sie sind in die Textur gemalt; wäre ein eigenes Teilprojekt mit Texturbearbeitung), Kauen beim Baby, Sitzen und Meditieren beim Baby, Verteidigen beim Baby, und ob jeder Gegner einen Liege- und Sterbe-Clip hat.

## Block B: Export und Umwandeln (Phase 1b)
| Schritt | Inhalt | Prüfung |
|---|---|---|
| B0 | **Klären mit dem Nutzer:** Pfad der WoW-Installation (für den MCP), Ort der `wow.export`-Ausgaben, welche Modelle es für Erwachsene, Spezialisierungen und Gegner gibt (offene Punkte in `04-client-check.md`) | Antworten |
| B1 | [Erledigt (2026-11-29).] **Spike:** der Baby-Murloc von `wow.export` (liegt bereits unter `C:\Users\Janva\wow.export\creature\murloc\`, außerhalb des Repos) bis auf die Karte: glTF in three.js laden, Frames offscreen rendern (fester Ausschnitt über alle Animationen, Fußanker), Encoder als WebAssembly, Datei per USB kopieren, im Spiel sehen | am Board |
| B2 | **Metadaten je Kreatur** (Ausschnitt, Fußanker, Mund-Position, Bildrate) in einer Begleitdatei statt Konstanten im Code: `layout::CREATURE_ANIM`, `CREATURE_BODY` und `food_flight` sind heute auf den Platzhalter-Murloc geeicht | Host-Tests gegen die Datei |
| B3 | [Teilweise erledigt: Zuordnung über das Namensschema (`describeModel`, feste Farbnummern `COLORS`), Animationstabelle je Stufe (`SLOTS_BY_STAGE`), Auswahl der Farben und Miniaturen in der Seite. Offen: Modelle anderer Familien (Gegner; `murlocblueblack` gehört nicht zu Retail und wird ignoriert).] **Slot-Zuordnung** über das Namensschema `<modell>_<skin>`, Zuordnung der Animationsnamen (Tabelle in `04-client-check.md`), Statusliste, Miniaturen | Browser-Test |
| B4 | **Icons** (PNG → `.mgi`), **Sounds** (OGG → 16 kHz mono → `.mgs`), **Hintergründe** (Kreis-Zuschnitt, Nachtvariante automatisch) | Browser-Test, Board |
| B5 | [Erledigt mit B1 (der Importer kopiert die Dateien aus dem Speicher per `copyFiles`).] **Übertragung:** `usb-copy.js` nimmt Dateien aus dem Speicher (heute holt es sie per `fetch`) | Node-Test mit Ersatz-Board, Board |
| B6 | [Teilweise erledigt: Zubehör ist standardmäßig aus (Option in der Seite), Hautfarben-Varianten laufen über die Farbauswahl (A4.2). Offen: Zubehör pro Material einzeln schalten.] Accessoires (Zylinder, Stock) pro Material ein- und ausschalten, Hautfarben-Varianten | Browser-Test |
| B7 | **Schrift aus einer TrueType-Datei** (zum Beispiel `FRIZQT__.TTF` aus WoW, die Datei bleibt außerhalb des Repositorys): (a) neues Schriftformat `.mgf` Version 2 mit unterschiedlich breiten Zeichen und Graustufen in `assets-format`; (b) der Importer lädt die Schrift im Browser (`FontFace`), zeichnet die gebrauchten Zeichen (Latein mit Umlauten und ß) in vier festen Größen und kodiert sie mit dem WebAssembly-Encoder; (c) Firmware und Oberfläche: die Schrift von der Karte laden und zeichnen, die Textstellen (heute `draw_label` und `draw_text` mit Skalierung 2 bis 10) auf Schriftgrößen umstellen, Zeilen und Knöpfe auf dem runden Bild neu prüfen; **ohne Schriftdatei bleibt die eingebaute Schrift (nur Großbuchstaben)**. Rund 400 bis 500 KB und etwa 10 s Kopieren; jeder Teil ein eigener Commit | Host-Tests (Format, Schriftzeichnen, Layout im Kreis), Importer-Prüfung, Board |

**Risiken von Block B:** (a) Echte Sprites sind größer (rund 6,4 MB je Kreatur, 31 KB je Bild): das **Vorladen beim Start** (heute alle Animationen, 1 MB) muss auf „Idle zuerst, Rest bei Bedarf“ umgestellt werden; (b) Kopierzeit wächst (heute 160 s für 70 Dateien, 1 MB): Messen und gegebenenfalls das USB-Protokoll beschleunigen; (c) WebGL im Browser verhält sich je nach Rechner anders als die headless-Chromium-Probe; (d) der Importer ist ein eigenes Teilprojekt mit eigenen Tests.

## Block C: Kämpfe (Phase 2b, schlank), nach Block A
| Schritt | Inhalt |
|---|---|
| C1 | Gegner-Pool Stufe 1 bis 10 als Tabelle in `core` (Keiler, Wolf, Kobold, Krabbe, Spinne), Attributprofil je Typ, levelskaliert |
| C2 | Kampfsystem in `core`: rundenbasiert, Angriff und Verteidigen, Zugreihenfolge nach Beweglichkeit, Krit und Ausweichen, deterministisch mit `Rng`; **Balancing als Test**: tausende simulierte Kämpfe je Stufe und Veranlagung müssen eine Siegquote in einem Zielband liefern |
| C3 | Bildschirm `Scene::Battle`, Zugang (offen: Eintrag in der Spiele-Liste oder eigenes Symbol) |
| C4 | Ergebnisse: Sieg → Trainingspunkt (zufälliges Attribut unter der Obergrenze), Bindung, Energie sinkt; Niederlage mildert Folgen (kein Tod) |
| C5 | Gegner-Sprites (mit dem Importer aus Block B, bis dahin Platzhalter-Formen) |

Danach, je ein Paket: Fähigkeiten der Spezialisierungen, Rare Spawns, Bestiarium, Stufen 10 bis 25.

## Reihenfolge und Abhängigkeiten
1. **A0** und **B0** zuerst (Abnahme und Klärung, nichts davon blockiert das andere).
2. **A1 bis A2** und **B1** laufen parallel (verschiedene Verzeichnisse: `crates/core` gegen `installer/` und `tools/`).
3. **B2** (und damit der Rest von **A4.1**) vor allem, was echte Kreaturen zeigt; **B7** (Schrift) danach, unabhängig von A und C; **A3** darf davor, **A5 bis A6** danach; der Export des Erwachsenen (A4.7) läuft parallel, sobald der Nutzer Zeit hat.
4. **C1 bis C4** auf Platzhaltern, sobald A2 fertig ist; **C5** nach B3.
5. Jedes Paket auf einem frischen Branch von `origin/main`, ein PR je Block, keine gestapelten PRs.

## Offene Fragen an den Auftraggeber
- Spielwerte: **abgenommen** am 2026-11-29 (`10-spielwerte-phase-2.md`, einschließlich E8 bis E10).
- Kämpfe: Eintrag in der Spiele-Liste oder eigenes Symbol? (erst mit Block C)
- ~~Meditation: Sitzen oder Stand mit Leuchten?~~ Beantwortet durch die Exporte: keines der Murloc-Modelle hat SitGround, also Stand mit Leuchten.
- ~~Hautfarben: 2 oder alle?~~ Beantwortet: alle nutzen; wer nicht alle installiert, fällt auf die vorhandenen zurück (umgesetzt in A4.2).
- Kampfbild: wie groß sind die Kreaturen (zwei Sprites nebeneinander), dürfen Gegner 160 × 160 sein? Welche Gegnertypen zuerst? (erst mit Block C)
- Aufgabe für den Nutzer: später einen Gegner (zum Beispiel Wolf oder Keiler) mit wow.export exportieren (A4.8); der Erwachsene ist erledigt

Beantwortet am 2026-11-29 (A4): offene Augen beim Schlafen sind in Ordnung, Hautfarbe 1 fällt auf 0 zurück. Beantwortet: Pfade (WoW `G:\World of Warcraft\`, `wow.export` in `G:\wow.export\`, Exporte in `C:\Users\Janva\wow.export\`); keine Umstellung alter Spielstände (gilt endgültig, seit 2026-11-30 mit Version 1 als einziger Version); Fische fangen wird Beweglichkeitstraining.
