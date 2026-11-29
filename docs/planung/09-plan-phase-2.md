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
| A1 | **Datenmodell und Speicherformat v2:** 5 Attribute, Veranlagung 1 bis 5 je Attribut (beim Schlüpfen gewürfelt), Trainingspunkte; `FORMAT_VERSION` auf 2, Umstellung v1 → v2 für bestehende Spielstände (Veranlagung nachwürfeln, Training 0). **Ab hier ist die Meldung „Spielstand neuerer Version“ erstmals echt gefragt:** ältere Firmware trifft auf v2 | Host-Tests, Umstellungstest, einmal am Board (Spielstand von v1 laden) |
| A2 | **Abgeleitete Werte und Ausdauer passiv** (alle Bedürfnisse ≥ 60 und Schlaf) | Host-Tests |
| A3 | **Training:** vier Spiele als weitere Einträge der Spiele-Liste (Platz für 3, die Liste braucht dafür **Blättern** oder ein eigenes Trainingsmenü): Schlagsack (Stärke), Reaktionstest (Beweglichkeit), Runen-Memory (Intelligenz), Meditation (Willenskraft); jedes Spiel ein eigener Commit, Logik wie `ui::fishing` getrennt testbar | Host-Tests, Simulator-Szenario, Board |
| A4 | **Spezialisierung:** Stufe nach Murloc, angeboten mit der höchsten Paarsumme, bei Abstand unter 10 % wählbar, „Form behalten“; Anzeige der Attribute (Bildschirm, Sterne) | Host-Tests, Simulator |
| A5 | Attribut-Bildschirm und Anzeige der Veranlagung in Sternen | Simulator, Board |

Zurückgestellt: Würfe des nächsten Eis aus Pflege und Streak (braucht Enden und Abschied, Phase 3).

## Block B: Export und Umwandeln (Phase 1b)
| Schritt | Inhalt | Prüfung |
|---|---|---|
| B0 | **Klären mit dem Nutzer:** Pfad der WoW-Installation (für den MCP), Ort der `wow.export`-Ausgaben, welche Modelle es für Erwachsene, Spezialisierungen und Gegner gibt (offene Punkte in `04-client-check.md`) | Antworten |
| B1 | **Spike:** ein Baby-Murloc von `wow.export` bis auf die Karte: glTF in three.js laden, Frames offscreen rendern (fester Ausschnitt über alle Animationen, Fußanker), Encoder als WebAssembly, Datei per USB kopieren, im Spiel sehen | am Board |
| B2 | **Metadaten je Kreatur** (Ausschnitt, Fußanker, Mund-Position, Bildrate) in einer Begleitdatei statt Konstanten im Code: `layout::CREATURE_ANIM`, `CREATURE_BODY` und `food_flight` sind heute auf den Platzhalter-Murloc geeicht | Host-Tests gegen die Datei |
| B3 | **Slot-Zuordnung** über das Namensschema `<modell>_<skin>`, Zuordnung der Animationsnamen (Tabelle in `04-client-check.md`), Statusliste, Miniaturen | Browser-Test |
| B4 | **Icons** (PNG → `.mgi`), **Sounds** (OGG → 16 kHz mono → `.mgs`), **Hintergründe** (Kreis-Zuschnitt, Nachtvariante automatisch) | Browser-Test, Board |
| B5 | **Übertragung:** `usb-copy.js` nimmt Dateien aus dem Speicher (heute holt es sie per `fetch`) | Node-Test mit Ersatz-Board, Board |
| B6 | Accessoires (Zylinder, Stock) pro Material ein- und ausschalten, Hautfarben-Varianten | Browser-Test |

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
3. **B2** vor allem, was echte Kreaturen zeigt; **A3 bis A5** danach.
4. **C1 bis C4** auf Platzhaltern, sobald A2 fertig ist; **C5** nach B3.
5. Jedes Paket auf einem frischen Branch von `origin/main`, ein PR je Block, keine gestapelten PRs.

## Offene Fragen an den Auftraggeber
- Pfad der WoW-Installation und Ort der bisherigen `wow.export`-Ausgaben?
- Spiele-Liste: Blättern oder getrenntes Trainingsmenü?
- Kämpfe: Eintrag in der Spiele-Liste oder eigenes Symbol?
- Bestehende Spielstände (v1): Veranlagung einfach nachwürfeln, oder zurücksetzen?
