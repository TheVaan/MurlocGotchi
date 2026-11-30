// The rules of the importer: which file of a wow.export folder is what, and who handles it.
// A folder is scanned (`planImport`), every file is looked at by the rules below, in order, and
// the first rule that knows it makes an item (a model, a font...). What no rule knows is ignored
// and listed with the reason. Pure logic, no DOM, no three.js: node loads it (tools/importer/rules.test.mjs)
// and the page (import.html, import-run.js) runs the handlers the rules name.
//
// HOW TO ADD A KIND OF EXPORT (icons, backgrounds, sounds...)
// 1. Add a rule to `RULES` (below, before the last one if it is more special than another):
//      { id: "icon", kind: "icon", ext: [".png"], handler: "icon",
//        title: "Symbol",                      // what the page calls it
//        match(entry) {                        // entry: { path, dir, name, stem, ext, size } (all lowercase)
//          if (!entry.dir.includes("icons")) return null;   // null: not mine, the next rule looks
//          return { label: `Symbol ${entry.stem}`, group: `icon-${entry.stem}`, params: { name: entry.stem } };
//          // or { ignore: "why this is skipped" } for something you know and do not want
//        } }
//    `group` makes items exclusive (only one of a group is imported, the first is ticked);
//    `needsGltf: true` reads the glTF of the file first (animations, referenced files) and fails
//    the item when a file is missing or no slot fits (see `checkModel`).
// 2. Add the handler of that name in `HANDLERS` of import-run.js: `async run(item, ctx)` returning
//    `{ files: Map(path -> bytes), report: [...] }`.
// 3. Add `estimateItem` support for it below (files, bytes, frames) so the report is honest.
// A test of this extension is in tools/importer/rules.test.mjs.
import {
  COLORS, COLOR_ALIASES, ENEMY_KINDS, STAGES, defaultOptions, metaPath, pickClip, slotFrames, slotPath, slotsFor,
} from "./import-slots.js";

// ---- entries (the files of the folder) ----

/** A file of the scan: `path` relative to the chosen folder, `/` as separator. `file` is the Blob in the browser. */
export function makeEntry(path, size = 0, file = null) {
  const clean = path.replace(/\\/g, "/").replace(/^\/+/, "");
  const i = clean.lastIndexOf("/");
  const name = clean.slice(i + 1);
  const dot = name.lastIndexOf(".");
  return {
    path: clean,
    dir: i < 0 ? "" : clean.slice(0, i),
    name,
    lname: name.toLowerCase(),
    stem: (dot > 0 ? name.slice(0, dot) : name).toLowerCase(),
    ext: dot > 0 ? name.slice(dot).toLowerCase() : "",
    size,
    file,
  };
}

/**
 * The entries of a picked folder: when the browser gives `webkitRelativePath` (`wow.export/creature/egg/x.gltf`)
 * the first part is the folder itself and is dropped, so the paths do not depend on its name.
 * A drop of loose files has no path: they are all in the root.
 */
export function entriesFromFiles(files) {
  const raw = [...files].map((f) => ({ path: f.webkitRelativePath || f.relativePath || f.name, size: f.size, file: f }));
  const first = (p) => p.split("/")[0];
  const strip = raw.length > 0 && raw.every((r) => r.path.includes("/") && first(r.path) === first(raw[0].path));
  return raw.map((r) => makeEntry(strip ? r.path.slice(r.path.indexOf("/") + 1) : r.path, r.size, r.file));
}

/** Lowercase letters and digits only: `Murloc_SahauginSkin-Blue` is `murlocsahauginskinblue`. */
export const compact = (s) => s.toLowerCase().replace(/[^a-z0-9]/g, "");

// ---- names ----

const NAME_WORDS = ["sahaugin", "skin", "murloc", "baby"];

/**
 * What the name of a murloc model says: `{ stage: "b" | "a", color, skin }`, `{ ignore }` when it
 * is a murloc but this importer does not know what to make of the rest of the name, or null for
 * a name that is not a murloc. `babymurloc_murlocbabypink` is the pink baby (`b`, skin 3);
 * `murloc_sahauginskinblue` the blue grown one (`a`); `murloc_sahauginskin` has no color in its name and is
 * the green one; `murlocblueblack_3987167` goes by the spelling in `COLOR_ALIASES` (black).
 */
