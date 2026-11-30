# Platzhalter-Assets und Dateiformate (Phase 1, Stand 2026-11-26)

Aufgabe 6 aus `docs/auftraege/phase-1-mvp.md`. Alles hier ist **selbst gezeichnet und selbst erzeugt** (Formen und Töne in Code), es liegt keine Datei aus einem Spiel zugrunde und der Generator liest keine Eingabedateien.

## Erzeugen
```
cargo run --release -p murlocgotchi-gen-assets -- assets/build
```
(unter Windows in WSL ausführen, siehe `docs/HARDWARE.md`). Ergebnis: 70 Dateien, 6,6 MB, dazu `manifest.txt` und PNG-Vorschauen in `preview/`. `assets/build/` steht in `.gitignore`, die erzeugten Dateien werden **nicht** eingecheckt; der Installer (Aufgabe 12) erzeugt oder verteilt sie. Der Generator ist deterministisch (zwei Läufe ergeben dieselben Bytes, getestet).

## Dateinamen: FAT 8.3
Die Firmware liest die SD-Karte mit `embedded-sdmmc`, das nur **kurze Namen** (8 Zeichen plus 3 Zeichen Endung) kennt. Deshalb sind alle Namen klein geschrieben, höchstens 8 Zeichen lang und höchstens eine Verzeichnisebene tief; ein Test prüft das für jede erzeugte Datei.

| Pfad | Inhalt | Bildgröße, Bilder |
|---|---|---|
| `bg/a<gebiet><d\|n>.mgi` | Hintergründe, 6 Gebiete (0–5, Reihenfolge `Area::ALL`) × Tag/Nacht, z. B. `a0d.mgi` | 466 × 466, 1, ohne Alpha, unkomprimiert (je 434 KB) |
| `spr/<b\|a><haut><anim>.mgi` | Murloc: Baby (`b`) oder erwachsen (`a`), Hautfarbe 0/1, Animation `idle` (6 Bilder), `eat` (6), `play` (6), `sleep` (4), `sad` (4), z. B. `b0idle.mgi` | 240 × 240 mit Alpha, RLE |
| `spr/b<haut>hatch.mgi` | Baby schlüpft (8 Bilder) | 240 × 240, RLE |
| `spr/egg.mgi`, `egg1.mgi`, `egg2.mgi` | Ei: wackelnd (4), ein Riss, zwei Risse | 240 × 240, RLE |
| `spr/poop.mgi` | Kot | 64 × 64, RLE |
| `spr/e<art><name>.mgi` | Gegner des Kampfes: Art 0 bis 4 (Keiler, Wolf, Kobold, Krabbe, Spinne), Animationen `idle` (4 Bilder), `attack` (4), `hurt` (3), `defeat` (4), z. B. `e0attack.mgi` | 160 × 160 mit Alpha, RLE, schauen nach links |
| `icons/<name>.mgi` | `nfood njoy nenergy nhygiene` (Bedürfnisse), `afeed aplay abath alight afight` (Aktionen; `aplay` ist ein Spiele-Controller, `afight` zwei gekreuzte Schwerter für den Kampf), `heart settings evolve`, `food0 food1 food2 candy` (Futter) | 48 × 48, RLE |
| `snd/<name>.mgs` | 16 Töne: `tap menu feed favorite candy play clean caress sleep wake hatch evolve sad hungry error startup` (`startup` ist die Startmelodie, ein weicher Glockenklang aus Sinus und Obertönen, die anderen sind Rechtecke), 25 bis 780 ms | 16 kHz, mono, 16 Bit |
| `font/default.mgf` | Zeichensatz 5 × 9, nur **Großbuchstaben**, Ziffern, ÄÖÜ und gängige Zeichen (ß als SS, Kleinbuchstaben als Großbuchstaben darstellen) | 58 Zeichen |

Die Bildrate für Animationen steht im Dateikopf (`idle` 6, `eat` 8, `play` 10, `sleep` 3, `sad` 4, `hatch` 8 Bilder pro Sekunde) als Vorgabe für den Spieler; die Firmware darf davon abweichen.

## Formate (`crates/assets-format`)
Alle drei Formate beginnen mit einer vierstelligen Kennung und einer Versionsnummer; **jeder Decoder prüft Größen und Offsets, bevor er liest**, und liefert bei beschädigten Dateien einen Fehler statt abzustürzen (getestet mit tausenden zufällig beschädigten Dateien). Die Decoder brauchen keinen Speicher vom Heap: sie leihen sich die Bytes und schreiben in Puffer des Aufrufers. Die genaue Byte-Beschreibung steht als Kommentar am Anfang von `image.rs`, `sound.rs` und `font.rs`.

- **Bild/Animation `.mgi`** (`MGIM`): Kopf mit Breite, Höhe, Bildzahl, fps, Alpha-Flag und Kodierung; danach eine **Offset-Tabelle** (jedes Bild einzeln anspringbar, damit die SD-Karte ein Bild nach dem anderen streamen kann); danach die Bilder. Kodierung **roh** (RGB565 big endian, ggf. dazu ein Alpha-Byte pro Pixel) oder **RLE** mit Transparenz: Befehle für transparente Läufe, undurchsichtige Einzelpixel, undurchsichtige gleichfarbige Läufe und halbtransparente Pixel (Farbe + Alpha). Decodiert wird in `u16`-Pixel plus `u8`-Alpha, genau die Form, die `hw-drivers::sprite` zeichnet
- **Ton `.mgs`** (`MGSN`): Abtastrate, Anzahl, danach 16-Bit-Samples; `read` liefert Stücke zum Streamen
- **Zeichensatz `.mgf`** (`MGFN`): eine Bitmap pro Zeichen, sortiert nach Unicode-Wert (binäre Suche); der Renderer skaliert

Mit **RLE** ist die Transparenz-Kodierung aus Phase 0 („Zielgröße ≈ 31 KB pro Frame“) erledigt: ein 240×240-Frame mit Alpha hat roh 172 KB, die Platzhalter-Frames liegen als RLE bei **8 bis 12 KB** (z. B. `b0idle.mgi` 47 KB für 6 Bilder, `a0play.mgi` 69 KB für 6, `b0hatch.mgi` 73 KB für 8; der Test `creature_frames_stay_under_the_streaming_budget` setzt die Grenze großzügig bei 45 KB pro Bild). Echte, detailreichere Kreaturen werden größer. **Die tatsächliche Größe und das Streaming mit 12 fps von der Karte sind auf dem Board noch nicht gemessen** (kommt mit Aufgabe 11).

## Was bewusst fehlt
- Die Töne sind **noch nicht in der Firmware abspielbar**: die Firmware spielt bisher nur Rechteck-Sequenzen aus `hw-drivers::tone`. Das Abspielen von `.mgs` (PCM über I2S) gehört zu Aufgabe 8 oder 11
- Ob die Platzhalter-Optik gefällt, ist reine Geschmackssache und wird nicht weiter poliert; echte Assets kommen über den Importer (Phase 1b)
