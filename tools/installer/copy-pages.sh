#!/bin/bash
# Copies the static files of the installer site (pages, scripts, styles) from installer/ into a dist folder.
# This is the part of tools/installer/build.sh that needs no toolchain, on its own so that the light CI job
# (tools/installer/check-pages.sh) can run exactly the copy list of the real build. What the build GENERATES
# (firmware image, manifest.json, importer.wasm, assets/) is not made here.
# Usage: tools/installer/copy-pages.sh <dist folder>
# Environment: MG_PUBLIC=1 leaves out the developer console (console.html) and the link to it on the start page.
set -euo pipefail
DIST="${1:?usage: copy-pages.sh <dist folder>}"
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SRC="$REPO/installer"
mkdir -p "$DIST"

# The importer page and the modules it loads. When a module is added to installer/, it must be added here
# (tools/installer/check-refs.mjs fails the build and the CI when a page asks for a file that is not copied).
cp "$SRC/usb-copy.js" "$SRC/usb-flow.js" "$SRC/import-state.js" "$SRC/import.html" "$SRC/importer.js" "$SRC/fontimport.js" "$SRC/import-slots.js" "$SRC/import-rules.js" "$SRC/import-run.js" "$SRC/import-files.js" "$SRC/import-measure.js" "$DIST/"
# the language helper and the texts of the pages (English and German, see installer/i18n.js)
cp "$SRC/i18n.js" "$SRC/text-common.js" "$SRC/text-index.js" "$SRC/text-import.js" "$SRC/text-guide.js" "$DIST/"
# The developer console is for the person who builds the game. A public build (MG_PUBLIC=1) has neither the page nor the
# link to it on the start page (the lines between the local-only markers); env.js keeps the page itself closed on any
# non-local host as a second layer.
if [ "${MG_PUBLIC:-}" = "1" ]; then
  sed '/local-only:begin/,/local-only:end/d' "$SRC/index.html" > "$DIST/index.html"
else
  cp "$SRC/index.html" "$SRC/console.html" "$SRC/console-session.js" "$DIST/"
fi
# the shared look, the check for a local instance (the console page) and the export guide (generated from the two guide documents by tools/installer/make-guide.mjs)
cp "$SRC/site.css" "$SRC/env.js" "$SRC/export-guide.html" "$DIST/"
