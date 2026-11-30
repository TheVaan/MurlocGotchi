# Installation: Firmware flashen und SD-Karte einrichten

Für Spieler (Web-Installer) und für Entwickler (Installer selbst bauen). Hintergrund und Messwerte stehen in `docs/HARDWARE.md`.

## Für Spieler: mit dem Web-Installer

Die Installer-Seite (`installer/index.html`, Deutsch und Englisch mit Umschalter oben rechts) macht zwei Dinge:

1. **Firmware auf das Board spielen.** Chrome oder Edge am Computer, Board per USB-C (Datenkabel), Knopf **Installieren**, Board wählen, warten. Das Board startet danach von selbst. Der Dialog, der sich öffnet, ist auf Englisch (er kommt vom Werkzeug `esp-web-tools`).
2. **Bilder und Töne auf die SD-Karte, immer per USB-Kabel** (Knopf „Dateien per USB kopieren“). Nach dem Zusammenbau kommt man nicht mehr an die Karte heran, deshalb gibt es keinen Weg über einen Kartenleser mehr. Die Karte steckt im Board und ist mit **FAT32** formatiert (Karten bis 32 GB, „SDHC“; größere sind meist exFAT und gehen nicht), das Spiel läuft auf dem Board. Knopf klicken, Board wählen: Das Board zeigt den Ladebildschirm mit einem Fortschrittsbalken, schreibt jede Datei auf die Karte, liest sie zurück und prüft sie, und startet am Ende neu. Alte Dateien gleichen Namens werden ersetzt.
   Ohne Karte läuft das Spiel mit einfachen Formen.
   **Neue Karte:** Hat die Karte kein lesbares Dateisystem (neu aus dem Laden, exFAT, gelöscht), fragt das Board beim Start auf dem Display „SD-Karte: Kein lesbares Dateisystem. Formatieren löscht alles.“ mit den Knöpfen **Überspringen** und **Formatieren** (zweisprachig, weil noch keine Sprache gewählt ist). Erst ein Tipp auf „Formatieren“ schreibt etwas; „Überspringen“ lässt die Karte, wie sie ist. Nach dem Formatieren (je nach Größe einige Sekunden bis eine halbe Minute, mit Fortschrittsbalken) ist die Karte leer: danach Schritt 2 mit dem Knopf „Dateien per USB kopieren“. Eine Karte mit lesbarem Dateisystem wird **nie** gefragt oder formatiert, auch bei einem Update der Firmware nicht.

**Der Spielstand bleibt bei einem Update erhalten.** Das Abbild enthält Bootloader, Partitionstabelle und Programm und endet weit vor der Partition `mgsave` (ab 0x400000), in der das Spiel liegt. Nur das Kästchen „Erase device“ im Dialog löscht alles, auch den Spielstand; es ist standardmäßig aus.

Nicht jede SD-Karte läuft im SPI-Modus: Auf dem neuen Board scheiterte eine 16-GB-SDHC-Karte schon bei der Initialisierung, eine andere ging sofort. Erkennt das Spiel die Karte nicht, eine andere probieren.

## Für Entwickler: den Installer bauen und ausprobieren

Alles in WSL, wie in `docs/HARDWARE.md` („Entwicklung unter Windows“) beschrieben.

```
tools/installer/build.sh      # baut nach installer/dist/ (steht in .gitignore)
tools/installer/serve.sh      # http://localhost:8080
```

**Achtung, `installer/dist/` veraltet:** Der Ordner liegt nicht in Git und wird nur von Hand gebaut. Wer nach neuen Commits `serve.sh` startet, ohne vorher `build.sh` zu laufen, flasht den alten Stand (so geschehen am 2026-11-29: ein Build vom 27.11. ohne Angelspiel und mit der alten Sprachwahl in den Einstellungen). Die Seite zeigt unter dem Titel die Version `0.1.0-alpha.N`; **jeder Lauf von `build.sh` zählt N hoch** (der Zähler liegt in `~/.mg-alpha-build` in WSL, außerhalb des Repositorys, und gilt für alle Checkouts), so sieht man sofort, ob man den neuesten Build flasht. Den Commit des Builds (mit `-dirty` bei uncommitteten Änderungen) legt `build.sh` in `installer/dist/build-commit.txt`; `serve.sh` warnt beim Start, wenn er nicht der ausgecheckte ist.

