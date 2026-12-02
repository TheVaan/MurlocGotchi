#!/bin/bash
# Prints the version of an installer build (shown on the installer page, written to manifest.json).
# Used by tools/installer/build.sh and tested by installer/test/version.test.mjs.
# Usage: tools/installer/version.sh [<repo folder> [<commit>]]
#   A RELEASE build has MG_VERSION=X.Y.Z (release.yml sets it from the tag without the "v"). It must
#   be the workspace version of Cargo.toml, which release-please bumps in the release PR: a tag and a
#   Cargo.toml that disagree stop the build (exit 1, nothing printed).
#   Every other build is a LOCAL build and can never be mistaken for a release:
#       <Cargo.toml version without a prerelease part>-dev.<N>+<commit>      e.g. 0.1.0-dev.12+a1b2c3d-dirty
#   N counts up with EVERY local build (file ~/.mg-alpha-build, outside the repository, so all
#   checkouts share it; the file keeps its old name so the counter goes on); MG_DEV_BUILD=<N>
#   (or the old name MG_ALPHA) sets it without touching the file. MG_DEV_COUNTER_FILE names another file.
# The repository and the commit name default to this script's repository and "unknown".
set -euo pipefail
REPO="${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)}"
COMMIT="${2:-unknown}"

# the workspace version: the first `version =` line of [workspace.package] in Cargo.toml (CRLF-safe)
CARGO="$(tr -d '\r' < "$REPO/Cargo.toml" | awk -F'"' '/^\[/{s=$0} s=="[workspace.package]" && /^version[ \t]*=/{print $2; exit}')" || CARGO=""   # (a missing Cargo.toml gets the message below, not only the exit of tr)
if ! [[ "$CARGO" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "version: cannot read the workspace version from $REPO/Cargo.toml (got '$CARGO')" >&2
  exit 1
fi

if [ -n "${MG_VERSION:-}" ]; then
  if ! [[ "$MG_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
    echo "version: MG_VERSION='$MG_VERSION' is not a version like 1.2.3 (the tag without the leading v)" >&2
    exit 1
  fi
  if [ "$MG_VERSION" != "$CARGO" ]; then
    echo "version: the release is $MG_VERSION but Cargo.toml says $CARGO: the tag and the files disagree, refusing to build" >&2
    exit 1
  fi
  echo "$MG_VERSION"
  exit 0
fi

N="${MG_DEV_BUILD:-${MG_ALPHA:-}}"
if [ -z "$N" ]; then
  COUNTER="${MG_DEV_COUNTER_FILE:-$HOME/.mg-alpha-build}"
  N=$(( $(cat "$COUNTER" 2>/dev/null || echo 0) + 1 ))
  echo "$N" > "$COUNTER"
fi
echo "${CARGO%%-*}-dev.$N+$COMMIT"
