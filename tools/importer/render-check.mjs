// Runs the importer page in headless Chrome against a wow.export model folder and writes what it
// makes (the .mgi files and a screenshot of the previews) to an output folder.
// Usage: node render-check.mjs <model-folder> <out-folder> <importer.wasm>
// Converts every model of the folder the importer knows (all colors, baby and grown up) with the
// page of the importer (the whole-folder flow of import.html, here with one model folder; for a whole
// export folder and the comparison with the old flow see folder-check.mjs).
// Needs Chrome (the path below) and network access (the page loads three.js from unpkg).
// The model folder holds game files of someone else: keep it and the output outside the repository.
import { chromium } from "playwright-core";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const [modelDir, outDir, wasmPath] = process.argv.slice(2);
if (!modelDir || !outDir || !wasmPath) {
  console.error("usage: node render-check.mjs <model-folder> <out-folder> <importer.wasm>");
  process.exit(1);
}
const here = path.dirname(fileURLToPath(import.meta.url));
const site = path.resolve(here, "../../installer");
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm", ".json": "application/json" };

const server = http.createServer((req, res) => {
  const url = decodeURIComponent(req.url.split("?")[0]);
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
  const page = await browser.newPage({ viewport: { width: 900, height: 900 } });
  page.on("pageerror", (e) => console.error("page error:", e.message));
  page.on("console", (m) => { if (m.type() === "error") console.error("console:", m.text()); });
  await page.goto(`http://localhost:${port}/import.html`);
  await page.setInputFiles("#folder", modelDir);
  await page.waitForSelector("#plan:not([hidden])");
  // MG_BATTLE=1 also makes the fight animations
  if (process.env.MG_BATTLE) await page.check("#battle");
  const t0 = Date.now();
  await page.click("#convert");
  await page.waitForFunction(() => /^(Finished|Error)/.test(document.getElementById("status").textContent), null, { timeout: 180000 });
  const status = await page.textContent("#status");
  console.log(status, `(${((Date.now() - t0) / 1000).toFixed(1)} s)`);
  if (!status.startsWith("Finished")) process.exit(2);
  const made = await page.evaluate(() => [...window.mgResult.files].map(([p, b]) => {
    let s = "";
    for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192));
    return [p, btoa(s)];
  }));
  for (const [p, b64] of made) {
    const target = path.join(outDir, p);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, Buffer.from(b64, "base64"));
    console.log(p, fs.statSync(target).size, "bytes");
  }
  console.log(await page.textContent("#missing"));
  fs.mkdirSync(outDir, { recursive: true });
  await page.screenshot({ path: path.join(outDir, "previews.png"), fullPage: true });
} finally {
  await browser.close();
  server.close();
}
