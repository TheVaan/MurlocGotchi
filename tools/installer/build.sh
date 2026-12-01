#!/bin/bash
# Build everything the web installer serves into installer/dist/ (run in WSL):
#   murlocgotchi-firmware.bin   bootloader + partition table + program as one image for offset 0
#   manifest.json               what esp-web-tools flashes
#   index.html, usb-copy.js     the page and its code for the copy over USB
#   import.html, importer.wasm and its modules (import-slots.js, import-rules.js, import-run.js, import-files.js, importer.js, fontimport.js)
#                               the importer for a whole wow.export folder: creatures, the egg, enemies and a font from a TrueType file
#   console.html                the developer console (commands like level 5 for the game on the board; it refuses to run unless the page is a local instance, see env.js);
#                               NOT in a public build (MG_PUBLIC=1), which also has no link to it on the start page
#   site.css, env.js            the shared look of the pages; the local-instance check
#   i18n.js, text-*.js          the language helper (English default, German selectable) and the texts of the pages
#   export-guide.html           the guide to exporting from wow.export, both languages (made from docs/EXPORT-GUIDE.en.md and docs/EXPORT-ANLEITUNG.md by tools/installer/make-guide.mjs)
#   assets/                     the asset files one by one, with files.json, for the copy over USB
#   .nojekyll           so a static host that runs Jekyll leaves the files alone
# Usage: tools/installer/build.sh
# The repository is where this script lives (also a git worktree); on the Windows disk that is the WSL view of it.
# The same script runs locally (WSL) and in the GitHub Actions workflow .github/workflows/pages.yml (called by release.yml for a release).
# Environment (all optional; the defaults are the local WSL setup):
#   MG_DIST              output folder (default: installer/dist in the repository)
#   MG_TARGET_DIR        cargo target folder of the firmware and the asset generator (default: ~/murlocgotchi-target)
#   MG_WASM_TARGET_DIR   cargo target folder of the importer (default: ~/mg-importer-target)
#   MG_VERSION           the exact version of a RELEASE build (X.Y.Z, the tag without the v; release.yml sets it). It must equal the
#                        workspace version in Cargo.toml, else the build stops before it starts. Without it the build is a local one and
#                        its version is X.Y.Z-dev.N+<commit>, which can never be mistaken for a release (tools/installer/version.sh)
#   MG_DEV_BUILD         the N of a local version; without it a counter in ~/.mg-alpha-build counts up (old name: MG_ALPHA)
#   MG_COMMIT            the commit name when git cannot read the repository (git in WSL and a Windows worktree)
#   MG_PUBLIC            1 for the build that gets published (pages.yml): leaves out the developer console and the link to it;
#                        check-dist.sh fails when a public dist still holds them. Without it (a local build) the console stays.
set -e
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# Locally the toolchains come from rustup and espup in the home folder; in CI the actions have put them on the PATH already.
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
[ -f "$HOME/export-esp.sh" ] && . "$HOME/export-esp.sh"
export CARGO_TARGET_DIR="${MG_TARGET_DIR:-$HOME/murlocgotchi-target}"
WASM_TARGET_DIR="${MG_WASM_TARGET_DIR:-$HOME/mg-importer-target}"
DIST="${MG_DIST:-$REPO/installer/dist}"
rm -rf "$DIST"
mkdir -p "$DIST"

# The commit the build came from, plus "-dirty" when the working tree had uncommitted changes, goes
# into build-commit.txt (serve.sh compares it with the checkout) and into the version of a local build.
# (git in WSL cannot read a worktree made by Windows git: then MG_COMMIT names the commit)
COMMIT="$(git -C "$REPO" rev-parse --short HEAD 2>/dev/null || echo "${MG_COMMIT:-unknown}")"
# (core.autocrlf=true: the checkout is on Windows with CRLF line ends, which WSL's git would
# otherwise report as a change in nearly every file)
if [ -n "$(git -c core.autocrlf=true -C "$REPO" status --porcelain --untracked-files=no 2>/dev/null)" ]; then COMMIT="$COMMIT-dirty"; fi
# The version on the installer page and in manifest.json. A release build (MG_VERSION) must agree with
# Cargo.toml and fails here, before the long firmware build; a local build is X.Y.Z-dev.N+commit.
VERSION="$(bash "$REPO/tools/installer/version.sh" "$REPO" "$COMMIT")"
echo "version: $VERSION"