`build.sh` erzeugt:

| Datei | Inhalt |
|---|---|
| `murlocgotchi-firmware.bin` | ein Abbild ab Adresse 0: Bootloader, Partitionstabelle (`firmware/partitions.csv`), Programm; **ohne Auffüllen** (`espflash save-image --merge --skip-padding`), sonst würde es auf 16 MB aufgefüllt und den Spielstand überschreiben. Das Skript bricht ab, wenn das Abbild 0x400000 erreicht |
| `manifest.json` | was `esp-web-tools` flasht; `new_install_prompt_erase` zeigt das Löschen-Kästchen |
| `index.html` | die Seite (Quelle: `installer/index.html`) |

Zum Ausprobieren im Browser:
1. Das Board von WSL abhängen (`usbipd detach --busid <BUSID>`), damit Windows es sieht, und kein anderes Programm darf den COM-Port offen halten.
2. `tools/installer/serve.sh` in WSL laufen lassen und `http://localhost:8080` in Chrome oder Edge öffnen (Web Serial geht auf `localhost` ohne HTTPS; im Netz braucht die Seite HTTPS).
3. Installieren klicken und das Board wählen.

Das Abbild lässt sich auch ohne Browser prüfen (schreibt wie der Browser ab Adresse 0): `espflash write-bin --chip esp32s3 --port /dev/ttyACM0 --after watchdog-reset 0x0 installer/dist/murlocgotchi-firmware.bin`. So geprüft am 2026-11-27: das Board startet, der Spielstand (Folgenummer 80) ist danach noch da.

Die Uhr: `MG_BUILD_UNIX` (Bauzeit) ist der Startwert für eine stehende RTC (`firmware/build.rs`). Beim Installer ist das die Zeit des Bauens, nicht des Flashens; ist die RTC leer, fragt das Spiel beim ersten Start nach der Uhrzeit.

## Kopieren über USB: Protokoll und Werkzeuge

Das Protokoll steht in `crates/transfer` (Parser, am PC getestet) und im Kopf von `crates/transfer/src/lib.rs`: eine Begrüßungszeile `MGXFER1 <Dateien> <Bytes>`, dann je Datei `PUT <pfad> <größe>`, die Rohdaten und das CRC-32 (4 Byte, little endian); das Board antwortet nach jeder Datei mit `OK …` oder `ERR <grund>`, am Ende `DONE`. Pfade sind nur kleingeschriebene 8.3-Namen in `bg`, `spr`, `icons`, `snd` oder `font`, so kann eine Übertragung nie woanders auf die Karte schreiben.

