import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { COLORS, ENEMY_KINDS } from "../import-slots.js";
import { DEFAULT_LANG, LANGS, pickLang, t, tIn, useLang } from "../i18n.js";
import { KNOWN_FAILURES } from "../usb-flow.js";
import { TEXTS as COMMON } from "../text-common.js";
import { TEXTS as GUIDE } from "../text-guide.js";
import { TEXTS as IMPORT } from "../text-import.js";
import { TEXTS as INDEX } from "../text-index.js";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const read = (name) => fs.readFileSync(path.join(root, name), "utf8");
const MODULES = { "text-common.js": COMMON, "text-guide.js": GUIDE, "text-import.js": IMPORT, "text-index.js": INDEX };
const PAGES = { "index.html": ["text-common.js", "text-index.js"], "import.html": ["text-common.js", "text-import.js"], "export-guide.html": ["text-common.js", "text-guide.js"] };

const placeholders = (text) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
const tags = (text) => [...text.matchAll(/<\/?([a-z]+)/g)].map((m) => m[1]).sort();

test("English is the default language", () => {
  assert.equal(DEFAULT_LANG, "en");
  assert.deepEqual(LANGS, ["en", "de"]);
});

for (const [file, texts] of Object.entries(MODULES)) {
  test(`${file}: every key exists in both languages, with the same placeholders and the same markup`, () => {
    const en = Object.keys(texts.en).sort();
    const de = Object.keys(texts.de).sort();
    assert.deepEqual(en.filter((k) => !de.includes(k)), [], "keys missing in German");
    assert.deepEqual(de.filter((k) => !en.includes(k)), [], "keys missing in English");
    for (const key of en) {
      assert.ok(texts.en[key].trim() !== "" && texts.de[key].trim() !== "", `${key} is empty`);
      assert.deepEqual(placeholders(texts.de[key]), placeholders(texts.en[key]), `${key}: the placeholders differ`);
      assert.deepEqual(tags(texts.de[key]), tags(texts.en[key]), `${key}: the markup differs`);
    }
  });
}

test("no key is defined by two modules (the registry is one table), except the title of each page", () => {
  const seen = new Map();
  for (const [file, texts] of Object.entries(MODULES)) {
    for (const key of Object.keys(texts.en)) {
      if (key === "page_title") continue; // every page has its own
      assert.ok(!seen.has(key), `${key} is in ${seen.get(key)} and in ${file}`);
      seen.set(key, file);
    }
  }
});

/** Keys a page's markup asks for: data-i18n, data-i18n-html, data-i18n-attr, and a key the script puts into a dataset. */
function markupKeys(html) {
  const keys = new Set();
  for (const m of html.matchAll(/data-i18n(?:-html)?="([\w]+)"/g)) keys.add(m[1]);
  for (const m of html.matchAll(/data-i18n-attr="([^"]+)"/g)) for (const pair of m[1].split(";")) keys.add(pair.split(":")[1].trim());
  for (const m of html.matchAll(/dataset\.i18nHtml = .*?\? "(\w+)" : "(\w+)"/g)) { keys.add(m[1]); keys.add(m[2]); }
  return keys;
}

for (const [page, modules] of Object.entries(PAGES)) {
  test(`${page}: the page loads its text modules and every key its markup uses is there in both languages`, () => {
    const html = read(page);
    const have = new Set();
    for (const mod of modules) {
      assert.ok(html.includes(`./${mod}`), `${page} does not load ${mod}`);
      for (const k of Object.keys(MODULES[mod].en)) have.add(k);
    }
    for (const key of markupKeys(html)) assert.ok(have.has(key), `${page}: no text for the key ${key}`);
    // a page that is not generated shows no German or English text of its own outside the keys (except the language buttons)
    assert.ok(html.includes('data-lang="en"') && html.includes('data-lang="de"'), `${page} has no language switch`);
  });
}

/** The keys the scripts ask for with a literal: t("key"). */
function scriptKeys(source) {
  return [...source.matchAll(/\bt\("(\w+)"\s*[,)]/g)].map((m) => m[1]);
}

