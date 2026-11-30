# Export-Anleitung: Murlocs, Ei und Schrift aus World of Warcraft für MurlocGotchi

Diese Anleitung ist für Spielerinnen und Spieler, die ihr Gerät selbst gebaut haben und die Platzhalter-Figuren durch eigene Bilder ersetzen wollen. Sie beschreibt **wow.export 0.2.21** (Windows); in anderen Versionen können Namen und Knöpfe anders heißen. Dieselbe Anleitung steht auf der Installer-Seite (`export-guide.html`).

## Kurz gesagt

MurlocGotchi läuft auch ohne all das: Jedes Bild hat eine selbst gezeichnete Platzhalter-Figur. Wer World of Warcraft besitzt, kann sie durch die Murlocs, das Ei und die Schrift aus dem eigenen Spiel ersetzen. Der Installer führt in vier Schritten durch die Einrichtung: 1 Flashen, 2 Standarddateien auf die Karte, 3 Importieren, 4 Kopieren. Diese Anleitung bereitet **Schritt 3** vor und beschreibt Schritt 4 am Ende. Die Handgriffe für deine eigenen Bilder:

1. **Exportieren (diese Anleitung):** Mit dem Programm wow.export legst du Murlocs, Ei und Schrift in einen Ordner auf deinem Computer.
2. **Importieren (Schritt 3):** Auf der Seite „Importieren“ des Installers wählst du diesen ganzen Ordner. Die Seite wandelt die Modelle in kleine Bilderfolgen für das Display um.
3. **Kopieren (Schritt 4):** Die fertigen Dateien gehen per USB-Kabel auf die SD-Karte im Gerät, nachdem die Standarddateien (Schritt 2) schon dort liegen.

Nichts davon ist Pflicht. Was du nicht exportierst, bleibt der Platzhalter.

## Was du brauchst

- **Eine WoW-Installation auf diesem Computer, am besten der Retail-Client.** Das Spiel baut auf den Retail-Modellen auf: `babymurloc` in sechs Farben und `murloc2` (der Erwachsene) in zehn Skins, von denen das Spiel sechs nutzt. Ältere Clients (Classic und andere) haben andere Murloc-Modelle mit anderen Namen und Farben und werden nicht unterstützt. wow.export liest die Dateien direkt aus dem Spielordner, das Spiel muss dafür nicht laufen.
- **wow.export** (kostenlos, siehe unten) und **Chrome oder Edge** für den Importer.
- **Etwas Platz und Zeit:** Der Export aller Modelle ist rund 30 MB groß. Der erste Start von wow.export lädt eine Dateiliste aus dem Netz und braucht deshalb Internet; danach geht es auch ohne.

## Was ist wow.export, und wo bekommst du es?

wow.export ist ein freies Programm von Dritten (Kruithne, Marlamin und Mitwirkende, MIT-Lizenz). Es liest die Dateien deiner eigenen WoW-Installation und speichert Modelle, Bilder und Schriften in gängigen Formaten. Es gehört **nicht** zu MurlocGotchi und wird hier **nicht** angeboten oder mitgeliefert. Lade es nur von der offiziellen Projektseite:

