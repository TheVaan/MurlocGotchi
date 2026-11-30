#!/bin/bash
# Build everything the web installer serves into installer/dist/ (run in WSL):
#   murlocgotchi-firmware.bin   bootloader + partition table + program as one image for offset 0
#   manifest.json               what esp-web-tools flashes
#   index.html, usb-copy.js     the page and its code for the copy over USB
#   import.html, importer.wasm and its modules (import-slots.js, import-rules.js, import-run.js, import-files.js, importer.js, fontimport.js)
#                               the importer for a whole wow.export folder: creatures, the egg, enemies and a font from a TrueType file
#   console.html                the developer console (commands like level 5 for the game on the board; it refuses to run unless the page is a local instance, see env.js)
#   site.css, env.js            the shared look of the pages; the local-instance check
#   export-guide.html           the guide to exporting from wow.export (made from docs/EXPORT-ANLEITUNG.md by tools/installer/make-guide.mjs)
#   assets/                     the asset files one by one, with files.json, for the copy over USB
# Usage: tools/installer/build.sh
# The repository is where this script lives (also a git worktree); on the Windows disk that is the WSL view of it.
set -e
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
. "$HOME/.cargo/env"
. "$HOME/export-esp.sh"
export CARGO_TARGET_DIR="$HOME/murlocgotchi-target"
DIST="$REPO/installer/dist"
rm -rf "$DIST"
mkdir -p "$DIST"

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

# The version on the installer page is the one in Cargo.toml without its alpha part, plus an alpha
# number that counts up with EVERY build (kept in ~/.mg-alpha-build, outside the repository, so all
# checkouts share it): two builds never look the same on the page, and a flash of an old build is
# easy to spot. The commit the build came from, plus "-dirty" when the working tree had
# uncommitted changes, goes into build-commit.txt: serve.sh compares it with the checkout.
# (git in WSL cannot read a worktree made by Windows git: then MG_COMMIT names the commit)
COMMIT="$(git -C "$REPO" rev-parse --short HEAD 2>/dev/null || echo "${MG_COMMIT:-unknown}")"
# (core.autocrlf=true: the checkout is on Windows with CRLF line ends, which WSL's git would
# otherwise report as a change in nearly every file)
if [ -n "$(git -c core.autocrlf=true -C "$REPO" status --porcelain --untracked-files=no 2>/dev/null)" ]; then COMMIT="$COMMIT-dirty"; fi
ALPHA_FILE="$HOME/.mg-alpha-build"
ALPHA=$(( $(cat "$ALPHA_FILE" 2>/dev/null || echo 0) + 1 ))
echo "$ALPHA" > "$ALPHA_FILE"
BASE="$(grep -m1 '^version' "$REPO/Cargo.toml" | sed 's/.*"\(.*\)".*/\1/; s/-alpha.*//')"
VERSION="$BASE-alpha.$ALPHA"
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
CARGO_TARGET_DIR="$HOME/mg-importer-target" cargo +stable build --release --target wasm32-unknown-unknown -p murlocgotchi-importer-wasm
cp "$HOME/mg-importer-target/wasm32-unknown-unknown/release/murlocgotchi_importer_wasm.wasm" "$DIST/importer.wasm"
cp "$REPO/installer/index.html" "$REPO/installer/usb-copy.js" "$REPO/installer/import.html" "$REPO/installer/importer.js" "$REPO/installer/fontimport.js" "$REPO/installer/import-slots.js" "$REPO/installer/import-rules.js" "$REPO/installer/import-run.js" "$REPO/installer/import-files.js" "$REPO/installer/console.html" "$DIST/"
# the shared look, the check for a local instance (the console page) and the export guide (generated from docs/EXPORT-ANLEITUNG.md by tools/installer/make-guide.mjs)
cp "$REPO/installer/site.css" "$REPO/installer/env.js" "$REPO/installer/export-guide.html" "$DIST/"
ls -l "$DIST"
echo "Serve it with: tools/installer/serve.sh"
