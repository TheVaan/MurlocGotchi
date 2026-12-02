#!/bin/bash
# The light version of the completeness check, for CI (job "installer-pages" in ci.yml) and for a quick run at your desk:
# no firmware toolchain, no WebAssembly build. It runs the copy list of the real build (copy-pages.sh), once as a public
# build (MG_PUBLIC=1, no console) and once as a local one, adds stand-ins for the few files that only the full build
# GENERATES, and lets check-refs.mjs follow every reference of every page. So a page that asks for a file that
# build.sh does not copy fails here, in the pull request, and not first at the release.
# Usage: tools/installer/check-pages.sh
set -euo pipefail
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# What build.sh makes itself (keep in step with it): the image, the manifest, the encoder, the asset list.
# Their content is of no interest here, only that the references to them have a target.
add_generated() {
  local dist="$1"
  mkdir -p "$dist/assets"
  : > "$dist/murlocgotchi-firmware.bin"
  : > "$dist/importer.wasm"
  echo '{"name":"MurlocGotchi","version":"0.0.0","builds":[{"chipFamily":"ESP32-S3","parts":[{"path":"murlocgotchi-firmware.bin","offset":0}]}]}' > "$dist/manifest.json"
  echo '[]' > "$dist/assets/files.json"
}

for mode in public local; do
  dist="$WORK/$mode"
  if [ "$mode" = public ]; then export MG_PUBLIC=1; else export MG_PUBLIC=0; fi
  echo "== $mode build: copy list of build.sh, then every reference of every page"
  bash "$REPO/tools/installer/copy-pages.sh" "$dist"
  add_generated "$dist"
  node "$REPO/tools/installer/check-refs.mjs" "$dist"
done
