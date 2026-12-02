# Versions and releases

How commits become a version, how a release runs and what has to be set up once. The installer site on the web and the firmware images exist **only for released versions**.

## The rules

- The version follows [Semantic Versioning](https://semver.org/) and is **calculated from the Conventional Commits** (nobody assigns it by hand). The tool for this is `release-please` (workflow `.github/workflows/release.yml`, settings in `release-please-config.json` and `.release-please-manifest.json`).
- Every version is a Git tag `vX.Y.Z` with a GitHub release, an entry in `CHANGELOG.md` and two files on the release: `murlocgotchi-firmware-vX.Y.Z.bin` (the image from address 0, as the installer flashes it) and `murlocgotchi-installer-vX.Y.Z.zip` (the installer site). The first version is `v0.1.0`.
- GitHub Pages (https://thevaan.github.io/MurlocGotchi/) always shows **the latest release** and nothing else. A push to `main` publishes nothing.

### Commit type and version bump (as long as the major number is 0)

| Commit | Bump | Example | In the changelog |
|---|---|---|---|
| `feat:` | minor (0.1.0 → 0.2.0) | `feat(ui): add the dance game` | yes, "Features" |
| `fix:` | patch (0.2.0 → 0.2.1) | `fix(firmware): keep the save on flashing` | yes, "Bug Fixes" |
| `perf:` | patch | `perf(ui): redraw only the fish area` | yes, "Performance" |
| `refactor:` | patch | `refactor(core): split the battle module` | yes, "Refactoring" |
| breaking change: `!` after type and scope, or `BREAKING CHANGE:` in the description | **minor** (while 0.x; from 1.0.0 major) | `refactor(core)!: save format is version 1` | yes, with a note |
| `docs:` `build:` `ci:` `test:` `style:` `chore:` | none | `docs: update the handover` | **no** (hidden) |

- The **title of the pull request** becomes the commit title on a squash merge and therefore has to be a Conventional Commit (English, imperative, lowercase, see `CLAUDE.md`). The whole history of `main` so far follows this.
- If there are only hidden types since the last release (only `docs:`, `chore:` ...), **no** release pull request is made. Which types are visible is set in `changelog-sections` in `release-please-config.json` (`docs` is hidden there on purpose, because almost every handover change is a `docs:` commit; set `"hidden": false` if documentation should trigger releases).
- To force a certain version (for example `1.0.0`): put the footer `Release-As: 1.0.0` in a commit on `main`. From 1.0.0 on, a `!` becomes a major bump and a `feat` a minor bump.
- **Nobody changes a version number, `CHANGELOG.md` or `.release-please-manifest.json` by hand, and nobody makes a tag.** `release-please` does that in the release pull request. A test in the CI (`tools/release/check-versions.py`) fails when `Cargo.toml`, `firmware/Cargo.toml` and the two `Cargo.lock` files do not carry the same version.
- **There is no `version.txt`, and none is expected.** The `simple` type of `release-please` knows a `version.txt` only as an option: it updates the file when it is in the repository and does **not** create it (in the source of the type: `createIfMissing: false`; the file name can be set with `version-file`). None of the release pull requests so far (0.1.0 to 0.1.3) contained it. The version is in the four Cargo files, `.release-please-manifest.json` holds the last published one. If somebody created a `version.txt` anyway, `release-please` would keep it up to date and `check-versions.py` would check it too.

## How a release runs

1. **Carry on as usual:** merge feature pull requests into `main`, as before.
2. After every push to `main` the workflow "Release" runs. As soon as there is a visible commit since the last release, `release-please` opens a **release pull request** ("chore(main): release 0.2.0") and updates it with every further push. It contains: the new version in `Cargo.toml`, `firmware/Cargo.toml` and both `Cargo.lock` files, the new section in `CHANGELOG.md` and the new state in `.release-please-manifest.json`.
3. **Check:** Is the changelog right (read the titles, are the breaking changes there)? Is the version bump right? Is the job `verify-release-pr` in the "Release" run green (Actions → Release)? The release pull request gets **no CI** (see below); this job checks what matters: all four version files carry the version that `release-please` wrote to `.release-please-manifest.json` in the same pull request (`check-versions.py --manifest`; if `release-please` left out one of the files, the job is red, and not only after the merge, when the tag exists already), and `cargo metadata --locked` works for both workspaces. In the normal CI run, in contrast, the only rule is that the files agree with each other. The manifest is no reference there, even though between two releases it has been equal to the Cargo files since `v0.1.0` (checked against the history of `main`; before that, with `0.0.0` against `0.1.0-alpha.1`, it was not).
4. **Merge** (the client, when they want a release; until then the pull request can stay open as long as needed and grows along).
5. The workflow "Release" runs again and does, in order:
   - Job `release-please`: the tag `vX.Y.Z` and a **draft** of the GitHub release with the changelog text (`draft` and `force-tag-creation` in `release-please-config.json`).
   - Job `pages`: builds the state **of the tag** (`pages.yml`, with `MG_VERSION` = tag without the `v`; the build stops if `Cargo.toml` says something else) and publishes the site. The first run with an empty cache takes long (order of 15 to 25 minutes, not measured). At its end the build checks that the site is complete: `tools/installer/check-refs.mjs` follows every relative reference of every HTML page (scripts, imports, `importer.wasm`, `manifest.json`, `assets/files.json`) and fails when a file is missing in the output folder (in version 0.1.2 `import-measure.js` was missing like this and the importer page was dead). The same check without the firmware toolchain already runs in the pull request (CI job `installer-pages`) and locally with `bash tools/installer/check-pages.sh`. **A new file in `installer/` that a page loads: add it to `tools/installer/copy-pages.sh`**, otherwise the CI fails.
   - Job `assets`: attaches the image and the ZIP to the draft and **publishes** the release afterwards. So it is never public without its files.
6. **Check:** the new version (without `-dev`) is shown on the site under the title, and the two files are under Releases.

**Why everything is in one workflow:** tags, releases and pull requests made with the built-in `GITHUB_TOKEN` **do not start other workflows** (GitHub's protection against endless loops). A workflow "on tag" would therefore never run; `release.yml` calls `pages.yml` and the upload itself, depending on the outputs of `release-please` (`release_created`, `tag_name`).

### Why the release is a draft first (immutable releases)

"Immutable releases" is switched on in the repository (Settings → General). A published release then **can get no more files**, and its tag cannot be moved or reused, not even after the release is deleted. That is why `release-please` makes the release a draft, the job `assets` uploads the files and only then publishes it. If the build fails, the draft stays (not public): job "Re-run failed jobs" in the "Release" run. A partly successful upload can be repeated that way as well: the step first asks what is on the draft already, skips a complete file of the same size, and deletes and uploads again what is there incomplete or with another size (deleting is allowed as long as the release is a draft). The release is published only when both files are on the draft, complete and of the right size. A mistake in the release after publishing cannot be corrected, only by a new release.

The tag `v0.1.0` was used up by the first attempt (a release without files, deleted afterwards); `.release-please-manifest.json` says `0.1.0`, so the next release is `0.1.1` or `0.2.0`.

### A hotfix

There is only `main` (no maintenance branch): fix the bug with a `fix:` commit on `main` (pull request as usual), the release pull request proposes `X.Y.Z+1`, check, merge. For an urgently needed state without other work in progress: merge nothing else into `main` beforehand. Do not "repair" a mistake **in** the release process (tag there, build broken) by moving or deleting the tag, but forwards: `fix:` and a new release.

### Publishing a version again

Rebuild and publish the site from an existing tag (for example after an outage of Pages): **Actions → Pages → Run workflow**, branch **`main`**, field `tag` = `v0.1.0` (empty = the latest release). The build runs on the state of the tag. A run on another branch or without a release only builds (a test of the workflow). This does not change the files on the release; if they are missing, use **Re-run failed jobs** in the "Release" run (the intermediate result of the files is kept for 14 days).

### Local versions

`tools/installer/build.sh` without `MG_VERSION` builds a developer version: `X.Y.Z-dev.N+<commit>` (for example `0.1.0-dev.12+a1b2c3d-dirty`), where `X.Y.Z` is the version in `Cargo.toml` (that of the **last** release), `N` is a counter that goes up with every local build (`~/.mg-alpha-build` in WSL), and `-dirty` shows that uncommitted changes are in it. Such a version is in `manifest.json` and on the site and can never be mistaken for a release. `MG_VERSION` is meant for the workflow; setting it to a number that does not match `Cargo.toml` stops the build (`tools/installer/version.sh`).

## Supply chain: fixed versions and checksums

- **Actions** (`actions/checkout`, `googleapis/release-please-action` and the others) are pinned to a **commit** in all three workflows, with the version as a comment behind it: `uses: actions/checkout@3d3c42e… # v7.0.1`. A tag can be moved; a moved tag of `release-please-action` would run with the write rights of `release.yml`. To update: choose the new version, find the commit for it (`git ls-remote https://github.com/<owner>/<name> refs/tags/<tag> 'refs/tags/<tag>^{}'`; for an annotated tag the line with `^{}` counts) and replace both parts. A test (`installer/test/workflows.test.mjs`) fails when an action is again there with a tag only.
- **espup and espflash** are downloaded by `pages.yml` as a file from GitHub. Next to `ESPUP_VERSION` and `ESPFLASH_VERSION` the SHA-256 values are in `env` (`ESPUP_SHA256`, `ESPFLASH_SHA256`); the step checks the file before use (`sha256sum --check --strict`) and stops on a difference. For a new version: download the file, make its `sha256sum` and compare it with the "digest" of the asset on the release page (`gh api repos/esp-rs/espup/releases/tags/<tag> --jq '.assets[] | [.name,.digest]'`), then replace both values. **Not checked** are the parts that espup downloads itself (Xtensa Rust toolchain, GCC) and the packages of `cargo`.
- **esp-web-tools and three from unpkg** (`installer/index.html`, `installer/import.html`) have no integrity check. An `integrity` attribute on the module script checks only that one file, not what it loads later (measured in Chrome 158); only an `integrity` section in the import map would apply, and it needs every module URL with its hash (for esp-web-tools 26 files with a hash in the name). This has not been half-done. Suggestion: ship them with the build (download the package from the npm registry with a fixed hash and put it in `installer/dist/vendor/`), which also removes the request to a foreign server.

## To set up once (settings in the repository)

1. **Settings → Actions → General → Workflow permissions → tick "Allow GitHub Actions to create and approve pull requests".** Without it `release-please` fails when it creates the pull request ("GitHub Actions is not permitted to create or approve pull requests").
2. **Settings → Pages → Source: "GitHub Actions"** (already set so, see `docs/INSTALLATION.md`).
3. **The first release (`v0.1.0`):**
   - Merge the pull request with this setup. After that the first run of "Release" makes the release pull request "chore(main): release 0.1.0". Until the first release the site on the web shows the state from before the switch.
   - **Why 0.1.0:** as long as there is no release, `release-please` takes the version from `initial-version` in `release-please-config.json` (`0.1.0`) and calculates nothing (without this setting the first version would be `1.0.0`, even with `0.0.0` in the manifest). The manifest `.release-please-manifest.json` starts at `0.0.0`, which stands for "nothing published yet". So there is **no `release-as`** that would have to be removed afterwards: `initial-version` only works until the first release, after that `release-please` calculates from the commits. The earlier version `0.1.0-alpha.1` in the files becomes `0.1.0` that way.
   - **Why the changelog is short:** `bootstrap-sha` in `release-please-config.json` is the commit `c8c6337` ("use 0.1.0-alpha.1 as the version"). The first changelog lists only commits since then (about 20, of which the `feat` entries and the breaking change are visible), not all 131 of the history (those are in `git log` and in `docs/HANDOVER.md`). `bootstrap-sha` only works until there is a release; after that it has no effect and may stay.
   - Check the release pull request (see above, step 3), merge it and watch the "Release" run. Afterwards the site must say `0.1.0` and the release must have the two files.
4. Nothing else: no secret, no token of its own.

### The release pull request has no CI

Pull requests made with the `GITHUB_TOKEN` do not start workflows either, so the CI (`ci.yml`) does not run on the release pull request. This is not critical, because it changes only version numbers, the manifest and the changelog; the job `verify-release-pr` checks exactly that. If you want CI on it anyway:

- **Quick, by hand:** close the pull request and open it again (a "reopened" triggered by a person starts the CI). Again after every new push by `release-please`.
- **Permanently:** create a personal access token (or a GitHub App) as a secret (`RELEASE_PLEASE_TOKEN`) and pass it in `release.yml` at the step `release-please` with `token: ${{ secrets.RELEASE_PLEASE_TOKEN }}`. Then pull requests and tags of the tool start workflows like those of a person. It changes nothing else in the process; it is not needed.

## What the program version is **not**

The version of the program (`vX.Y.Z`) is independent of the versions of the file formats. These have numbers of their own that change only when the respective layout changes, and **not** automatically with a release:

- **Save format:** `FORMAT_VERSION` in `crates/core/src/save.rs` (1 today). **Rule (decision of the client, 2026-11-30):** every change to the layout of the saved game needs a bump of `FORMAT_VERSION` **and** a reader (migration) for the previous version(s); saved games of published versions must never become unreadable. That there are no readers today is only the current state: version 1 is the basis, there is nothing to migrate yet (`docs/HANDOVER.md`, row "Speicherformat wieder Version 1"). A save of a foreign version is not touched by the game and triggers the message to delete it. A version bump of the program (for example 0.3.0) says nothing about this, and a save survives an update as long as the layout stays the same.
- **Asset formats:** `.mgi` (images), `.mgf` (font, version 2; the placeholder font version 1), `.mgs` (sounds), `MGM1` (metadata of the creatures) and the USB transfer protocol (`VERSION` in `crates/transfer`).

A release that changes one of these layouts should be marked with `!` (breaking change) when existing saved games or files on the SD card are affected.
