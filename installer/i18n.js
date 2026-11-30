// The shared language helper of the installer pages (start page, importer, export guide): English is
// the default, German is selectable. The texts live in small modules next to the pages
// (text-common.js, text-index.js, text-import.js, text-guide.js) as `{ en: { key: "..." }, de: { ... } }`
// and are registered with `addTexts`; installer/test/i18n.test.mjs fails when a key is missing in one language.
//
// The language of a visit: `?lang=de` or `?lang=en` in the address (also remembered), else the choice
// the visitor made last (localStorage, which may be blocked: every access is in try/catch), else English.
// In markup:
//   data-i18n="key"                  the text of the element
//   data-i18n-html="key"             the same, as HTML (only for our own texts with links and <strong>)
//   data-i18n-attr="aria-label:key"  attributes, several separated by ";"
//   data-lang-block="de"             an element that only shows in that language (the export guide: one article per language)
//   .lang button[data-lang]          the language switch (aria-pressed marks the current one)
// The pure parts work in node (no document needed); the DOM part is `applyDom` and `initI18n`.

export const LANGS = ["en", "de"];
export const DEFAULT_LANG = "en";
export const STORAGE_KEY = "mg-installer-lang";

const registry = { en: {}, de: {} };
let current = DEFAULT_LANG;

/** Register texts: `{ en: { key: text }, de: { key: text } }`. Later registrations win; returns `texts` (for tests). */
export function addTexts(texts) {
  for (const lang of LANGS) Object.assign(registry[lang], texts[lang] ?? {});
  return texts;
}

/** `lang` if it is one we have, else null. */
export const asLang = (lang) => (LANGS.includes(String(lang).toLowerCase()) ? String(lang).toLowerCase() : null);

/**
 * The language to start in: the `lang` of the query string (`?lang=de`), else the stored choice, else
 * English. `search` is `location.search`, `stored` what localStorage held (or null).
 */
export function pickLang(search = "", stored = null) {
  let fromUrl = null;
  try { fromUrl = asLang(new URLSearchParams(search).get("lang")); } catch { /* no URLSearchParams: ignore */ }
  return fromUrl ?? asLang(stored) ?? DEFAULT_LANG;
}

export const getLang = () => current;

/** A text in the current language (English when this language lacks the key, the key itself when both do), `{name}` filled from `vars`. */
export function t(key, vars = {}) {
  const text = registry[current][key] ?? registry.en[key] ?? key;
  return text.replace(/\{(\w+)\}/g, (_, k) => (vars[k] ?? ""));
}

/** The same in a given language (for tests and for texts that go next to each other). */
export function tIn(lang, key, vars = {}) {
  const before = current;
  current = lang;
  try { return t(key, vars); } finally { current = before; }
}

/** Set the language of the page's texts without touching the DOM or the storage (node, tests). */
export function useLang(lang) {
  current = asLang(lang) ?? DEFAULT_LANG;
  return current;
}

/** Write the texts of the current language into the elements below `root` (default: the whole document). */
export function applyDom(root = globalThis.document) {
  if (!root) return;
  const doc = root.ownerDocument ?? root;
  doc.documentElement.lang = current;
  root.querySelectorAll("[data-i18n]").forEach((el) => { el.textContent = t(el.dataset.i18n); });
  root.querySelectorAll("[data-i18n-html]").forEach((el) => { el.innerHTML = t(el.dataset.i18nHtml); });
  root.querySelectorAll("[data-i18n-attr]").forEach((el) => {
    for (const pair of el.dataset.i18nAttr.split(";")) {
      const [attr, key] = pair.split(":");
      if (attr && key) el.setAttribute(attr.trim(), t(key.trim()));
    }
  });
  root.querySelectorAll("[data-lang-block]").forEach((el) => { el.hidden = el.dataset.langBlock !== current; });
  root.querySelectorAll(".lang button[data-lang]").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.lang === current)));
  const title = registry[current].page_title ?? registry.en.page_title;
  if (title) doc.title = title;
}

/** Change the language: remember it, rewrite the page, tell the page's own code (event `mg-language`). */
export function setLang(lang) {
  useLang(lang);
  try { localStorage.setItem(STORAGE_KEY, current); } catch { /* storage may be blocked */ }
  applyDom();
  globalThis.document?.dispatchEvent(new Event("mg-language"));
}

/** Start a page: pick the language, wire the switch buttons, write the texts. Returns the language. */
export function initI18n() {
  let stored = null;
  try { stored = localStorage.getItem(STORAGE_KEY); } catch { /* storage may be blocked */ }
  useLang(pickLang(globalThis.location?.search ?? "", stored));
  // ?lang= is a choice too: remember it
  try { if (asLang(new URLSearchParams(globalThis.location?.search ?? "").get("lang"))) localStorage.setItem(STORAGE_KEY, current); } catch { /* ignore */ }
  document.querySelectorAll(".lang button[data-lang]").forEach((b) => b.addEventListener("click", () => setLang(b.dataset.lang)));
  applyDom();
  return current;
}
