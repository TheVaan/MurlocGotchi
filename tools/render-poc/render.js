// Proof of concept: render animation frames from a wow.export glTF with three.js (headless Chromium).
// Usage:
//   npm install
//   npx http-server . -p 8765 &   (or: python3 -m http.server 8765)
//   node render.js <path-to-gltf-relative-to-this-dir> [outDir] [fps]
// The glTF must sit below this directory (e.g. ./input/, which is git-ignored).
const { chromium } = require('playwright');
const fs = require('fs');

const model = process.argv[2];
const outDir = process.argv[3] || 'out';
const fps = Number(process.argv[4] || 12);
if (!model) { console.error('usage: node render.js <model.gltf> [outDir] [fps]'); process.exit(1); }

(async () => {
  const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const page = await browser.newPage({ viewport: { width: 240, height: 240 } });
  page.on('pageerror', e => console.error('page error:', e.message));
  await page.goto(`http://localhost:8765/index.html?m=${encodeURIComponent(model)}`);
  await page.waitForFunction('window.ready === true', null, { timeout: 60000 });
  const info = await page.evaluate('window.info');
  fs.mkdirSync(outDir, { recursive: true });
  for (const [fullName] of info.clips) {
    const frames = await page.evaluate(([n, f]) => window.renderClip(n, f), [fullName, fps]);
    const safe = fullName.replace(/[^A-Za-z0-9]+/g, '_').replace(/_+$/, '');
    frames.forEach((d, i) =>
      fs.writeFileSync(`${outDir}/${safe}_${String(i).padStart(2, '0')}.png`, Buffer.from(d.split(',')[1], 'base64')));
    console.log(`${fullName}: ${frames.length} frames`);
  }
  await browser.close();
})();
