// Drives the importer page in headless Chrome against a WHOLE wow.export folder: the folder is
// chosen like a person does (the directory input), the page classifies it, the check asserts what was
// found and how, runs "import all selected", asserts the files that came out, compares them byte for
// byte with what the old flow (one model folder at a time, importer.js of an older commit) makes, and
// writes the files and screenshots to an output folder.
// Usage: node folder-check.mjs <export-folder> <out-folder> <importer.wasm> [--synthetic] [--battle]
//   --synthetic  builds a test folder from the real one (make-synthetic.mjs: copies renamed as a boar
//                and a wolf, broken and useless files) and checks that the page handles all of it
//   --battle     with the option "Kampf-Animationen" on
// Environment: CHROME (default C:/Program Files/Google/Chrome/Application/chrome.exe), LEGACY_REV
// (the commit whose installer/importer.js is the old flow; default 68e157e).
// Needs Chrome and network access (the page loads three.js from unpkg). The folder holds game files of
// someone else: keep it and the output outside the repository. Exit code 1 when something is wrong.
import { chromium } from "playwright-core";
import { execFileSync } from "node:child_process";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { makeSynthetic } from "./make-synthetic.mjs";
import { readZip } from "../../installer/import-files.js";

const flags = process.argv.slice(2).filter((a) => a.startsWith("--"));
const [exportDir, outDir, wasmPath] = process.argv.slice(2).filter((a) => !a.startsWith("--"));
if (!exportDir || !outDir || !wasmPath) {
  console.error("usage: node folder-check.mjs <export-folder> <out-folder> <importer.wasm> [--synthetic] [--battle]");
  process.exit(1);
}
const synthetic = flags.includes("--synthetic");
const battle = flags.includes("--battle");
const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "../..");
const site = path.join(repo, "installer");
const legacyRev = process.env.LEGACY_REV || "68e157e";
const legacySource = execFileSync("git", ["-C", repo, "show", `${legacyRev}:installer/importer.js`], { encoding: "utf8" });
fs.mkdirSync(outDir, { recursive: true });
const folder = synthetic ? path.join(outDir, "_synthetic-input") : exportDir;
if (synthetic) makeSynthetic(exportDir, folder);

const failures = [];
const check = (ok, what) => { console.log(`${ok ? "ok  " : "FAIL"} ${what}`); if (!ok) failures.push(what); };

// ---- what the check expects ----

