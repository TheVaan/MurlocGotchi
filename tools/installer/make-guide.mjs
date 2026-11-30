// Makes installer/export-guide.html from the two documents of the guide: docs/EXPORT-GUIDE.en.md (English,
// the default) and docs/EXPORT-ANLEITUNG.md (German), so the page and the documents are one text. The page holds
// both, one article per language; installer/i18n.js shows the one of the chosen language.
// A small Markdown reader (headings, paragraphs, lists with one nesting level, tables,
// fenced code, bold, italic, code, links) is all the guide needs.
// Usage: node tools/installer/make-guide.mjs        (writes installer/export-guide.html)
// installer/test/guide.test.mjs fails when the page is not what this script makes of the documents.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { TEXTS as COMMON } from "../../installer/text-common.js";
import { TEXTS as GUIDE } from "../../installer/text-guide.js";

// the texts of the page frame in English (the default language of the page; the script swaps them for German)
const TEXTS = { en: { ...COMMON.en, ...GUIDE.en } };

const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

/** Inline Markdown: `code`, **bold**, *italic*, [text](url). */
export function inline(text) {
  const codes = [];
  let s = esc(text).replace(/`([^`]+)`/g, (_, c) => `\u0000${codes.push(`<code>${c}</code>`) - 1}\u0000`);
  s = s.replace(/\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/g, '<a href="$2" rel="noopener noreferrer" target="_blank">$1</a>');
  s = s.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>").replace(/(^|[\s(„])\*([^*\s][^*]*)\*/g, "$1<em>$2</em>");
  return s.replace(/\u0000(\d+)\u0000/g, (_, i) => codes[+i]);
}

export const slug = (t) => t.toLowerCase().replace(/ä/g, "ae").replace(/ö/g, "oe").replace(/ü/g, "ue").replace(/ß/g, "ss").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

const itemRe = /^(\s*)([-*]|\d+\.)\s+(.*)$/;

function renderList(lines, i) {
  // lines[i] is a list item; returns [html, next index]
  const m = itemRe.exec(lines[i]);
  const base = m[1].length;
  const ordered = /\d/.test(m[2]);
  let html = ordered ? "<ol>" : "<ul>";
  while (i < lines.length) {
    const mm = itemRe.exec(lines[i]);
    if (!mm || mm[1].length < base) break;
    if (mm[1].length > base) { // nested list belongs to the previous item
      const [sub, next] = renderList(lines, i);
      html = html.replace(/<\/li>$/, sub + "</li>");
      i = next;
      continue;
    }
    let text = mm[3];
    i += 1;
    // continuation lines (indented, not a new item)
    while (i < lines.length && /^\s+\S/.test(lines[i]) && !itemRe.test(lines[i])) { text += " " + lines[i].trim(); i += 1; }
    const box = /^\[( |x)\] /.exec(text);
    if (box) text = (box[1] === "x" ? "☑ " : "☐ ") + text.slice(4);
    html += `<li>${inline(text)}</li>`;
  }
  return [html + (ordered ? "</ol>" : "</ul>"), i];
}

/** The body HTML of the document and the list of its `##` headings (`idPrefix` goes in front of every heading id: two languages share a page). */
export function renderMarkdown(md, idPrefix = "") {
  const lines = md.replace(/\r\n/g, "\n").split("\n");
  const out = [];
  const headings = [];
  let title = "";
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    if (line.trim() === "") { i += 1; continue; }
    let m;
    if (line.startsWith("```")) {
      const code = [];
      i += 1;
      while (i < lines.length && !lines[i].startsWith("```")) code.push(lines[i++]);
      i += 1;
      out.push(`<pre><code>${esc(code.join("\n"))}</code></pre>`);
    } else if ((m = /^(#{1,3}) (.*)$/.exec(line))) {
      const level = m[1].length;
      if (level === 1) title = m[2];
      else {
        const id = idPrefix + slug(m[2]);
        if (level === 2) headings.push({ id, text: m[2] });
        out.push(`<h${level} id="${id}">${inline(m[2])}</h${level}>`);
      }
      i += 1;
    } else if (line.startsWith("|")) {
      const rows = [];
      while (i < lines.length && lines[i].startsWith("|")) rows.push(lines[i++]);
      const cells = (r) => r.replace(/^\||\|$/g, "").split(/(?<!\\)\|/).map((c) => c.trim().replace(/\\\|/g, "|"));
      const head = cells(rows[0]);
      const body = rows.slice(2).map(cells);
      out.push(`<div class="scroll"><table><thead><tr>${head.map((c) => `<th scope="col">${inline(c)}</th>`).join("")}</tr></thead><tbody>${body.map((r) => `<tr>${r.map((c, k) => (k === 0 ? `<th scope="row">${inline(c)}</th>` : `<td>${inline(c)}</td>`)).join("")}</tr>`).join("")}</tbody></table></div>`);
    } else if (itemRe.test(line)) {
      const [html, next] = renderList(lines, i);
      out.push(html);
      i = next;
    } else {
      const para = [];
      while (i < lines.length && lines[i].trim() !== "" && !/^(#{1,3} |```|\||\s*([-*]|\d+\.)\s)/.test(lines[i])) para.push(lines[i++].trim());
      out.push(`<p>${inline(para.join(" "))}</p>`);
    }
  }
  return { title, headings, body: out.join("\n") };
}

const PAGE_CSS = `
  main { max-width: 64rem; }
  article { background: var(--card); border: 1px solid var(--line); border-radius: var(--radius); padding: 1.25rem 1.5rem 1.5rem; }
  article h1 { font-size: 1.7rem; margin-top: 0; }
  article h2 { margin-top: 2rem; padding-top: 1rem; border-top: 1px solid var(--line); scroll-margin-top: 1rem; }
  article h3 { margin-top: 1.4rem; }
  article p, article li { max-width: 46rem; }
  table { border-collapse: collapse; width: 100%; min-width: 40rem; font-size: .9rem; margin: .8rem 0; }
  td code, th code { overflow-wrap: anywhere; }
  th, td { text-align: left; vertical-align: top; padding: .45rem .6rem; border-bottom: 1px solid var(--line); }
  thead th { background: var(--accent-soft); font-weight: 600; position: sticky; top: 0; }
  tbody th { font-weight: 600; white-space: nowrap; }
  pre { background: var(--bg); border: 1px solid var(--line); border-radius: 10px; padding: .8rem 1rem; overflow-x: auto; font-size: .85rem; }
  pre code { background: none; border: 0; padding: 0; }
  .toc { margin: 0 0 1.5rem; padding: .9rem 1.1rem; background: var(--accent-soft); border-radius: 10px; }
  .toc h2 { font-size: 1rem; border: 0; margin: 0 0 .4rem; padding: 0; }
  .toc ol { columns: 2 16rem; margin: 0; }
  .toc li { margin: .15rem 0; }
  .cta { margin-top: 1.5rem; }
`;

/** The "on this page" heading of the table of contents, per language (it sits inside the article, so it is static). */
const TOC_TITLE = { en: "On this page", de: "Auf dieser Seite" };

/** One language of the guide: the article with its table of contents. Only the English one is visible without JavaScript. */
function renderArticle(lang, md) {
  const { title, headings, body } = renderMarkdown(md, `${lang}-`);
  const toc = `<nav class="toc" aria-labelledby="toc-${lang}"><h2 id="toc-${lang}">${TOC_TITLE[lang]}</h2><ol>${headings.map((h) => `<li><a href="#${h.id}">${inline(h.text)}</a></li>`).join("")}</ol></nav>`;
  // the toc goes after the first paragraph block (the introduction), before the first h2
  const at = body.indexOf("<h2 ");
  const withToc = body.slice(0, at) + toc + "\n" + body.slice(at);
  return `  <article lang="${lang}" data-lang-block="${lang}"${lang === "en" ? "" : " hidden"}>
<h1>${inline(title)}</h1>
${withToc}
  </article>`;
}

/** The page: `docs` is `{ en: markdown, de: markdown }`. */
export function renderPage(docs) {
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${esc(TEXTS.en.page_title)}</title>
<link rel="stylesheet" href="site.css">
<style>${PAGE_CSS}</style>
</head>
<body>
<!-- Generated from docs/EXPORT-GUIDE.en.md and docs/EXPORT-ANLEITUNG.md by tools/installer/make-guide.mjs: change the documents, not this page. -->
<a class="skip" href="#main" data-i18n="skip">${esc(TEXTS.en.skip)}</a>
<main id="main">
  <div class="topbar">
    <nav aria-label="${esc(TEXTS.en.nav_label)}" data-i18n-attr="aria-label:nav_label">
      <ol class="stepnav">
        <li><a href="index.html#flash"><span class="n">1</span><span data-i18n="nav1">${esc(TEXTS.en.nav1)}</span></a></li>
        <li><a href="index.html#standard"><span class="n">2</span><span data-i18n="nav2">${esc(TEXTS.en.nav2)}</span></a></li>
        <li><a href="import.html"><span class="n">3</span><span data-i18n="nav3">${esc(TEXTS.en.nav3)}</span></a></li>
        <li><a href="index.html#copy"><span class="n">4</span><span data-i18n="nav4">${esc(TEXTS.en.nav4)}</span></a></li>
        <li class="guide"><a href="export-guide.html" aria-current="page"><span data-i18n="nav_guide">${esc(TEXTS.en.nav_guide)}</span></a></li>
      </ol>
    </nav>
    <div class="lang" role="group" aria-label="${esc(TEXTS.en.lang_label)}" data-i18n-attr="aria-label:lang_label">
      <button type="button" data-lang="en">EN</button>
      <button type="button" data-lang="de">DE</button>
    </div>
  </div>
${renderArticle("en", docs.en)}
${renderArticle("de", docs.de)}
  <p class="cta"><a class="btn" href="import.html" data-i18n="cta_import">${esc(TEXTS.en.cta_import)}</a> <a class="btn secondary" href="index.html" data-i18n="cta_back">${esc(TEXTS.en.cta_back)}</a></p>
</main>
<script type="module">
  import { initI18n } from "./i18n.js";
  import "./text-common.js";
  import "./text-guide.js";
  initI18n();
</script>
</body>
</html>
`;
}

const here = path.dirname(fileURLToPath(import.meta.url));
export const DOC_EN = path.join(here, "../../docs/EXPORT-GUIDE.en.md");
export const DOC_DE = path.join(here, "../../docs/EXPORT-ANLEITUNG.md");
export const PAGE = path.join(here, "../../installer/export-guide.html");

/** The page made from the two documents on disk. */
export const renderPageFromDocs = () => renderPage({ en: fs.readFileSync(DOC_EN, "utf8"), de: fs.readFileSync(DOC_DE, "utf8") });

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  fs.writeFileSync(PAGE, renderPageFromDocs());
  console.log("wrote " + PAGE);
}
