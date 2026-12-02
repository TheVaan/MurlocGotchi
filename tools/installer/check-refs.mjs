#!/usr/bin/env node
// Completeness check of the built site (installer/dist): every relative reference that a page of the site
// makes must point at a file that is in the folder. Until version 0.1.2 build.sh forgot to copy
// installer/import-measure.js; importer.js imports it statically, so the browser got a 404 and the whole
// module graph of the importer page died, and nothing in the build noticed. check-dist.sh only looks at file
// TYPES, so this is the other half: it looks at what the pages ask for.
//
// Usage: node tools/installer/check-refs.mjs <dist folder>
// Exit code 0 = everything the pages reference is there, 1 = something is missing (printed), 2 = usage error.
//
// For every *.html in the folder (the pages), it follows:
//   - HTML: href, src, manifest and action attributes (script, link, a, img, esp-web-install-button, ...)
//   - the code of inline <script> blocks and of every .js/.mjs file reached (the scripts are followed in turn)
//       static imports and `export ... from`, dynamic import("..."), new URL("...", import.meta.url),
//       fetch("...") with a plain string, and any string that is by itself the name of a web file
//       ("importer.wasm", "manifest.json", ...), which also catches a default like `wasmUrl = "importer.wasm"`
//   - CSS files: url(...) and @import
//   - manifest.json (every path of builds[].parts[]) and assets/files.json (every file it lists must exist with that size)
// Not followed: external URLs (https:, data:, ...), and the bare names of the import map ("three"): those go to a
// CDN. A bare name that the import map of the page does not have IS an error (the browser would refuse it).
// Not seen: paths put together at run time ("assets/" + name); files.json covers the ones the site uses.
// A public build (MG_PUBLIC=1) has no console.html on purpose, and no page links to it; this check does not
// special-case that: a page that did link to it would show up here as a missing file.
// File names are compared with their exact case, because GitHub Pages is case sensitive and a Windows disk is not.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const SCHEME = /^(?:[a-z][a-z0-9+.-]*:|\/\/)/i; // https:, data:, mailto:, blob:, //host
const WEB_FILE = /^(?:\.{1,2}\/)?[A-Za-z0-9_][\w./-]*\.(?:wasm|json|bin|html|css|js|mjs)$/;
const HTML_ATTRS = new Set(["href", "src", "manifest", "action"]);