- **Firmware** (`firmware/src/usb_transfer.rs`): Die Spielschleife prüft in jedem Durchlauf, ob die Begrüßung angekommen ist (`UsbLink::poll_hello`), speichert dann das Spiel und übergibt an `usb_transfer::run`. Das schreibt jede Datei in 16-KB-Stücken (`SdFiles::create/write/finish`), liest sie von der Karte zurück und vergleicht das CRC (`crc_of`); ein Fehler löscht die Datei und wird mit `ERR` gemeldet. Nach `DONE` oder `ABORT` startet das Board neu, weil das Spiel die Karte nur beim Start liest; nach 30 s Stille ebenfalls. Ohne Karte antwortet es `MGNOCARD` und das Spiel läuft weiter. Der Bildschirm ist der Ladebildschirm mit dem pulsierenden Strudel und einem Balken (`ui::TransferScreen`).
- **Computerseite:** `tools/installer/usb-copy.py` (Python, für Entwickler und Tests, in WSL mit `sudo python3 -I tools/installer/usb-copy.py assets/build`; Optionen `--only PREFIX` und `--chunk BYTES`) und `installer/usb-copy.js` (Web Serial, von der Installer-Seite benutzt; Tests: `node --test installer/test/`, ein Ersatz-Board prüft Müll vor dem Hallo, ein verlorenes Hallo, fehlende Karte, Fehler bei einer Datei und Verbindungsabbruch). `tools/installer/build.sh` legt die Dateien dafür einzeln nach `installer/dist/assets/` mit `files.json`.
- **Geschwindigkeit:** Über WSL und `usbipd` kamen 38 bis 44 KB/s an (alle 69 Dateien, 6,6 MB: 167 s). Das Board meldet bei jeder Datei, wo die Zeit hinging (`OK total= sd= draw= verify=`, in ms): bei der 434-KB-Datei 9,6 s insgesamt, davon nur 3,7 s Arbeit (Karte 1,3, Zeichnen 1,8, Zurücklesen 0,6) und der Rest Warten auf die USB-Leitung; die Blockgröße der Computerseite ändert nichts. Am echten USB eines Windows-Rechners, mit dem Knopf der Installer-Seite in Chrome (2026-11-29, gestoppt): rund 160 s für alle Dateien, kaum schneller als über WSL; der Engpass liegt also nicht an WSL. Ideen, falls es zu langsam bleibt: den Empfang per Unterbrechung in einen Ringpuffer legen, damit die Leitung auch während des Schreibens auf die Karte weiterläuft, und das Pulsieren seltener zeichnen.

## Noch nicht gebaut

- Der Import eigener Kreaturen aus den WoW-Dateien (Phase 1b)

## Eigene Kreaturen importieren (Importer, Stand Spike)

Die Platzhalter-Kreaturen lassen sich durch echte Modelle ersetzen. Das Modell exportiert der Nutzer selbst mit **wow.export** (Format glTF mit Animationen, Texturen als PNG; Beispiel: `creature/murloc` mit dem Baby-Murloc). Die Seite `import.html` (Link auf der Installer-Seite) wandelt es **im Browser** um, nichts wird hochgeladen:

1. Den Ordner mit der `.gltf`-Datei wählen (oder die Dateien in die Seite ziehen).
2. Die erkannten Modelle erscheinen mit einem Haken je Farbe (Baby und Erwachsener, `babymurloc_murlocbaby<Farbe>` und `murloc_sahauginskin<Farbe>`); wer nicht alle Farben will, nimmt Haken weg. Dazu, falls gewünscht, das Zubehör (Hut, Stock; standardmäßig aus), dann **Umwandeln**.
3. Die Seite rendert jede Animation mit three.js vorab in Einzelbilder (240 × 240, 3/4-Ansicht, ein fester Ausschnitt für alle Animationen, Füße auf Zeile 220), kodiert sie mit demselben Rust-Code wie die Firmware (`crates/importer-wasm`, WebAssembly) und zeigt je Datei eine Miniatur.
4. **Per USB auf die Karte kopieren** (wie auf der Installer-Seite, das Spiel muss auf dem Board laufen).

Zuordnung der Animationen (`installer/importer.js`, `SLOTS_BY_STAGE`): **Baby:** `idle` = Stand (6 Bilder/s), `eat` = Stand Variante 3 (der Mund öffnet sich, 6/s), `play` = EmoteDance (10/s), `sad` = Cower (4/s), `sleep` = das letzte Bild von Death (liegt auf der Seite, atmet leicht, 4 Bilder bei 2/s), `hatch` = Stand, der aus dem Kleinen auf volle Größe wächst (12 Bilder bei 8/s). **Erwachsener:** `idle` = Stand (4/s), `eat` = Stand Variante 1, `play` = SpecialUnarmed (ein Sprung, 8/s), `sad` = Stun (3/s), `sleep` wie beim Baby; Schlüpfen gibt es dort nicht. Der Bildausschnitt ist für alle stehenden Animationen gleich; ein liegender Murloc behält die Größe, ruht aber auf derselben Bodenzeile. Was das Modell nicht hat, bleibt der Platzhalter. Gemessen: rund 19 KB je Bild beim Baby, 11 KB beim Erwachsenen; eine Baby-Farbe mit allen sechs Dateien ist etwa 820 KB, eine Erwachsenen-Farbe etwa 400 KB.

