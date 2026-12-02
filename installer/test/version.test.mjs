// The version of a build: a release build takes the exact version from the tag and refuses a Cargo.toml that
// says something else, a local build is X.Y.Z-dev.N+commit and can never be mistaken for a release
// (tools/installer/version.sh). Also: the files that carry the version agree (tools/release/check-versions.py)
// and the release setup (release-please, the workflows) has the shape docs/RELEASE.md describes.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "../..");
const read = (p) => fs.readFileSync(path.join(root, p), "utf8");
const posix = (p) => p.replace(/\\/g, "/");

const have = (cmd, args) => {
  const r = spawnSync(cmd, args, { encoding: "utf8" });
  return r.status === 0;
};
const haveBash = have("bash", ["-c", "true"]);
const havePython = have("python3", ["-c", "import tomllib"]);

const cargoToml = (version, eol = "\n") =>
  ["[workspace]", 'members = ["crates/core"]', "", "[workspace.package]", 'edition = "2021"', `version = "${version}"`, ""].join(eol);

/** A throw-away repository folder holding `files` ({ name: text }). */
function withRepo(files, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "mg-version-"));
  try {
    for (const [name, text] of Object.entries(files)) {
      fs.mkdirSync(path.dirname(path.join(dir, name)), { recursive: true });
      fs.writeFileSync(path.join(dir, name), text);
    }
    return fn(dir);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

/** Runs version.sh for a repository folder; `env` replaces MG_VERSION, MG_DEV_BUILD and MG_ALPHA. */
function version(dir, env = {}, commit = "abc1234") {
  const script = posix(path.join(root, "tools/installer/version.sh"));
  const clean = { ...process.env, MG_VERSION: "", MG_DEV_BUILD: "", MG_ALPHA: "", MG_DEV_COUNTER_FILE: posix(path.join(dir, "counter")) };
  const r = spawnSync("bash", [script, posix(dir), commit], { encoding: "utf8", env: { ...clean, ...env } });
  return { ok: r.status === 0, out: r.stdout.trim(), err: r.stderr };
}

test("a release build takes the version of the tag when Cargo.toml says the same", { skip: !haveBash }, () => {
  withRepo({ "Cargo.toml": cargoToml("0.1.0") }, (dir) => {
    const r = version(dir, { MG_VERSION: "0.1.0" });
    assert.ok(r.ok, r.err);
    assert.equal(r.out, "0.1.0");
  });
});

test("a release build stops when the tag and Cargo.toml disagree", { skip: !haveBash }, () => {
  withRepo({ "Cargo.toml": cargoToml("0.1.0") }, (dir) => {
    for (const tagged of ["0.2.0", "0.1.1", "0.1.0-alpha.1", "1.0.0"]) {
      const r = version(dir, { MG_VERSION: tagged });
      assert.ok(!r.ok, `${tagged} was accepted`);
      assert.equal(r.out, "");
      assert.match(r.err, /disagree/);
    }
  });
});

test("a release build wants the plain version, not the tag name", { skip: !haveBash }, () => {
  withRepo({ "Cargo.toml": cargoToml("0.1.0") }, (dir) => {
    for (const bad of ["v0.1.0", "0.1", "latest", "0.1.0 "]) {
      assert.ok(!version(dir, { MG_VERSION: bad }).ok, `'${bad}' was accepted`);
    }
  });
});

test("a local build is X.Y.Z-dev.N+commit, from the Cargo.toml version without its prerelease part", { skip: !haveBash }, () => {
  for (const cargo of ["0.1.0", "0.1.0-alpha.1", "0.4.2"]) {
    withRepo({ "Cargo.toml": cargoToml(cargo) }, (dir) => {
      const r = version(dir, { MG_DEV_BUILD: "12" }, "a1b2c3d-dirty");
      assert.ok(r.ok, r.err);
      assert.equal(r.out, `${cargo.split("-")[0]}-dev.12+a1b2c3d-dirty`);
    });
  }
});

test("a local build can never look like a release", { skip: !haveBash }, () => {
  withRepo({ "Cargo.toml": cargoToml("0.1.0") }, (dir) => {
    const r = version(dir, { MG_DEV_BUILD: "1" });
    assert.notEqual(r.out, "0.1.0");
    assert.doesNotMatch(r.out, /^\d+\.\d+\.\d+$/);
  });
});

test("the local number counts up with every build and MG_ALPHA still names it", { skip: !haveBash }, () => {
  withRepo({ "Cargo.toml": cargoToml("0.1.0") }, (dir) => {
    assert.equal(version(dir).out, "0.1.0-dev.1+abc1234");
    assert.equal(version(dir).out, "0.1.0-dev.2+abc1234");
    assert.equal(version(dir, { MG_ALPHA: "9" }).out, "0.1.0-dev.9+abc1234");
    assert.equal(version(dir).out, "0.1.0-dev.3+abc1234", "a given number does not touch the counter");
  });
});

test("Cargo.toml with Windows line ends reads the same", { skip: !haveBash }, () => {
  withRepo({ "Cargo.toml": cargoToml("0.3.1", "\r\n") }, (dir) => {
    assert.equal(version(dir, { MG_VERSION: "0.3.1" }).out, "0.3.1");
  });
});

test("the version of the repository itself is readable", { skip: !haveBash }, () => {
  const r = version(root, { MG_DEV_BUILD: "1" });
  assert.ok(r.ok, r.err);
  assert.match(r.out, /^\d+\.\d+\.\d+-dev\.1\+abc1234$/);
});

// --- the files that carry the version ---

const lock = (version, extra = "") =>
  `version = 4\n\n[[package]]\nname = "serde"\nversion = "1.0.0"\n\n[[package]]\nname = "murlocgotchi-core"\nversion = "${version}"\n${extra}`;
const files = (v) => ({
  "Cargo.toml": cargoToml(v),
  "firmware/Cargo.toml": `[package]\nname = "murlocgotchi-firmware"\nversion = "${v}"\n`,
  "Cargo.lock": lock(v),
  "firmware/Cargo.lock": lock(v, `\n[[package]]\nname = "murlocgotchi-firmware"\nversion = "${v}"\n`),
});
const checkVersions = (dir, ...args) => {
  const r = spawnSync("python3", [path.join(root, "tools/release/check-versions.py"), "--root", dir, ...args], { encoding: "utf8" });
  return { status: r.status, out: r.stdout, err: r.stderr };
};

test("check-versions: the four files agree", { skip: !havePython }, () => {
  withRepo(files("0.1.0"), (dir) => {
    assert.equal(checkVersions(dir).status, 0);
    assert.equal(checkVersions(dir, "0.1.0").status, 0);
    assert.equal(checkVersions(dir, "v0.1.0").status, 0, "a leading v is allowed");
    assert.equal(checkVersions(dir, "0.2.0").status, 1);
  });
});

test("check-versions: a lock file that was not bumped is found", { skip: !havePython }, () => {
  for (const stale of ["Cargo.lock", "firmware/Cargo.lock", "firmware/Cargo.toml", "Cargo.toml"]) {
    withRepo({ ...files("0.2.0"), [stale]: files("0.1.0")[stale] }, (dir) => {
      const r = checkVersions(dir);
      assert.equal(r.status, 1, `${stale} stale was not found`);
      assert.match(r.out, /0\.1\.0/);
    });
  }
});

test("check-versions --manifest: every file must say the version of the manifest", { skip: !havePython }, () => {
  const manifest = (v) => ({ ".release-please-manifest.json": JSON.stringify({ ".": v }) });
  // what a good release pull request looks like: the manifest and the four files all bumped
  withRepo({ ...files("0.2.0"), ...manifest("0.2.0") }, (dir) => {
    const r = checkVersions(dir, "--manifest");
    assert.equal(r.status, 0, r.out + r.err);
    assert.match(r.out, /manifest\.json: 0\.2\.0/);
  });
  // release-please bumped the manifest but not one of the extra-files: the files agree with each other, and still it is red
  for (const stale of ["Cargo.lock", "firmware/Cargo.lock", "firmware/Cargo.toml", "Cargo.toml"]) {
    withRepo({ ...files("0.1.0"), [stale]: files("0.1.0")[stale], ...manifest("0.2.0") }, (dir) => {
      assert.equal(checkVersions(dir).status, 0, "without --manifest the old files agree with each other");
      const r = checkVersions(dir, "--manifest");
      assert.equal(r.status, 1, `${stale} without the bump was not found`);
      assert.match(r.err, /do not all say 0\.2\.0 \(the manifest\)/);
    });
  }
  // the manifest unreadable or the arguments wrong: exit 2, not a pass
  withRepo(files("0.2.0"), (dir) => assert.equal(checkVersions(dir, "--manifest").status, 2));
  withRepo({ ...files("0.2.0"), ...manifest("0.2.0") }, (dir) => {
    assert.equal(checkVersions(dir, "--manifest", "0.2.0").status, 2);
    assert.equal(checkVersions(dir, "--nonsense").status, 2);
  });
});

test("check-versions --manifest: the real repository (between two releases the manifest is the version of the files)", { skip: !havePython }, () => {
  const r = checkVersions(root, "--manifest");
  assert.equal(r.status, 0, r.out + r.err);
});

test("check-versions: a version.txt is checked when it is there", { skip: !havePython }, () => {
  withRepo({ ...files("0.2.0"), "version.txt": "0.2.0\n" }, (dir) => assert.equal(checkVersions(dir).status, 0));
  withRepo({ ...files("0.2.0"), "version.txt": "0.1.0\n" }, (dir) => assert.equal(checkVersions(dir).status, 1));
});

test("check-versions: the real repository agrees", { skip: !havePython }, () => {
  const r = checkVersions(root);
  assert.equal(r.status, 0, r.out + r.err);
});

// --- the release setup ---

test("release-please: the settings of the versioning rules", () => {
  const cfg = JSON.parse(read("release-please-config.json"));
  assert.equal(cfg["release-type"], "simple");
  assert.equal(cfg["bump-minor-pre-major"], true, "a breaking change bumps the minor while major is 0");
  assert.notEqual(cfg["bump-patch-for-minor-pre-major"], true, "a feature bumps the minor, not the patch");
  assert.equal(cfg["include-v-in-tag"], true);
  assert.ok(!("release-as" in cfg) && !("release-as" in cfg.packages["."]), "release-as must not stay in the config");
  const manifest = JSON.parse(read(".release-please-manifest.json"));
  assert.deepEqual(Object.keys(manifest), ["."]);
  assert.match(cfg["bootstrap-sha"], /^[0-9a-f]{40}$/);
  assert.equal(cfg["initial-version"], "0.1.0", "without it the first release would be 1.0.0");
  const shown = cfg["changelog-sections"].filter((s) => !s.hidden).map((s) => s.type);
  for (const t of ["feat", "fix"]) assert.ok(shown.includes(t), `${t} must be in the changelog`);
});

test("release-please: it updates every file that carries the version", () => {
  const cfg = JSON.parse(read("release-please-config.json"));
  const extra = cfg.packages["."]["extra-files"].map((e) => e.path).sort();
  assert.deepEqual(extra, ["Cargo.lock", "Cargo.toml", "firmware/Cargo.lock", "firmware/Cargo.toml"]);
  for (const p of extra) assert.ok(fs.existsSync(path.join(root, p)), `${p} is missing`);
});

test("workflows: Pages is published for a release only, no longer on a push", () => {
  const pages = read(".github/workflows/pages.yml");
  assert.match(pages, /workflow_call:/);
  assert.match(pages, /workflow_dispatch:/);
  assert.doesNotMatch(pages, /^\s*push:/m, "pages.yml must not deploy on every push to main");
  assert.doesNotMatch(pages, /run_number|MG_ALPHA/, "the run number is no version any more");
  assert.match(pages, /MG_VERSION/);
  const release = read(".github/workflows/release.yml");
  assert.match(release, /googleapis\/release-please-action@[0-9a-f]{40} # v\d+\.\d+\.\d+\s*$/m, "the action is pinned to a commit, with its version as a comment");
  assert.match(release, /uses: \.\/\.github\/workflows\/pages\.yml/);
  assert.match(release, /release_created == 'true'/);
});