const STAGE_FILES = {
  b: (n) => ["idle", "eat", "play", "sad", "sleep", "hatch"].map((s) => `spr/b${n}${s}.mgi`).concat(`spr/b${n}meta.mgm`),
  a: (n, skip = []) => ["idle", "eat", "play", "sad", "sleep"].filter((s) => !skip.includes(s)).map((s) => `spr/a${n}${s}.mgi`).concat(`spr/a${n}meta.mgm`),
  e: () => ["spr/egg.mgi", "spr/egg1.mgi", "spr/egg2.mgi"],
  enemy: (n) => ["idle", "attack", "hurt", "defeat"].map((s) => `spr/e${n}${s}.mgi`),
  font: () => [16, 24, 32, 48].map((s) => `font/f${s}.mgf`),
  flag: () => ["icons/afight.mgi"],
};
// path of the glTF (or font) -> what the rules have to make of it (the retail export: the egg, six babies, the six grown ups
// murloc2_<skin> the game uses, the dueling flag and the font; the other grown up skins are ignored, see below)
const REAL = {
  "creature/egg/eggcreature01.gltf": { rule: "egg", files: STAGE_FILES.e() },
  "creature/murloc/babymurloc_murlocbabyblue.gltf": { rule: "murloc", files: STAGE_FILES.b(0) },
  "creature/murloc/babymurloc_murlocbabygreen.gltf": { rule: "murloc", files: STAGE_FILES.b(1) },
  "creature/murloc/babymurloc_murlocbabyorange.gltf": { rule: "murloc", files: STAGE_FILES.b(2) },
  "creature/murloc/babymurloc_murlocbabypink.gltf": { rule: "murloc", files: STAGE_FILES.b(3) },
  "creature/murloc/babymurloc_murlocbabypurple.gltf": { rule: "murloc", files: STAGE_FILES.b(4) },
  "creature/murloc/babymurloc_murlocbabywhite.gltf": { rule: "murloc", files: STAGE_FILES.b(5) },
  // the grown ups keep the number of the baby: purple is the grown up of the pink baby (3), darkpurple that of the purple one (4)
  "creature/murloc2/murloc2_blue.gltf": { rule: "murloc", files: STAGE_FILES.a(0) },
  "creature/murloc2/murloc2_green.gltf": { rule: "murloc", files: STAGE_FILES.a(1) },
  "creature/murloc2/murloc2_orange.gltf": { rule: "murloc", files: STAGE_FILES.a(2) },
  "creature/murloc2/murloc2_purple.gltf": { rule: "murloc", files: STAGE_FILES.a(3) },
  "creature/murloc2/murloc2_darkpurple.gltf": { rule: "murloc", files: STAGE_FILES.a(4) },
  "creature/murloc2/murloc2_white.gltf": { rule: "murloc", files: STAGE_FILES.a(5) },
  "world/generic/passivedoodads/duelingflag/duelingflag.gltf": { rule: "fightflag", files: STAGE_FILES.flag() },
  "fonts/frizqt__.ttf": { rule: "font", files: STAGE_FILES.font() },
};
const SYNTHETIC = {
  "creature/egg/eggcreature01.gltf": { rule: "egg", files: STAGE_FILES.e() },
  "creature/egg2/eggcreature01.gltf": { rule: "egg", unchecked: true },
  "creature/murloc/babymurloc_murlocbabyblue.gltf": { rule: "murloc", files: STAGE_FILES.b(0) },
  "creature/murloc2/murloc2_blue.gltf": { rule: "murloc", files: STAGE_FILES.a(0) },
  "creature/boar/boar.gltf": { rule: "enemy", files: STAGE_FILES.enemy(0) },
  "creature/Wolf/WOLF.gltf": { rule: "enemy", files: STAGE_FILES.enemy(1) },
  "creature/notex/murloc2_green.gltf": { rule: "murloc", files: STAGE_FILES.a(1), warning: /Texture missing/ },
  "creature/trunc/babymurloc_murlocbabygreen.gltf": { rule: "murloc", failsWhenRun: true },
  "world/generic/passivedoodads/duelingflag/duelingflag.gltf": { rule: "fightflag", files: STAGE_FILES.flag() },
  "fonts/frizqt__.ttf": { rule: "font", files: STAGE_FILES.font() },
  "fonts/other.ttf": { rule: "font", unchecked: true },
};
const IGNORED_SYNTHETIC = [
  [/creature\/broken\/murloc2_white\.gltf/, /File missing/],
  [/creature\/garbage\/murloc2_orange\.gltf/, /not readable/],
  [/creature\/empty\/eggcreature01\.gltf/, /no fitting clip/],
  [/creature\/odd\/murlocgolem\.gltf/, /not used by the game/],
  [/creature\/odd\/murlocblueblack_3987167\.gltf/, /not used by the game/],
  [/creature\/murloc2\/murloc2_fel\.gltf/, /not used by the game/],
  [/creature\/stag\/stag\.gltf/, /No rule/],
  [/sounds\/\*\.ogg/, /Sound/],
  [/sounds\/\*\.wav/, /Sound/],
  [/interface\/icons\/\*\.png/, /Texture/],
  [/\*\.txt/, /without a rule/],
  [/creature\/egg\/\*\.png/, /Texture/],
  // the particle textures of the dueling flag: in its glTF, but on no mesh
  [/duelingflag\/\*\.png/, /Texture/],
];
// the real folder may hold only some of the models: what is not in it is not expected
const EXPECT = synthetic ? SYNTHETIC : Object.fromEntries(Object.entries(REAL).filter(([p]) => fs.existsSync(path.join(folder, p))));

// ---- a local server for the page ----

const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm", ".json": "application/json" };
const server = http.createServer((req, res) => {
  const url = decodeURIComponent(req.url.split("?")[0]);
  if (url === "/legacy/importer.js") { res.writeHead(200, { "content-type": "text/javascript" }).end(legacySource); return; }
  const file = url === "/importer.wasm" ? wasmPath : path.join(site, url === "/" ? "import.html" : url);
  if (!file.startsWith(site) && file !== wasmPath) { res.writeHead(403).end(); return; }
  fs.readFile(file, (err, data) => {
    if (err) { res.writeHead(404).end(); return; }
    res.writeHead(200, { "content-type": types[path.extname(file)] || "application/octet-stream" }).end(data);
  });
}).listen(0);
const port = server.address().port;

