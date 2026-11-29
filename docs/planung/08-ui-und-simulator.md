# Oberfläche und Simulator (Phase 1, Stand 2026-11-26)

Aufgabe 7 aus `docs/auftraege/phase-1-mvp.md`. Code: `crates/ui` (Bildschirme, Layout, Eingabe), `crates/sim` (Simulator). Der Zeichencode ist **derselbe** in Simulator und Firmware; nur der Bildpuffer unterscheidet sich.

## Aufteilung
- `crates/ui` (no_std mit `alloc`): kennt Pixel und Berührungen, aber keine Spielregeln. Es ruft die Aktionen aus `murlocgotchi_core` auf und meldet der Firmware per `Event` (Ton, Speichern, Helligkeit, Lautstärke, „Uhr stellen“), was zu tun ist.
  - `app.rs`: welcher Bildschirm, was eine Geste bewirkt (`App::handle`), Zeitfortschritt (`App::update` laufend, `App::resume` nach Aus oder Leichtschlaf), `App::set_screen_off`
  - `render.rs`: zeichnet den ganzen Bildschirm (`Renderer::render`)
  - `layout.rs`: alle Positionen; ein Test prüft, dass **alles innerhalb des runden Displays** liegt und gleichartige Tipp-Ziele sich nicht überlappen
  - `fb.rs`: Bildpuffer 466 × 466 RGB565, wahlweise **big endian** (Firmware, DMA-Format) oder nativ (Simulator); `text.rs`: Text mit der eingebauten Schrift; `i18n.rs`: Deutsch und Englisch; `assets.rs`: Asset-Speicher (`Assets`-Trait) und Bildzeichner
- `crates/sim`: `Sim` bündelt Spiel, Bildschirme, Assets und eine **virtuelle Uhr** (ein Tag vergeht in einer Zeile). Gesteuert per Skript (ohne Fenster, schreibt PNG) oder per SDL-Fenster.

## Bildschirme
| Bildschirm | Zugang | Bedienung |
|---|---|---|
| Sprachwahl | allererster Start (nichts gespeichert) | zwei große Knöpfe „Deutsch“ und „English“; die Sprache lässt sich danach **nicht mehr ändern** (nur hier; sie beim Flashen vorzuwählen wurde bewusst nicht gebaut) |
| Gebietswahl | nach der Sprachwahl, vor jedem neuen Ei | Wischen links/rechts oder Pfeile wechseln das Gebiet (6, mit Punkten), OK startet das Spiel mit einem Ei |
| Ei | nach OK | beliebig antippen (3× = Schlüpfen), nach 3 Minuten schlüpft es von selbst; Wisch nach oben öffnet das Menü |
| Schlüpfen | Ei bricht auf | Animation (1,5 s), Eingaben werden ignoriert |
| Hauptansicht | danach | ganz oben die **Akkuanzeige** (kleiner Akku, füllt sich mit dem Ladestand: über 20 % grün, 20 bis 11 % gelb mit Stich ins Orange, 10 bis 6 % rot, bei 5 % und darunter rot blinkend; unter 21 % ist auch der Rahmen eingefärbt; ohne Akku, nur mit USB, fehlt sie; auch auf dem Ei-Bildschirm), darunter vier Bedürfnisse (Symbol und Balken, Symbol blinkt unter 30), Stufe, Murloc mit Animation (Leerlauf, Essen, Spielen, Schlafen, traurig unter 30), Kot am Boden, unten vier Aktionen: Füttern, Spielen (Symbol: Controller; öffnet die Liste der Spiele, dort „Fische fangen“ und „Zurück“; weitere Spiele kommen als Zeilen dazu, Platz für 3), Baden, Licht; Antippen des Murlocs streichelt; „Entwickeln“-Pfeil rechts, wenn angeboten; Titelzeile oder Wisch nach oben öffnen das Menü |
| Futterwahl | Füttern | 3 Futtersorten und Leckerei als Symbole; daneben tippen oder wischen schließt |
| Uhr stellen | erster Start (nach der Gebietswahl), Menü | Zeitzone (± 1 h) und fünf Felder (Jahr, Monat, Tag, Stunde, Minute) mit Pfeilen; eingegeben wird die **Ortszeit**, das Ergebnis meldet `ClockSet(UTC)` an die Firmware (RTC schreiben); das Spiel altert dabei nicht (neuer Zeitbezug); Wisch nach unten bricht ab |
| Menü | Titelzeile, Wisch hoch | Uhr stellen, Einstellungen, Schließen |
| Einstellungen | Menü | Helligkeit (0 bis 100 in Stufen von 10; 0 ist das dunkelste noch lesbare Niveau, nicht schwarz), Lautstärke (in Stufen von 10), Ton, Zurück; vier große Zeilen (je 72 px hoch), Pfeile an den Rändern (80 px breit), Wisch nach unten geht zurück. **Sprache, Gebiet und Zeitzone gibt es hier nicht:** die Sprache wird beim ersten Start gewählt, das Gebiet nur vor einem neuen Ei, die Zeitzone nur im Dialog „Uhr stellen“ |