const stripJsComments = (code) => code.replace(/(^|[\s;{}(),])\/\*[\s\S]*?\*\//g, "$1").replace(/^[ \t]*\/\/.*$/gm, "");
const stripHtmlComments = (html) => html.replace(/<!--[\s\S]*?-->/g, "");

/** The references in JavaScript: { kind, spec }. kind "import" = relative to the file, "doc" = relative to the page. */
export function jsRefs(source) {
  const code = stripJsComments(source);
  const refs = [];
  const add = (kind, rx, group = 2) => { for (const m of code.matchAll(rx)) refs.push({ kind, spec: m[group] }); };
  add("import", /\bimport\s+(?:[^"';]*?\sfrom\s*)?(["'])([^"'\n]+)\1/g);
  add("import", /\bexport\s+(?:\*(?:\s+as\s+\w+)?|\{[^}]*\})\s*from\s*(["'])([^"'\n]+)\1/g);
  add("import", /\bimport\s*\(\s*(["'`])([^"'`$\n]+)\1\s*[,)]/g);
  add("url", /\bnew\s+URL\(\s*(["'`])([^"'`$\n]+)\1\s*,\s*import\.meta\.url/g);
  add("doc", /\bfetch\(\s*(["'`])([^"'`$\n]+)\1/g);
  // a string that an import, URL or fetch has already named is not a second reference
  const named = new Set(refs.map((r) => r.spec));
  for (const m of code.matchAll(/(["'`])([^"'`$\s\n]+)\1/g)) if (WEB_FILE.test(m[2]) && !named.has(m[2])) refs.push({ kind: "doc", spec: m[2] });
  return refs;
}

/** The references in CSS: url(...) and @import. */
export function cssRefs(source) {
  const css = source.replace(/\/\*[\s\S]*?\*\//g, "");
  const refs = [];
  for (const m of css.matchAll(/url\(\s*(["']?)([^)"']+)\1\s*\)/g)) refs.push({ kind: "url", spec: m[2] });
  for (const m of css.matchAll(/@import\s+(["'])([^"']+)\1/g)) refs.push({ kind: "url", spec: m[2] });
  return refs;
}

/** The parts of an HTML page: attribute references, scripts to follow, inline code and the import map. */
export function htmlParts(source) {
  const html = stripHtmlComments(source);
  const attrRefs = [];
  const inline = [];
  let importMap = null;
  const attrs = (text) => [...text.matchAll(/([\w:-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)].map((m) => [m[1].toLowerCase(), m[2] ?? m[3]]);
  for (const m of html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/gi)) {
    const a = new Map(attrs(m[1]));
    const type = (a.get("type") ?? "").toLowerCase();
    if (type === "importmap") {
      try { importMap = JSON.parse(m[2]); } catch { importMap = { invalid: true }; }
    } else if (!a.has("src") && (type === "" || type === "module" || type === "text/javascript")) {
      inline.push(m[2]);
    }
  }
  for (const m of html.matchAll(/<([a-z][\w-]*)\b([^>]*)>/gi)) {
    for (const [name, value] of attrs(m[2])) {
      if (HTML_ATTRS.has(name)) attrRefs.push({ tag: m[1].toLowerCase(), spec: value });
    }
  }
  return { attrRefs, inline, importMap };
}

/** Does this exact path exist below root (compared with the exact case)? Returns "file", "dir" or null. */
function kindOf(root, abs) {
  const rel = path.relative(root, abs);
  if (rel.startsWith("..") || path.isAbsolute(rel)) return null;
  let at = root;
  for (const part of rel.split(path.sep).filter(Boolean)) {
    if (!fs.readdirSync(at).includes(part)) return null;
    at = path.join(at, part);
  }
  return fs.statSync(at).isDirectory() ? "dir" : "file";
}

export function checkDist(dist) {
  const root = path.resolve(dist);
  const problems = [];
  const rel = (abs) => path.relative(root, abs).split(path.sep).join("/");
  const pages = fs.readdirSync(root).filter((n) => n.toLowerCase().endsWith(".html")).sort();
  if (!pages.includes("index.html")) problems.push("index.html is not in the folder (is this a dist?)");
  let refCount = 0;
  const followed = new Set();

  for (const page of pages) {
    const pagePath = path.join(root, page);
    const parts = htmlParts(fs.readFileSync(pagePath, "utf8"));
    const importMap = parts.importMap?.imports ?? {};
    if (parts.importMap?.invalid) problems.push(`${page}: the import map is not valid JSON`);
    const visited = new Set();
    const queue = [];

    // Resolves one reference found in `fromAbs`; `base` is the folder a plain path is relative to.
    const resolve = (fromAbs, kind, spec, base) => {
      refCount += 1;
      const from = rel(fromAbs);
      const bare = !SCHEME.test(spec) && !/^\.{0,2}\//.test(spec) && kind === "import";
      if (SCHEME.test(spec)) return;
      if (bare) {
        const key = Object.keys(importMap).find((k) => k === spec || (k.endsWith("/") && spec.startsWith(k)));
        if (!key) problems.push(`${from}: "${spec}" is a bare import that the import map of ${page} does not have`);
        return;
      }
      if (spec.startsWith("/")) { problems.push(`${from}: "${spec}" starts with / (the site lives in a sub folder, use a relative path)`); return; }
      const clean = decodeURIComponent(spec.split(/[?#]/)[0]);
      if (clean === "") return; // "#top", "?x"
      const abs = path.resolve(base, clean);
      const kind2 = kindOf(root, abs);
      if (kind2 === null) { problems.push(`${from}: "${spec}" is not in the folder (${rel(abs)})`); return; }
      if (kind2 === "file" && !visited.has(abs)) { visited.add(abs); queue.push(abs); }
    };

    for (const value of Object.values(importMap)) {
      if (typeof value === "string" && !SCHEME.test(value)) resolve(pagePath, "url", value, root);
    }
    for (const { spec } of parts.attrRefs) {
      if (spec.startsWith("#")) continue;
      resolve(pagePath, "attr", spec, root);
    }
    for (const code of parts.inline) {
      for (const { kind, spec } of jsRefs(code)) resolve(pagePath, kind, spec, root);
    }

    while (queue.length > 0) {
      const file = queue.shift();
      followed.add(file);
      const dir = path.dirname(file);
      const ext = path.extname(file).toLowerCase();
      if (ext === ".js" || ext === ".mjs") {
        for (const { kind, spec } of jsRefs(fs.readFileSync(file, "utf8"))) resolve(file, kind, spec, kind === "doc" ? root : dir);
      } else if (ext === ".css") {
        for (const { spec } of cssRefs(fs.readFileSync(file, "utf8"))) resolve(file, "url", spec, dir);
      } else if (ext === ".json") {
        let data;
        try { data = JSON.parse(fs.readFileSync(file, "utf8")); } catch { problems.push(`${rel(file)}: is not valid JSON`); continue; }
        // the manifest of esp-web-tools: the files it flashes
        for (const build of Array.isArray(data?.builds) ? data.builds : []) {
          for (const part of build.parts ?? []) resolve(file, "url", String(part.path), dir);
        }
        // assets/files.json: [{ path, size }], every file must be there with that size
        if (Array.isArray(data) && data.every((e) => e && typeof e.path === "string")) {
          for (const e of data) {
            const abs = path.resolve(dir, e.path);
            if (kindOf(root, abs) !== "file") problems.push(`${rel(file)}: lists ${e.path}, which is not in the folder`);
            else if (typeof e.size === "number" && fs.statSync(abs).size !== e.size) problems.push(`${rel(file)}: ${e.path} has ${fs.statSync(abs).size} bytes, the list says ${e.size}`);
          }
        }
      }
    }
  }
  return { problems: [...new Set(problems)], pages: pages.length, files: followed.size, refs: refCount };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const dist = process.argv[2];
  if (!dist || !fs.existsSync(dist) || !fs.statSync(dist).isDirectory()) {
    console.error("usage: node tools/installer/check-refs.mjs <dist folder>");
    process.exit(2);
  }
  const { problems, pages, files, refs } = checkDist(dist);
  if (problems.length > 0) {
    console.error(`check-refs: ${problems.length} problem(s) in ${dist}:`);
    for (const p of problems) console.error(`  ${p}`);
    process.exit(1);
  }
  console.log(`check-refs: ok (${pages} pages, ${files} files followed, ${refs} references, nothing missing)`);
}
