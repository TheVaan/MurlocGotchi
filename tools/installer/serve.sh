#!/bin/bash
# Serve installer/dist/ on http://localhost:8080 (Web Serial works on localhost without HTTPS).
# Open the address in Chrome or Edge on Windows; the board must be attached to Windows, not to WSL
# (usbipd detach), and no other program may hold the serial port.
REPO=/mnt/c/Users/Janva/Development/MurlocGotchi
cd "$REPO/installer/dist" || { echo "run tools/installer/build.sh first"; exit 1; }
echo "http://localhost:8080  (stop with Ctrl+C)"
exec python3 -m http.server 8080