**Kampf-Animationen (Option „Kampf-Animationen“, standardmäßig aus, das Spiel nutzt sie noch nicht):** `attack` (AttackUnarmed Variante 1, 8 Bilder), `hurt` (CombatWound, 5), `defend` (Baby: Cower, Erwachsener: CombatWound, je ein Standbild), `cast` (SpellCast, 6), `defeat` (Death über die ganze Länge auf 10 Bilder verteilt, das Tier liegt am Ende) und `stun` (Stun, 4). Etwa 0,6 MB je Baby-Farbe, 0,4 MB je Erwachsenen-Farbe; mit allen elf Modellen 138 Dateien und 12,8 MB (etwa 5 Minuten Kopieren). Diese Animationen gehören nicht zum gemeinsamen Bildausschnitt, damit der Sprung eines Angriffs den Murloc nicht kleiner macht; `defeat` wird auf seine eigene Bodenzeile gesetzt.

**Metadaten der Kreatur:** Zu jeder Farbe schreibt der Importer eine kleine Textdatei `spr/<stufe><farbe>meta.mgm` (`MGM1`, dann `mouth X Y`, `body X Y B H`, `anim X Y B H`, alles in Bildpunkten des 240 × 240-Bildes). `mouth` ist die Stelle, zu der das Futter fliegt (aus dem Bild geschätzt: der vorderste Punkt des Kopfbereichs, die Kreaturen schauen nach rechts; auf der Importer-Seite zeigt ein roter Punkt auf dem Leerlauf-Bild, wo das Spiel den Mund vermutet), `body` ist der Kasten des stehenden Tieres (dort wirkt Streicheln), `anim` der Kasten, den alle Animationen zusammen zeichnen (so viel zeichnet der Bildschirm bei Animationen neu). Fehlt die Datei oder eine Zeile, gelten die Zahlen des Platzhalter-Tiers. Darüber hinaus zeigt das Spiel beim Schlafen ein Zzz über dem Tier (`ui::effects`). Das Spiel liest außerdem (der Importer schreibt sie noch nicht, siehe `docs/HANDOVER.md`, „Importer-Aufgaben aus A4“): `feet X Y` (Boden zwischen den Füßen), `head X Y`, `head.sleep X Y` und `head.sick X Y` (Scheitel im Stehen, Liegen und Betäubtsein: dort beginnen Herz, Zzz, Sterne und Blasen), `shield X Y B H` (Schild im Kampf) und `slots idle eat …` (die Slots, die Dateien haben). Unbekannte Zeilen werden überlesen, alte Dateien lesen wie vorher. Die Bilder `stun` (krank, sonst `sad`) und `evolve` (Entwickeln, nur beim Erwachsenen, sonst `play`) sind freiwillig.

**Das Ei:** Das Modell `creature/egg/eggcreature01` ersetzt die Ei-Bilder (`spr/egg.mgi`, `egg1.mgi`, `egg2.mgi`, ohne Hautfarbe im Namen): `egg` ist `Stand` mit einem leichten Hin- und Herwiegen (6 Bilder bei 6/s), `egg1` und `egg2` sind zwei frühe Momente des Schlüpf-Clips `Despawn` (der Deckel beginnt sich zu lösen; ein Spalt öffnet sich). Die Effekt-Netze des Modells (dunkle Bodenplatte, Wasserblasen) werden nie gezeichnet. Etwa 320 KB, 8 Sekunden Kopieren.

