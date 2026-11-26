# Arbeitsregeln für Agents

Diese Regeln gelten für alle Agents (z. B. Claude Code mit Sonnet), die an diesem Repository arbeiten.

## Git
- Hauptbranch ist `main`. Für größere Arbeiten einen Feature-Branch anlegen (`feat/…`, `fix/…`, `chore/…`) und per Pull Request nach `main` mergen
- **Ausschließlich Conventional Commits** (`feat:`, `fix:`, `docs:`, `chore:`, `refactor:`, `test:`, `build:`, `ci:`, `perf:`, `style:`), optional mit Scope, z. B. `feat(firmware): add CO5300 QSPI driver`
- Commit-Messages auf Englisch, im Imperativ, kleine und in sich geschlossene Commits
- **Keine `Co-Authored-By`-Zeilen und keine anderen Hinweise auf KI-Tools** in Commit-Messages oder PR-Beschreibungen

## Assets und Recht
- **Niemals Blizzard-Dateien committen** (glTF/GLB, PNG-Exporte aus dem Spiel, BLP, M2, OGG/WAV aus dem Client, Screenshots aus dem Spiel). `.gitignore` deckt die üblichen Formate ab; lokale Exporte gehören nach `input/` oder `exports/`
- Im Repo nur eigene Platzhalter-Assets (generiert oder selbst erstellt)
- Keine Blizzard-Logos oder -Markennamen im Code bzw. in der UI, außer bei rein beschreibenden Begriffen in der Doku

## Sprache
- Code, Bezeichner und Code-Kommentare: Englisch
- Planungs- und Übergabedokumente in `docs/`: Deutsch

## Arbeitsweise
- Vor dem Start die passenden Dokumente in `docs/planung/` und den jeweiligen Arbeitsauftrag in `docs/auftraege/` lesen
- Hardware-Wissen und Stolperfallen in `docs/HARDWARE.md` festhalten; den aktuellen Stand am Ende jeder Sitzung in `docs/HANDOVER.md`
- Spiellogik gehört in `crates/core` (no_std, ohne Hardware-Abhängigkeiten) und wird dort mit Unit-Tests abgedeckt
- Referenz für Verhalten und Hardware-Init: TamaPoke (github.com/thevaan/TamaPoke, MIT). Übernommene Init-Sequenzen in den Credits nennen
