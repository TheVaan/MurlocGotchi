#!/bin/bash
# Legal check for what gets published (installer/dist): fails when the folder holds anything but our
# own code and the generated placeholder assets. Never publish game files (models, textures, fonts,
# sounds from the client): the repository and the site hold only code, the placeholders made by
# crates/gen-assets, and the importer that runs in the visitor's browser on files of their own PC.
# Usage: tools/installer/check-dist.sh <dist folder> [<folder gen-assets wrote to>]
# 1. Only file types we make ourselves are allowed (an allow list, so a new type of game file cannot slip through).
# 2. Typical game formats fail with a clearer message (the list is also in .gitignore).
# 3. With the second argument: every file under assets/ must be byte for byte one that gen-assets wrote.
# 4. With MG_PUBLIC=1 (the build that gets published): no developer console and no link to it.
set -euo pipefail
DIST="${1:?usage: check-dist.sh <dist folder> [<gen-assets output folder>]}"
GENERATED="${2:-}"   # optional: without it the assets are not compared with what gen-assets wrote
[ -d "$DIST" ] || { echo "check-dist: $DIST is not a folder" >&2; exit 1; }
FAIL=0

# 2. The formats of the game client and of wow.export.
BAD="$(find "$DIST" -type f \( -iname '*.blp' -o -iname '*.m2' -o -iname '*.skin' -o -iname '*.anim' -o -iname '*.gltf' -o -iname '*.glb' \
  -o -iname '*.ttf' -o -iname '*.otf' -o -iname '*.ogg' -o -iname '*.mp3' -o -iname '*.wav' -o -iname '*.png' -o -iname '*.jpg' -o -iname '*.jpeg' \
  -o -iname '*.obj' -o -iname '*.mpq' -o -iname '*.db2' -o -iname '*.wmo' \))"
if [ -n "$BAD" ]; then
  echo "check-dist: game formats in $DIST (never publish these):" >&2
  echo "$BAD" >&2
  FAIL=1
fi

# 1. Allow list of extensions: web code and data, the firmware image, and the formats of crates/assets-format
# (.mgi image, .mgf font, .mgs sound, .mgm creature metadata). Files without a dot or hidden ones: only .nojekyll.
OTHER="$(find "$DIST" -type f ! \( -name '*.html' -o -name '*.js' -o -name '*.mjs' -o -name '*.css' -o -name '*.wasm' -o -name '*.json' \
  -o -name '*.bin' -o -name '*.txt' -o -name '*.mgi' -o -name '*.mgf' -o -name '*.mgs' -o -name '*.mgm' -o -name '.nojekyll' \))"
if [ -n "$OTHER" ]; then
  echo "check-dist: files of an unknown type in $DIST:" >&2
  echo "$OTHER" >&2
  FAIL=1
fi

# 3. The assets must be the generated ones.
if [ -n "$GENERATED" ] && [ -d "$DIST/assets" ]; then
  [ -d "$GENERATED" ] || { echo "check-dist: $GENERATED (the output of gen-assets) is missing" >&2; exit 1; }
  while IFS= read -r f; do
    rel="${f#"$DIST/assets/"}"
    case "$rel" in files.json) continue ;; esac
    if ! cmp -s "$f" "$GENERATED/$rel"; then
      echo "check-dist: assets/$rel is not a file that gen-assets wrote" >&2
      FAIL=1
    fi
  done < <(find "$DIST/assets" -type f)
fi

# 4. The developer console is local only. A public dist must hold neither console.html nor a link to it
# (a link or a script source naming it); env.js and the texts only mention it in comments, which is fine.
if [ "${MG_PUBLIC:-}" = "1" ]; then
  if [ -e "$DIST/console.html" ]; then
    echo "check-dist: MG_PUBLIC=1 but $DIST/console.html is there (the developer console must not be published)" >&2
    FAIL=1
  fi
  LINKS="$(grep -rEl "[\"'/=]console\.html" "$DIST" --include='*.html' --include='*.js' --include='*.mjs' --include='*.css' --include='*.json' || true)"
  if [ -n "$LINKS" ]; then
    echo "check-dist: MG_PUBLIC=1 but these files link to console.html:" >&2
    echo "$LINKS" >&2
    FAIL=1
  fi
fi

if [ "$FAIL" -ne 0 ]; then exit 1; fi
echo "check-dist: ok ($(find "$DIST" -type f | wc -l) files, only our own code and generated placeholders)"