const browser = await chromium.launch({
  executablePath: process.env.CHROME || "C:/Program Files/Google/Chrome/Application/chrome.exe",
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"],
});
try {
  const page = await browser.newPage({ viewport: { width: 1100, height: 1000 } });
  const pageErrors = [];
  const consoleErrors = [];
  page.on("pageerror", (e) => pageErrors.push(e.message));
  page.on("console", (m) => { if (m.type() === "error" && !m.location().url.endsWith("favicon.ico") && !/favicon/.test(m.text())) consoleErrors.push(m.text()); });
  // is the page responsive while it works? a timer in the page notes the longest gap between its ticks
  await page.addInitScript(() => {
    window.__maxGap = 0;
    let last = performance.now();
    setInterval(() => { const n = performance.now(); window.__maxGap = Math.max(window.__maxGap, n - last); last = n; }, 20);
  });
  await page.goto(`http://localhost:${port}/import.html`);

  // 1. choose the whole folder, like a person with the folder button
  const tScan = Date.now();
  await page.setInputFiles("#folder", folder);
  await page.waitForSelector("#plan:not([hidden])", { timeout: 120000 });
  const scanMs = Date.now() - tScan;
  console.log(await page.textContent("#found"));
  console.log(await page.textContent("#summary"));
  const plan = await page.evaluate(() => ({
    items: window.mgPlan.items.map((i) => ({ path: i.entry.path, rule: i.rule, label: i.label, checked: i.checked, note: i.note ?? null, warnings: i.warnings, group: i.group, files: i.files.length })),
    ignored: window.mgPlan.ignored,
    stats: window.mgPlan.stats,
  }));
  console.log(`scan: ${scanMs} ms for ${plan.stats.files} files`);

  // 2. what was found and how it was classified
  for (const [p, want] of Object.entries(EXPECT)) {
    const got = plan.items.find((i) => i.path === p);
    check(!!got, `found ${p}`);
    if (!got) continue;
    check(got.rule === want.rule, `${p}: rule ${got.rule} (want ${want.rule}): ${got.label}`);
    check(got.checked === !want.unchecked, `${p}: ${want.unchecked ? "not ticked" : "ticked"} (${got.note ?? "no note"})`);
    if (want.warning) check(got.warnings.some((w) => want.warning.test(w)), `${p}: warning ${want.warning}`);
  }
  check(plan.items.length === Object.keys(EXPECT).length, `${plan.items.length} items, want ${Object.keys(EXPECT).length}: ${plan.items.map((i) => i.path).join(", ")}`);
  if (synthetic) {
    for (const [pathRe, reasonRe] of IGNORED_SYNTHETIC) {
      const row = plan.ignored.find((r) => pathRe.test(r.path));
      check(!!row && reasonRe.test(row.reason), `ignored ${pathRe}: ${row ? row.reason.slice(0, 90) : "(missing)"}`);
    }
    check(plan.ignored.length === IGNORED_SYNTHETIC.length, `${plan.ignored.length} ignored rows, want ${IGNORED_SYNTHETIC.length}: ${plan.ignored.map((r) => r.path).join(", ")}`);
    const stag = plan.ignored.find((r) => /stag\.gltf/.test(r.path));
    check(stag?.count === 4, `the files of the ignored stag go with it (${stag?.count} of 4)`);
  } else {
    // left over: the particle textures of the dueling flag (partrock, dust2b), when the flag is in the folder, and
    // the grown up skins of the retail export the game does not use (fel, murk, red, yellow), when they are in it
    const flagged = fs.existsSync(path.join(folder, "world/generic/passivedoodads/duelingflag/duelingflag.gltf"));
    const unusedSkins = ["fel", "murk", "red", "yellow"].filter((s) => fs.existsSync(path.join(folder, `creature/murloc2/murloc2_${s}.gltf`)));
    const rest = plan.ignored.filter((r) => !(flagged && /duelingflag\/\*\.png$/.test(r.path) && r.count === 2) && !unusedSkins.some((s) => r.path.endsWith(`murloc2_${s}.gltf`) && /not used by the game/.test(r.reason)));
    check(rest.length === 0, `nothing ignored in the real folder but the 2 particle textures of the flag and the unused skins ${unusedSkins.join(", ")} (${JSON.stringify(plan.ignored.map((r) => r.path))})`);
    check(plan.ignored.length === unusedSkins.length + (flagged ? 1 : 0), `${plan.ignored.length} ignored rows`);
  }
  await page.screenshot({ path: path.join(outDir, "folder-plan.png"), fullPage: true });
  // the collapsed list of the ignored: open it for the picture
  await page.evaluate(() => { document.getElementById("ignored").open = true; });
  await page.screenshot({ path: path.join(outDir, "folder-plan-ignored.png"), fullPage: true });

  // 3. import all selected
  if (battle) await page.check("#battle");
  const t0 = Date.now();
  await page.click("#convert");
  await page.waitForFunction(() => /^(Finished|Error)/.test(document.getElementById("status").textContent), null, { timeout: 900000 });
  const status = await page.textContent("#status");
  console.log(status, `(${((Date.now() - t0) / 1000).toFixed(1)} s)`);
  check(status.startsWith("Finished"), "the run ended with Finished");
  const ran = await page.evaluate(() => window.mgResult.items.map((r) => ({ path: r.item.entry.path, ok: r.ok, ms: Math.round(r.ms), error: r.error ?? null, files: r.files, bytes: r.bytes, estimate: r.estimate.bytes, frames: r.estimate.frames })));
  const maxGap = await page.evaluate(() => window.__maxGap);
  console.log(`longest gap of the page's timer while it worked: ${Math.round(maxGap)} ms`);
  check(maxGap < 2500, `the page stayed responsive (longest gap ${Math.round(maxGap)} ms)`);

  // 4. what came out, per item
  for (const r of ran) {
    const want = EXPECT[r.path];
    if (want?.failsWhenRun) {
      check(!r.ok && !!r.error, `${r.path}: fails while running, the others go on (${r.error})`);
      continue;
    }
    check(r.ok, `${r.path}: made (${r.ms} ms${r.error ? ", " + r.error : ""})`);
    if (want?.files) {
      // with the option battle there are the fight slots besides
      const extra = r.files.filter((f) => !want.files.includes(f));
      const extraOk = extra.every((f) => battle && /(attack|hurt|defend|cast|defeat|stun).mgi$/.test(f));
      check(want.files.every((f) => r.files.includes(f)) && extraOk, `${r.path}: files ${r.files.join(" ")}`);
    }
    if (r.ok && r.estimate) {
      const off = Math.abs(r.bytes - r.estimate) / r.bytes;
      check(off < 0.2, `${r.path}: size ${r.bytes} B, estimate ${r.estimate} B (${(off * 100).toFixed(1)} % off)`);
    }
  }
  check(ran.length === plan.items.filter((i) => i.checked).length, `${ran.length} items ran, ${plan.items.filter((i) => i.checked).length} were ticked`);
  // the status cell of every row says something about the item
  const cells = await page.evaluate(() => [...document.querySelectorAll("#items tr")].slice(1).map((tr) => tr.lastChild.textContent));
  console.log(cells.join("\n"));

  // 5. the files, to disk and hashed
  const made = await page.evaluate(async () => {
    const out = [];
    for (const [p, b] of window.mgResult.files) {
      const hash = [...new Uint8Array(await crypto.subtle.digest("SHA-256", b))].map((x) => x.toString(16).padStart(2, "0")).join("");
      let s = "";
      for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192));
      out.push([p, btoa(s), hash]);
    }
    return out;
  });
  const hashes = new Map();
  for (const [p, b64, hash] of made) {
    const target = path.join(outDir, "files", p);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, Buffer.from(b64, "base64"));
    hashes.set(p, hash);
  }
  console.log(`${made.length} files written to ${path.join(outDir, "files")}`);
  const total = made.reduce((n, [, b64]) => n + Buffer.from(b64, "base64").length, 0);
  console.log(`${(total / 1024).toFixed(1)} KB`, await page.textContent("#missing"));

  // 6. the old flow: one model folder at a time, the old importer.js; byte for byte the same?
  const legacy = await page.evaluate(async (opts) => {
    const old = await import("/legacy/importer.js");
    const enc = await old.loadEncoder("importer.wasm");
    const all = [...window.mgPlan.index.byPath.values()];
    const out = [];
    for (const i of window.mgPlan.items) {
      if (!i.checked || i.handler !== "model") continue;
      if (!old.describeModel(i.entry.name)) { out.push({ path: i.entry.path, unsupported: true }); continue; }
      const files = new Map(all.filter((e) => e.dir === i.entry.dir).map((e) => [e.name, e.file]));
      let one;
      try { one = await old.convert(files, i.entry.name, enc, { battle: opts.battle }); } catch (e) { out.push({ path: i.entry.path, error: e.message }); continue; }
      const list = [];
      for (const [p, b] of one.files) {
        list.push([p, [...new Uint8Array(await crypto.subtle.digest("SHA-256", b))].map((x) => x.toString(16).padStart(2, "0")).join("")]);
      }
      out.push({ path: i.entry.path, files: list });
    }
    return out;
  }, { battle });
  let compared = 0;
  for (const l of legacy) {
    if (l.unsupported) { console.log(`     ${l.path}: the old flow does not know this model (new)`); continue; }
    if (l.error) { check(!!EXPECT[l.path]?.failsWhenRun, `${l.path}: the old flow fails too (${l.error})`); continue; }
    // (a model with a missing texture: the old flow drew it without, the new one grey, so they differ on purpose)
    if (EXPECT[l.path]?.warning) { console.log(`     ${l.path}: missing texture, not comparable`); continue; }
    const same = l.files.filter(([p, h]) => hashes.get(p) === h).length;
    compared += l.files.length;
    check(same === l.files.length, `${l.path}: ${same} of ${l.files.length} files byte-identical with the old flow`);
  }
  console.log(`${compared} files compared with the old flow`);

  // 7. the ZIP download of the result has the same files
  const [download] = await Promise.all([page.waitForEvent("download"), page.click("#zip")]);
  const zipPath = path.join(outDir, "result.zip");
  await download.saveAs(zipPath);
  const zipped = readZip(new Uint8Array(fs.readFileSync(zipPath)));
  check(zipped.size === made.length && made.every(([p]) => zipped.has(p)), `the ZIP (${download.suggestedFilename()}) holds the ${made.length} files, CRCs fine`);
  check(made.every(([p, b64]) => Buffer.compare(Buffer.from(zipped.get(p)), Buffer.from(b64, "base64")) === 0), "the files in the ZIP are the files of the result");

  // 8. errors of the page
  check(pageErrors.length === 0, `no uncaught exception (${pageErrors.join(" | ")})`);
  if (synthetic) console.log(`console errors (expected for the broken model): ${consoleErrors.length}`);
  else check(consoleErrors.length === 0, `no console errors (${consoleErrors.join(" | ")})`);

  // 9. pictures
  await page.screenshot({ path: path.join(outDir, "folder-result.png"), fullPage: true });
  const previews = await page.$("#previews");
  if (previews) await previews.screenshot({ path: path.join(outDir, "folder-previews.png") });

  // 10. the advanced entry still works: loose files (one model with its files, one font file), no folder
  if (!synthetic) {
    const eggDir = path.join(folder, "creature/egg");
    const fontFile = path.join(folder, "fonts/frizqt__.ttf");
    if (fs.existsSync(eggDir)) {
      await page.reload();
      await page.setInputFiles("#pick", fs.readdirSync(eggDir).map((n) => path.join(eggDir, n)));
      await page.waitForSelector("#plan:not([hidden])");
      const loose = await page.evaluate(() => window.mgPlan.items.map((i) => [i.rule, i.entry.path]));
      check(JSON.stringify(loose) === JSON.stringify([["egg", "eggcreature01.gltf"]]), `loose files of a model: ${JSON.stringify(loose)}`);
      await page.click("#convert");
      await page.waitForFunction(() => /^(Finished|Error)/.test(document.getElementById("status").textContent), null, { timeout: 120000 });
      const eggFiles = await page.evaluate(() => [...window.mgResult.files.keys()]);
      check(eggFiles.join() === "spr/egg.mgi,spr/egg1.mgi,spr/egg2.mgi", `loose model made ${eggFiles.join(" ")}`);
    }
    if (fs.existsSync(fontFile)) {
      await page.reload();
      await page.setInputFiles("#pick", fontFile);
      await page.waitForSelector("#plan:not([hidden])");
      await page.click("#convert");
      await page.waitForFunction(() => /^(Finished|Error)/.test(document.getElementById("status").textContent), null, { timeout: 120000 });
      const fontFiles = await page.evaluate(() => [...window.mgResult.files.keys()]);
      check(fontFiles.length === 4, `a single font file made ${fontFiles.join(" ")}`);
    }
  }

} finally {
  await browser.close();
  server.close();
}
console.log(failures.length ? `\n${failures.length} FAILED:\n${failures.join("\n")}` : "\nall checks passed");
process.exit(failures.length ? 1 : 0);
