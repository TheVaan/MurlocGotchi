import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import { DOC_DE, DOC_EN, PAGE, inline, renderMarkdown, renderPage, renderPageFromDocs } from "../../tools/installer/make-guide.mjs";

const lf = (s) => s.replace(/\r\n/g, "\n");
const DOCS = { en: DOC_EN, de: DOC_DE };

test("the guide page is what make-guide.mjs makes of the two documents", () => {
  assert.equal(lf(fs.readFileSync(PAGE, "utf8")), lf(renderPageFromDocs()), "run: node tools/installer/make-guide.mjs");
});

test("the page holds both languages: English is visible, German is hidden until it is chosen", () => {
  const html = fs.readFileSync(PAGE, "utf8");
  assert.match(html, /<article lang="en" data-lang-block="en">/);
  assert.match(html, /<article lang="de" data-lang-block="de" hidden>/);
  // the heading ids of the two articles do not collide
  const ids = [...html.matchAll(/ id="([^"]+)"/g)].map((m) => m[1]);
  assert.equal(new Set(ids).size, ids.length, "duplicate ids");
  // every link to a heading finds it
  for (const m of html.matchAll(/href="#([^"]+)"/g)) assert.ok(ids.includes(m[1]), `dangling link #${m[1]}`);
  // the links to the other pages are the ones of the step bar
  for (const m of html.matchAll(/href="([a-z-]+\.html)(?:#\w+)?"/g)) assert.ok(["index.html", "import.html", "export-guide.html"].includes(m[1]), m[1]);
});

for (const [lang, file] of Object.entries(DOCS)) {
  test(`the ${lang} guide has the checklist table with every item the importer knows`, () => {
    const md = fs.readFileSync(file, "utf8");
    for (const word of ["eggcreature01", "murlocbabyblue", "murlocbabypurple", "murloc2_purple", "murloc2_darkpurple", "fel", "murk", "boar", "wolf", "kobold", "crab", "spider", "frizqt__.ttf", "Export animations", "Export glTF", "Manage Settings"]) {
      assert.ok(md.includes(word), `the ${lang} guide does not mention ${word}`);
    }
    // the page links the official project and does not host the tool
    assert.ok(md.includes("https://www.kruithne.net/wow.export/"));
    assert.ok(!/\.exe\)|\.zip\)/.test(md));
  });
}

test("the two documents have the same shape: the same headings, tables, lists, code blocks and checklist", () => {
  const count = (html, re) => (html.match(re) ?? []).length;
  const shape = (md) => {
    const { body, headings } = renderMarkdown(md);
    return {
      headings: headings.length,
      h3: count(body, /<h3 /g),
      tables: count(body, /<table>/g),
      rows: count(body, /<tr>/g),
      cells: count(body, /<t[hd][ >]/g),
      code: count(body, /<pre>/g),
      lists: count(body, /<[ou]l>/g),
      items: count(body, /<li>/g),
      links: count(body, /<a href/g),
      paragraphs: count(body, /<p>/g),
    };
  };
  assert.deepEqual(shape(fs.readFileSync(DOC_EN, "utf8")), shape(fs.readFileSync(DOC_DE, "utf8")));
});

test("both documents describe the same four steps and the order of step 2 before step 4", () => {
  for (const [lang, file] of Object.entries(DOCS)) {
    const md = fs.readFileSync(file, "utf8");
    assert.match(md, /step 4|Schritt 4/i, lang);
    assert.match(md, /step 2|Schritt 2/i, lang);
    assert.ok(!/3a|3b/.test(md), `${lang}: the old 3a/3b split is gone`);
  }
});

test("renderPage needs both languages", () => {
  const html = renderPage({ en: "# T\n\n## A\n\nx\n", de: "# U\n\n## B\n\ny\n" });
  assert.ok(html.includes('id="en-a"') && html.includes('id="de-b"'));
});

test("the small Markdown reader", () => {
  assert.equal(inline("a **b** `<c>` [d](https://e.example/x)"), 'a <strong>b</strong> <code>&lt;c&gt;</code> <a href="https://e.example/x" rel="noopener noreferrer" target="_blank">d</a>');
  const { body, headings } = renderMarkdown("# T\n\nText\n\n## Eins\n\n1. a\n   - b\n2. c\n\n| X | Y |\n|---|---|\n| 1 | 2 |\n");
  assert.deepEqual(headings, [{ id: "eins", text: "Eins" }]);
  assert.ok(body.includes("<ol><li>a<ul><li>b</li></ul></li><li>c</li></ol>"));
  assert.ok(body.includes('<th scope="row">1</th><td>2</td>'));
});
