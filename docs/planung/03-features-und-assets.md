# Feature-Umfang & Asset-Import (Stand 2026-11-26)

Grundlage: das TamaPoke-„Game manual“ (README im Fork github.com/thevaan/TamaPoke). Pokémon-Spezifisches entfällt.

## Spielablauf
1. **Neues Spiel → Startgebiet wählen.** Das Gebiet bestimmt nur den **Hintergrund** (Tag/Nacht) und die Atmosphäre. Es gibt genau 6 Gebiete: Wald von Elwynn, Dun Morogh, Teldrassil, Durotar, Mulgore, Tirisfal (Skyborn aus WoW Forever ist bewusst ausgeschlossen). Das Gebiet lässt sich in den Einstellungen ändern
2. **Ei** → 3× antippen oder abwarten → Baby-Murloc schlüpft (Hautfarbe wird gewürfelt)
3. **Pflege:** Füttern, Spielen, Trainieren, Säubern, Streicheln, Schlafen
4. **Wachsen:** zeitbasiert (Level pro Stunde, wie bei TamaPoke); Entwicklung mit Pflege-Gate
5. **Kämpfen** gegen wilde Kreaturen aus einem **gebietsübergreifenden Pool**

## Attribute (die 5 klassischen WoW-Primärwerte)
| Attribut | Wirkung im Kampf | Training |
|---|---|---|
| **Stärke** | Nahkampfschaden | Schlagsack (Tippen auf Treffer) |
| **Beweglichkeit** | Kritische Treffer, Ausweichen, Zugreihenfolge | Reaktionstest (Ziel antippen, bevor es verschwindet) |
| **Ausdauer** | Lebenspunkte | Passiv durch gute Pflege (alle Bedürfnisse ≥ 60) und Schlaf |
| **Intelligenz** | Zauberschaden, Mana | Runen-Memory (Simon-Prinzip: Runenfolge nachtippen) |
| **Willenskraft** | Heilung, Mana-Regeneration, Widerstand | Meditation (Kreis halten bzw. Rhythmus-Tippen) |

- **Veranlagung** pro Attribut (1–5 Sterne, beim Schlüpfen gewürfelt, vergleichbar mit den IVs bei TamaPoke): erhöht den Grundwert und die Trainings-Obergrenze
- Gute Pflege und Streak verbessern die Würfe des nächsten Eis (Prinzip aus TamaPoke)
- Kampfwert = Basis + Level-Anteil + Veranlagung + Training (Formel analog TamaPoke)
- Abgeleitete Werte: LP, Mana, Krit-Chance, Ausweichen

## Entwicklung
Ei → Baby-Murloc → Murloc → **Spezialisierung** (beim Entwickeln angeboten; ab Spezialisierungslevel, wenn alle Bedürfnisse ≥ 40 sind):
| Spezialisierung | Schwerpunkt | Kampfstil | Fähigkeiten (Beispiele) |
|---|---|---|---|
| **Krieger** | Stärke + Ausdauer | robust, Schaden | Heldenhafter Stoß, Kampfschrei (Buff) |
| **Gezeitenjäger** | Beweglichkeit + Stärke | schnell, kritisch | Netz werfen (Gegner verlangsamt), Mehrfachschlag |
| **Orakel** | Intelligenz + Willenskraft | Zauber + Heilung | Frostblitz, Heilende Woge |

- Angeboten wird die Spezialisierung mit der höchsten Paarsumme. Liegen zwei innerhalb von 10 %, darf der Spieler wählen. „Form behalten“ ist möglich (wird beim nächsten Level erneut angeboten)
- Nach der Spezialisierung trainiert man weiter; die Paar-Attribute bekommen einen Bonus
- Baby- und Erwachsenen-Murloc gibt es mit mehreren Hautfarben (siehe `04-client-check.md`)

## Kämpfe (Phase 2)
- **Gegner-Pool für alle Gebiete**, gestaffelt nach Stufenbereichen, z. B.:
  - Stufe 1–10: Keiler, Wolf, Kobold, Krabbe, Spinne
  - Stufe 10–25: Worg, Gnoll, Raptor, Harpyie, Riesenspinne
  - Stufe 25+: Worgen, Oger, Basilisk, Trogg-Anführer …
