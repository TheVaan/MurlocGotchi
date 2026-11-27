# Hardware-Wissen: Waveshare ESP32-S3-Touch-AMOLED-1.75

Quelle: TamaPoke `pin_config.h` (auf dem Board verifiziert), Arduino_GFX, SensorLib, Espressif esp-bsp. Alles, was unten mit **[ungeprüft]** markiert ist, stammt aus dem Gedächtnis/der Referenz und wurde in diesem Repo noch **nicht** auf dem Board bestätigt.

## Pins
| Funktion | Pin |
|---|---|
| Display QSPI SDIO0–3 | GPIO 4 / 5 / 6 / 7 |
| Display SCLK / CS / RST | 38 / 12 / 39 |
| I2C SDA / SCL | 15 / 14 (geteilt, Timeout ca. 50 ms) |
| Touch INT (active-low) / RST | 11 / 40 |
| ES8311 MCLK / BCLK / WS / DOUT / DIN | 42 (nicht 16!) / 9 / 45 / 8 / 10 |
| Verstärker-Enable (PA) | 46 |
| SD CLK / CMD / DATA / CS | 2 / 1 / 3 / 41 |

## I2C-Adressen
| Chip | Adresse |
|---|---|
| CST9217 Touch | 0x5A |
| ES8311 Audio | 0x18 |
| AXP2101 PMU | 0x34 (geprüft: antwortet, Chip-ID 0x4A) |
| PCF85063 RTC | 0x51 (geprüft: Zeit lesen und setzen, hält über MCU-Reset) |
| QMI8658 IMU | 0x6B (geprüft: Chip-ID 0x05, Beschleunigung gelesen) |
| TCA9554 IO-Expander | 0x20 (antwortet; Zuordnung vermutet) |
| ES7210 Mikrofon-ADC | 0x40 (antwortet; wird nicht verwendet) |

Bus-Scan am 2026-11-26 (400 kHz, GPIO 15/14): `18 20 34 40 51 5A 6B`. Die Zuordnung von 0x20, 0x40 und 0x6B stammt aus den üblichen Standardadressen der Chips, nicht aus einer Chip-ID-Abfrage.

## Init-Reihenfolge
1. I2C-Bus (Shared-Bus) starten
2. AXP2101: BLDO1 auf 3,3 V und einschalten (**vor** dem Display), PWR-Taster-IRQ aktivieren
3. Display: RST-Puls, CO5300-Init-Sequenz (QSPI), Helligkeit
4. Touch: Init mit bis zu 3 Versuchen (150 ms Pause), danach Hardware-Reset über TP_RESET (GPIO 40)
5. Audio: ES8311-Init, MCLK 42, PA (GPIO 46) erst für die Wiedergabe einschalten

## Stolperfallen
1. **Display-Strom:** OLED-VDD hängt an BLDO1; ohne 3,3 V davor bleibt das Panel nach einem PMU-Reset schwarz
2. **CO5300 (geprüft):** QSPI **40 MHz** (80 MHz verfälscht das Bild, siehe Display-Abschnitt unten), 466×466, Spalten-Offset 6 (Kreis am Rand voll sichtbar), RGB565-Vollbild = 434 KB → PSRAM
3. **I2C geteilt** zwischen Touch, AXP2101, PCF85063, ES8311, QMI8658, TCA9554
4. **CST9217:** erste Init schlägt manchmal fehl; nach der ID-Abfrage bleibt der Chip im Kommandomodus → Reset nach dem Init; X und Y spiegeln (Panel 180° gedreht); nur lesen, wenn INT ausgelöst hat
5. **ES8311 (geprüft):** MCLK = GPIO 42, Init-Sequenz aus TamaPoke `audio.cpp`; der Codec nimmt seinen Takt aus dem BCLK. Details im Abschnitt „Audio ES8311“
6. **AXP2101:** Akkustand höchstens alle ~2 s abfragen (`BatteryCache`), sonst flackert die Anzeige
7. **PSRAM (geprüft):** Das Board hat 8 MB **Octal**-PSRAM. esp-hal 1.0 nimmt standardmäßig `quad`; deshalb `ESP_HAL_CONFIG_PSRAM_MODE = "octal"` in `firmware/.cargo/config.toml`. Die 434-KB-Framebuffer-Allokation (`Vec<u16>`, 466×466) funktioniert damit. Die esp-hal-Docs verlangen für PSRAM-Code einen Release-Build
8. **USB-Log:** `esp-println` liest das Log-Level zur Compile-Zeit aus `ESP_LOG` (gesetzt in `.cargo/config.toml`); ohne die Variable bleibt das Log stumm
9. **USB-Log unter WSL/usbipd:** Der USB-Serial-JTAG-Puffer wird über USB/IP langsam geleert, zerstückelte `println!`-Ausgaben verlieren Bytes (es kamen nur Präfixe an). Zuverlässig ist eine Zeile pro Schreibaufruf (Stack-Puffer, `esp_println::print!("{}", zeile)`), ohne Farbcodes (Feature `colors` aus)

