// Runs the importer page in headless Chrome against a folder with a TrueType file and writes what it
// makes (font/f16.mgf to font/f48.mgf, a screenshot of the page and the sample line as a PNG) to an
// output folder.
// Usage: node font-check.mjs <font-folder> <out-folder> <importer.wasm>
// Needs Chrome (the path below) and network access (the page loads three.js from unpkg).
// The font belongs to someone else: keep it and the output outside the repository.
import { chromium } from "playwright-core";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const [fontDir, outDir, wasmPath] = process.argv.slice(2);
if (!fontDir || !outDir || !wasmPath) {
  console.error("usage: node font-check.mjs <font-folder> <out-folder> <importer.wasm>");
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
});
try {
  const page = await browser.newPage({ viewport: { width: 1000, height: 900 } });
  page.on("pageerror", (e) => console.error("page error:", e.message));
  page.on("console", (m) => { if (m.type() === "error") console.error("console:", m.text()); });
  await page.goto(`http://localhost:${port}/import.html`);
  await page.setInputFiles("#folder", fontDir);
  console.log(await page.textContent("#found"));
  // only the font: take the models off
  await page.evaluate(() => document.querySelectorAll("#models input[data-model]").forEach((b) => { b.checked = false; }));
  const t0 = Date.now();
  await page.click("#convert");
  await page.waitForFunction(() => /^(Fertig|Fehler)/.test(document.getElementById("status").textContent), null, { timeout: 120000 });
  const status = await page.textContent("#status");
  console.log(status, `(${((Date.now() - t0) / 1000).toFixed(1)} s)`);
  if (!status.startsWith("Fertig")) process.exit(2);
  const made = await page.evaluate(() => [...window.mgResult.files].map(([p, b]) => {
    let s = "";
    for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192));
    return [p, btoa(s)];
  }));
  fs.mkdirSync(outDir, { recursive: true });
  for (const [p, b64] of made) {
    const target = path.join(outDir, p);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, Buffer.from(b64, "base64"));
    console.log(p, fs.statSync(target).size, "bytes");
  }
  console.log(JSON.stringify(await page.evaluate(() => ({ sizes: window.mgResult.font.sizes, skipped: window.mgResult.font.skipped.map((c) => String.fromCodePoint(c)).join("") }))));
  console.log(await page.textContent("#missing"));
  // the sample line at its own size (the page may scale it down)
  const png = await page.evaluate(() => document.querySelector("#previews canvas.fontsample").toDataURL("image/png").split(",")[1]);
  fs.writeFileSync(path.join(outDir, "font-sample.png"), Buffer.from(png, "base64"));
  await page.screenshot({ path: path.join(outDir, "font-page.png"), fullPage: true });
} finally {
  await browser.close();
  server.close();
}
