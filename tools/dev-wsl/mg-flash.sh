#!/bin/bash
# Build the MurlocGotchi firmware (release) in WSL and flash it with a watchdog reset.
# Usage: mg-flash.sh [--no-flash]
#
# Copy the scripts of this folder to ~/bin in WSL (see README.md). The repository lives on the
# Windows disk, so the path below is the WSL view of it; adjust it if yours differs.
REPO=/mnt/c/Users/Janva/Development/MurlocGotchi
. "$HOME/.cargo/env"
. "$HOME/export-esp.sh"
export CARGO_TARGET_DIR="$HOME/murlocgotchi-target"
# Moment of flashing = start time for a stopped RTC (see firmware/build.rs).
export MG_BUILD_UNIX=$(date +%s)
cd "$REPO/firmware" || exit 1
LOG=$(mktemp)
cargo build --release > "$LOG" 2>&1
STATUS=$?
grep -E "^(error|warning: unused)|^error|Finished|-->|^\s+\|" "$LOG" | head -60
rm -f "$LOG"
# A failed build must not flash the old program (that once cost a confusing test).
if [ $STATUS -ne 0 ]; then
  echo "BUILD FAILED: nothing flashed"
  exit 1
fi
IMG="$CARGO_TARGET_DIR/xtensa-esp32s3-none-elf/release/murlocgotchi-firmware"
[ -f "$IMG" ] || exit 1
[ "${1:-}" = "--no-flash" ] && exit 0
for i in $(seq 1 30); do [ -e /dev/ttyACM0 ] && break; sleep 1; done
# the board did not show up in WSL: say so, do not go on with a flash that cannot work
if [ ! -e /dev/ttyACM0 ]; then
  echo "NOT FLASHED: /dev/ttyACM0 is not there after 30 s (is the board attached with usbipd? see README.md)" >&2
  exit 1
fi
sudo chmod 666 /dev/ttyACM0
# The exit status is the one of espflash, not of `tail`: a failed flash must not look like a success.
FLASH_LOG=$(mktemp)
if espflash flash --partition-table "$REPO/firmware/partitions.csv" --chip esp32s3 --port /dev/ttyACM0 --after watchdog-reset "$IMG" > "$FLASH_LOG" 2>&1; then
  tail -2 "$FLASH_LOG"
  rm -f "$FLASH_LOG"
else
  STATUS=$?
  tail -15 "$FLASH_LOG"
  rm -f "$FLASH_LOG"
  echo "FLASH FAILED (espflash exit $STATUS)" >&2
  exit "$STATUS"
fi