**Hautfarben:** Jede Farbe hat eine feste Nummer (`COLORS` in `importer.js` und `SKIN_COUNT` in `crates/core`): blau 0, grün 1, orange 2, rosa 3, lila 4, weiß 5, grau 6, schwarz 7; die Datei `spr/b3idle.mgi` ist das rosa Baby. Das Modell `murloc_sahauginskin` ohne Farbe im Namen ist der grüne Erwachsene. **Das Spiel schlüpft nur Farben, die auf der Karte liegen** (es sucht beim Start `spr/b<n>idle.mgi`; eine Karte ohne Bilder lässt alle zu), und **fehlt einer Stufe die Farbe eines Tieres**, zeichnet es für den Erwachsenen die festgelegte Farbe (`GROWN_UP_FALLBACK` in `crates/ui/src/render.rs`: blau, grün, orange und weiß bleiben, **rosa und lila werden grau**; den Erwachsenen gibt es in blau, grün, orange, weiß und grau), und ist auch die nicht da, die erste vorhandene. Alle elf Modelle zusammen sind 61 Dateien und 6,8 MB, das Kopieren dauert etwa 160 Sekunden.

**Prüfen ohne Board** (Entwickler): `node tools/importer/render-check.mjs <Modellordner> <Ausgabeordner> <importer.wasm>` startet die Seite in Chrome, wandelt um und schreibt die `.mgi`-Dateien samt Bildschirmfoto; `MG_IMPORT_OUT=<Ausgabeordner> cargo test -p murlocgotchi-importer-wasm --test real_output -- --ignored --nocapture` liest sie mit dem Dekoder der Firmware wieder ein. Modell und Ausgabe liegen **außerhalb des Repositorys** (Blizzard-Dateien werden nie committet).

## Entwickler-Konsole: Level und Zustand am Gerät setzen

Zum Testen am Board, ohne Tage auf Erfahrung zu warten: Die Seite `console.html` (Link auf der Installer-Seite) schickt Textzeilen über denselben USB-Anschluss an das laufende Spiel, und das Spiel antwortet im Klartext. Das Board muss direkt am Computer hängen, und kein anderes Programm darf den Anschluss halten (auch nicht das Log des Flash-Dialogs); beim Verbinden kann das Board neu starten.

| Befehl | Wirkung |
|---|---|
| `status` | Stufe, Level, Erfahrung, Hautfarbe, Bedürfnisse, die fünf Attribute mit Training, Limit und Veranlagung |
| `level N` / `xp N` / `addxp N` | Level (1 bis 100) oder Erfahrung setzen beziehungsweise erhöhen; ab Level 5 mit allen Bedürfnissen ≥ 40 erscheint der Entwickeln-Pfeil |
| `needs full` / `needs F J E H` | alle Bedürfnisse auf 100 oder einzeln (0 bis 100) |
| `skin N` | die Hautfarbe (0 bis 7) |
| `stage baby` / `stage murloc` | die Stufe wechseln (nicht beim Ei) |
| `train str\|agi\|sta\|int\|spi N` | Trainingspunkte hinzufügen (bis zum Limit) |
| `help` | die Liste |

Die Befehle sind kleingeschrieben; Großbuchstaben sind das Kopier-Protokoll (`crates/transfer`). Unbekannte Befehle ändern nichts. Das Spiel speichert nach einer Änderung von selbst. Beim Kopieren von Dateien antwortet das Gerät mit „busy“. Die Befehle laufen in `crates/ui/src/console.rs` (mit Tests, auch ohne Board prüfbar).

## Schrift aus einer TTF-Datei

Statt der eingebauten Schrift (nur Großbuchstaben, 5 × 9 Punkte) kann das Spiel später eine echte Schrift mit Groß- und Kleinbuchstaben zeichnen, zum Beispiel `FRIZQT__.TTF` aus WoW (wow.export legt sie unter `fonts/` ab; die Datei bleibt **außerhalb des Repositorys**, sie ist von Blizzard). Das hier beschriebene ist der Importer und das Dateiformat; das Spiel liest die vier Dateien beim Start von der Karte und zeichnet damit allen Text (Plan-Schritt B7 c, Beschreibung der Größenwahl in `docs/HANDOVER.md` und im Kopf von `crates/ui/src/text.rs`); fehlen die Dateien, bleibt die eingebaute Schrift. Nach dem Kopieren die Karte neu starten.