## Display CO5300 über QSPI (geprüft am 2026-11-26)
- **Verdrahtung:** SPI2, SCLK 38, CS 12, SIO0–3 = GPIO 4/5/6/7 (alle über die GPIO-Matrix), RST 39; esp-hal `Spi` + `with_dma(DMA_CH0)`, Modus 0
- **Befehle:** ein Befehl = Opcode `0x02`, Adresse `00 cmd 00` (24 Bit), Daten einzeilig; alles mit `half_duplex_write` auf `DataMode::Single`
- **Pixel:** Opcode `0x32` einzeilig, Adresse `00 2C 00` beim ersten Block, `00 3C 00` für jeden Folgeblock (Fortsetzung), Daten auf vier Leitungen (`DataMode::Quad`). Ein esp-hal-DMA-Transfer fasst höchstens 32 736 Byte; ein Vollbild sind 14 Blöcke mit je eigenem CS
- **Quelle direkt aus dem PSRAM:** `DmaTxBuf` über Teilstücke des Framebuffers (`unsafe`-Slices, jeder Block wird mit `wait()` abgeschlossen), esp-hal schreibt den Daten-Cache dabei selbst zurück. Kein Bounce-Puffer nötig
- **Byte-Reihenfolge:** Das Panel erwartet RGB565 mit dem High-Byte zuerst. Der Framebuffer (`Vec<u16>`) hält deshalb Pixel byte-vertauscht (`rgb565()` in `firmware/src/display.rs`), sonst stimmen Farben nicht
- **Takt:** **80 MHz geht nicht.** Das Bild ist dann verfälscht (nur Schwarz, Weiß, Grün, Pink, Blau in falschen Mustern; das orange Quadrat blinkt rosa), obwohl jeder Transfer `Ok` meldet und 60 fps gemessen werden. 40 MHz ist sauber. Dazwischen gibt es nichts: der SPI-Teiler von esp-hal geht von 80 MHz in ganzzahligen Schritten
- **Rücklesen geht nicht:** Opcode `0x03` + Adresse `00 reg 00` mit 0 oder 8 Dummy-Takten, einzeilig auf SIO0 oder SIO1, liefert für COLMOD (0x0C) und ID (0xDA) nur `00`. Diagnose also nur über das Bild
- **Zeit pro Vollbild:** 24 ms Flush bei 40 MHz (≈ 18 MB/s), mit Zeichnen und PMU-Abfrage ≈ 36 fps ungebremst
- **Tearing (beobachtet):** Das Panel liest sein RAM unsynchronisiert aus, während geschrieben wird; ein TE-Pin ist auf diesem Board nicht herausgeführt (keiner in der Pin-Liste, keiner in der ESPHome-Beschreibung). Ungebremste 36 fps ergeben ein unregelmäßiges Muster (Bild steht mal 1, mal 2 Refresh-Zeiten). Bei einem festen Raster von 33,3 ms (30 fps) bleibt ein Voreilen der oberen Bildhälfte etwa alle 6 s für ca. 0,5 s, weil Raster und Panel-Takt langsam gegeneinander driften. Abhilfe: nur geänderte Bereiche senden (Zeilenbänder liegen im Framebuffer zusammenhängend und gehen direkt per DMA raus), dann dauert der Flush wenige ms und die Tear-Zone schrumpft
- **Helligkeit und Aus/An (geprüft):** `0x51` (ein Byte) dimmt sichtbar und sehr deutlich; eine Dreieckswelle 0xFF ↔ 0x10 über 6 s ist praktisch bis auf fast Schwarz abgedunkelt (im Minimum nach hellem Bild kaum noch erkennbar, die Augen brauchen Zeit; für die Praxis eher Werte ab ca. 0x20 verwenden). `0x28` schaltet das Panel aus, `0x29` wieder ein; das RAM bleibt erhalten, das Bild kommt unverändert zurück. Während „aus“ wird nicht geflusht
- **CPU-Takt (geprüft):** `esp_hal::Config::default()` lässt die CPU deutlich unter 240 MHz laufen. Mit `.with_cpu_clock(CpuClock::max())` sank bei der Sprite-Szene die Arbeit pro Bild von 48 auf 31 ms (Zeichnen 35 → 22 ms, Flush 12,8 → 9,1 ms). Pixelarbeit im PSRAM ist CPU-gebunden, den Takt immer auf Maximum setzen
- **Dirty-Rect-Flush (geprüft):** `Display::flush_rect(Rect)` sendet nur den geänderten Bereich. Das Panel verlangt gerade Startkoordinaten und ungerade Endkoordinaten, das Rechteck wird dafür auf gerade Grenzen erweitert. Ein vollbreites Band liegt im Framebuffer zusammenhängend und geht als ein Block raus; schmalere Rechtecke gehen Zeile für Zeile (je ein DMA-Transfer pro Zeile, kein Bounce-Puffer). Gemessen: 243×242 px in 9,1 ms statt 24 ms für das Vollbild. Das Tearing ist damit bei einem bewegten 240×240-Sprite nicht mehr sichtbar
- **Alpha-Blit auf dem byte-vertauschten Framebuffer:** `hw-drivers::sprite::blit_be`; Sprite-Pixel bleiben native RGB565, nur das Ziel wird beim Lesen und Schreiben vertauscht. 240×240 mit Alpha kostet 11,7 ms, der Hintergrund-Restore (PSRAM → PSRAM, 117 KB) 9,9 ms
- **Log stört die Animation:** Jede Log-Zeile blockiert auf dem USB-Puffer und kostet ein bis mehrere Bilder. Im Spike nur alle 10 s loggen; die Demo-Firmware soll im Normalbetrieb nicht loggen
- **Init:** `INIT_SEQUENCE` aus `hw-drivers` läuft unverändert (Sleep-Out, 0xC4=0x80, COLMOD 0x55, TE, 0x53=0x20, Helligkeit, Display-On); Reset-Puls 10/20/120 ms

## Touch CST9217 (geprüft am 2026-11-26)
- **Verdrahtung:** I2C 0x5A am gemeinsamen Bus, INT = GPIO 11 (active low, Pull-up), RST = GPIO 40
- **Reset:** RST 10 ms auf Low, dann High und 100 ms warten genügt; eine ID-Abfrage ist nicht nötig (damit entfällt auch der Hardware-Reset „nach dem Kommandomodus“)
- **Report (bestätigt):** `[06, XH, YH, XL|YL, 00, Anzahl, AB, 00, 00, 00]` mit `x = XH<<4 | XL>>4`, `y = YH<<4 | YL&F`; `06` = gedrückt, Anzahl 1, `AB` = Gültigkeitsmarke. Das Loslassen kommt als Report mit Status `00` (Anzahl 1, `AB`). Beispiel: Druck `06 15 15 A1 …`, Loslassen `00 0E 01 03 …`
- **Spiegelung (bestätigt):** X und Y müssen gespiegelt werden (`465 − x`, `465 − y`); Punkte erscheinen in allen vier Quadranten an der Fingerposition, Farben pro Quadrant stimmen
- **Takt der Meldungen:** ein INT-Impuls pro Report, bei bewegtem Finger rund 100 pro Sekunde (728 Flanken bei einer Testrunde mit Zeichnen und Wischen)
- **Falle 1: nur nach INT-Flanke lesen.** Wer zusätzlich liest, solange INT niedrig ist (Pegel), erwischt den Controller im falschen Moment: Er hält dann die Leitung fest und der I2C-Aufruf kommt nie zurück. Beobachtet: Firmware friert nach wenigen Berührungen komplett ein (kein Panik-Text, Statuszeilen hören auf; ein Lese-Skript mit `tcsetattr` hängt dann ebenfalls). Lösung: GPIO-Interrupt auf fallende Flanke zählt die Impulse (`firmware/src/touch.rs`), gelesen wird genau einmal pro Flanke (Lesevorgänge = Flanken)
- **Falle 2: I2C-Software-Timeout setzen.** esp-hal blockiert im Standard ohne Software-Timeout für immer. `Config::with_software_timeout(SoftwareTimeout::Transaction(Duration::from_millis(50)))` macht aus dem Einfrieren einen Fehler. Gilt für den ganzen Bus (auch PMU, RTC)
- **Gesten:** `GestureDetector` aus `hw-drivers`: unter 60 px Bewegung = Tap, sonst Wisch in der dominanten Achse. Ein Finger gilt nach 120 ms ohne Report als losgelassen. Auf dem Board erkannt: Tap, Wisch links, rechts, hoch, runter (je Richtung mehrfach, ohne Fehlklassifikation)