- Gegner haben dieselben 5 Attribute (Profil je Kreaturentyp) und sind levelskaliert
- **Rare Spawns** (seltener Silberdrache-Gegner) mit höherer Belohnung
- Rundenbasiert: Angriff / 2 Spezialisierungs-Fähigkeiten / Verteidigen / Fliehen; vor der Spezialisierung nur Angriff + Verteidigen
- Ein Sieg bringt Trainingspunkte (zufälliges Attribut unterhalb der Obergrenze) und Bindung, kostet Energie
- Bestiarium mit besiegten Kreaturen
- Optional (Phase 3+): Beute (grüne/blaue Gegenstände als kleine Attribut-Boni)
- Phase 4: LAN-Kämpfe (Vorlage TamaPoke `link.cpp`)

## Übernehmen aus TamaPoke
| TamaPoke | Hier |
|---|---|
| FOOD/JOY/ENE/HYG, Drain, Kot, Slip-ups | gleich |
| Beeren/Bonbon, Lieblingsgeschmack | 3 Futtersorten + Leckerei, versteckte Lieblingsspeise |
| Ball-Minispiel | Minispiel „Fische fangen“ (Freude, kein Training) |
| Schlaf + automatischer Nachtschlaf (Display aus, 0–6 Uhr), Untergrenzen | **unbedingt übernehmen** |
| Offline-Fortschritt per RTC | gleich |
| Evolution per Button | gleich |
| Abschied/Weglaufen, Streak/Bindung/Medaillen | Phase 3 („Erfolge“) |
| PWR, Dimmen, Burn-in-Schutz, Einstellungen | gleich (DE + EN) |
| Web-Installer (Flash + SD per Web Serial) | gleich + Asset-Import |

## Entfällt
Team/Party/Box, Regionen-Starter, Pokédex, Arenen/Orden, Trainer, TMs, Mikrofon, Spielen im Browser.

## Asset-Import
**Client:** WoW Forever 1.16 (überarbeitetes Classic auf Retail-Basis), **CASC**. **wow.export funktioniert** (Details: `04-client-check.md`).

### Ablauf für den Nutzer
1. **wow.export** auf den Spielordner richten
2. Die in der Slot-Anleitung genannten Modelle suchen und als **glTF mit Animationen** exportieren; Texturen kommen als PNG mit. Icons als PNG, Sounds als OGG
3. Den Export-Ordner **komplett in den Importer ziehen**; der Importer ordnet die Dateien über das Namensschema `<modell>_<skin>` automatisch den Slots zu

### Importer (Web-App, lokal im Browser, zusammen mit dem Firmware-Installer)
- Lädt glTF mit three.js (Standard-Loader, Machbarkeit bewiesen in `tools/render-poc/`)
- Rendert die Animationen offscreen; **ein fester Bildausschnitt pro Kreatur** (Bounding-Box über alle Frames, Fußanker); Mapping der Animationsnamen auf Aktionen (Tabelle in `04-client-check.md`)
- Accessoire-Meshes pro Material ein- und ausschaltbar
- Hautfarben-Varianten pro Modell
- Hintergründe: eigener Screenshot oder Ladebildschirm-Textur, Kreis-Zuschnitt, Nachtvariante automatisch
- Icons (PNG → RGB565), Sounds (OGG → 16 kHz mono)
- Slot-Übersicht mit Status und Vorschau; Übertragung per Web Serial (PUT) oder als ZIP
- Fehlende Slots behalten die eigenen Platzhalter, das Spiel läuft immer

## Priorisierung
- **Phase 0:** Hardware-Spike in Rust
- **Phase 1 (MVP):** Gebietswahl, Ei, Bedürfnisse, Füttern/Spielen/Säubern/Streicheln/Schlafen, Wachstum, Speichern, Einstellungen, Platzhalter, Desktop-Simulator, Installer
- **Phase 1b:** Asset-Format + Importer (zuerst Hintergründe/Icons/Sounds, danach glTF-Rendering)
- **Phase 2:** 5 Attribute + Veranlagung, Trainingsspiele, Spezialisierungen, PvE-Kämpfe mit globalem Pool, Rare Spawns, Bestiarium
- **Phase 3:** Enden, Erfolge, Streak/Bindung, eventuell Beute
- **Phase 4:** LAN-Kämpfe