export function parseMurlocName(stem) {
  const all = compact(stem);
  if (!all.includes("murloc")) return null;
  const baby = all.includes("baby");
  // what remains of the name after the words every murloc file has and the numbers (ids of the export)
  let rest = all.replace(/\d+/g, "");
  for (const w of NAME_WORDS) rest = rest.split(w).join("");
  if (rest === "" && !baby) rest = "green";
  const color = COLOR_ALIASES[rest] ?? rest;
  const skin = COLORS.indexOf(color);
  if (skin < 0) {
    return { ignore: rest ? `Murloc mit unbekannter Farbe „${rest}“ (bekannt: ${COLORS.join(", ")}, Schreibweisen: ${Object.keys(COLOR_ALIASES).join(", ")})` : "Baby-Murloc ohne Farbe im Namen" };
  }
  return { stage: baby ? "b" : "a", color, skin, spelled: rest };
}

/** The kind of enemy a name or a folder name says (`{ name, index }`), or null. */
export function parseEnemyName(...names) {
  for (const n of names.map(compact)) {
    const index = ENEMY_KINDS.findIndex((k) => k.words.some((w) => n.includes(w)));
    if (index >= 0) return { name: ENEMY_KINDS[index].name, index };
  }
  return null;
}

/**
 * What a model file is: `{ stage, color, skin }`, or null when this importer does not know it
 * (the function of the first importer; the rules below are the general way). `stage` is `b`, `a`,
 * `e` (the egg) or `enemy` (then `kind` and `index`).
 */
export function describeModel(gltfName) {
  const e = makeEntry(gltfName);
  const r = RULES.find((rule) => rule.ext.includes(e.ext) && rule.handler === "model" && rule.match(e));
  const m = r?.match(e);
  return m && m.params ? { ...m.params.model } : null;
}

// ---- the rules ----

const modelDescription = (stage, extra = {}) => ({ stage, ...extra });

/**
 * The rules, in the order they look at a file. `match(entry)` returns null (not mine), `{ ignore: reason }`
 * (known, but skipped) or `{ label, group, rank?, params }` (an item; `params` goes to the handler).
 */
export const RULES = [
  {
    id: "egg",
    kind: "creature",
    title: "Ei",
    ext: [".gltf"],
    handler: "model",
    needsGltf: true,
    match(e) {
      if (!/^eggcreature\d*$/.test(compact(e.stem))) return null;
      return { label: "Ei", group: "egg", params: { model: modelDescription("e", { color: null, skin: null }) } };
    },
  },
  {
    id: "murloc",
    kind: "creature",
    title: "Murloc (Baby oder Erwachsener, Farbe aus dem Namen)",
    ext: [".gltf"],
    handler: "model",
    needsGltf: true,
    match(e) {
      const m = parseMurlocName(e.stem);
      if (!m) return null;
      if (m.ignore) return { ignore: m.ignore };
      const note = m.spelled in COLOR_ALIASES ? `Farbe aus „${m.spelled}“ geschätzt` : undefined;
      return {
        label: `${STAGES[m.stage].label}, ${COLOR_DE[m.color]} (Farbe ${m.skin})`,
        group: `${m.stage}${m.skin}`,
        note,
        params: { model: modelDescription(m.stage, { color: m.color, skin: m.skin }) },
      };
    },
  },
  {
    id: "enemy",
    kind: "creature",
    title: "Gegner (Wildschwein, Wolf, Kobold, Krabbe, Spinne)",
    ext: [".gltf"],
    handler: "model",
    needsGltf: true,
    match(e) {
      const kind = parseEnemyName(e.stem, e.dir.split("/").pop());
      if (!kind) return null;
      return {
        label: `Gegner: ${ENEMY_DE[kind.name]} (spr/e${kind.index}*.mgi)`,
        group: `e${kind.index}`,
        params: { model: modelDescription("enemy", { color: null, skin: null, kind: kind.name, index: kind.index }) },
      };
    },
  },
  {
    id: "font",
    kind: "font",
    title: "Schrift (TrueType)",
    ext: [".ttf"],
    handler: "font",
    match(e) {
      // the game has one font: the one of WoW first, any other only when it is the only one
      return { label: `Schrift (TrueType): ${e.name}`, group: "font", rank: /^frizqt/.test(e.stem) ? 0 : 1, params: { ttf: e.name } };
    },
  },
];