## RTC PCF85063 (geprüft am 2026-11-26)
- **Lesen und Setzen:** 7 Byte ab Register 0x04, genau wie im Treiber. Gelesene Werte waren sofort plausibel (Datum, Wochentag, 24-h-Zeit); Setzen per Schreiben ab 0x04 mit Sekunden-Bit 7 = 0 funktioniert (Zeit sofort danach wieder lesbar)
- **Beim ersten Lesen** hielt die RTC bereits einen gültigen, aber falschen Wert (`2026-01-01 03:03:51` UTC, vermutlich aus früherer Nutzung) und lief korrekt weiter. Eine reine „Oszillator-Stopp-Flag“-Prüfung reicht deshalb nicht: Die Firmware setzt die Zeit auch bei Werten vor 2025 oder außerhalb des Kalenderbereichs (`DateTime::is_plausible`), und nur eine plausible Zeit bleibt unverändert erhalten
- **Persistenz (geprüft):** Die Zeit überlebt einen MCU-Reset (Watchdog-Reset beim Flashen und RESET-Taste). Gemessen als Abstand RTC − Host-Uhr: −245 s vor dem Neustart, −245 s danach, ebenfalls unverändert über mehr als 5 Minuten (Auflösung ±10 s). Dabei war der Akku angeschlossen; ein Test ohne Akku und ohne USB (echter Stromverlust der RTC) wurde nicht gemacht
- **Zeitzone:** Die RTC speichert UTC. Die Uhr-Demo (`firmware/src/clock.rs`) zeigt UTC + 1 h (`DISPLAY_OFFSET_S`, Winterzeit); die Sommerzeit ist im Spike nicht umgesetzt
- **Startzeit nach Verlust:** `MG_BUILD_UNIX` (Zeitpunkt des Flashens, vom Skript per `date +%s` gesetzt, sonst Zeit des Builds) in `firmware/build.rs`. Die WSL-Uhr kann nach Ruhezustand von Windows abweichen; bei diesem Test stimmten Windows- und WSL-Uhr überein
- **Bedienung der Demo:** PWR-Langdruck stellt die RTC auf Flash-Zeit + Laufzeit seit dem Start; Wischen stellt sie (links/rechts −/+ 1 Minute, runter/hoch −/+ 1 Stunde)
- **Offen:** Die RTC steht derzeit etwa 4 Minuten falsch (Abweichung konstant; Ursache vermutlich das Verstellen per Wischen beim Test, nicht aus dem Log belegt). Der Langdruck stellt sie wieder richtig. Eine Messung der Gangabweichung über Stunden fehlt

## Audio ES8311 + I2S (geprüft am 2026-11-26)
- **Verdrahtung:** I2S0, BCLK GPIO 9, WS GPIO 45, DOUT (zum Codec) GPIO 8, MCLK GPIO 42 (läuft, wird vom Init aber nicht gebraucht), Verstärker (PA) GPIO 46 (High = an), Codec I2C 0x18. DIN (GPIO 10, Mikrofon) bleibt unbenutzt. DMA-Kanal 1 (Kanal 0 gehört dem Display)
- **Format:** 16 kHz, 16 Bit, Stereo (links = rechts), Codec als I2S-Slave. esp-hal 1.0 kennt im Master nur TDM; `Config::new_tdm_philips()` + `DataFormat::Data16Channel16` + `Channels::STEREO` entspricht bei zwei Kanälen dem normalen I2S. Gemessen: 160 085 Frames in 10 s, 2,4 Mio. in ca. 150 s, 0 DMA-Fehler
- **Codec-Init (aus TamaPoke `audio.cpp`, dort auf diesem Board verifiziert):** I2S muss **vorher** laufen (BCLK/WS da). Zwei Dinge machen den Ton erst hörbar: `reg01 = 0xBF` (Takt aus BCLK, kein externer MCLK) und `reg44 = 0x58` (interne Referenz für den DAC). Ohne beide antwortet der Codec nur auf I2C. Die komplette Sequenz steht als Tabelle in `hw-drivers::es8311::INIT` (Host-Tests prüfen Reihenfolge und Masken)
- **Falle 1: Der Verstärker braucht ca. 100 ms zum Hochlaufen.** Mit nur 6 ms Wartezeit nach dem Einschalten von GPIO 46 (wie in der Referenz) gingen die ersten 60 bis 100 ms jedes Tons verloren: Der erste Jingle-Ton fehlte, ein 60-ms-Piep war gar nicht zu hören, nach dem ersten Ton waren alle weiteren sauber. Lösung: nach dem Einschalten 150 ms Stille streamen (nicht blockierend) und den Verstärker nach dem letzten Ton noch 5 s anlassen, damit schnelle Folgetöne ohne Vorlauf erklingen. Mit angeschaltetem Verstärker im Leerlauf ist nichts zu hören (kein Rauschen, kein Brummen), mit abgeschaltetem ebenfalls nicht
- **Falle 2: esp-hal meldet freien Platz im zirkulären DMA nur in ganzen Deskriptoren** (Standard 4092 Byte = 64 ms). Wer nur dann nachfüllt, wenn weniger als ein Teil des Puffers belegt ist (Vorlauf-Limit), füllt nie nach: `frames` blieb bei 0, der Verstärker ging nie aus. Lösung: kleiner Puffer (4096 Byte = 64 ms) mit kleinen Deskriptoren (`dma_circular_buffers_chunk_size!(0, 4096, 1024)`, 16 ms Granularität) und immer alles Freie nachfüllen. Nachfüllen mindestens alle ca. 48 ms (Hauptschleife und Wartezeit vor dem Frame-Raster erledigen das); ein hängender Aufruf wiederholt sonst den Puffer
- **Kurze und tiefe Töne:** Ein 880-Hz-Piep mit 20 ms ist nicht zu hören, ab ca. 40 ms schon. Töne unter ca. 600 Hz sind auf dem kleinen Lautsprecher schwach. Für Rückmeldungen mindestens 60 ms und Pausen zwischen Noten, sonst lassen sich Noten nicht zählen
- **Lautstärke:** Rechteck mit Amplitude 3500 von 32767 (ca. −19 dBFS) und DAC-Lautstärke `0xBF` (≈ 0 dB) ist angenehm; die Töne haben 64 Samples Anstieg und 96 Samples Abfall gegen Knacken (`hw-drivers::tone`)
- **Auslöser in der Demo:** Jingle beim Start (vier Töne), kurzer Piep bei jedem Tipper, zwei Töne bei jedem Wisch. Gemessen: 29 Töne = 1 Jingle + 17 Tipper + 11 Wischer, Verstärker im Leerlauf aus

## microSD (geprüft am 2026-11-26)
- **Verdrahtung und Modus:** Der Slot ist wie ein SDMMC-Slot verdrahtet (CLK 2, CMD 1, DAT0 3, DAT3/CS 41, nur DAT0 als Datenleitung). esp-hal hat keinen SDMMC-Host, deshalb läuft die Karte im **SPI-Modus** auf SPI3: CLK = SCK, CMD = MOSI, DAT0 = MISO, DAT3 = CS (GPIO 41, per GPIO gesteuert). Es sind keine zusätzlichen Pull-ups nötig
- **Start:** Mindestens 74 Takte bei hohem CS und höchstens 400 kHz (`SpiBus::write(&[0xFF; 10])`), danach erst die Karte ansprechen; Init dauerte 2–38 ms. Danach lässt sich der Takt umstellen (`ExclusiveDevice::bus_mut().apply_config`)
- **Software:** `embedded-sdmmc 0.10` (`default-features = false`, damit kein `log` mitkommt) auf `embedded-hal-bus::ExclusiveDevice`; FAT16/FAT32 bis 2 TB, kein exFAT. Dateien mit 8.3-Namen (`MG_TEST.TXT`), Verzeichnisse per `iterate_dir`, Zeitstempel über eine `TimeSource` (hier die lokale RTC-Zeit)
- **Getestet:** SDHC/SDXC-Karte mit 15 634 MB, FAT, mit macOS-Altlasten. Datei geschrieben, zurückgelesen und verglichen (OK), Wurzelverzeichnis aufgelistet (5 Einträge), 1-MiB-Datei geschrieben und gelesen. `MG_TEST.TXT` (54 Byte) bleibt auf der Karte, `MG_BENCH.BIN` wird gelöscht
- **Durchsatz (1 MiB sequenziell, mit CRC-Prüfung, alle Daten korrekt):**

