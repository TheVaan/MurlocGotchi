#!/usr/bin/env python3
"""Checks that every file that carries the version of the project says the same.

release-please bumps these files in the release pull request (release-please-config.json, "extra-files"):
  Cargo.toml          [workspace.package] version
  firmware/Cargo.toml [package] version
  Cargo.lock          version of every murlocgotchi-* crate
  firmware/Cargo.lock version of every murlocgotchi-* crate (the firmware itself and the workspace crates it uses)
  version.txt         only when it exists (the "simple" release type writes it with the first release)
Run by the verify-release-pr job of release.yml and by CI. Nobody edits these versions by hand.

Usage: tools/release/check-versions.py [--root DIR] [VERSION]
  With VERSION every file must say exactly that; without, they must only agree with each other.
Exit code 0 = all the same, 1 = a difference (printed), 2 = a file could not be read.
"""
import pathlib
import sys
import tomllib


def versions(root: pathlib.Path) -> dict[str, set[str]]:
    """Maps a description of every place to the set of versions found there."""
    found: dict[str, set[str]] = {}

    def toml(name: str) -> dict:
        with open(root / name, "rb") as f:
            return tomllib.load(f)

    found["Cargo.toml [workspace.package]"] = {toml("Cargo.toml")["workspace"]["package"]["version"]}
    found["firmware/Cargo.toml [package]"] = {toml("firmware/Cargo.toml")["package"]["version"]}
    for lock in ("Cargo.lock", "firmware/Cargo.lock"):
        crates = [p for p in toml(lock)["package"] if p["name"].startswith("murlocgotchi-")]
        if not crates:
            raise ValueError(f"{lock} has no murlocgotchi-* crate")
        found[f"{lock} (murlocgotchi-* crates)"] = {p["version"] for p in crates}
    version_txt = root / "version.txt"
    if version_txt.exists():
        found["version.txt"] = {version_txt.read_text().strip()}
    return found


def main(argv: list[str]) -> int:
    root = pathlib.Path(__file__).resolve().parents[2]
    expected = None
    args = list(argv)
    while args:
        a = args.pop(0)
        if a == "--root":
            root = pathlib.Path(args.pop(0))
        else:
            expected = a.removeprefix("v")
    try:
        found = versions(root)
    except (OSError, KeyError, ValueError, tomllib.TOMLDecodeError) as e:
        print(f"check-versions: cannot read the versions: {e!r}", file=sys.stderr)
        return 2
    every = set().union(*found.values())
    for place, vs in found.items():
        print(f"{place}: {', '.join(sorted(vs))}")
    if len(every) != 1 or (expected is not None and every != {expected}):
        print(f"check-versions: the files do not all say {expected or 'the same version'}", file=sys.stderr)
        return 1
    print(f"check-versions: ok ({next(iter(every))})")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