# The firmware. The build time is the start time for a stopped RTC chip (firmware/build.rs); the
# first-start dialog lets the player correct it.
export MG_BUILD_UNIX=$(date +%s)
cd "$REPO/firmware"
# The production variant: --no-default-features leaves out the periodic status log (feature
# "status-log"), which would stall the main loop for a moment every 10 s. Nobody reads it there.
cargo build --release --no-default-features
ELF="$CARGO_TARGET_DIR/xtensa-esp32s3-none-elf/release/murlocgotchi-firmware"
# One image from offset 0 up to the end of the program. Without --skip-padding it would be padded
# to the full 16 MB and overwrite the saved game (partition "mgsave" at 0x400000); this way an
# update keeps the game. The check below makes sure it stays that way.
espflash save-image --chip esp32s3 --merge --skip-padding --flash-size 16mb \
  --partition-table "$REPO/firmware/partitions.csv" "$ELF" "$DIST/murlocgotchi-firmware.bin"

SIZE=$(stat -c %s "$DIST/murlocgotchi-firmware.bin")
if [ "$SIZE" -ge $((0x400000)) ]; then
  echo "ERROR: the image ($SIZE bytes) reaches the saved game at 0x400000" >&2
  exit 1
fi

# The placeholder assets. They only go onto the SD card over USB (the card is not reachable once
# the device is assembled), so there is no ZIP for a card reader.
cd "$REPO"
cargo run --release -q -p murlocgotchi-gen-assets -- assets/build

# The files one by one, for the copy over USB (the page fetches them and sends them to the board),
# with a list of their paths and sizes.
mkdir -p "$DIST/assets"
(cd assets/build && cp -r bg spr icons snd font "$DIST/assets/")
python3 - "$DIST/assets" <<'PY'
import json, os, sys
root = sys.argv[1]
files = []
for folder in ["bg", "spr", "icons", "snd", "font"]:
    for name in sorted(os.listdir(os.path.join(root, folder))):
        files.append({"path": f"{folder}/{name}", "size": os.path.getsize(os.path.join(root, folder, name))})
json.dump(files, open(os.path.join(root, "files.json"), "w"))
print(f"{len(files)} files in assets/files.json")
PY

echo "$COMMIT" > "$DIST/build-commit.txt"
cat > "$DIST/manifest.json" <<EOF
{
  "name": "MurlocGotchi",
  "version": "$VERSION",
  "new_install_prompt_erase": true,
  "builds": [
    {
      "chipFamily": "ESP32-S3",
      "parts": [ { "path": "murlocgotchi-firmware.bin", "offset": 0 } ]
    }
  ]
}
EOF
# The importer page and its encoder (the Rust code of the firmware's file format, as WebAssembly).
cd "$REPO"
CARGO_TARGET_DIR="$WASM_TARGET_DIR" cargo +stable build --release --target wasm32-unknown-unknown -p murlocgotchi-importer-wasm
cp "$WASM_TARGET_DIR/wasm32-unknown-unknown/release/murlocgotchi_importer_wasm.wasm" "$DIST/importer.wasm"
cp "$REPO/installer/usb-copy.js" "$REPO/installer/import.html" "$REPO/installer/importer.js" "$REPO/installer/fontimport.js" "$REPO/installer/import-slots.js" "$REPO/installer/import-rules.js" "$REPO/installer/import-run.js" "$REPO/installer/import-files.js" "$REPO/installer/import-measure.js" "$DIST/"
# the language helper and the texts of the pages (English and German, see installer/i18n.js)
cp "$REPO/installer/i18n.js" "$REPO/installer/text-common.js" "$REPO/installer/text-index.js" "$REPO/installer/text-import.js" "$REPO/installer/text-guide.js" "$DIST/"
# The developer console is for the person who builds the game. A public build (MG_PUBLIC=1) has neither the page nor the
# link to it on the start page (the lines between the local-only markers); env.js keeps the page itself closed on any
# non-local host as a second layer.
if [ "${MG_PUBLIC:-}" = "1" ]; then
  sed '/local-only:begin/,/local-only:end/d' "$REPO/installer/index.html" > "$DIST/index.html"
else
  cp "$REPO/installer/index.html" "$REPO/installer/console.html" "$DIST/"
fi
# the shared look, the check for a local instance (the console page) and the export guide (generated from the two guide documents by tools/installer/make-guide.mjs)
cp "$REPO/installer/site.css" "$REPO/installer/env.js" "$REPO/installer/export-guide.html" "$DIST/"
touch "$DIST/.nojekyll"
# Nothing of the game's files may be in what gets published: only code and the generated placeholders.
bash "$REPO/tools/installer/check-dist.sh" "$DIST" "$REPO/assets/build"
ls -la "$DIST"
echo "Serve it with: tools/installer/serve.sh"