| SPI-Takt | Lesen |
|---|---|
| 10 MHz | 606 KB/s |
| 20 MHz | 828 KB/s |
| 26 MHz | 912 KB/s |
| 40 MHz | 1016 KB/s |

  Schreiben: 261 KB/s bei 20 MHz. 40 MHz liegt über der Spezifikation für den Standardmodus (25 MHz), die Daten waren auf dieser Karte trotzdem korrekt; für Kompatibilität mit anderen Karten besser 20–26 MHz verwenden
- **Engpass ist die CPU, nicht die Leitung:** Bei 20 MHz könnte die Leitung 2,5 MB/s, gemessen werden 0,83. Die CRC-Prüfung in Software kostet nur etwa 8 % (ohne CRC 894 statt 828 KB/s). Pro 512-Byte-Block bleiben bei 10 MHz und bei 40 MHz fast gleich viele Mikrosekunden Festaufwand übrig (ca. 360–390 µs); das passt zu vielen kleinen Einzeltransaktionen (Befehl, Antwort, Token) und den 64-Byte-FIFO-Schritten des blockierenden SPI, ist aber nur geschlossen, nicht einzeln nachgemessen. Hebel dafür: SPI mit DMA, Mehrblock-Lesen
- **Folgerung für das Sprite-Streaming:** Ein Frame mit ca. 31 KB bei 20 fps braucht ca. 620 KB/s. Das schafft die Karte ab etwa 20 MHz, aber das blockierende Lesen belegt dabei die CPU vollständig (und Zeichnen braucht allein schon 22 ms pro Bild). Für echtes Streaming muss das Lesen über DMA im Hintergrund laufen oder die Frames werden vorab in den PSRAM geladen
- **Nicht getestet:** Karte im Betrieb ziehen und stecken, exFAT-Karten (Karten ab 64 GB sind werksseitig exFAT), SDMMC-Modus mit 1 Bit, Schreib-Dauertest

## Animation von der SD-Karte (Zwischenschritt 10b, geprüft am 2026-11-26)
- **Aufbau:** Testdatei `MG_ANIM.BIN` (24 Frames × 31 744 B = 762 KB, die Größe eines RLE-komprimierten 240×240-Frames laut Render-Test; wird beim ersten Start auf der Karte angelegt, 3,1 s Schreiben). Abgespielt wird mit 12 fps. Pro Bild: Frame lesen, gegen sein Muster prüfen, Sprite 240×240 mit Alpha zeichnen, Dirty-Rect senden. **Annahme:** Der Alpha-Blit steht für das Dekodieren eines RLE-Frames; das Dekodieren selbst wurde nicht gemessen
- **Modus „stream“ (jeden Frame von der Karte lesen, in 4-KB-Stücken, dazwischen Audio nachfüllen):** 12,0 fps, 0 verpasste Bilder, größter Bildabstand 83,3 ms. Frame lesen 40,6 ms (ca. 762 KB/s), Zeichnen 21,5 ms, Senden 9,0 ms, **Arbeit pro Bild 71,3 ms von 83,3 ms = 86 % Auslastung**. 0 Datenfehler über mehrere Minuten. Größte Pause zwischen Audio-Nachfüllungen 35 ms (Grenze 48 ms)
- **Modus „preload“ (ganze Animation einmal in den PSRAM laden, dann aus dem Speicher abspielen):** Laden 955 ms bei 797 KB/s, danach Arbeit pro Bild **33,4 ms = 40 % Auslastung** (Frame holen 2,7 ms)
- **Folgerung:** Der **SPI-Modus reicht für eine Kreatur-Animation mit 12 fps**, auch im reinen Streaming; die Reserve ist mit 12 ms aber klein, mehr als etwa eine solche Animation gleichzeitig (zweite Figur, Effekte) würde sie aufbrauchen. Preload senkt die Last auf 40 % und kostet eine Sekunde beim Animationswechsel und 31 KB × Frames PSRAM (8 MB reichen für mehrere Animationen). Für DMA oder den zweiten Kern gibt es damit keinen Zwang, nur Reserve
- **Falle: Das Status-Log blockiert die Schleife.** Alle 10 s gaben ca. 11 Log-Zeilen mit je 20 ms Pause rund 250 ms Stillstand: Die Animation hing kurz, und der 64-ms-Audio-Puffer lief leer (der Ring wiederholt dann alte Daten, hörbar als Knarzen). Behoben, indem das Log in der Animations-Demo auf zwei Zeilen kürzer ist und Audio zwischen den Zeilen nachgefüllt wird; danach läuft die Animation einwandfrei
- **Falle: Lange Blockierungen in der Hauptschleife** (Lesen, Zeichnen, Senden) müssen Audio zwischendurch nachfüllen. Beim Lesen geschieht das in 4-KB-Stücken; beim Zeichnen und Senden (zusammen ca. 31 ms am Stück) geschieht es bisher nicht
- **Offen: Audio knarzt leicht unter CPU-Last (Ursache nicht gefunden).** Gleichmäßige Ticks (659 Hz, 100 ms, alle 500 ms) während der Animation klingen unsauber, die Effekt-Piepser bei Tipper und Wisch dagegen sauber. Das Knarzen sitzt hörbar **am Ende der Töne** und alle ca. 14–15 Töne gibt es einen Stolperer. Messreihe (Phasen je 25 s, Gehör):

  | Was läuft | Knarzen |
  |---|---|
  | alles (SD lesen + zeichnen + senden) | viele Töne |
  | lesen + zeichnen | einige |
  | zeichnen + senden (ohne SD) | einige |
  | nur SD lesen | keins |
  | nur senden | keins |
  | nichts | keins |
  | nur zeichnen | leicht |
  | 21 ms rechnen ohne Speicherzugriff | leicht |
  | 21 ms PSRAM lesen | leicht (wie rechnen) |
  | 21 ms PSRAM schreiben | sehr selten |

  **Ausgeschlossen:** (1) Puffer läuft leer: kleinster Füllstand beim Nachfüllen immer ca. 21 ms, nie nahe 0, auch in knarzenden Phasen; (2) DMA-Puffer oder Deskriptoren im PSRAM: liegen im internen RAM (`0x3fc9…`); (3) SD-Lesen oder Senden allein als Ursache (beide klingen sauber). **Auffällig:** Auch reines Rechnen ohne Speicherzugriff knarzt leicht; je mehr CPU-Last, desto mehr Knarzen. Offene Vermutungen (ungeprüft): Versorgungs- oder Einstreuungseffekt durch Lastwechsel (12 Hz-Muster) auf Codec/Verstärker, der erst am Tonende (Signal fällt auf null) hörbar wird; oder ein Detail des Tonende-Pfads (Rampe, Stille) im Codec. Nächste Experimente: Verstärker an und Codec still mit CPU-Last (knarzt es auch ohne Töne?), Rampe am Tonende verlängern, DAC-Lautstärke senken, Last gleichmäßiger verteilen

