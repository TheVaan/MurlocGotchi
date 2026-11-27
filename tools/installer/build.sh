#!/bin/bash
# Build everything the web installer serves into installer/dist/ (run in WSL):
#   murlocgotchi-firmware.bin   bootloader + partition table + program as one image for offset 0
#   murlocgotchi-assets.zip     the placeholder assets, to be unpacked into the root of the SD card
#   manifest.json               what esp-web-tools flashes
#   index.html                  the page
# Usage: tools/installer/build.sh
# The repository lives on the Windows disk; the path below is the WSL view of it.
set -e
REPO=/mnt/c/Users/Janva/Development/MurlocGotchi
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
cargo build --release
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

# The placeholder assets, zipped with the folders at the top (unpack into the card's root).
cd "$REPO"
cargo run --release -q -p murlocgotchi-gen-assets -- assets/build
(cd assets/build && python3 -m zipfile -c "$DIST/murlocgotchi-assets.zip" bg spr icons snd font)

VERSION="$(grep -m1 '^version' "$REPO/Cargo.toml" | sed 's/.*"\(.*\)".*/\1/')+$(git -C "$REPO" rev-parse --short HEAD)"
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
cp "$REPO/installer/index.html" "$DIST/index.html"
ls -l "$DIST"
echo "Serve it with: tools/installer/serve.sh"
