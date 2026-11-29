#!/bin/bash
# Serve installer/dist/ on http://localhost:8080 or another port given as the first argument (Web
# Serial works on localhost without HTTPS).
# Open the address in Chrome or Edge on Windows; the board must be attached to Windows, not to WSL
# (usbipd detach), and no other program may hold the serial port.
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
PORT="${1:-8080}"
cd "$REPO/installer/dist" || { echo "run tools/installer/build.sh first"; exit 1; }
# installer/dist is not in git and is built by hand: warn when it is older than the checked-out code.
BUILT="$(cat build-commit.txt 2>/dev/null)"
HEAD_COMMIT="$(git -C "$REPO" rev-parse --short HEAD 2>/dev/null || echo "${MG_COMMIT:-$BUILT}")"
if [ "${BUILT%-dirty}" != "$HEAD_COMMIT" ]; then
  echo "WARNING: this build is from commit ${BUILT:-unknown}, the checkout is at $HEAD_COMMIT: run tools/installer/build.sh first" >&2
fi
echo "http://localhost:$PORT  (stop with Ctrl+C)"
exec python3 -m http.server "$PORT"