## IMU QMI8658 (geprüft am 2026-11-26)
- **Adresse und Chip:** I2C 0x6B am gemeinsamen Bus, WHO_AM_I (Register 0x00) liefert 0x05. Damit ist auch die Zuordnung dieser Adresse bestätigt
- **Konfiguration (aus dem Gedächtnis, durch Messung bestätigt):** Reset (Register 0x60 ← 0xB0, 15 ms warten), CTRL1 (0x02) ← 0x40 (Adress-Auto-Inkrement, Little-Endian), CTRL2 (0x03) ← 0x16 (±4 g), CTRL7 (0x08) ← 0x01 (Beschleunigungssensor an; das Gyroskop bleibt aus). Daten: STATUS0 (0x2D) Bit 0 = neues Sample, Beschleunigung X/Y/Z ab 0x35 (je 16 Bit, Little-Endian), 8192 LSB pro g bei ±4 g
- **Selbstprüfung über die Schwerkraft:** Im Ruhezustand liegt der Betrag der Beschleunigung bei 958–970 mg, also etwa 1 g (4 % darunter, vermutlich Kalibrierung ohne Offset-Abgleich). Das bestätigt Registerwahl, Byte-Reihenfolge und Empfindlichkeit zugleich. Ein Vektor wie `[455, 96, -842] mg` zeigt, dass das Board nicht ganz flach liegt
- **Abtastrate:** Gemessen ca. 58 Samples pro Sekunde, **unabhängig vom Raten-Code** in CTRL2 (0x13, 0x15 und 0x16 versucht, alle 57–58 Hz). Die Ursache ist nicht geklärt (der Code wirkt nicht wie vermutet, oder das Sample-Flag ist anders gelagert). Für Schütteln mehr als genug, für schnellere Auswertung offen
- **Schüttel-Erkennung (`hw-drivers::shake`):** Nur der Betrag der Beschleunigung wird bewertet, die Lage des Geräts spielt keine Rolle. Ein „Treffer“ ist eine Abweichung von mindestens 500 mg von 1 g (erst nach Rückkehr auf unter 250 mg zählt der nächste); vier Treffer innerhalb einer Sekunde sind ein Schütteln, danach 1,5 s Sperre. Auf dem Board: kräftiges Schütteln wird erkannt (4 von 4 Versuchen im Zähler), Klopfen, langsames Kippen und sanftes Wackeln lösen nichts aus. Rückmeldung in der Demo: gelber Balken oben für 0,6 s und ein dreiteiliges Zwitschern
- **Nicht getestet:** Gyroskop, Neigungswinkel, Wake-on-Motion für den Schlaf, FIFO, Verhalten im fertigen Gehäuse (dort ändern sich Lage und Dämpfung), Schwellen bei unterschiedlich kräftigem Schütteln

## Schlafmodi (Aufgabe 12, geprüft am 2026-11-26)
- **Bedienung der Demo (`Demo::Sleep`):** Wisch nach unten = Leichtschlaf (höchstens 20 s), Wisch nach oben = Tiefschlaf (höchstens 30 s); Berührung weckt jeweils früher. Nach dem Aufwachen zeigt das Display 6 s lang oben einen Balken (grün = Berührung, gelb = Timer) und darunter Siebensegment-Zahlen: Schlafdauer in Sekunden (3 Stellen, aus dem RTC-Chip), Aufwach-Code (1 Stelle: 1 GPIO, 2 Timer, 3 Ext0, 0 unbekannt, 9 anderes), Zähler (2 Stellen) und ein Quadrat (grün = PSRAM-Prüfmuster unversehrt, rot = verloren, grau = nicht anwendbar). Die Rückmeldung läuft über das Display, weil das USB-Log den Leichtschlaf nicht überlebt (siehe unten)
- **Vorbereitung vor jedem Schlaf:** Verstärker aus, Display aus (`0x28`, dann Sleep-In `0x10`), Display-Spannung (BLDO1) aus, und warten, bis die Touch-INT-Leitung 100 ms lang hoch war, sonst weckt eine noch laufende Berührung sofort
- **Leichtschlaf (geprüft):** `Rtc::sleep_light` mit Timer und GPIO-Wake. Die Touch-INT-Leitung (GPIO 11, low = Report liegt an) weckt; der Flanken-Interrupt wird dafür abgeschaltet und danach wiederhergestellt, weil beide dasselbe Register der Leitung nutzen. Nach dem Aufwachen läuft das Programm einfach weiter; Display-Spannung an, Panel zurücksetzen und neu initialisieren, ganzes Bild neu senden. **Der PSRAM-Inhalt überlebt** (Prüfmuster mit 4096 Wörtern, grünes Quadrat). Gemessene Schlafdauer bei Berührung 3 bis 4 s, bei Timer 18 s (eingestellt: 20 s)
- **Tiefschlaf (geprüft):** `Rtc::sleep_deep` mit Timer und Ext0 auf GPIO 11 (ein RTC-Pin), Low-Pegel weckt. Das Aufwachen ist ein Neustart, **ca. 1 s bis das Bild da ist**. Wake-Ursache wird korrekt gemeldet (Code 3 bei Berührung, Code 2 beim Timer). Drei Variablen leben im RTC-Speicher (`#[ram(unstable(rtc_fast, persistent))]`): Magic, Zähler und Startzeit; sie überleben den Tiefschlaf (Zähler 01 → 02), und die Schlafdauer ergibt sich aus der Differenz der RTC-Chip-Zeit (Timer: 27 s bei 30 s eingestellt, Berührung: 7 s)
- **Der Schlaf-Timer ist ungenau:** Er läuft auf dem internen RC-Oszillator und war in beiden Modi etwa 10 % zu schnell (20 s → 18 s, 30 s → 27 s). Für die Uhrzeit immer den RTC-Chip PCF85063 nehmen, den Schlaf-Timer nur als grobe Weckzeit
- **Nach dem Leichtschlaf ist die USB-Schnittstelle des Chips tot:** Es kommt kein Log mehr an (0 Byte in 26 s, obwohl die Firmware läuft: Uhr zählt, Piepser kommt), und das Flashen scheitert mit „Failed to connect to the device“, weil der automatische Sprung in den Flash-Modus über dieselbe Schnittstelle läuft. Abhilfe: RESET-Taste drücken (nur RESET). Nach dem Tiefschlaf (Neustart) ist die Schnittstelle wieder da. Im fertigen Gerät ist das irrelevant, für die Entwicklung heißt es: Nach jedem Leichtschlaf-Test RESET drücken, bevor geflasht wird
- **Aufwach-Ursache nach dem Leichtschlaf:** esp-hal meldet auf dem S3 immer `Undefined` (Code 0), auch bei Timer und Berührung. Unterscheiden lässt es sich über die Schlafdauer (kürzer als der Timer = Berührung)
- **PWR-Taste als Wake-Quelle des Chips: nicht möglich, gelöst durch Abfragen (siehe nächster Abschnitt).** Der Taster und die PMU-Unterbrechung liegen am IO-Expander und sind für den ESP32 nur über I2C lesbar
- **Stromaufnahme: nicht gemessen** (kein Messgerät, der Akku hängt am Board, USB lädt). Aus dem Gedächtnis liegen die Datenblattwerte des Chips allein bei etwa 7 µA im Tiefschlaf und etwa 240 µA im Leichtschlaf; **das ist ungeprüft und ohne Display, PMU, Codec, IMU und Berührungs-Controller gerechnet**, also keine Aussage über das Board. Die Akkuanzeige der PMU ist für kurze Tests zu grob. Messung mit einem USB-Strommessgerät (am besten ohne Akku oder bei vollem Akku) nachholen
- **Nicht getestet:** Schlaf mit laufender Audiowiedergabe (der Verstärker wird vorher abgeschaltet), Wake per IMU (Wake-on-Motion) oder RTC-Alarm, Schlaf mit abgezogenem USB-Kabel über Stunden, wiederholte Zyklen (mehr als zwei hintereinander)

