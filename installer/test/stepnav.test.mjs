import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const page = (name) => fs.readFileSync(path.join(root, name), "utf8");

/** The step bar of a page as [number, target] pairs plus the target of the guide link; `index.html#x` and `#x` are the same on the start page. */
function stepBar(html) {
  const nav = /<ol class="stepnav">([\s\S]*?)<\/ol>/.exec(html);
  assert.ok(nav, "no step bar");
  const steps = [...nav[1].matchAll(/<a href="([^"]+)"[^>]*><span class="n">(\d)<\/span>/g)].map((m) => [m[2], m[1].replace(/^index\.html(?=#)/, "")]);
  const guide = /<li class="guide"><a href="([^"]+)"/.exec(nav[1]);
  return { steps, guide: guide?.[1] };
}

const WANT = [["1", "#flash"], ["2", "#standard"], ["3", "import.html"], ["4", "#copy"]];

for (const name of ["index.html", "import.html", "export-guide.html"]) {
  test(`${name}: the step bar is 1 flash, 2 standard files, 3 import, 4 copy, then the guide`, () => {
    const bar = stepBar(page(name));
    assert.deepEqual(bar.steps, WANT);
    assert.equal(bar.guide, "export-guide.html");
  });
}

test("the start page has a card for every step the bar points to", () => {
  const html = page("index.html");
  for (const id of ["flash", "standard", "copy"]) assert.ok(html.includes(`id="${id}"`), `no card #${id}`);
  // the cards are numbered in the same order
  const badges = [...html.matchAll(/class="badge"[^>]*>(\d)</g)].map((m) => m[1]);
  assert.deepEqual(badges, ["1", "2", "3", "4"]);
});
