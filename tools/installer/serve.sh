#!/bin/bash
# Serve installer/dist/ on http://localhost:8080 (Web Serial works on localhost without HTTPS).
# Open the address in Chrome or Edge on Windows; the board must be attached to Windows, not to WSL
# (usbipd detach), and no other program may hold the serial port.
REPO=/mnt/c/Users/Janva/Development/MurlocGotchi
cd "$REPO/installer/dist" || { echo "run tools/installer/build.sh first"; exit 1; }
# installer/dist is not in git and is built by hand: warn when it is older than the checked-out code.
BUILT="$(grep -o '"version": *"[^"]*"' manifest.json | sed 's/.*+//; s/"$//')"
HEAD_COMMIT="$(git -C "$REPO" rev-parse --short HEAD)"
if [ "${BUILT%-dirty}" != "$HEAD_COMMIT" ]; then
  echo "WARNING: this build is from commit ${BUILT:-unknown}, the checkout is at $HEAD_COMMIT: run tools/installer/build.sh first" >&2
fi
echo "http://localhost:8080  (stop with Ctrl+C)"
exec python3 -m http.server 8080