Hintergrund Tag oder Nacht nach der Ortszeit (Tag 6 bis 20 Uhr); schlafend erzwingt Nacht. Namen der Gebiete sind neutral (Wald, Schnee, Mondwald, Wüste, Prärie, Gruft); ein Test stellt sicher, dass keine Spielnamen in der Oberfläche stehen. **Die Schrift kennt nur Großbuchstaben** (ß wird SS), die Texte stehen dafür normal geschrieben in `i18n.rs`.

## Fehlende Assets
Fehlt eine Datei, zeichnet die Oberfläche einen einfachen Ersatz (einfarbiger Hintergrund, Kreis statt Murloc, Quadrat statt Symbol), damit das Spiel läuft; ein Test prüft jeden Bildschirm ohne jedes Asset. Die Schrift ist **eingebaut** (`assets-format::builtin_font`) und braucht keine Datei. Das Laden von der SD-Karte mit Zwischenspeicher ist Aufgabe 11.

## Simulator
```
cargo run --release -p murlocgotchi-sim --bin sim -- --out assets/shots     # Rundgang, 24 PNG
cargo run --release -p murlocgotchi-sim --bin sim -- --script mein.txt --out out
cargo run --release -p murlocgotchi-sim --bin sim --features window -- --window   # SDL-Fenster
```
- Ohne `--assets VERZEICHNIS` erzeugt der Simulator die Platzhalter-Assets im Speicher (`crates/gen-assets`), sonst liest er die Dateien aus dem Verzeichnis (z. B. `assets/build`)
- **Unter Windows in WSL ausführen** (Smart App Control blockiert selbst gebaute Programme). Das Fenster braucht `sudo apt install libsdl2-dev` und erscheint dank WSLg. Fenster: Maus = Finger (tippen, ziehen = wischen), `F` schaltet die Zeit auf 1×, 60× und 3600×, `Esc` beendet. Beim Bauen und Starten kurz geprüft (läuft ohne Absturz), **Aussehen und Bedienung im Fenster hat noch niemand angesehen**
- `assets/shots/` steht in `.gitignore`

### Skriptsprache (eine Anweisung pro Zeile, `#` = Kommentar)
`shot NAME`, `press ZIEL` (z. B. `ok feed play bath light evolve title creature food0..3 menu-settings game-fishing games-back row0..6 rowleft3 rowright3`), `battery PROZENT [charging]` und `battery none` (Akkustand setzen; Szenario `crates/sim/scenarios/battery.txt`), `tap X Y`, `swipe left|right|up|down`, `wait SEKUNDEN`, `advance 24h` (Gerät läuft, mit Pflegefehlern), `offline 24h` (Gerät war aus), `time HH:MM`, `screen on|off`, `lang de|en`, `set food|joy|energy|hygiene|poops|weight|age|favorite|skin N`, `expect scene|stage|sleeping WERT` (bricht mit Zeilennummer ab, wenn es nicht stimmt). Der eingebaute Rundgang (`crates/sim/scenarios/tour.txt`) zeigt alle Bildschirme und prüft unterwegs mit `expect`.

## Geprüft
- `cargo test --workspace`: 265 Tests grün (ui 35, sim 11, core 108, assets-format 24, gen-assets 26, hw-drivers 61), Clippy sauber
- Spieldurchlauf **über den Touchscreen** als Test (`a_day_of_good_care_through_the_touch_screen…`): Gebiet wählen, Ei schlüpfen, 20 Stunden lang im 5-Minuten-Takt füttern, baden, spielen, ins Bett bringen und wecken wie ein Spieler, dann entwickeln; Ergebnis: **0 Pflegefehler, Murloc entwickelt**. Beobachtung dabei: Das Spiel ist anspruchsvoll (Kot und Hunger zehren schnell), ein Murloc, der mit zwei Kothaufen einschläft, hat nach dem Aufwachen schon in 6 Minuten einen Pflegefehler. Das sind die Werte aus TamaPoke; wenn es zu streng wirkt, ist die Spielwerte-Tabelle (Dokument 05) die Stellschraube
- Alle 24 Bilder des Rundgangs angesehen; der Rundgang erzeugt in jedem Lauf byte-gleiche Bilder (getestet)
- **Nicht geprüft:** das Aussehen auf dem echten Display (Rundung, Farben, Lesbarkeit der 5×9-Schrift bei Maßstab 2), Geschwindigkeit des Zeichnens auf dem ESP32 (Hintergrund und Murloc werden jedes Mal neu entpackt, der Zeichner ist für die PC-Seite gebaut; Aufgabe 8 muss auf Rechtecke und Zwischenspeicher umstellen)