- Projektseite: [kruithne.net/wow.export](https://www.kruithne.net/wow.export/)
- Quellcode und Downloads: [github.com/Kruithne/wow.export](https://github.com/Kruithne/wow.export)

## Deine Dateien bleiben bei dir

- Der Export liegt auf deiner Festplatte. Weder wow.export noch der Importer schickt Spieldateien irgendwohin.
- Der Importer läuft **in deinem Browser**: Er liest den Ordner nur lokal. Chrome fragt beim Ordnerwählen vielleicht „Dateien auf diese Website hochladen?“ – das ist nur der übliche Wortlaut des Browsers, es wird nichts hochgeladen.
- Gib die exportierten Dateien nicht weiter und lade sie nirgends hoch. Sie gehören Blizzard (siehe „Rechtliches“).

## wow.export einrichten (einmalig)

1. wow.export von der Projektseite laden und starten (`wow.export.exe`).
2. Auf dem Startbildschirm **Open Local Installation (Recommended)** wählen und den WoW-Ordner angeben, also den Ordner, in dem `_retail_` (oder `_classic_era_`) und die Datei `.build.info` liegen, zum Beispiel `C:\Program Files (x86)\World of Warcraft`. Nicht den Unterordner `_retail_` selbst.
3. Auf dem Bildschirm **Select Build** den Client wählen, dessen Dateien du nutzen willst (zum Beispiel Retail). Beim ersten Mal lädt wow.export Listen und liest den Spielspeicher ein; das dauert einige Minuten. Danach siehst du oben die Reiter (**Models**, **Textures**, **Fonts** …).
4. **Einstellungen prüfen:** Oben rechts in der Leiste (neben dem Fragezeichen) das Menü öffnen und **Manage Settings** wählen. Dort:
   - **Export Directory:** der Ordner, in den exportiert wird. Standard ist `C:\Users\<Name>\wow.export`. Am besten ein Pfad ohne Leerzeichen. Genau diesen Ordner wählst du später im Importer.
   - **Load Model Skins (Requires Restart):** muss **Enable** sein (ist es standardmäßig). Ohne das gibt es die Liste der Farben nicht. Nach einer Änderung wow.export neu starten.
   - Alle anderen Einstellungen können bleiben, wie sie sind (auch „Enable Shared Textures“). Mit **Apply** speichern.

## Was exportiert werden muss (die Liste)

Alles in der Tabelle suchst du im Reiter **Models** (die Schrift im Reiter **Fonts**) im Eingabefeld über der Liste. Pro Zeile ist ein Export nötig. **Nichts ist Pflicht**; je mehr du exportierst, desto mehr echte Figuren hat das Spiel.

| Was | Suchbegriff (Feld „Filter models…“) | Modell in der Liste | Skin in der Liste „Skins“ | Pflicht? | Ergebnisdatei im Export-Ordner |
|---|---|---|---|---|---|
| Ei | `eggcreature` | `creature/egg/eggcreature.m2` | `eggcreature01` | empfohlen | `eggcreature01.gltf` |
| Baby-Murloc, blau | `babymurloc` | `creature/murloc/babymurloc.m2` | `murlocbabyblue` | optional | `babymurloc_murlocbabyblue.gltf` |
| Baby-Murloc, grün | wie oben | wie oben | `murlocbabygreen` | optional | `babymurloc_murlocbabygreen.gltf` |
| Baby-Murloc, orange | wie oben | wie oben | `murlocbabyorange` | optional | `babymurloc_murlocbabyorange.gltf` |
| Baby-Murloc, rosa | wie oben | wie oben | `murlocbabypink` | optional | `babymurloc_murlocbabypink.gltf` |
| Baby-Murloc, lila | wie oben | wie oben | `murlocbabypurple` | optional | `babymurloc_murlocbabypurple.gltf` |
| Baby-Murloc, weiß | wie oben | wie oben | `murlocbabywhite` | optional | `babymurloc_murlocbabywhite.gltf` |
| Erwachsener, blau (vom blauen Baby) | `murloc2` | `creature/murloc2/murloc2.m2` | `murloc2_blue` | optional | `murloc2_blue.gltf` |
| Erwachsener, grün (vom grünen Baby) | wie oben | wie oben | `murloc2_green` | optional | `murloc2_green.gltf` |
| Erwachsener, orange (vom orangen Baby) | wie oben | wie oben | `murloc2_orange` | optional | `murloc2_orange.gltf` |
| Erwachsener, **purple** (vom **rosa** Baby) | wie oben | wie oben | `murloc2_purple` | optional | `murloc2_purple.gltf` |
| Erwachsener, **darkpurple** (vom **lila** Baby) | wie oben | wie oben | `murloc2_darkpurple` | optional | `murloc2_darkpurple.gltf` |
| Erwachsener, weiß (vom weißen Baby) | wie oben | wie oben | `murloc2_white` | optional | `murloc2_white.gltf` |
| Gegner Wildschwein | `boar` | `creature/boar/boar.m2` | irgendein Eintrag | optional | `boar….gltf` |
| Gegner Wolf | `wolf` | `creature/wolf/wolf.m2` | irgendein Eintrag | optional | `wolf….gltf` |
| Gegner Kobold | `kobold` | `creature/kobold/kobold.m2` | irgendein Eintrag | optional | `kobold….gltf` |
| Gegner Krabbe | `crab` | `creature/crab/crab.m2` | irgendein Eintrag | optional | `crab….gltf` |
| Gegner Spinne | `spider` | `creature/spider/spider.m2` | irgendein Eintrag | optional | `spider….gltf` |
| Schrift (Reiter **Fonts**) | `frizqt` | `fonts/frizqt__.ttf` | entfällt | optional (sonst eingebaute Schrift) | `frizqt__.ttf` |
| Kampf-Symbol (Duellflagge, Weltobjekt) | `duelingflag` | `world/generic/passivedoodads/duelingflag/duelingflag.m2` | entfällt (falls die Liste Einträge zeigt, der erste) | optional (sonst das gezeichnete Schwert-Symbol) | `duelingflag.gltf` |

Hinweise zur Tabelle:

- **Wohin die Dateien kommen:** wow.export legt sie in einen Ordner, der dem Modellpfad folgt: das Ei nach `creature/egg/`, die Baby-Murlocs nach `creature/murloc/`, die Erwachsenen nach `creature/murloc2/`, die Schrift nach `fonts/`, die Flagge nach `world/generic/passivedoodads/duelingflag/`. Zu jeder `.gltf` gehören eine `.bin`, mehrere `_anim….bin` und die `.png`-Texturen.
- **Der Skin ist die Farbe.** Jedes Modell hat in der Liste „Skins“ (rechte Seitenleiste) mehrere Einträge, zum Beispiel `murlocbabyblue (1234)`: erst der Name, dahinter in Klammern eine Nummer. Pro Export gilt immer **ein** Skin, also machst du für jede Farbe einen eigenen Export.
- **Geprüft** ist der Export der Zeilen Ei, sechs Baby-Farben (blau, grün, orange, rosa, lila, weiß), sechs Erwachsene (blau, grün, orange, purple, darkpurple, weiß) und die Duellflagge, jeweils aus einem Retail-Client. Die Gegner sind bisher nur mit umbenannten Murlocs getestet; bei echten Tieren können einzelne Animationen fehlen (dann bleibt dieses Bild der Platzhalter).
- **Sechs Farben, dieselbe Nummer für Baby und Erwachsenen.** Der Erwachsene einer Farbe wächst aus dem Baby dieser Farbe. Nur zwei Namen weichen in Retail ab: Der Erwachsene des **rosa** Babys heißt dort `purple`, der des **lila** Babys `darkpurple`; der Importer weiß das. Die anderen Skins von `murloc2` (`fel`, `murk`, `red`, `yellow`) werden **nicht gebraucht**: Exportierst du sie trotzdem, listet der Importer sie unter „Ignoriert“ mit „Skin wird vom Spiel nicht verwendet“.
- **Die kleinen Zusatzbilder** im Export (`shockwave1.png`, `waterblobs1.png`, `tophat.png`, `armorreflect4.png`) gehören zu den Modellen und sind harmlos. Die Flagge bringt zwei Partikel-Texturen mit (`partrock.png`, `dust2b.png`); der Importer braucht sie nicht und listet sie unter „Ignoriert“.

### Welche Namen der Importer versteht

Die Seite ordnet die Modelle nach dem Dateinamen der `.gltf` (Groß- und Kleinschreibung egal):

- **Murloc:** „murloc“ steckt im Namen. Steckt „baby“ darin, ist es ein Baby, sonst ein Erwachsener. Die **Farbe** ist der Rest des Namens, wenn man „murloc“, „baby“, „sahaugin“, „skin“ und Zahlen weglässt. Beim Baby: `blue`, `green`, `orange`, `pink`, `purple`, `white` (Skins 0 bis 5). Beim Erwachsenen: `blue`, `green`, `orange`, `purple`, `darkpurple`, `white` (Skins 0 bis 5, also ist `purple` der Erwachsene des rosa Babys, Skin 3, und `darkpurple` der des lila Babys, Skin 4). Jede andere Farbe (`fel`, `murk`, `red`, `yellow`, `gray`, `black` …) nutzt das Spiel nicht und wird mit dem Grund ignoriert. Bleibt nichts übrig (`murloc_sahauginskin`), ist der Erwachsene grün.
- **Ei:** der Name ist `eggcreature` mit Ziffern (`eggcreature01`).
- **Gegner:** „boar“, „wolf“, „kobold“, „crab“ oder „spider“ steckt im Namen oder im Namen des Ordners.
- **Kampf-Symbol:** der Name der `.gltf` beginnt mit `duelingflag` oder der Ordner heißt `duelingflag`. Daraus wird `icons/afight.mgi`, das Bild des Kampf-Knopfs.
- **Schrift:** jede `.ttf`-Datei; `frizqt__.ttf` hat Vorrang.

### Was mindestens sinnvoll ist

Ei, ein Baby und ein Erwachsener in **derselben** Farbe (zum Beispiel blau) und die Schrift. Das Spiel schlüpft nur Baby-Farben, für die Bilder auf der Karte liegen; fehlt einem Erwachsenen die Farbe des Tiers, nimmt es die erste vorhandene Farbe.

## Schritt für Schritt: einmal die Export-Einstellungen im Reiter „Models“

Das musst du nur einmal tun; wow.export merkt es sich.

1. Oben auf den Reiter **Models** klicken.
2. In der rechten Seitenleiste unter der Überschrift **Export**:
   - **Textures** ankreuzen (ist standardmäßig an). Ohne Texturen wird der Murloc grau.
   - **Texture Alpha** an lassen.
   - **Export animations** ankreuzen. **Das ist standardmäßig aus** und erscheint erst, wenn das Format glTF gewählt ist und ein Modell ausgewählt wurde. Ohne Animationen kann der Importer nichts machen.
3. Unten rechts ist der Export-Knopf. Daneben sitzt ein kleiner **Pfeil**: Darauf klicken und **Export glTF** wählen (die Voreinstellung ist **Export OBJ**, das geht nicht; auch **Export GLB** versteht der Importer noch nicht). Danach steht auf dem Knopf selbst „Export glTF“.
4. In der Seitenleiste unter **Preview** muss **Auto Preview** angekreuzt sein (ist es standardmäßig): Nur dann zeigt die Liste „Skins“ die Farben des gerade gewählten Modells.

## Schritt für Schritt: ein Murloc (jede Farbe einzeln)

Das Beispiel ist das blaue Baby; für alle anderen Zeilen der Tabelle genauso.

1. Im Reiter **Models** ins Feld **Filter models…** `babymurloc` tippen.
2. In der Liste auf `creature/murloc/babymurloc.m2` klicken. Rechts erscheint das Modell in der Vorschau, in der Seitenleiste füllt sich die Liste **Skins**.
3. In **Skins** den Eintrag `murlocbabyblue (…)` anklicken. Die Vorschau zeigt jetzt den blauen Murloc. Prüfe, dass die Farbe stimmt und das Modell nicht schwarz oder grau ist.
4. Auf den Knopf **Export glTF** klicken. Unten läuft eine Meldung mit dem Fortschritt; warte, bis sie fertig ist.
5. Für die nächste Farbe im selben Modell einfach in **Skins** einen anderen Eintrag wählen und wieder exportieren. Für den Erwachsenen im Filter `murloc2` eintippen und `creature/murloc2/murloc2.m2` wählen (nicht `murloc2maria`, `murloc2shark` und die anderen). Von seinen zehn Skins brauchst du sechs: `blue`, `green`, `orange`, `purple`, `darkpurple` und `white`.

**Wichtig:** Wähle den Skin, bevor du exportierst, und klicke dazwischen nicht ein anderes Modell an. Der gewählte Skin gilt nur für das Modell, das gerade in der Vorschau ist.

### Das Ei

Genauso mit dem Filter `eggcreature`, dem Modell `creature/egg/eggcreature.m2` und dem Eintrag `eggcreature01`. (Das Modell `eggcreature_white` ist ein anderes Ei, das der Importer nicht braucht.)

### Die Gegner (optional)

Genauso mit den Filtern `boar`, `wolf`, `kobold`, `crab` und `spider` und den Modellen aus der Tabelle. Es genügt irgendein Skin je Tier.

### Die Duellflagge (optional)

Das Bild des Kampf-Knopfs: Filter `duelingflag`, Modell `world/generic/passivedoodads/duelingflag/duelingflag.m2` (ein Weltobjekt, keine Kreatur), mit **Export animations** und **Export glTF** wie bei den Murlocs. Der Importer macht daraus ein einziges Standbild (die Flagge mit den gekreuzten Schwertern, von der Seite); der Klip „Stand“ muss im Export sein.

## Schritt für Schritt: die Schrift

1. Oben auf den Reiter **Fonts** klicken.
2. Ins Feld **Filter fonts…** `frizqt` tippen und `fonts/frizqt__.ttf` anklicken.
3. Unten auf **Export Selected** klicken. Die Datei landet als `fonts/frizqt__.ttf` im Export-Ordner.

## So sieht der Export-Ordner danach aus

Rechtsklick in der Liste und **Open export directory**, oder im Explorer `C:\Users\<Name>\wow.export` öffnen:

```
wow.export/
  creature/
    egg/
      eggcreature01.gltf        (+ .bin und .png)
    murloc/
      babymurloc_murlocbabyblue.gltf       (+ .bin, viele _anim….bin)
      murlocbabyblue.png, murlocbabygreen.png …    (die Texturen)
    murloc2/
      murloc2_blue.gltf                    (+ .bin, viele _anim….bin)
      murloc2_darkpurple.gltf, …
      murloc2_blue.png, armorreflect4.png …   (die Texturen)
  fonts/
    frizqt__.ttf
  world/
    generic/
      passivedoodads/
        duelingflag/
          duelingflag.gltf      (+ .bin und .png)
```

Zu jeder `.gltf` gehören eine `.bin`, mehrere `_anim….bin` (die Animationen) und mindestens eine `.png` (die Textur). Der Importer sucht sie selbst; sie dürfen im selben oder in einem Nachbarordner liegen. Die Ordnernamen sind egal, nur die Dateinamen zählen.

## Importieren

1. Öffne die Seite **Importieren** im Installer (Schritt 3).
2. **Ordner wählen…** und den **ganzen** Export-Ordner wählen (`wow.export`), oder den Ordner auf die Seite ziehen. Nicht einen einzelnen Unterordner.
3. Die Seite zeigt eine Tabelle **Gefunden**: jedes erkannte Modell mit einem Haken, dazu Dateizahl, geschätzte Größe und Dauer. Was die Seite nicht braucht, steht eingeklappt unter **Ignoriert** mit dem Grund.
4. Mit **Alle ausgewählten importieren** startet die Umwandlung. Die Seite bleibt bedienbar, jedes Element zeigt seinen Stand. Das dauert je nach Rechner Sekunden bis wenige Minuten (zum Vergleich: alle 15 Elemente eines echten Exports in etwa 4 Sekunden auf einem Rechner ohne Grafikkarte). Danach siehst du Vorschaubilder.
5. Die Optionen über der Tabelle kannst du meist aus lassen: **Zubehör** (Hut, Stock), **Kampf-Animationen** (Angriff, Treffer, Verteidigen, Zaubern und K.o. für den Kampf-Bildschirm; etwa 0,5 MB mehr je Farbe) und **Zeitverdichtung** (weniger Bilder je Animation, derselbe Clip in kürzerer Zeit: kleinere Dateien und schnelleres Kopieren, aber ruckeliger). Unter **Einzelne Animationen rückwärts abspielen** kannst du Animationen ankreuzen, deren Bilder in umgekehrter Reihenfolge laufen sollen (meist nicht nötig).
6. Der Importer schreibt immer auch die Animationen **krank** (`stun`, das Bild, wenn es dem Murloc schlecht geht) und, nur beim Erwachsenen, **Entwicklung** (`evolve`, ein kurzer Tanz, den das Spiel mit Blitzen und Sternen schmückt). Dazu misst er auf den fertigen Bildern, wo Kopf, Füße und Schild sind, und legt die Zahlen in die kleine Datei `meta.mgm` neben den Bildern; das Spiel zeichnet Herzen, Zzz, Blasen und das Schild dort. In der **Vorschau** siehst du die Punkte: ein gelbes Kreuz ist der Scheitel (stehend, liegend, krank), ein grünes der Boden zwischen den Füßen, der rote Punkt der Mund, der blaue Kasten der Körper, der graue alles, was eine Animation zeichnet, der orange das Schild. Liegt ein Punkt offensichtlich falsch, geht nichts kaputt: das Spiel zeichnet seine Effekte dann nur an der falschen Stelle. Die Tabelle **Alle Dateien** nennt je Animation die Dauer und, wenn sie schneller oder rückwärts läuft, das Tempo.

## Auf das Gerät kopieren (Schritt 4)

1. Gerät per USB an den Computer, das Spiel muss laufen.
2. Die **Standarddateien** (Schritt 2 auf der Startseite, „Dateien per USB kopieren“) müssen **vorher** schon auf der Karte liegen; sonst fehlen Töne, Symbole und Hintergründe, und kämen sie erst nach deinen Dateien, überschrieben sie deine eigenen Bilder wieder.
3. Auf der Seite „Importieren“ den Knopf **Per USB auf die Karte kopieren**. Die Dateien ersetzen die gleichnamigen Standardfiguren.
4. Warten: Das Ei, sechs Babys, sechs Erwachsene, die Flagge und die Schrift zusammen sind rund 10,4 MB und brauchen etwa 250 Sekunden. Das Gerät prüft jede Datei und startet am Ende neu.

Alternativ gibt es **Als ZIP speichern** und **In einen Ordner schreiben**; die brauchst du nur, wenn du die Karte selbst beschreiben kannst.

## Was passiert, wenn etwas fehlt?

Nichts geht kaputt. Das Spiel nimmt für alles, was fehlt, den Platzhalter:

| Fehlt | Folge |
|---|---|
| ein Modell, eine Farbe, ein Gegner | Dieses Bild bleibt die selbst gezeichnete Platzhalter-Figur. Das Spiel schlüpft nur Baby-Farben, die auf der Karte liegen; ein Erwachsener ohne seine Farbe bekommt die erste vorhandene. |
| eine einzelne Animation im Modell (zum Beispiel „Stun“) | Nur dieses Bild bleibt Platzhalter; der Bericht nennt es („Nicht im Modell, bleibt Platzhalter“). Fehlt die Animation „krank“ (`stun`), zeigt das Spiel die traurige (`sad`); fehlt „Entwicklung“ (`evolve`), tanzt der Murloc wie beim Spielen (`play`). |
| das Ei | Das Spiel zeigt das Platzhalter-Ei. |
| die Duellflagge | Der Kampf-Knopf zeigt das gezeichnete Schwert-Symbol. |
| eine Textur | Das Modell wird grau gezeichnet; die Seite warnt („Textur fehlt“). |
| die Schrift | Die eingebaute Schrift (nur Großbuchstaben). |
| die SD-Karte ganz | Das Spiel läuft mit einfachen Formen. |

## Häufige Probleme

- **Der Murloc ist grau oder schwarz.** Beim Export war **Textures** aus, oder die `.png` liegt nicht beim Modell. Prüfe, ob zu jeder `.gltf` eine passende `.png` im Ordner liegt, und exportiere das Modell noch einmal mit **Textures** an. Der Importer warnt mit „Textur fehlt (wird grau gezeichnet)“.
- **Die Animation fehlt / „kein passender Clip im Modell“.** Beim Export war **Export animations** aus, oder du hast **OBJ** statt **glTF** gewählt. Hole das nach (Abschnitt „Export-Einstellungen“) und exportiere erneut. `.obj`-, `.glb`- und `.blp`-Dateien übergeht der Importer mit einem Hinweis.
- **Die Liste „Skins“ ist leer.** „Load Model Skins“ ist in den Einstellungen aus (dann wow.export neu starten), oder die Vorschau hat das Modell noch nicht geladen: kurz warten, **Auto Preview** prüfen.
- **Ein Skin steht unter „Skin wird vom Spiel nicht verwendet“.** Der Importer kennt nur die sechs Farben und die Namen aus „Welche Namen der Importer versteht“; `fel`, `murk`, `red` und `yellow` sollen weggelassen werden. Ist es eine Farbe, die du brauchst, prüfe den Namen: Der Erwachsene des rosa Babys ist `murloc2_purple`, der des lila Babys `murloc2_darkpurple`. Benenne die `.gltf` falls nötig um (nur diese Datei; sie verweist selbst auf ihre `.bin` und `.png`).
- **Zwei Modelle belegen denselben Platz.** Von zwei Eiern, zwei Schriften oder zwei Modellen derselben Stufe und Farbe ist nur das erste angehakt. Wer das andere ankreuzt, nimmt das erste heraus.
- **Die Seite findet nichts.** Du hast vermutlich einen Unterordner gewählt oder in OBJ exportiert. Wähle den ganzen Export-Ordner.
- **Die Vorschau in wow.export ist schwarz oder leer.** Meist ein Grafikproblem von wow.export: das Programm neu starten und das Modell erneut wählen; die Support-Seite von wow.export hilft weiter.
- **Der Importer startet nicht oder kopiert nicht.** Kopieren und Ordnerwählen gehen nur in Chrome oder Edge am Computer.

## Rechtliches

- Du brauchst eine **eigene Kopie** von World of Warcraft. Die Dateien aus deiner Installation sind nur für deinen **persönlichen Gebrauch** auf deinem eigenen Gerät gedacht.
- MurlocGotchi ist ein privates Fan-Projekt. Es ist **nicht mit Blizzard Entertainment verbunden und nicht von Blizzard unterstützt**. World of Warcraft, die Namen der Figuren und zugehörige Marken gehören Blizzard Entertainment beziehungsweise ihren jeweiligen Inhabern.
- **Dieses Projekt enthält keine Dateien aus dem Spiel.** Der Installer liefert nur selbst gezeichnete Platzhalter. Exportierte Modelle, Bilder und Schriften bleiben auf deinem Computer (und auf dem SD-Karten-Gerät, das du selbst benutzt); gib sie nicht weiter, lade sie nicht hoch und lege sie nicht in ein Repository.
- wow.export ist ein eigenständiges Programm Dritter mit eigener Lizenz; für seine Nutzung gelten dessen Bedingungen.

## Prüfliste vor dem Importieren

- [ ] wow.export zeigt unter **Manage Settings** das gewünschte **Export Directory**.
- [ ] Im Reiter **Models**: **Textures** an, **Export animations** an, Knopf auf **Export glTF**.
- [ ] Ei, die sechs Baby-Farben und die sechs Erwachsenen-Skins (`blue`, `green`, `orange`, `purple`, `darkpurple`, `white`) exportiert (jede Farbe ein eigener Export, Skin vorher gewählt); `fel`, `murk`, `red` und `yellow` werden nicht gebraucht.
- [ ] Optional: Gegner, die Duellflagge `duelingflag` und die Schrift `frizqt__.ttf` (Reiter **Fonts**).
- [ ] Im Export-Ordner liegen zu jeder `.gltf` auch `.bin` und `.png`.
- [ ] Auf der Seite „Importieren“ den **ganzen** Export-Ordner gewählt; die Tabelle „Gefunden“ zeigt Haken bei allen Wunsch-Elementen.
- [ ] Zuerst die Standarddateien (Schritt 2), danach die eigenen Dateien (Schritt 4) per USB kopiert.