test("every t(\"key\") of the scripts has a text in both languages", () => {
  const all = new Set(Object.values(MODULES).flatMap((m) => Object.keys(m.en)));
  const files = fs.readdirSync(root).filter((f) => /\.(js|html)$/.test(f) && !f.startsWith("text-") && f !== "console.html");
  let seen = 0;
  for (const f of files) {
    for (const key of scriptKeys(read(f))) {
      seen += 1;
      assert.ok(all.has(key), `${f}: t("${key}") has no text`);
    }
  }
  assert.ok(seen > 40, "the scan found hardly any t() calls: is the pattern wrong?");
});

test("the keys that are built at run time exist: colors, enemies, stages, the reasons of a file type, the errors of the copy", () => {
  const en = IMPORT.en;
  for (const c of COLORS) assert.ok(en[`color_${c}`], `color_${c}`);
  for (const k of ENEMY_KINDS) assert.ok(en[`enemy_${k.name}`], `enemy_${k.name}`);
  for (const stage of ["a", "b"]) assert.ok(en[`label_stage_${stage}`], `label_stage_${stage}`);
  for (const m of read("import-rules.js").matchAll(/"(ext_\w+)"/g)) assert.ok(en[m[1]], m[1]);
  // the errors of the copy are shared by the start page and the importer (usb-flow.js): one text each, in text-common.js
  for (const code of KNOWN_FAILURES) assert.ok(COMMON.en[`usb_fail_${code}`], `usb_fail_${code}`);
  for (const code of ["bad_path", "file_too_big", "total_too_big", "too_many_files"]) assert.ok(IMPORT.en[`copy_fail_${code}`], `copy_fail_${code}`);
  for (const code of Object.keys(COMMON.en).filter((k) => k.startsWith("usb_fail_")).map((k) => k.slice(9))) assert.ok(KNOWN_FAILURES.includes(code) || code === "other", `usb_fail_${code} is never asked for`);
});

test("a text that no markup and no script uses is a leftover", () => {
  const sources = fs.readdirSync(root).filter((f) => /\.(js|html)$/.test(f) && !f.startsWith("text-")).map(read).join("\n");
  const dynamic = /^(usb_fail_|copy_fail_|color_|enemy_|label_stage_|ext_)/;
  for (const [file, texts] of Object.entries(MODULES)) {
    for (const key of Object.keys(texts.en)) {
      if (dynamic.test(key) || key === "page_title") continue; // (page_title is read by applyDom)
      assert.ok(sources.includes(`"${key}"`) || sources.includes(`:${key}"`), `${file}: ${key} is not used anywhere`);
    }
  }
});

test("the language of a visit: the address wins, then the stored choice, then English", () => {
  assert.equal(pickLang("", null), "en");
  assert.equal(pickLang("?lang=de", null), "de");
  assert.equal(pickLang("?lang=DE", "en"), "de");
  assert.equal(pickLang("?lang=en", "de"), "en");
  assert.equal(pickLang("", "de"), "de");
  assert.equal(pickLang("?x=1", "de"), "de");
  assert.equal(pickLang("?lang=fr", null), "en");
  assert.equal(pickLang("", "fr"), "en");
  assert.equal(pickLang("?lang=", "de"), "de");
});

test("t() fills placeholders, falls back to English and then to the key", () => {
  useLang("en");
  assert.equal(t("usb_copying", { index: 2, count: 9, path: "a/b" }), "Copying 2 / 9: a/b");
  assert.equal(tIn("de", "usb_copying", { index: 2, count: 9, path: "a/b" }), "Kopiere 2 / 9: a/b");
  assert.equal(t("usb_copying"), "Copying  / : ");
  assert.equal(t("no_such_key"), "no_such_key");
  useLang("de");
  assert.equal(t("nav1"), "Flashen");
  useLang("xx");
  assert.equal(t("nav1"), "Flash");
});
