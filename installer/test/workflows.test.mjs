// The supply chain of the workflows: every action is pinned to a commit (a tag can be moved, which would run other
// code with the write rights of release.yml), and what pages.yml downloads is checked against a SHA-256 first.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "../..");
const workflows = fs.readdirSync(path.join(root, ".github/workflows")).filter((n) => n.endsWith(".yml"));
const read = (name) => fs.readFileSync(path.join(root, ".github/workflows", name), "utf8");

test("every action of every workflow is pinned to a commit SHA, with its version as a comment", () => {
  assert.ok(workflows.length >= 3);
  let count = 0;
  for (const name of workflows) {
    const uses = [...read(name).matchAll(/^\s*(?:- )?uses:[ \t]*(\S+)(.*)$/gm)].filter((m) => !m[1].startsWith("./"));
    for (const [, action, rest] of uses) {
      count += 1;
      assert.match(action, /^[\w.-]+\/[\w./-]+@[0-9a-f]{40}$/, `${name}: ${action} is not pinned to a 40 character commit SHA`);
      assert.match(rest, /^\s+# v\d+(\.\d+)*\s*$/, `${name}: ${action} has no "# vX.Y.Z" comment after the SHA`);
    }
  }
  assert.ok(count >= 10, `only ${count} actions found, is the pattern right?`);
});

test("pages.yml checks the SHA-256 of espup and espflash before it uses them", () => {
  const pages = read("pages.yml");
  for (const tool of ["ESPUP", "ESPFLASH"]) {
    assert.match(pages, new RegExp(`^  ${tool}_VERSION: v\\d+\\.\\d+\\.\\d+\\s*$`, "m"));
    assert.match(pages, new RegExp(`^  ${tool}_SHA256: [0-9a-f]{64}\\s*$`, "m"), `${tool}_SHA256 is not a SHA-256`);
    assert.match(pages, new RegExp(`echo "\\$\\{${tool}_SHA256\\}  \\S+" \\| sha256sum --check --strict -`), `${tool} is not checked`);
  }
  // the check comes between the download and the use
  const at = (text) => {
    const i = pages.indexOf(text);
    assert.notEqual(i, -1, `${text} is not in pages.yml`);
    return i;
  };
  assert.ok(at('-o "$RUNNER_TEMP/espup"') < at('echo "${ESPUP_SHA256}') && at('echo "${ESPUP_SHA256}') < at('install -m 755 "$RUNNER_TEMP/espup"'));
  assert.ok(at('-o "$RUNNER_TEMP/espflash.zip"') < at('echo "${ESPFLASH_SHA256}') && at('echo "${ESPFLASH_SHA256}') < at('unzip -o "$RUNNER_TEMP/espflash.zip"'));
});
