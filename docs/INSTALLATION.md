# Installation: Firmware flashen und SD-Karte einrichten

Für Spieler (Web-Installer) und für Entwickler (Installer selbst bauen). Hintergrund und Messwerte stehen in `docs/HARDWARE.md`.

## Für Spieler: mit dem Web-Installer

Die Installer-Seite (`installer/index.html`, Deutsch und Englisch mit Umschalter oben rechts) macht zwei Dinge:

1. **Firmware auf das Board spielen.** Chrome oder Edge am Computer, Board per USB-C (Datenkabel), Knopf **Installieren**, Board wählen, warten. Das Board startet danach von selbst. Der Dialog, der sich öffnet, ist auf Englisch (er kommt vom Werkzeug `esp-web-tools`).
2. **Bilder und Töne auf die SD-Karte.** Karte mit **FAT32** formatieren (Karten bis 32 GB, „SDHC“; größere sind meist exFAT und gehen nicht), das ZIP von der Seite laden und so entpacken, dass die Ordner `bg`, `spr`, `icons`, `snd` und `font` **direkt im Hauptverzeichnis der Karte** liegen. Karte ins Board stecken und RESET drücken (die Karte wird nur beim Start gelesen). Ohne Karte läuft das Spiel mit einfachen Formen.

**Der Spielstand bleibt bei einem Update erhalten.** Das Abbild enthält Bootloader, Partitionstabelle und Programm und endet weit vor der Partition `mgsave` (ab 0x400000), in der das Spiel liegt. Nur das Kästchen „Erase device“ im Dialog löscht alles, auch den Spielstand; es ist standardmäßig aus.

Nicht jede SD-Karte läuft im SPI-Modus: Auf dem neuen Board scheiterte eine 16-GB-SDHC-Karte schon bei der Initialisierung, eine andere ging sofort. Erkennt das Spiel die Karte nicht, eine andere probieren.

## Für Entwickler: den Installer bauen und ausprobieren

Alles in WSL, wie in `docs/HARDWARE.md` („Entwicklung unter Windows“) beschrieben.

```
tools/installer/build.sh      # baut nach installer/dist/ (steht in .gitignore)
tools/installer/serve.sh      # http://localhost:8080
```

`build.sh` erzeugt:

| Datei | Inhalt |
|---|---|
| `murlocgotchi-firmware.bin` | ein Abbild ab Adresse 0: Bootloader, Partitionstabelle (`firmware/partitions.csv`), Programm; **ohne Auffüllen** (`espflash save-image --merge --skip-padding`), sonst würde es auf 16 MB aufgefüllt und den Spielstand überschreiben. Das Skript bricht ab, wenn das Abbild 0x400000 erreicht |
| `murlocgotchi-assets.zip` | die Platzhalter-Dateien aus `crates/gen-assets` (siehe `docs/planung/07-platzhalter-assets.md`), Ordner ganz oben im ZIP |
| `manifest.json` | was `esp-web-tools` flasht; `new_install_prompt_erase` zeigt das Löschen-Kästchen |
| `index.html` | die Seite (Quelle: `installer/index.html`) |

Zum Ausprobieren im Browser:
1. Das Board von WSL abhängen (`usbipd detach --busid <BUSID>`), damit Windows es sieht, und kein anderes Programm darf den COM-Port offen halten.
2. `tools/installer/serve.sh` in WSL laufen lassen und `http://localhost:8080` in Chrome oder Edge öffnen (Web Serial geht auf `localhost` ohne HTTPS; im Netz braucht die Seite HTTPS).
3. Installieren klicken und das Board wählen.

Das Abbild lässt sich auch ohne Browser prüfen (schreibt wie der Browser ab Adresse 0): `espflash write-bin --chip esp32s3 --port /dev/ttyACM0 --after watchdog-reset 0x0 installer/dist/murlocgotchi-firmware.bin`. So geprüft am 2026-11-27: das Board startet, der Spielstand (Folgenummer 80) ist danach noch da.

Die Uhr: `MG_BUILD_UNIX` (Bauzeit) ist der Startwert für eine stehende RTC (`firmware/build.rs`). Beim Installer ist das die Zeit des Bauens, nicht des Flashens; ist die RTC leer, fragt das Spiel beim ersten Start nach der Uhrzeit.

## Noch nicht gebaut

- Dateien **über USB** auf die Karte schreiben (ohne die Karte herauszunehmen) und die Karte **nur bei einer Erstinstallation** formatieren (auf Wunsch, nie bei einem Update; braucht einen FAT-Formatierer in der Firmware und eine Bestätigung am Display, der Browser kann nicht formatieren)
- Der Import eigener Kreaturen aus den WoW-Dateien (Phase 1b)
