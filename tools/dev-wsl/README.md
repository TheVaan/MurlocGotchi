# Entwicklungs-Skripte für WSL

Diese kleinen Skripte baue, flashe und lese ich unter Windows mit WSL2 (Ubuntu) und usbipd. Sie liegen im Repo, damit sie nicht verloren gehen; benutzt werden sie aus `~/bin` in WSL. Hintergrund und Einrichtung: `docs/HARDWARE.md`, Abschnitt „Entwicklung unter Windows“.

| Skript | Zweck |
|---|---|
| `mg-flash.sh [--no-flash]` | Firmware bauen (Release) und mit Watchdog-Reset flashen, mit der Partitionstabelle `firmware/partitions.csv`. Bricht bei einem Build-Fehler ab, **ohne** das alte Programm zu flashen; endet mit Fehler (Exit-Code von `espflash`), wenn das Flashen scheitert, und ebenso, wenn `/dev/ttyACM0` nach 30 s nicht da ist |
| `mg-cargo.sh <cargo-Argumente>` | beliebigen Cargo-Befehl im Ordner `firmware/` mit der ESP-Umgebung ausführen |
| `mg-read.py [Sekunden] [Regex]` | das USB-Log des Boards mitlesen (Port direkt lesen; `espflash monitor` startet über usbipd nicht). Als `sudo python3 -I ~/bin/mg-read.py 20 'game'` aufrufen |

Einrichten (einmalig, in WSL):
```
mkdir -p ~/bin && cp /mnt/c/Users/Janva/Development/MurlocGotchi/tools/dev-wsl/mg-* ~/bin/ && chmod +x ~/bin/mg-*
```

Ablauf für einen Test am Board:
1. Board per USB anstecken, in einem Windows-Terminal `usbipd attach --wsl Ubuntu --busid <BUSID> --auto-attach` laufen lassen (die BUSID zeigt `usbipd list`; zuletzt `4-8`)
2. `wsl -d Ubuntu -- bash ~/bin/mg-flash.sh`
3. Log mitlesen: `wsl -d Ubuntu -- bash -c "sudo chmod 666 /dev/ttyACM0; sudo python3 -I ~/bin/mg-read.py 20 'game'"`

Status-Log: `mg-flash.sh` baut die **Entwicklungs-Variante** mit dem Status-Log der Spiel-Firmware (Cargo-Feature `status-log`, standardmäßig an); `mg-read.py` braucht es. Das **Installer-Abbild** (`tools/installer/build.sh`) wird ohne das Log gebaut, damit die Animation alle 10 s nicht kurz hängt. Ein Produktionsabbild von Hand: `wsl -d Ubuntu -- bash ~/bin/mg-cargo.sh build --release --no-default-features`. Wer so ein Abbild flasht, sieht im Log nichts vom Spiel (nur die Antworten des USB-Kopierprotokolls).

Stolperfallen: Nach dem Leichtschlaf (alte Phase-0-Demo) ist die USB-Schnittstelle des Chips tot, dann zeigt `usbipd list` „Fehler beim Festlegen der Adresse“; **RESET drücken**, dann geht es wieder. Die Host-Tests (`cargo test --workspace`) laufen in WSL, weil Windows selbst gebaute Programme blockiert.
