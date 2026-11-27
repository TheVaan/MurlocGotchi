#!/bin/bash
# Run a cargo command with the ESP toolchain environment, in the firmware directory.
# Usage: mg-cargo.sh <cargo args...>
. "$HOME/.cargo/env"
. "$HOME/export-esp.sh"
export CARGO_TARGET_DIR="$HOME/murlocgotchi-target"
cd /mnt/c/Users/Janva/Development/MurlocGotchi/firmware || exit 1
cargo "$@"