export const COLOR_DE = { blue: "blau", green: "grün", orange: "orange", pink: "rosa", purple: "lila", white: "weiß", gray: "grau", black: "schwarz" };
export const ENEMY_DE = { boar: "Wildschwein", wolf: "Wolf", kobold: "Kobold", crab: "Krabbe", spider: "Spinne" };

/** Why a file type is skipped when no item needs it (`ext` -> reason). */
const EXT_REASONS = {
  ".png": "Textur, die kein verwendetes Modell braucht",
  ".bin": "Modelldaten ohne verwendetes Modell",
  ".gltf": "Modell ohne Regel",
  ".glb": "glTF-Binärdatei: noch nicht unterstützt (als glTF mit Dateien exportieren)",
  ".blp": "BLP-Textur: wow.export soll PNG liefern",
  ".ogg": "Ton: dafür gibt es noch keine Regel",
  ".mp3": "Ton: dafür gibt es noch keine Regel",
  ".wav": "Ton: dafür gibt es noch keine Regel",
  ".obj": "Modell ohne Animationen: nicht verwendbar",
  ".mtl": "Material zu einem OBJ-Modell: nicht verwendbar",
  ".otf": "OpenType-Schrift: noch nicht unterstützt (TrueType nehmen)",
  ".json": "Datei ohne Regel",
  ".csv": "Tabelle ohne Regel",
  ".txt": "Textdatei ohne Regel",
};
const JUNK = new Set([".ds_store", "thumbs.db", "desktop.ini"]);
const reasonForExt = (ext) => EXT_REASONS[ext] ?? "Dateityp ohne Regel";

// ---- the glTF ----

/**
 * What the importer needs to know of a glTF (the parsed JSON): the animations with their length,
 * and the files it refers to (`buffers`, `images`; embedded `data:` URIs are not files).
 */
export function summarizeGltf(json) {
  const accessors = json.accessors ?? [];
  const animations = (json.animations ?? []).map((a) => ({
    name: a.name ?? "",
    duration: Math.max(0, ...(a.samplers ?? []).map((s) => accessors[s.input]?.max?.[0] ?? 0)),
  }));
  const uris = (list) => (list ?? []).map((x) => x.uri).filter((u) => typeof u === "string" && !u.startsWith("data:"));
  return { animations, buffers: uris(json.buffers), images: uris(json.images) };
}

/** The entry a `uri` of a glTF in `dir` points to (URL-decoded, relative), or undefined. */
function resolveRef(index, dir, uri) {
  const parts = [];
  for (const p of ((dir ? dir + "/" : "") + decodeURIComponent(uri.split("?")[0])).split("/")) {
    if (p === "..") parts.pop();
    else if (p && p !== ".") parts.push(p);
  }
  return index.byPath.get(parts.join("/").toLowerCase());
}

/**
 * The checks of a model item against its glTF: sets `item.files` (what the handler needs), adds
 * `item.warnings` (a missing texture: it will be drawn grey) and returns a reason when the model
 * cannot be imported (a missing data file, no animation that fits a slot).
 */
function checkModel(item, summary, index) {
  item.summary = summary;
  item.files = [item.entry];
  const missingFiles = [];
  for (const uri of summary.buffers) {
    const e = resolveRef(index, item.entry.dir, uri);
    if (e) item.files.push(e); else missingFiles.push(uri);
  }
  if (missingFiles.length) {
    const more = missingFiles.length > 3 ? ` und ${missingFiles.length - 3} weitere` : "";
    return `Datei fehlt: ${missingFiles.slice(0, 3).join(", ")}${more}`;
  }
  item.missingTextures = [];
  for (const uri of summary.images) {
    const e = resolveRef(index, item.entry.dir, uri);
    if (e) item.files.push(e); else item.missingTextures.push(decodeURIComponent(uri));
  }
  if (item.missingTextures.length) item.warnings.push(`Textur fehlt (wird grau gezeichnet): ${item.missingTextures.join(", ")}`);
  const model = item.params.model;
  // without a standing animation there is no common picture section: a model needs at least one
  const standing = STAGES[model.stage].slots.filter((s) => !s.option && !s.apart);
  if (!standing.some((s) => pickClip(summary.animations, s))) {
    return `kein passender Clip im Modell (erwartet zum Beispiel ${standing[0].clip}), ${summary.animations.length} Animation(en) gefunden`;
  }
  return null;
}