## Ein-/Ausschalten per PWR-Taste (geprüft am 2026-11-26)
- **Wo die Taste hängt (per Messung bestimmt):** Die PWR-Taste ist **EXIO4 des TCA9554** (I2C 0x20, Eingangsregister 0; 1 = gedrückt), die PMU-Unterbrechung ist **EXIO5** (0 = Unterbrechung liegt an). Gemessene Werte: Ruhe `0xEF`, Taste gehalten `0xFF`, gehalten mit Unterbrechung `0xDF`, losgelassen mit Unterbrechung `0xCF`. Gescannt wurden die ESP32-Pins 13, 16, 17, 18, 21, 47 und 48: **keiner sieht die Taste oder die PMU-Unterbrechung** (GPIO 13 schwebt und flackert). `QMI_INT2` hängt laut Schaltplan an GPIO 21. Folge: Ein Tastendruck kann den Chip **nicht** aus einem Schlaf wecken, in dem er keinen Code ausführt
- **PMU-Unterbrechungen (0x41 freigeben, 0x49 Status):** Bit 1 = Taste gedrückt (Flanke), Bit 0 = losgelassen, Bit 2 = langer Druck (ca. 1,5 s nach dem Drücken), Bit 3 = kurzer Druck (erst beim Loslassen)
- **Ausschalten:** AXP2101 `COMMON_CONFIG` (0x10) Bit 0 = Abschaltung (bestätigt in XPowersLib). Danach ist alles aus, auch das Display; ein PWR-Druck schaltet die PMU in Hardware wieder ein (kein Code nötig). Quellen nach dem Start: `PWRON_STATUS` (0x20) Bit 0 = Taste, `PWROFF_STATUS` (0x21) Bit 1 = Software-Abschaltung (gelesen: 001 und 002). **Der RTC-Chip PCF85063 läuft dabei weiter** (Uhrzeit und RAM-Byte in Register 0x03 bleiben erhalten, kein Oszillator-Stopp). Mit angestecktem USB-Kabel ist das Verhalten der Abschaltung nicht eigens geprüft (die Tests liefen mit Akku, meist ohne Kabel); die Firmware zeigt einen roten Banner, falls das Board 1,5 s danach noch läuft
- **Hardware-Notaus der PMU:** Wer die Taste länger als ca. 5 s hält, schaltet die PMU in Hardware aus, egal was die Firmware tut. Das ist brauchbar als Notaus und bleibt so
- **Bedienung in der Demo (`Demo::Sleep`):** PWR kurz drücken = Leichtschlaf, PWR 3 s halten = Aus (PMU-Abschaltung), PWR drücken = Wecken bzw. Einschalten, Berührung weckt ebenfalls aus dem Leichtschlaf. Das Drücken, das geweckt hat, wird ignoriert, bis die Taste losgelassen ist (sonst würde langes Halten sofort wieder ausschalten). Logik in `hw-drivers::power_button` (Kurz/Lang aus Zeitstempeln, 8 Tests), Expander in `hw-drivers::tca9554`
- **Leichtschlaf mit Abfragen:** Der Chip schläft in Naps von 100 ms (`SLEEP_POLL_MS`), danach liest er kurz die Taste (Expander) und den Touch-Controller; so wacht er beim Drücken nach höchstens ca. 0,1 s auf. **Stromaufnahme dieses Verfahrens ist nicht gemessen** (kein Messgerät), die Wachzeit pro Nap ist kurz, ein längeres Intervall spart Strom und kostet Reaktionszeit
- **Falle 1: Berührungs-Wecken verpasst Berührungen.** Die Touch-INT-Leitung weckt den Nap zwar, ist aber oft schon wieder high, wenn die Firmware danach nachsieht; mit der INT-Leitung als einziger Bedingung musste man mehrfach tippen. Lösung: nach jedem Nap den Touch-Controller lesen (liegt ein Finger auf, wecken). Danach klappte das Wecken in vier von vier Versuchen fast sofort
- **Falle 2: Die vom Chip gemeldete Nap-Dauer ist unbrauchbar.** `Rtc::current_time_us` lieferte bei Naps von 100 ms immer 0, und esp-hal meldet nach dem Leichtschlaf die Ursache `Undefined`. Ein Test „Nap kürzer als 70 ms = Berührung“ weckte deshalb **sofort** nach jedem Nap-Beginn. Aufwach-Bedingungen nur aus Zuständen ableiten (Taste, Finger), nie aus Dauer oder Ursache
- **Anzeige nach dem Wecken:** Zahlen sind Aufwach-Grund (6 = PWR, 7 = Touch), Nap-Zähler (ca. 10 pro Sekunde Schlaf) und das PSRAM-Quadrat; die erste Zahl ist ungenutzt (000)

## Spiel-Firmware (Phase 1, Aufgabe 8, geprüft am 2026-11-27)
- **Aufbau:** `firmware/src/game.rs` verbindet `murlocgotchi_core` und `murlocgotchi_ui` mit der Hardware (`Demo::Game`): Touch, Bild zum Panel, Töne, Uhr vom RTC-Chip, PWR-Taste. Die UI zeichnet direkt in den Bildpuffer der Anzeige (`Framebuffer::over`, big endian). Voll gezeichnet und gesendet wird nur, wenn sich `visual_signature` ändert (anderer Bildschirm, andere Werte); sonst nur der animierte Bereich (`animated_area`, mit Clip-Rechteck gezeichnet), alle 100 ms. Ein Host-Test beweist, dass das Teil-Zeichnen exakt dasselbe Bild ergibt wie komplettes Zeichnen
- **Falle: kaputtes Band oben auf dem Panel (gelöst).** Nach dem ersten Vollbild-Senden zeigte das Panel oben über die ganze Breite einen Streifen in falscher Farbe (blau, in den Einstellungen schwarz, später zufällige Farben), 3 bis 6 mm hoch, wie 1 bis 2 Sende-Blöcke (ein Block = 32 736 Byte = 35 Zeilen). Er wurde nach mehrmaligem Senden kleiner und tauchte bei Bildwechseln zufällig wieder auf. **Der Bildpuffer war nachweislich richtig** (Abtastwerte der oberen Zeilen im Log) und das Senden meldete keinen Fehler; es kamen also kaputte Daten am Panel an. Nicht geholfen haben: ein zweites Senden der oberen Zeilen, ein kleiner Probe-Transfer vor dem Senden, ein ausdrückliches Zurückschreiben des Daten-Caches. **Gelöst** hat es, die Pixel vor dem Senden jeweils in einen **Puffer im internen RAM** (32 736 Byte, `PIX_BOUNCE` in `display.rs`) zu kopieren und die DMA von dort lesen zu lassen. Wahrscheinliche Ursache (nicht bewiesen): Die DMA-Lesezugriffe auf den PSRAM wurden ab und zu so verzögert (Wettbewerb mit Zugriffen der CPU auf PSRAM und Flash-Cache), dass der Datenstrom des ersten Blocks abriss; in Phase 0 trat das nicht auf, weil dort selten und in kleinen Rechtecken gesendet wurde. Kosten: Vollbild-Senden 36 statt 23 ms
- **Zeiten auf dem Board** (UI mit Ersatzformen, also ohne Dekodieren von Bildern): Teil-Aktualisierung (Murloc-Bereich, 10 pro Sekunde) Zeichnen 10 bis 12 ms plus Senden 15 bis 18 ms; Vollbild Zeichnen 26 bis 50 ms (Dimmen für Menüs ist am teuersten) plus Senden 36 ms, in der Schleife höchstens 111 ms. Bei 30 Durchläufen pro Sekunde bleiben die Teil-Aktualisierungen unter der Bildzeit, einzelne Vollbilder überziehen sie (zu sehen als kurzer Hänger beim Bildschirmwechsel, nicht als Flackern). **Mit echten Bildern kommt das Dekodieren dazu; das ist noch nicht gemessen**
- **Geprüft am Board:** Gebietswahl, Uhr-Dialog, Ei (3× tippen), Hauptansicht mit allen Aktionen und Tönen, Menü, Einstellungen, PWR kurz (Display aus/an), PWR 3 s (Aus), die Uhr überlebt RESET und Aus (Dialog startet mit der Zeit des RTC-Chips)
- **Noch nicht in Aufgabe 8:** Assets von der SD-Karte (Aufgabe 11; bis dahin zeichnet die UI Ersatzformen), Speichern und Nachholen nach dem Ausschalten (Aufgabe 9), Leichtschlaf (Aufgabe 10), Lautstärke (der Synthesizer hat einen festen Pegel)

