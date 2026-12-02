// tools/installer/check-refs.mjs: a page of the built site must find every file it asks for.
// The case behind it: version 0.1.2 shipped without import-measure.js (build.sh did not copy it), and the importer page was dead.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { checkDist, jsRefs } from "../../tools/installer/check-refs.mjs";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "../..");

const INDEX = `<!doctype html><link rel="stylesheet" href="site.css"><a href="import.html#top">import</a>
<esp-web-install-button manifest="manifest.json"></esp-web-install-button>
<script type="module" src="https://unpkg.com/esp-web-tools@10/dist/web/install-button.js?module"></script>
<script type="module">
  import { copyFiles } from "./usb-copy.js";
  fetch("manifest.json"); fetch("assets/files.json");
  const f = await fetch("assets/" + name);
</script>`;
const IMPORT = `<!doctype html><script type="importmap">{ "imports": { "three": "https://unpkg.com/three@0.170.0/build/three.module.js", "three/addons/": "https://unpkg.com/three@0.170.0/examples/jsm/" } }</script>
<script type="module">import { run } from "./importer.js";</script>`;
const GOOD = {
  "index.html": INDEX,
  "import.html": IMPORT,
  "site.css": "body { background: url(bg.svg); }",
  "bg.svg": "<svg/>",
  "usb-copy.js": "export function copyFiles() {}",
  "importer.js": `import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import {
  a,
  b,
} from "./helper.js";
export { c } from "./helper.js";
export async function load(url = "importer.wasm") { return WebAssembly.instantiateStreaming(fetch(url)); }
// import "./not-a-reference.js"
/* import "./nor-this.js" */`,
  "helper.js": "export const a = 1, b = 2, c = 3;",
  "importer.wasm": "",
  "murlocgotchi-firmware.bin": "",
  "manifest.json": JSON.stringify({ builds: [{ parts: [{ path: "murlocgotchi-firmware.bin", offset: 0 }] }] }),
};

/** Makes a dist folder of `files` ({ "dir/name": text }), runs `fn(dir)` and removes it again. */
function withDist(files, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "mg-refs-"));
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
const withFiles = (extra, remove = []) => {
  const files = { ...GOOD, "assets/files.json": "[]", ...extra };
  for (const name of remove) delete files[name];
  return files;
};
const problemsOf = (files) => withDist(files, (dir) => checkDist(dir).problems);

test("a complete dist passes; comments, external URLs, the import map and a prefix like assets/ are no problem", () => {
  assert.deepEqual(problemsOf(withFiles({})), []);
});

test("a static import of a file that is not in the dist fails (the 0.1.2 case)", () => {
  const problems = problemsOf(withFiles({}, ["helper.js"]));
  assert.equal(problems.length, 1, problems.join("\n"));
  assert.match(problems[0], /^importer\.js: "\.\/helper\.js" is not in the folder/);
});

test("a dynamic import in an inline module, a script src and a link href are followed", () => {
  const page = '<!doctype html><link rel="icon" href="icon.svg"><script src="boot.js"></script><script type="module">const m = await import("./late.js");</script>';
  const problems = problemsOf(withFiles({ "index.html": page }, ["usb-copy.js"]));
  assert.deepEqual(problems.map((p) => p.replace(/ \(.*$/, "")), [
    'index.html: "icon.svg" is not in the folder',
    'index.html: "boot.js" is not in the folder',
    'index.html: "./late.js" is not in the folder',
  ]);
});

test("a missing importer.wasm, manifest or firmware image fails, also when only a default value names it", () => {
  assert.match(problemsOf(withFiles({}, ["importer.wasm"])).join("\n"), /importer\.js: "importer\.wasm" is not in the folder/);
  assert.match(problemsOf(withFiles({}, ["manifest.json"])).join("\n"), /index\.html: "manifest\.json" is not in the folder/);
  assert.match(problemsOf(withFiles({}, ["murlocgotchi-firmware.bin"])).join("\n"), /manifest\.json: "murlocgotchi-firmware\.bin" is not in the folder/);
});

test("assets/files.json: every listed file must be there with its size", () => {
  const list = JSON.stringify([{ path: "bg/a.mgi", size: 3 }, { path: "bg/b.mgi", size: 3 }, { path: "snd/c.mgs", size: 5 }]);
  const files = withFiles({ "assets/files.json": list, "assets/bg/a.mgi": "abc", "assets/bg/b.mgi": "abcd" });
  const problems = problemsOf(files);
  assert.equal(problems.length, 2, problems.join("\n"));
  assert.match(problems.join("\n"), /b\.mgi has 4 bytes, the list says 3/);
  assert.match(problems.join("\n"), /lists snd\/c\.mgs, which is not in the folder/);
});

test("a bare import that the import map of the page does not have fails", () => {
  const page = '<!doctype html><script type="module">import { run } from "./importer.js";</script>'; // no import map
  const problems = problemsOf(withFiles({ "import.html": page }));
  assert.match(problems.join("\n"), /"three" is a bare import that the import map of import\.html does not have/);
});

test("the exact case counts (GitHub Pages is case sensitive, a Windows disk is not)", () => {
  const problems = problemsOf(withFiles({ "index.html": INDEX.replace('href="site.css"', 'href="Site.css"') }));
  assert.match(problems.join("\n"), /"Site\.css" is not in the folder/);
});

test("a link to console.html in a dist without it fails: that is what a public build must not have", () => {
  const problems = problemsOf(withFiles({ "index.html": INDEX + '<a href="console.html">console</a>' }));
  assert.match(problems.join("\n"), /index\.html: "console\.html" is not in the folder/);
});

test("a path that starts with / fails (the site lives in a sub folder of its host)", () => {
  const problems = problemsOf(withFiles({ "index.html": INDEX + '<script src="/site.js"></script>' }));
  assert.match(problems.join("\n"), /"\/site\.js" starts with \//);
});

test("a folder without index.html is not a dist", () => {
  assert.match(problemsOf({ "other.html": "<!doctype html>" }).join("\n"), /index\.html is not in the folder/);
});

test("jsRefs finds the shapes the installer uses", () => {
  const refs = jsRefs('import "./a.js";\nimport x, { y } from "./b.js";\nconst m = await import("./c.js");\nnew URL("d.json", import.meta.url);\nfetch("e.json");\nconst u = "f.wasm";\n');
  assert.deepEqual(refs.map((r) => `${r.kind}:${r.spec}`).sort(), ["doc:e.json", "doc:f.wasm", "import:./a.js", "import:./b.js", "import:./c.js", "url:d.json"]);
});

const bash = spawnSync("bash", ["-c", "echo ok"], { encoding: "utf8" });
const haveBash = bash.status === 0 && bash.stdout.trim() === "ok";

test("check-pages.sh: the copy list of build.sh covers every reference of the real pages (public and local build)", { skip: !haveBash }, () => {
  const script = path.join(root, "tools/installer/check-pages.sh").replaceAll("\\", "/");
  const r = spawnSync("bash", [script], { encoding: "utf8" });
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout, /public build[\s\S]*ok \(3 pages[\s\S]*local build[\s\S]*ok \(4 pages/);
});