// ---- the estimate ----

/** Honest numbers for the report: measured on the real export (about what a picture costs in the file), copy speed 42 KB/s. */
export const COPY_KB_PER_S = 42;
/** The first guess of the time to make a picture (ms), per item overhead (ms); the page replaces them by what it measures. */
export const PRIOR_MS_PER_FRAME = 12;
export const PRIOR_MS_PER_ITEM = 400;
const FONT_BYTES = 176 * 1024;

/**
 * What an item will make with these options: `{ files, bytes, frames, slots: [{ slot, clip, frames, fps, path }], missing: [slot...] }`.
 * A model: the slots of its stage that the options switch on and the clips of the model fill (the
 * number of pictures as `convert` of importer.js counts them); the size is the frames times what a
 * picture of the stage takes, so only a guess (`bytesPerFrame` in import-slots.js), within a few percent
 * for the creatures; the page shows what was really made afterwards.
 */
export function estimateItem(item, options = defaultOptions()) {
  if (item.handler === "font") return { files: 4, bytes: FONT_BYTES, frames: 0, slots: [], missing: [] };
  if (item.handler !== "model" || !item.summary) return { files: 0, bytes: 0, frames: 0, slots: [], missing: [] };
  const model = item.params.model;
  const stage = STAGES[model.stage];
  const slots = [];
  const missing = [];
  for (const s of slotsFor(model.stage, options)) {
    const clip = pickClip(item.summary.animations, s);
    if (!clip) { missing.push(s.slot); continue; }
    slots.push({ slot: s.slot, clip: clip.name, frames: slotFrames(s, clip.duration), fps: s.fps, path: slotPath(model, s.slot) });
  }
  const frames = slots.reduce((n, s) => n + s.frames, 0);
  const meta = metaPath(model) && slots.some((s) => s.slot === "idle") ? 1 : 0;
  return { files: slots.length + meta, bytes: Math.round(frames * stage.bytesPerFrame) + meta * 60, frames, slots, missing };
}

/** The sums of the ticked items: files, bytes, frames and the seconds the conversion and the copy will take (guesses). */
export function totals(items, options = defaultOptions(), perFrameMs = PRIOR_MS_PER_FRAME) {
  const sum = { items: 0, files: 0, bytes: 0, frames: 0 };
  for (const item of items) {
    if (!item.checked) continue;
    const e = estimateItem(item, options);
    sum.items += 1;
    sum.files += e.files;
    sum.bytes += e.bytes;
    sum.frames += e.frames;
  }
  sum.convertSeconds = Math.round((sum.frames * perFrameMs + sum.items * PRIOR_MS_PER_ITEM) / 1000);
  sum.copySeconds = Math.round(sum.bytes / 1024 / COPY_KB_PER_S);
  return sum;
}

// ---- the scan ----

/**
 * Look at all the entries of a folder and plan the import.
 * `entries`: from `entriesFromFiles` (or `makeEntry`). `opts`: `rules` (default `RULES`), `readText(entry)`
 * (default `entry.file.text()`), `options` (the importer options, for the estimate), `onProgress(text)`, and `yieldNow()`
 * (awaited now and then so a page stays responsive).
 * Returns `{ items, ignored, stats, index }`:
 * - `items`: what will be imported, `{ id, rule, kind, handler, label, entry, files, group, params, summary, checked, note, warnings }`
 *   (`checked` is the default of the checkbox: the first of a `group` is ticked, the others not);
 * - `ignored`: `[{ path, count, bytes, reason }]`, one row per model without a rule or with a problem and one per folder and file type of the rest;
 * - `stats`: `{ files, folders, bytes }`.
 */