## Flash-Partitionen und Speichern (Phase 1, Aufgabe 9)
- Die Firmware kommt mit eigener Partitionstabelle (`firmware/partitions.csv`): App ab `0x10000`, dahinter die Datenpartition `mgsave` ab `0x400000` (64 KB) für den Spielstand. Flashen: `espflash flash --partition-table firmware/partitions.csv …`. Ohne diese Tabelle rechnet die Firmware mit demselben Offset weiter
- `esp-storage` 0.8 passt zu esp-hal 1.0 (0.9 und 0.10 verlangen eine neuere Rust-Version). Löschen und Schreiben im laufenden Betrieb stört die Touch-Abfrage und den Ton nicht spürbar (2,2 ms)
- Einzelheiten zu Ring, Wartezeiten und Messungen: `docs/planung/06-speicherformat.md`

## Strom in der Spiel-Firmware (Phase 1, Aufgabe 10, geprüft am 2026-11-27)
- **Ablauf (`firmware/src/game.rs`):** PWR kurz = Spiel speichern, Display aus, Display-Spannung aus, Leichtschlaf in Naps von 100 ms (`NAP_MS`), dazwischen Expander (PWR) und Touch-Controller abfragen. Beim Aufwachen: Spannung an, Panel neu initialisieren, Uhr vom RTC-Chip lesen (der CPU-Timer ist über den Schlaf nicht verlässlich), Spiel mit `App::resume` nachholen, **dabei zählt der Bildschirm noch als aus** (Nachtregel), erst danach `set_screen_off(false)`
- **Falle: Kurze Drücke gehen zwischen zwei Abfragen verloren.** Der Pin wird nur einmal pro Nap gelesen; ein kurzer Druck, der dazwischen beginnt und endet, wurde nicht gesehen (am Board: erst nach mehrmaligem Drücken ging das Display an). Lösung: zusätzlich das Merker-Bit der PMU (`poll_button`, Kurzdruck-Bit kommt beim Loslassen und hält, bis es gelesen wird) abfragen und vor dem Einschlafen löschen, damit der Druck, der einschlafen ließ, nicht sofort wieder weckt
- **Wecken:** per PWR oder Tipp, am Board bestätigt (5 von 5 beim ersten Druck), dauert etwa 1 s bis zum Bild. Der weckende Druck bzw. Tipp ist keine Spielaktion (`ignore_until_release` bzw. Verschlucken der Geste, `SWALLOW_MS` = 500 ms)
- **Dimmen:** nach 30 s ohne Touch auf 25 % der Einstellung (`co5300::dimmed_level`, nie ganz dunkel), der erste Tipp danach hellt nur auf. Am Board bestätigt
- **Nicht geprüft:** Nachtschlaf am Board (ohne Sprites nicht sichtbar), Stromaufnahme (kein Messgerät). Im Leichtschlaf wird nicht gespeichert, nur davor. Das USB-Log ist im Leichtschlaf tot, nach dem Aufwachen hilft nur RESET, bevor man wieder flasht

## Assets von der SD-Karte im Spiel (Phase 1, Aufgabe 11, geprüft am 2026-11-27)
- **Aufbau:** `ui::CachedAssets` (Zwischenspeicher, 3 MB im PSRAM, die am längsten unbenutzte Datei fliegt zuerst raus) vor `sd::SdFiles` (liest ganze Dateien in 16-KB-Stücken, Pfade wie `bg/a0d.mgi`, ein Verzeichnis tief, 8.3-Namen). Dateien liegen als `Arc<Vec<u8>>` vor, damit ein Zeichnen seine Datei behält, auch wenn der Speicher sie gerade verdrängt. Fehlende Dateien werden nur einmal gesucht
- **Vorladen:** beim Start und bei jedem Wechsel von Gebiet, Stufe oder Hautfarbe (`preload_paths`: 2 Hintergründe, 5 Animationen bzw. die Ei-Dateien, Kot, 15 Symbole). Gemessen: 23 Dateien, 1058 KB, 1405 ms (ca. 750 KB/s); danach ohne Nachladen. Das Laden blockiert die Schleife
- **Falle: Nicht jede Karte läuft im SPI-Modus.** Auf dem neuen Board scheiterte die erste Karte (16 GB SDHC) schon bei der Initialisierung mit `RegisterReadError` (mit und ohne CRC, auch mit dem Selbsttest aus Phase 0); eine andere 16-GB-SDHC-Karte (15 634 MB, FAT) lief sofort (Init 3 bis 28 ms). Ursache der ersten Karte nicht geklärt (Karte, Kontakt oder Board). Für den Installer: bei diesem Fehler eine andere Karte empfehlen
- **Falle: Nicht über den Zwischenpuffer dekodieren.** `decode_frame` für ein rohes 466×466-Bild füllt 217 156 Pixel plus 217 KB Alpha im PSRAM, das Murloc-Bild (240×240 mit Alpha) ebenso; bei jedem Teilbild der Animation kostete das zusammen den Großteil der 80 ms Zeichenzeit (gemessen durch Weglassen: Hintergrund ca. 15 ms, Murloc ca. 16 ms). Jetzt kopiert `Framebuffer::copy_opaque_be` Hintergründe direkt aus den Datei-Bytes und `Framebuffer::draw_rle` zeichnet RLE-Sprites direkt (nur Zeilen im Ausschnitt, transparente Läufe kosten fast nichts); dazu wird nur der Bereich `CREATURE_ANIM` (201×237) statt 280×270 neu gezeichnet und gesendet. Ergebnis: Zeichnen 80 → 13 ms, Senden 15 → 10,5 ms pro Teilbild
- **Falle: Zeichnen während des Ladens bremst das Laden.** Ein Bild des Ladebildschirms (264×264 mit zwei Mischvorgängen pro Pixel) kostete anfangs ca. 35 ms + 12 ms Senden nach jedem 16-KB-Stück; das Vorladen stieg von 1,4 auf 7,8 s. Mit einem Bit-Trick für das Mischen (`blend32`, ein Multiplizieren für alle drei Farbfelder) und höchstens 10 Bildern pro Sekunde sind es 2,7 s
- **Karte befüllen:** `cargo run --release -p murlocgotchi-gen-assets -- assets/build` (in WSL), dann die Ordner `bg`, `spr`, `icons`, `snd`, `font` in das Hauptverzeichnis der Karte kopieren. Die Karte wird nur beim Start geöffnet: nach einem Kartenwechsel neu starten

