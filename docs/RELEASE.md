# Versionen und Veröffentlichung

Wie aus Commits eine Version wird, wie ein Release abläuft und was dafür einmalig einzustellen ist. Die Installer-Seite im Netz und die Firmware-Abbilder gibt es **nur für veröffentlichte Versionen**.

## Die Regeln

- Die Version folgt [Semantic Versioning](https://semver.org/lang/de/) und wird **aus den Conventional Commits berechnet** (nicht von Hand vergeben). Das Werkzeug dafür ist `release-please` (Workflow `.github/workflows/release.yml`, Einstellungen in `release-please-config.json` und `.release-please-manifest.json`).
- Jede Version ist ein Git-Tag `vX.Y.Z` mit einem GitHub-Release, einem Eintrag in `CHANGELOG.md` und zwei Dateien am Release: `murlocgotchi-firmware-vX.Y.Z.bin` (das Abbild ab Adresse 0, wie der Installer es flasht) und `murlocgotchi-installer-vX.Y.Z.zip` (die Installer-Seite). Die erste Version ist `v0.1.0`.
- GitHub Pages (https://thevaan.github.io/MurlocGotchi/) zeigt **immer das neueste Release** und sonst nichts. Ein Push nach `main` veröffentlicht nichts.

### Commit-Typ und Versionssprung (solange die Hauptnummer 0 ist)

| Commit | Sprung | Beispiel | im Changelog |
|---|---|---|---|
| `feat:` | Minor (0.1.0 → 0.2.0) | `feat(ui): add the dance game` | ja, „Features“ |
| `fix:` | Patch (0.2.0 → 0.2.1) | `fix(firmware): keep the save on flashing` | ja, „Bug Fixes“ |
| `perf:` | Patch | `perf(ui): redraw only the fish area` | ja, „Performance“ |
| `refactor:` | Patch | `refactor(core): split the battle module` | ja, „Refactoring“ |
| Breaking Change: `!` hinter Typ und Scope oder `BREAKING CHANGE:` in der Beschreibung | **Minor** (solange 0.x; ab 1.0.0 Major) | `refactor(core)!: save format is version 1` | ja, mit Hinweis |
| `docs:` `build:` `ci:` `test:` `style:` `chore:` | keiner | `docs: update the handover` | **nein** (versteckt) |

- Der **Titel des Pull Requests** wird beim Squash-Merge zum Commit-Titel und muss deshalb ein Conventional Commit sein (englisch, Imperativ, kleingeschrieben, siehe `CLAUDE.md`). Die gesamte bisherige Historie von `main` hält sich daran.
- Gibt es seit dem letzten Release nur versteckte Typen (nur `docs:`, `chore:` …), entsteht **kein** Release-Pull-Request. Welche Typen sichtbar sind, steht in `changelog-sections` in `release-please-config.json` (`docs` ist dort bewusst versteckt, weil fast jede Übergabe-Änderung ein `docs:`-Commit ist; auf `"hidden": false` stellen, wenn Dokumentation Releases auslösen soll).
- Eine bestimmte Version erzwingen (zum Beispiel `1.0.0`): in einem Commit auf `main` die Fußzeile `Release-As: 1.0.0` setzen. Ab 1.0.0 wird ein `!` zum Major-Sprung, ein `feat` zum Minor-Sprung.
- **Von Hand ändert niemand eine Versionsnummer, die `CHANGELOG.md` oder `.release-please-manifest.json` und legt niemand ein Tag an.** Das erledigt `release-please` im Release-Pull-Request. Ein Test im CI (`tools/release/check-versions.py`) schlägt an, wenn `Cargo.toml`, `firmware/Cargo.toml` und die beiden `Cargo.lock` nicht dieselbe Version tragen.
- **Es gibt keine `version.txt`, und sie wird nicht erwartet.** Der Typ `simple` von `release-please` kennt eine `version.txt` nur als Option: Er aktualisiert sie, wenn sie im Repository liegt, und legt sie **nicht** an (im Quelltext des Typs `createIfMissing: false`, Dateiname einstellbar mit `version-file`). Bei keinem der bisherigen Release-Pull-Requests (0.1.0 bis 0.1.3) war sie dabei. Die Version steht in den vier Cargo-Dateien, `.release-please-manifest.json` hält die zuletzt veröffentlichte. Legte jemand trotzdem eine `version.txt` an, würde `release-please` sie mitführen und `check-versions.py` sie mitprüfen.

## So läuft ein Release ab

1. **Normal weiterarbeiten:** Feature-Pull-Requests nach `main` zusammenführen, wie bisher.
2. Nach jedem Push nach `main` läuft der Workflow „Release“. Sobald es einen sichtbaren Commit seit dem letzten Release gibt, öffnet `release-please` einen **Release-Pull-Request** („chore(main): release 0.2.0“) und aktualisiert ihn bei jedem weiteren Push. Er enthält: die neue Version in `Cargo.toml`, `firmware/Cargo.toml`, und beiden `Cargo.lock`, den neuen Abschnitt in `CHANGELOG.md` und den neuen Stand in `.release-please-manifest.json`.
3. **Prüfen:** Stimmt der Changelog (Titel lesen, Breaking Changes vorhanden)? Stimmt der Versionssprung? Ist der Job `verify-release-pr` im Lauf „Release“ grün (Actions → Release)? Der Release-Pull-Request bekommt **kein CI** (siehe unten), dieser Job prüft das Wichtige: alle vier Versionsdateien tragen die Version, die `release-please` im selben Pull-Request in `.release-please-manifest.json` eingetragen hat (`check-versions.py --manifest`; hat `release-please` eine der Dateien ausgelassen, ist der Job rot, und nicht erst nach dem Zusammenführen, wenn das Tag schon existiert), und `cargo metadata --locked` klappt für beide Workspaces. Im normalen CI-Lauf gilt dagegen nur: die Dateien stimmen untereinander überein. Das Manifest ist dort keine Vorgabe, auch wenn es seit `v0.1.0` zwischen zwei Releases gleich den Cargo-Dateien war (nachgeprüft an der Historie von `main`; davor, bei `0.0.0` gegen `0.1.0-alpha.1`, war es das nicht).
4. **Zusammenführen** (der Auftraggeber, wann er ein Release will; vorher kann der Pull-Request beliebig lange offen bleiben und wächst mit).
5. Der Workflow „Release“ läuft erneut und macht der Reihe nach:
   - Job `release-please`: das Tag `vX.Y.Z` und ein **Entwurf** des GitHub-Releases mit dem Changelog-Text (`draft` und `force-tag-creation` in `release-please-config.json`).
   - Job `pages`: baut den Stand **des Tags** (`pages.yml`, mit `MG_VERSION` = Tag ohne `v`; der Build bricht ab, wenn `Cargo.toml` etwas anderes sagt) und veröffentlicht die Seite. Der erste Lauf mit leerem Cache braucht lange (Größenordnung 15 bis 25 Minuten, nicht gemessen). Der Bau prüft am Ende, dass die Seite vollständig ist: `tools/installer/check-refs.mjs` folgt jedem relativen Verweis jeder HTML-Seite (Skripte, Importe, `importer.wasm`, `manifest.json`, `assets/files.json`) und schlägt an, wenn eine Datei im Ausgabeordner fehlt (in der Version 0.1.2 fehlte so `import-measure.js` und die Importer-Seite war tot). Dieselbe Prüfung ohne Firmware-Toolchain läuft schon im Pull-Request (CI-Job `installer-pages`) und lokal mit `bash tools/installer/check-pages.sh`. **Neue Datei in `installer/`, die eine Seite lädt: in `tools/installer/copy-pages.sh` eintragen**, sonst schlägt das CI an.
   - Job `assets`: hängt das Abbild und das ZIP an den Entwurf und **veröffentlicht** das Release danach. Es ist also nie ohne seine Dateien öffentlich.
6. **Prüfen:** Auf der Seite steht unter dem Titel die neue Version (ohne `-dev`), unter Releases liegen die beiden Dateien.

**Warum alles in einem Workflow:** Tags, Releases und Pull Requests, die mit dem eingebauten `GITHUB_TOKEN` entstehen, starten **keine anderen Workflows** (Schutz von GitHub gegen Endlosschleifen). Ein Workflow „bei Tag“ würde deshalb nie laufen; `release.yml` ruft `pages.yml` und den Upload selbst auf, abhängig von den Ausgaben von `release-please` (`release_created`, `tag_name`).

### Warum das Release erst ein Entwurf ist (unveränderliche Releases)

Im Repository sind „Immutable releases“ eingeschaltet (Settings → General). Ein veröffentlichtes Release kann danach **keine Dateien mehr bekommen**, und sein Tag lässt sich nicht verschieben oder wieder verwenden, auch nicht nach dem Löschen des Releases. Deshalb legt `release-please` das Release als Entwurf an, der Job `assets` lädt die Dateien hoch und veröffentlicht erst dann. Scheitert der Bau, bleibt der Entwurf liegen (nicht öffentlich): Job „Re-run failed jobs“ im Lauf „Release“. Auch ein halb gelungener Upload ist so wiederholbar: Der Schritt fragt vorher ab, was am Entwurf schon hängt, überspringt eine vollständige Datei mit gleicher Größe und löscht und lädt neu, was dort unvollständig oder in anderer Größe liegt (Löschen ist erlaubt, solange das Release ein Entwurf ist). Veröffentlicht wird erst, wenn beide Dateien vollständig und in der richtigen Größe am Entwurf hängen. Ein Fehler beim Entwurf nach dem Veröffentlichen ist nicht korrigierbar, nur mit einem neuen Release.

Das Tag `v0.1.0` ist durch den ersten Versuch (Release ohne Dateien, danach gelöscht) verbraucht; `.release-please-manifest.json` steht auf `0.1.0`, das nächste Release ist daher `0.1.1` oder `0.2.0`.

### Ein Hotfix

Es gibt nur `main` (keinen Wartungszweig): Den Fehler mit einem `fix:`-Commit auf `main` beheben (Pull-Request wie sonst), der Release-Pull-Request schlägt `X.Y.Z+1` vor, prüfen, zusammenführen. Ein eilig nötiger Stand ohne andere angefangene Arbeit: vorher nichts anderes mehr nach `main` zusammenführen. Einen Fehler **im** Release-Prozess (Tag da, Build kaputt) nicht durch Verschieben oder Löschen des Tags „reparieren“, sondern vorwärts: `fix:` und ein neues Release.

### Eine Version neu veröffentlichen

Seite aus einem vorhandenen Tag neu bauen und veröffentlichen (zum Beispiel nach einem Ausfall von Pages): **Actions → Pages → Run workflow**, Branch **`main`**, Feld `tag` = `v0.1.0` (leer = das neueste Release). Der Build läuft auf dem Stand des Tags. Der Lauf auf einem anderen Branch oder ohne Release baut nur (ein Test des Workflows). Die Dateien am Release ändert das nicht; fehlen sie, im Lauf „Release“ **Re-run failed jobs** (das Zwischenergebnis der Dateien bleibt 14 Tage).

### Lokale Versionen

`tools/installer/build.sh` ohne `MG_VERSION` baut eine Entwicklerversion: `X.Y.Z-dev.N+<Commit>` (zum Beispiel `0.1.0-dev.12+a1b2c3d-dirty`), wobei `X.Y.Z` die Version in `Cargo.toml` ist (die des **letzten** Releases), `N` ein Zähler, der bei jedem lokalen Bau hochzählt (`~/.mg-alpha-build` in WSL), und `-dirty` anzeigt, dass uncommittete Änderungen drin sind. Eine solche Version steht in `manifest.json` und auf der Seite und kann nie mit einem Release verwechselt werden. `MG_VERSION` ist für den Workflow gedacht; es mit einer Zahl zu setzen, die nicht zu `Cargo.toml` passt, bricht den Bau ab (`tools/installer/version.sh`).

## Lieferkette: feste Stände und Prüfsummen

- **Aktionen** (`actions/checkout`, `googleapis/release-please-action` und die übrigen) sind in allen drei Workflows auf einen **Commit** festgelegt, die Version steht als Kommentar dahinter: `uses: actions/checkout@3d3c42e… # v7.0.1`. Ein Tag lässt sich verschieben; ein verschobenes Tag von `release-please-action` liefe mit den Schreibrechten von `release.yml`. Aktualisieren: neue Version wählen, den Commit dazu bestimmen (`git ls-remote https://github.com/<Eigner>/<Name> refs/tags/<Tag> 'refs/tags/<Tag>^{}'`; bei einem annotierten Tag zählt die Zeile mit `^{}`) und beide Teile tauschen. Ein Test (`installer/test/workflows.test.mjs`) schlägt an, wenn eine Aktion wieder nur mit Tag dasteht.
- **espup und espflash** lädt `pages.yml` als Datei von GitHub. Neben `ESPUP_VERSION` und `ESPFLASH_VERSION` stehen in `env` die SHA-256-Werte (`ESPUP_SHA256`, `ESPFLASH_SHA256`); der Schritt prüft die Datei vor dem Gebrauch (`sha256sum --check --strict`) und bricht bei einer Abweichung ab. Neue Version: die Datei laden, `sha256sum` bilden und mit dem „digest“ des Assets auf der Release-Seite vergleichen (`gh api repos/esp-rs/espup/releases/tags/<Tag> --jq '.assets[] | [.name,.digest]'`), dann beide Werte tauschen. **Nicht geprüft** sind die Teile, die espup selbst nachlädt (Xtensa-Rust-Toolchain, GCC) und die Pakete von `cargo`.
- **esp-web-tools und three von unpkg** (`installer/index.html`, `installer/import.html`) haben keine Integritätsprüfung. Ein `integrity`-Attribut am Modul-Skript prüft nur diese eine Datei, nicht, was sie später lädt (im Chrome 158 nachgemessen); gelten würde nur ein `integrity`-Abschnitt in der Import-Map, und der braucht jede Modul-URL mit ihrem Hash (bei esp-web-tools 26 Dateien mit Hash im Namen). Das ist nicht halb umgesetzt worden. Vorschlag: beim Bau mitliefern (Paket aus der npm-Registry mit festem Hash laden und nach `installer/dist/vendor/` legen), dann entfällt auch der Abruf von einem fremden Server.

## Einmalig einzurichten (Einstellungen im Repository)

1. **Settings → Actions → General → Workflow permissions → „Allow GitHub Actions to create and approve pull requests“ ankreuzen.** Ohne das scheitert `release-please` beim Anlegen des Pull-Requests („GitHub Actions is not permitted to create or approve pull requests“).
2. **Settings → Pages → Source: „GitHub Actions“** (steht schon so, siehe `docs/INSTALLATION.md`).
3. **Das erste Release (`v0.1.0`):**
   - Den Pull-Request mit dieser Einrichtung zusammenführen. Danach legt der erste Lauf von „Release“ den Release-Pull-Request „chore(main): release 0.1.0“ an. Bis zum ersten Release zeigt die Seite im Netz den Stand von vor der Umstellung.
   - **Warum 0.1.0:** Solange es kein Release gibt, nimmt `release-please` die Version aus `initial-version` in `release-please-config.json` (`0.1.0`) und rechnet nichts aus (ohne diese Einstellung wäre die erste Version `1.0.0`, auch mit `0.0.0` im Manifest). Das Manifest `.release-please-manifest.json` beginnt bei `0.0.0`, es steht für „noch nichts veröffentlicht“. Es gibt deshalb **kein `release-as`**, das man hinterher wieder entfernen müsste: `initial-version` wirkt nur bis zum ersten Release, danach rechnet `release-please` aus den Commits. Die bisherige Version `0.1.0-alpha.1` in den Dateien wird dabei zu `0.1.0`.
   - **Warum das Changelog kurz ist:** `bootstrap-sha` in `release-please-config.json` ist der Commit `c8c6337` („use 0.1.0-alpha.1 as the version“). Das erste Changelog führt nur Commits seit dort auf (rund 20, sichtbar davon die `feat`-Einträge und der Breaking Change), nicht alle 131 der Geschichte (die stehen in `git log` und in `docs/HANDOVER.md`). `bootstrap-sha` wirkt nur, bis es ein Release gibt; danach ist es ohne Wirkung und kann stehen bleiben.
   - Den Release-Pull-Request prüfen (siehe oben, Schritt 3), zusammenführen und dem Lauf „Release“ zusehen. Danach muss auf der Seite `0.1.0` stehen und das Release die zwei Dateien haben.
4. Nichts weiter: kein Geheimnis, kein eigenes Token.

### Der Release-Pull-Request hat kein CI

Auch Pull Requests, die mit dem `GITHUB_TOKEN` entstehen, starten keine Workflows, also läuft das CI (`ci.yml`) auf dem Release-Pull-Request nicht. Das ist unkritisch, weil er nur Versionsnummern, das Manifest und den Changelog ändert; der Job `verify-release-pr` prüft genau das. Wer trotzdem CI darauf möchte:

- **Schnell, von Hand:** den Pull-Request schließen und wieder öffnen (ein von einer Person ausgelöstes „reopened“ startet das CI). Bei jedem neuen Push von `release-please` nochmal.
- **Dauerhaft:** ein persönliches Zugriffstoken (oder eine GitHub-App) als Geheimnis anlegen (`RELEASE_PLEASE_TOKEN`) und in `release.yml` beim Schritt `release-please` mit `token: ${{ secrets.RELEASE_PLEASE_TOKEN }}` übergeben. Dann starten Pull-Requests und Tags des Werkzeugs Workflows wie die einer Person. Es ändert sonst nichts am Ablauf; es ist nicht nötig.

## Was die Programmversion **nicht** ist

Die Version des Programms (`vX.Y.Z`) ist unabhängig von den Versionen der Dateiformate. Diese haben eigene Nummern, die sich nur ändern, wenn sich das jeweilige Layout ändert, und **nicht** automatisch mit einem Release:

- **Speicherformat:** `FORMAT_VERSION` in `crates/core/src/save.rs` (heute 1). **Regel (Beschluss des Auftraggebers, 2026-11-30):** Jede Änderung am Layout des Spielstands braucht einen Sprung von `FORMAT_VERSION` **und** einen Leser (Migration) für die vorherige(n) Version(en); Spielstände veröffentlichter Versionen dürfen nie unlesbar werden. Dass es heute keine Leser gibt, ist nur der aktuelle Stand: Version 1 ist die Grundlage, es gibt noch nichts zu migrieren (`docs/HANDOVER.md`, Zeile „Speicherformat wieder Version 1“). Ein Stand fremder Version wird vom Spiel nicht angefasst und löst die Meldung zum Löschen aus. Ein Versionssprung des Programms (zum Beispiel 0.3.0) sagt darüber nichts, und ein Spielstand überlebt ein Update, solange das Layout gleich bleibt.
- **Asset-Formate:** `.mgi` (Bilder), `.mgf` (Schrift, Version 2; die Platzhalter-Schrift Version 1), `.mgs` (Töne), `MGM1` (Metadaten der Kreaturen) und das USB-Übertragungsprotokoll (`VERSION` in `crates/transfer`).

Ein Release, das eines dieser Layouts ändert, gehört mit `!` gekennzeichnet (Breaking Change), wenn bestehende Spielstände oder Dateien auf der SD-Karte davon betroffen sind.