export async function planImport(entries, opts = {}) {
  const {
    rules = RULES,
    readText = (e) => e.file.text(),
    options = defaultOptions(),
    onProgress = () => {},
    yieldNow = async () => {},
  } = opts;
  const sorted = [...entries].sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
  const index = { byPath: new Map(sorted.map((e) => [e.path.toLowerCase(), e])) };
  const used = new Set();
  const items = [];
  const ignored = [];
  // a model that is ignored takes its own files along (`dir/stem` -> its row)
  const stems = new Map();
  const ignoreModel = (e, reason) => {
    const row = { path: e.path, count: 1, bytes: e.size, reason };
    ignored.push(row);
    used.add(e);
    stems.set(`${e.dir}/${e.stem}`, row);
  };

  onProgress("Ordner wird gelesen");
  for (const e of sorted) {
    if (JUNK.has(e.lname)) { used.add(e); continue; }
    let found = null;
    for (const rule of rules) {
      if (!rule.ext.includes(e.ext)) continue;
      const m = rule.match(e);
      if (m) { found = { rule, m }; break; }
    }
    if (!found) {
      if (e.ext === ".gltf") ignoreModel(e, "keine Regel für dieses Modell (eine Kreatur, die das Spiel nicht braucht)");
      continue;
    }
    if (found.m.ignore) {
      if (e.ext === ".gltf") ignoreModel(e, found.m.ignore); else { ignored.push({ path: e.path, count: 1, bytes: e.size, reason: found.m.ignore }); used.add(e); }
      continue;
    }
    items.push({
      id: e.path, rule: found.rule.id, kind: found.rule.kind, title: found.rule.title, handler: found.rule.handler,
      label: found.m.label, entry: e, files: [e], group: found.m.group, rank: found.m.rank ?? 0, params: found.m.params,
      note: found.m.note, warnings: [], checked: true, needsGltf: !!found.rule.needsGltf,
    });
    used.add(e);
  }

  // the models: read the glTF, find the files it needs, check it can make something
  const kept = [];
  let n = 0;
  for (const item of items) {
    if (item.needsGltf) {
      onProgress(`Modell wird geprüft (${++n}): ${item.entry.name}`);
      let reason = null;
      try {
        const summary = summarizeGltf(JSON.parse(await readText(item.entry)));
        reason = checkModel(item, summary, index);
      } catch (err) {
        reason = `glTF nicht lesbar: ${err.message}`;
      }
      for (const f of item.files ?? []) used.add(f);
      if (reason) {
        ignored.push({ path: item.entry.path, count: item.files.length, bytes: item.files.reduce((s, f) => s + f.size, 0), reason: `${item.label}: ${reason}` });
        continue;
      }
      await yieldNow();
    }
    kept.push(item);
  }

  // the rest: files of ignored models by their names, everything else grouped by folder and type
  const groups = new Map();
  for (const e of sorted) {
    if (used.has(e)) continue;
    const base = e.stem.replace(/_anim\d+-\d+$/, "");
    const row = stems.get(`${e.dir}/${base}`) ?? stems.get(`${e.dir}/${e.stem}`);
    if (row) { row.count += 1; row.bytes += e.size; continue; }
    const key = `${e.dir}|${e.ext}`;
    let g = groups.get(key);
    if (!g) groups.set(key, (g = { path: `${e.dir ? e.dir + "/" : ""}*${e.ext}`, count: 0, bytes: 0, reason: reasonForExt(e.ext) }));
    g.count += 1;
    g.bytes += e.size;
  }
  ignored.push(...groups.values());
  ignored.sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));

  // exclusive groups: the best of each is ticked
  kept.sort((a, b) => a.rank - b.rank || (a.entry.path < b.entry.path ? -1 : 1));
  const first = new Map();
  for (const item of kept) {
    if (!item.group) continue;
    const owner = first.get(item.group);
    if (!owner) { first.set(item.group, item); continue; }
    item.checked = false;
    item.note = `gleicher Platz wie ${owner.entry.name}: nur eines von beiden kann auf die Karte`;
  }
  const order = { creature: 0, font: 1 };
  kept.sort((a, b) => (order[a.kind] ?? 9) - (order[b.kind] ?? 9) || (a.entry.path < b.entry.path ? -1 : 1));

  const folders = new Set(sorted.map((e) => e.dir));
  return {
    items: kept,
    ignored,
    index,
    stats: { files: sorted.length, folders: folders.size, bytes: sorted.reduce((s, e) => s + e.size, 0) },
  };
}