## Töne von der Karte (Phase 1, nach Aufgabe 12)
- **Ablauf:** `Event::Sound(name)` sucht `snd/<name>.mgs` im Zwischenspeicher (die 15 Töne werden mit vorgeladen: 38 Dateien statt 23, 1203 KB, Vorladen 3,2 s mit Ladebildschirm). Ist die Datei da und passt (16 kHz, gültig), spielt `Audio::play_pcm` sie über denselben Ringpuffer wie den Synthesizer (`assets-format::sound::Player` liefert Blöcke, der Synthesizer schweigt dabei); sonst spielt der Rückfall die Notenfolge aus `sounds.rs`, das Spiel hat also auch mit leerer Karte Ton
- **Lautstärke:** wirkt jetzt auf die Töne von der Karte (`sound_gain` in `game.rs`: Verstärkung 256 = unverändert). Die erzeugten Platzhalter-Töne haben eine Spitze von etwa 13100; bei Lautstärke 70 ergibt das eine Spitze von etwa 5800, rund 4 dB über den Rechteck-Noten (Spitze 3500), was der Auftraggeber so angenehm fand; bei 100 etwa 1,4-fach. Andere Ton-Sätze brauchen eine eigene Eichung. Die Rechteck-Noten ignorieren die Lautstärke weiterhin
- **Startmelodie:** `snd/startup.mgs` (weicher Glockenklang aus Sinus und Obertönen, 2,3 s, eigene Komposition, in `crates/gen-assets/src/sounds.rs`), Rückfall als Noten in `sounds.rs`. Sie wird vom Spiel gespielt, sobald Einstellungen und Töne geladen sind, und beachtet „Ton aus“ (die alte, fest eingebaute Melodie in `main.rs` lief vorher und tat das nicht; sie läuft nur noch in den Demos)
- **Knarzen am Tonende, Versuch: Verstärker früher abschalten.** Vermutung aus Phase 0: Lastwechsel rauschen in den leerlaufenden Verstärker (er blieb 5 s an). Versuch mit 0,25 s statt 5 s: es knarzte genauso oder mehr, die Vermutung ist damit widerlegt (zurückgenommen, `PA_HOLD_US` bleibt 5 s). Dass die Dateien selbst sauber auf 0 enden (mit kurzem Ausblenden), ist geprüft: kein Knacken in den Daten. Bleibt offen: Versorgung oder Takt des Codecs unter Last; ein Eingriff in Hardware oder Takt (z. B. APLL für I2S) wäre der nächste Versuch
- **Nicht geprüft:** das Knarzen am Tonende unter hoher CPU-Last (siehe Abschnitt Audio, weiterhin offen) bei den neuen Tönen im Vergleich zu den alten

## Entwicklung unter Windows (WSL2 + usbipd) – geprüft am 2026-11-26
Smart App Control blockiert unter Windows die heruntergeladenen Binaries (`espup`, `espflash`) und alles, was Cargo baut. Deshalb läuft die Toolchain in WSL2 (Ubuntu); das Repo bleibt unter Windows, `target/` liegt in WSL (`CARGO_TARGET_DIR=~/murlocgotchi-target`).
- Einmalig (Admin): `winget install dorssel.usbipd-win`, `usbipd bind --busid <BUSID>` (Board: VID `303a:1001`)
- Pro Sitzung: eine WSL-Shell offen halten, dann `usbipd attach --wsl Ubuntu --busid <BUSID> --auto-attach`; im Kernel liegt `cdc_acm` nur als Modul vor (`sudo modprobe cdc_acm`, steht in `/etc/wsl.conf` als Boot-Befehl); `/dev/ttyACM0` gehört root (`sudo chmod 666`, nach jedem Neuauftauchen nötig)
- **Reset:** `espflash` per DTR/RTS (Hard-Reset) landet über usbipd im Download-Modus (`boot:0x23 DOWNLOAD`, „waiting for download“), die Firmware läuft nicht. Lösung: `espflash flash --after watchdog-reset …`. Ein reines `espflash reset` oder `board-info` hinterlässt dieselbe Lage; dann Kabel ab- und anstecken oder RESET drücken
- `espflash monitor` verbindet nicht ohne Bootloader-Reset; zum Mitlesen den Port direkt mit einem Python-Skript lesen

## Register (in `crates/hw-drivers`, host-getestet, Hardware-Abgleich offen)
- AXP2101: Chip-ID 0x03 (0x4A), Status1 0x00 (Bit 5 VBUS, Bit 3 Akku vorhanden), Status2 0x01 (Bits 6:5 Laderichtung), LDO-Enable 0x90 (Bit 4 BLDO1), BLDO1-Spannung 0x96 ((mV−500)/100), IRQ-Enable 0x41, IRQ-Status 0x49 (Bit 3 kurz, Bit 2 lang), Akku-% 0xA4
  - **Auf dem Board geprüft (2026-11-26):** Chip-ID, BLDO1 3,3 V an, VBUS-Bit, Akku-vorhanden-Bit, Akku-% (100 % bei vollem Akku am USB), PWR-Kurzdruck (3 von 3 Drücken erkannt)
  - PWR-Langdruck (geprüft): wird nach ca. 2 s Halten als `Long` gemeldet (2 von 2 Drücken); ein längeres Halten (Board schaltet sich ab) wurde nicht ausprobiert
  - **Noch nicht geprüft:** Lade-Flag (Akku war voll, `chg=false`), Verhalten ohne Akku
- PCF85063 (geprüft): Zeit ab Register 0x04 (7 Byte Sekunde…Jahr, BCD, 24 h), Bit 7 der Sekunden = Oszillator-Stopp; Details im Abschnitt „RTC PCF85063“
- CST9217 (geprüft): Register 0xD000 lesen (10 Byte), danach `D0 00 AB` schreiben (Quittung); Details im Abschnitt „Touch CST9217“
- CO5300: Befehle siehe `co5300.rs` (0x11, 0x29, 0x2A/2B/2C, 0x3A, 0x51, 0x53, 0xC4)

## Credits
Init-Sequenzen und Register-Wissen angelehnt an TamaPoke (MIT), Arduino_GFX (`Arduino_CO5300.cpp`), SensorLib (CST92xx) und Espressif esp-bsp (ES8311).

Übernommen und portiert: die **ES8311-Init-Sequenz** (`hw-drivers::es8311::INIT`) stammt aus TamaPoke `audio.cpp` (MIT), das sie aus dem Espressif-esp-bsp-Treiber übernommen und auf diesem Board verifiziert hat; die Pinbelegung (I2S, PA) aus TamaPoke `pin_config.h`.