**Die Dateien:** eine je Pixelgröße, `font/f16.mgf`, `font/f24.mgf`, `font/f32.mgf` und `font/f48.mgf` (FAT-8.3-Namen im erlaubten Ordner `font`; die eingebaute Platzhalter-Datei `font/default.mgf` bleibt daneben, ihr Format ist Version 1). Format: `.mgf` **Version 2**, beschrieben im Kopf von `crates/assets-format/src/font2.rs`: Kopf (Größe, Zeilenhöhe, Oberlinie), Zeichentabelle nach Zeichencode sortiert (Binärsuche; je Zeichen Vorschub, Versatz links und oben, Breite und Höhe des Bildes) und je Zeichen ein 8-Bit-Alpha-Bild, **lauflängenkodiert** (Läufe aus 0 und 255 sind knapp, nur der weiche Rand bleibt Einzelwerte). Gemessen mit Friz Quadrata: 201 Zeichen, **176 KiB für alle vier Dateien** (16 px: 19,9 KiB, 24 px: 33,1, 32 px: 47,9, 48 px: 75,0), roh wären es 314 KiB; Kopieren etwa 4 bis 5 Sekunden. Der Dekoder (`Font2::parse`, `glyph`, `text_width`, Ersatzzeichen `?` für unbekannte Zeichen) legt nichts im Speicher an; `assets_format::fontdraw::blend_glyph` und `draw_text` mischen ein Zeichen mit Alpha in einen RGB565-Puffer (mit Beschneiden an allen vier Rändern).

**Wie der Importer sie macht** (`installer/fontimport.js`, ohne Hochladen): Liegt im gewählten Ordner eine `.ttf`-Datei, erscheint sie auf `import.html` als Eintrag „Schrift (TrueType)“ neben den Modellen; Umwandeln, Vorschau und Kopieren per USB laufen wie bei den Kreaturen. Der Browser lädt die Datei mit der `FontFace`-Schnittstelle, jedes Zeichen des Spiels wird mit Canvas 2D weiß auf Durchsichtig gezeichnet (der Alpha-Kanal ist das Zeichen), das Bild auf das tatsächlich Gezeichnete zugeschnitten, der Vorschub aus `measureText` auf ganze Punkte gerundet; Leerzeichen und leere Zeichen bekommen kein Bild. Zeichensatz: ASCII 0x20 bis 0x7E, Latin-1 0xA0 bis 0xFF (Umlaute, ß, Akzente) und „ “ ” ‚ ‘ ’ – — … €. Hat die Schrift ein Zeichen nicht, wird es ausgelassen (der Browser würde sonst eine Ersatzschrift zeichnen): das liest die `cmap`-Tabelle der Datei, und falls die nicht lesbar ist, vergleicht ein Zeichnen mit der Ersatzschrift. Die Zeilenhöhe und die Oberlinie sind Ober- und Unterlänge der Schrift laut Browser. Kodiert wird mit demselben Rust-Code wie die Firmware (`mg_encode_font` in `crates/importer-wasm`, Speicheraufbau im Kopf von `encode_font_glyphs`: 9 Bytes je Zeichen und alle Alpha-Bilder hintereinander); die Vorschauzeile „Hallo, Murlocs! Äöüß 0123456789“ wird aus den fertigen Dateien wieder gelesen und in allen vier Größen gezeichnet.

**Prüfen ohne Board** (Entwickler): `node tools/importer/font-check.mjs <Ordner mit der .ttf> <Ausgabeordner> <importer.wasm>` startet die Seite in Chrome, wandelt um und schreibt die vier Dateien, ein Bildschirmfoto und die Vorschauzeile als PNG; danach `MG_FONT_OUT=<Ausgabeordner> cargo test -p murlocgotchi-importer-wasm --test real_font_output -- --ignored --nocapture` (liest sie mit dem Dekoder der Firmware: Zeichenzahl, `A`, `a`, `ä`, `ß`, Breite von „Hello“ wächst mit der Größe). Schrift und Ausgabe liegen **außerhalb des Repositorys** (`*.ttf` steht in `.gitignore`).
