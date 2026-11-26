# Client-Check WoW Forever 1.16 – Ergebnisse (Stand 2026-11-26)

| Punkt | Ergebnis |
|---|---|
| Speicherformat | **CASC** bestätigt (Ordner `Data/` mit `data.000…` und `.build.info`) |
| wow.export | **funktioniert** mit der lokalen Installation (getestet mit v0.2.21) |
| Modelle | **Baby-Murloc** und **normaler Murloc** vorhanden, jeweils mit **mehreren Hautfarben** |
| Startgebiete | Skyborn existiert zusätzlich, ist aber **bewusst ausgeschlossen**. Es gelten nur die 6 Classic-Gebiete |

## Entscheidungen
- Der Importer nimmt **glTF von wow.export** als Eingabe. Es gibt kein eigenes M2/BLP-Parsing
- Hautfarben als zusätzliche Variation: beim Schlüpfen gewürfelt (eine seltene Farbe ersetzt die Shinys) oder als Kennfarbe je Spezialisierung

## Exportstruktur (Beispiel blauer Baby-Murloc)
Ordner `creature/murloc/`, insgesamt ca. 2,4 MB:
- `babymurloc_murlocbabyblue.gltf` (JSON) + `babymurloc_murlocbabyblue.bin` (Geometrie)
- `babymurloc_murlocbabyblue_anim<ID>-<Variante>.bin`: eine Datei pro Animation
- Texturen als PNG: `murlocbabyblue.png` (Haut), `tophat.png` (Accessoire)
- Dateinamensschema `<modell>_<skin>` → automatische Slot-Zuordnung möglich
- glTF-Inhalt: 4 Meshes, 2 Materialien, 1 Skin mit 61 Joints, 26 Animationen

### Animationen (aus dem glTF ausgelesen, Namen von wow.export: `"<Name> (ID <n> variation <v>)"`)
| Name (ID) | Dauer | Nutzung im Spiel |
|---|---|---|
| Stand (0, Var. 0–3) | 1,33 / 2,67 / 3,60 / 1,33 s | Idle, Varianten zufällig abwechseln |
| Walk (4) | 0,53 s | Herumlaufen (läuft auf der Stelle, gut) |
| Run (5) | 0,53 s | Minispiel, Flucht |
| Death (1) | 3,87 s | K.o. im Kampf |
| CombatWound (9) | 1,00 s | Treffer erhalten |
| Stun (14) | 2,00 s | Betäubt, schmutzig, krank |
| AttackUnarmed (16, Var. 0–1) | 1,33 / 1,00 s | Angriff |
| SpellCast (32) | 1,00 s | Zaubern (Orakel), Fähigkeiten |
| SwimIdle (41) / Swim (42) | 1,67 s | Bad, Säubern |
| EmoteDance (69, Var. 0–1) | 0,97 s | Freude, Spielen, Level-up |
| Drown (131) / Drowned (132) | 3,17 / 3,33 s | eventuell „Weglaufen“-Ende oder Bad-Gag |
| Cower (225) | 1,00 s | Angst, traurig, vernachlässigt |
| PetBattleStand/-Run/-Death/-Attack/-Wound/-SpellCast/-ReadySpell (742–754) | wie oben | Kampf-Varianten der Haustierkämpfe; PetBattleReadySpell eignet sich als Kampf-Idle |

Fehlt beim Baby: Essen, Schlafen, Sitzen → eigene Effekte (Krümel, „Zzz“) über Stand bzw. Stun legen; beim erwachsenen Murloc nach EmoteEat, EmoteSleep, SitGround suchen.

## Render-Machbarkeitstest (`tools/render-poc/`)
- three.js lädt den wow.export-glTF ohne Anpassung; headless in Chromium (SwiftShader) gerendert
- Orthografische Kamera in 3/4-Ansicht, transparenter Hintergrund, 240×240, 12 fps
- Ergebnis: 12 Animationen = 208 Frames; roh (RGB565) 24 MB, mit einfacher Transparenz-RLE **ca. 6,4 MB (≈ 31 KB pro Frame)** → passt problemlos auf die SD-Karte
- Bild auf dem runden 466er-Display wirkt gut (Sprite ca. 300 px hoch)

### Erkenntnisse für den Importer
1. **Bildausschnitt pro Kreatur fest, nicht pro Animation:** Angriff (Sprung) und Death verlassen den Ausschnitt, der aus der Stand-Pose berechnet wurde. Lösung: Bounding-Box über alle Frames aller Animationen bilden, Figur an den Füßen verankern (wie TamaPoke)
2. **Accessoires sind eigene Meshes** (hier Zylinder und Stock, Material `tophat`) → im Importer pro Mesh oder Material ein- und ausschaltbar
3. **Wurzelbewegung:** Walk und Run laufen auf der Stelle, Bewegung über den Bildschirm übernimmt die Firmware
4. Licht: Hemisphere + gerichtetes Licht von vorne oben reicht, die Textur trägt die Optik
5. Alpha-Test 0,5 für die Flossen-Texturen ist nötig

## Noch offen (Phase 1b, nicht blockierend)
- [ ] Erwachsener Murloc: Animationsliste (Eat, Sleep, SitGround, BattleRoar)
- [ ] Gibt es Krieger-, Orakel- und Gezeitenjäger-Modelle oder nur Skins?
- [ ] Gegnermodelle stichprobenartig: Keiler, Wolf, Spinne, Kobold, Worgen, Raptor, Gnoll
- [ ] Icons (`interface/icons`) und Murloc-Sounds als PNG bzw. OGG
- [ ] Hintergründe: Ladebildschirme der 6 Gebiete oder Screenshots
