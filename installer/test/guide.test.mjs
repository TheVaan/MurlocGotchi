import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import { DOC, PAGE, inline, renderMarkdown, renderPage } from "../../tools/installer/make-guide.mjs";

const lf = (s) => s.replace(/\r\n/g, "\n");

test("the guide page is what make-guide.mjs makes of the document", () => {
  const made = renderPage(fs.readFileSync(DOC, "utf8"));
  assert.equal(lf(fs.readFileSync(PAGE, "utf8")), lf(made), "run: node tools/installer/make-guide.mjs");
});

test("the guide has the checklist table with every item the importer knows", () => {
  const md = fs.readFileSync(DOC, "utf8");
  for (const word of ["eggcreature01", "murlocbabyblue", "murlocbabypurple", "sahauginskingray", "murlocblueblack", "boar", "wolf", "kobold", "crab", "spider", "frizqt__.ttf", "Export animations", "Export glTF", "Manage Settings"]) {
    assert.ok(md.includes(word), `the guide does not mention ${word}`);
  }
  // the page links the official project and does not host the tool
  assert.ok(md.includes("https://www.kruithne.net/wow.export/"));
  assert.ok(!/\.exe\)|\.zip\)/.test(md));
});

test("the small Markdown reader", () => {
  assert.equal(inline("a **b** `<c>` [d](https://e.example/x)"), 'a <strong>b</strong> <code>&lt;c&gt;</code> <a href="https://e.example/x" rel="noopener noreferrer" target="_blank">d</a>');
  const { body, headings } = renderMarkdown("# T\n\nText\n\n## Eins\n\n1. a\n   - b\n2. c\n\n| X | Y |\n|---|---|\n| 1 | 2 |\n");
  assert.deepEqual(headings, [{ id: "eins", text: "Eins" }]);
  assert.ok(body.includes("<ol><li>a<ul><li>b</li></ul></li><li>c</li></ol>"));
  assert.ok(body.includes('<th scope="row">1</th><td>2</td>'));
});
