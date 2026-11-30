# MurlocGotchi

A home-built Tamagotchi in the Warcraft style: a murloc hatches from an egg and wants to be fed, trained, washed and played with, and it fights wild creatures. The hardware is a Waveshare ESP32-S3-Touch-AMOLED-1.75 (466×466, round) in a 3D-printed Hearthstone-style case.

Inspired by [TamaPoke](https://github.com/socquique/TamaPoke) (MIT); the firmware is a new build in Rust.

> **Unofficial, non-commercial fan project.** Not affiliated with Blizzard Entertainment. This repository contains **no** game files. If you want the original artwork, export it from your own game installation and import it locally; without an import the game runs with its own placeholder graphics.

## Status

The game runs on the board: hatching, care (feed, play, wash, sleep), growing up, training mini games, specialization, fights against five kinds of wild creatures, experience and levels, a save game that survives firmware updates. Not everything has been tried on the board yet; see [`docs/HANDOVER.md`](docs/HANDOVER.md) for what is tested and what is not.

Versions are released from the Conventional Commits on `main` (see [`docs/RELEASE.md`](docs/RELEASE.md)). Each release has its firmware image and a ZIP of the installer attached.

## Try it: the web installer

The installer page flashes the firmware over USB, copies the standard files (sounds, icons, backgrounds, placeholder creatures) to the SD card and, if you like, imports your own creatures from a [wow.export](https://github.com/Kruithne/wow.export) folder (Retail is the recommended source). It needs Chrome or Edge and a USB-C data cable.

**https://thevaan.github.io/MurlocGotchi/** (English by default, German selectable)

Step by step, including the SD card and the import: [`docs/INSTALLATION.md`](docs/INSTALLATION.md) (German). What to export and how: [`docs/EXPORT-GUIDE.en.md`](docs/EXPORT-GUIDE.en.md) (English) or [`docs/EXPORT-ANLEITUNG.md`](docs/EXPORT-ANLEITUNG.md) (German).

## Build it yourself

Development happens on Windows with WSL; the host tests and the simulator run in WSL, the firmware needs the Xtensa Rust toolchain (`espup`). Details in [`docs/HARDWARE.md`](docs/HARDWARE.md) (section "Entwicklung unter Windows") and [`docs/INSTALLATION.md`](docs/INSTALLATION.md).

```
cargo test                       # host tests of the workspace
tools/installer/build.sh         # firmware, importer, placeholder assets -> installer/dist/
tools/installer/serve.sh         # the installer at http://localhost:8080
```

## Layout

```
crates/core           game logic (no_std, testable on the PC)
crates/ui             screens, rendering, mini games, fights (no hardware)
crates/sim            desktop simulator and scripted screenshots (development only)
crates/assets-format  sprite, sound and font formats, shared by firmware and importer
crates/gen-assets     the generated placeholder assets (sprites, icons, sounds)
crates/hw-drivers     display, touch, SD card and other drivers
crates/transfer       the USB copy protocol between the installer page and the board
crates/fatfmt         FAT32 formatting of a new SD card
crates/importer-wasm  image, font and creature encoding for the importer (WebAssembly)
firmware/             the ESP32-S3 firmware (Rust, own toolchain, outside the workspace)
installer/            the web installer and importer (static site)
tools/                build, release and importer check scripts
docs/                 planning, work orders, hand-over notes
```

## Documentation

The planning and hand-over documents in [`docs/`](docs/) are written in German; code, identifiers and code comments are in English.

| Topic | Document |
|---|---|
| Decisions, hardware, tech stack | [`docs/planung/02-entscheidungen-tech-stack.md`](docs/planung/02-entscheidungen-tech-stack.md) |
| Game scope, attributes, fights, asset import | [`docs/planung/03-features-und-assets.md`](docs/planung/03-features-und-assets.md) |
| Plan of phase 2 (experience, training, fights, importer) | [`docs/planung/09-plan-phase-2.md`](docs/planung/09-plan-phase-2.md) |
| Game values and fight balance | [`docs/planung/10-spielwerte-phase-2.md`](docs/planung/10-spielwerte-phase-2.md), [`11-kampf-balance.md`](docs/planung/11-kampf-balance.md) |
| Save format | [`docs/planung/06-speicherformat.md`](docs/planung/06-speicherformat.md) |
| Hardware notes and pitfalls | [`docs/HARDWARE.md`](docs/HARDWARE.md) |
| Current state and how to continue | [`docs/HANDOVER.md`](docs/HANDOVER.md) |
| Releases and versions | [`docs/RELEASE.md`](docs/RELEASE.md) |

## License

Code: MIT. Warcraft / World of Warcraft game content © Blizzard Entertainment, not part of this repository.
