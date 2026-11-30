// The developer console is not published: a public build (MG_PUBLIC=1) leaves out console.html and the link to it,
// and tools/installer/check-dist.sh fails when a public dist still has either.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "../..");
const read = (p) => fs.readFileSync(path.join(root, p), "utf8");

/** What build.sh does to the start page of a public build: `sed '/local-only:begin/,/local-only:end/d'`. */
const cutLocalOnly = (html) => html.replace(/^.*local-only:begin[\s\S]*?local-only:end.*\r?\n/m, "");

test("the start page keeps its link to the console between local-only markers, and a public build cuts it out", () => {
  const html = read("installer/index.html");
  assert.equal((html.match(/local-only:begin/g) ?? []).length, 1);
  assert.equal((html.match(/local-only:end/g) ?? []).length, 1);
  assert.ok(html.indexOf("local-only:begin") < html.indexOf('href="console.html"'));
  assert.ok(html.indexOf('href="console.html"') < html.indexOf("local-only:end"));
  const publicHtml = cutLocalOnly(html);
  assert.ok(!/console\.html|id="console-link"/.test(publicHtml), "a link to the console is left in the public start page");
  assert.ok(publicHtml.includes('id="usb-copy"'), "the cut took more than the link");
});

test("no other page links to the console", () => {
  for (const name of fs.readdirSync(path.join(root, "installer"))) {
    if (!/\.(html|js)$/.test(name) || name === "console.html" || name === "index.html") continue;
    assert.ok(!/["'/=]console\.html/.test(read(`installer/${name}`)), `${name} links to console.html`);
  }
});

test("build.sh knows MG_PUBLIC and pages.yml sets it", () => {
  assert.match(read("tools/installer/build.sh"), /MG_PUBLIC/);
  assert.match(read(".github/workflows/pages.yml"), /MG_PUBLIC:\s*"?1"?/);
});

const bash = spawnSync("bash", ["-c", "echo ok"], { encoding: "utf8" });
const haveBash = bash.status === 0 && bash.stdout.trim() === "ok";

/** Runs check-dist.sh on a dist folder made of `files` ({ name: text }). */
function check(files, env) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "mg-dist-"));
  try {
    for (const [name, text] of Object.entries(files)) fs.writeFileSync(path.join(dir, name), text);
    const script = path.join(root, "tools/installer/check-dist.sh");
    const r = spawnSync("bash", [script.replace(/\\/g, "/"), dir.replace(/\\/g, "/")], { encoding: "utf8", env: { ...process.env, MG_PUBLIC: "", ...env } });
    return { ok: r.status === 0, stderr: r.stderr };
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

const PAGE = '<!doctype html><a href="import.html">Import</a>';
const WITH_LINK = '<!doctype html><a href="console.html">Console</a>';

test("check-dist.sh: a public dist without the console passes", { skip: !haveBash }, () => {
  const r = check({ "index.html": PAGE, "env.js": "// the developer console (console.html) is local only\n" }, { MG_PUBLIC: "1" });
  assert.ok(r.ok, r.stderr);
});

test("check-dist.sh: a public dist with console.html fails", { skip: !haveBash }, () => {
  const r = check({ "index.html": PAGE, "console.html": "<!doctype html>" }, { MG_PUBLIC: "1" });
  assert.ok(!r.ok);
  assert.match(r.stderr, /console\.html is there/);
});

test("check-dist.sh: a public dist with a link to the console fails", { skip: !haveBash }, () => {
  const r = check({ "index.html": WITH_LINK }, { MG_PUBLIC: "1" });
  assert.ok(!r.ok);
  assert.match(r.stderr, /link to console\.html/);
});

test("check-dist.sh: a local dist may have the console", { skip: !haveBash }, () => {
  const r = check({ "index.html": WITH_LINK, "console.html": "<!doctype html>" }, {});
  assert.ok(r.ok, r.stderr);
});
