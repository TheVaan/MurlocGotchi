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
import { t } from "./i18n.js";
import "./text-import.js";
import {
  SKIN_NAMES, ENEMY_KINDS, STAGES, defaultOptions, metaPath, pickClip, slotFrames, slotPath, slotsFor,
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
 * is a murloc but not one the game uses, or null for a name that is not a murloc.
 * `babymurloc_murlocbabypink` is the pink baby (`b`, skin 3); `murloc2_purple` the grown one of
 * skin 3 and `murloc2_darkpurple` the one of skin 4 (see `SKIN_NAMES`); `murloc2_fel` is no skin of
 * the game. A grown one without a color in its name (`murloc_sahauginskin`) is the green one.
 */
export function parseMurlocName(stem) {
  const all = compact(stem);
  if (!all.includes("murloc")) return null;
  const baby = all.includes("baby");
  // what remains of the name after the words every murloc file has and the numbers (ids of the export)
  let rest = all.replace(/\d+/g, "");
  for (const w of NAME_WORDS) rest = rest.split(w).join("");
  if (rest === "" && !baby) rest = "green";
  const stage = baby ? "b" : "a";
  const skin = SKIN_NAMES[stage].indexOf(rest);
  if (skin < 0) {
    return { ignore: rest ? t("ignore_skin_unused", { rest, known: SKIN_NAMES[stage].join(", ") }) : t("ignore_baby_no_color") };
  }
  return { stage, color: rest, skin };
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
    get title() { return t("rule_egg"); },
    ext: [".gltf"],
    handler: "model",
    needsGltf: true,
    match(e) {
      if (!/^eggcreature\d*$/.test(compact(e.stem))) return null;
      return { label: t("label_egg"), group: "egg", params: { model: modelDescription("e", { color: null, skin: null }) } };
    },
  },
  {
    id: "murloc",
    kind: "creature",
    get title() { return t("rule_murloc"); },
    ext: [".gltf"],
    handler: "model",
    needsGltf: true,
    match(e) {
      const m = parseMurlocName(e.stem);
      if (!m) return null;
      if (m.ignore) return { ignore: m.ignore };
      return {
        label: t("label_murloc", { stage: t("label_stage_" + m.stage), color: t("color_" + m.color), skin: m.skin }),
        group: `${m.stage}${m.skin}`,
        params: { model: modelDescription(m.stage, { color: m.color, skin: m.skin }) },
      };
    },
  },
  {
    // the world doodad "dueling flag": the picture of the fight button (icons/afight.mgi)
    id: "fightflag",
    kind: "icon",
    get title() { return t("rule_flag"); },
    ext: [".gltf"],
    handler: "model",
    needsGltf: true,
    // the pictures of a material no mesh uses (its particle textures) are not part of the item
    skipUnusedTextures: true,
    match(e) {
      if (!compact(e.stem).startsWith("duelingflag") && compact(e.dir.split("/").pop()) !== "duelingflag") return null;
      return { label: t("label_flag"), group: "fightflag", params: { model: modelDescription("icon", { color: null, skin: null }) } };
    },
  },
  {
    id: "enemy",
    kind: "creature",
    get title() { return t("rule_enemy"); },
    ext: [".gltf"],
    handler: "model",
    needsGltf: true,
    match(e) {
      const kind = parseEnemyName(e.stem, e.dir.split("/").pop());
      if (!kind) return null;
      return {
        label: t("label_enemy", { name: t("enemy_" + kind.name), index: kind.index }),
        group: `e${kind.index}`,
        params: { model: modelDescription("enemy", { color: null, skin: null, kind: kind.name, index: kind.index }) },
      };
    },
  },
  {
    id: "font",
    kind: "font",
    get title() { return t("rule_font"); },
    ext: [".ttf"],
    handler: "font",
    match(e) {
      // the game has one font: the one of WoW first, any other only when it is the only one
      return { label: t("label_font", { name: e.name }), group: "font", rank: /^frizqt/.test(e.stem) ? 0 : 1, params: { ttf: e.name } };
    },
  },
];

/** Why a file type is skipped when no item needs it (`ext` -> the key of the reason in text-import.js). */
const EXT_REASONS = {
  ".png": "ext_png",
  ".bin": "ext_bin",
  ".gltf": "ext_gltf",
  ".glb": "ext_glb",
  ".blp": "ext_blp",
  ".ogg": "ext_audio",
  ".mp3": "ext_audio",
  ".wav": "ext_audio",
  ".obj": "ext_obj",
  ".mtl": "ext_mtl",
  ".otf": "ext_otf",
  ".json": "ext_json",
  ".csv": "ext_csv",
  ".txt": "ext_txt",
};
const JUNK = new Set([".ds_store", "thumbs.db", "desktop.ini"]);
const reasonForExt = (ext) => t(EXT_REASONS[ext] ?? "ext_other");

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
  // `unusedImages`: pictures of a material that no mesh uses (the particle textures of a doodad, `partrock`,
  // `dust2b`). They are never drawn; a rule with `skipUnusedTextures` leaves them in the list of the ignored files.
  const textureUri = (i) => json.images?.[json.textures?.[i]?.source]?.uri;
  const picturesOf = (m) => Object.values(m ?? {}).flatMap((v) => (v && typeof v === "object" ? [textureUri(v.index), ...picturesOf(v)] : []));
  const drawn = new Set((json.meshes ?? []).flatMap((m) => m.primitives.map((p) => p.material)));
  const inUse = new Set();
  const notUsed = new Set();
  (json.materials ?? []).forEach((m, i) => { for (const u of picturesOf(m)) if (u) (drawn.has(i) ? inUse : notUsed).add(u); });
  return { animations, buffers: uris(json.buffers), images: uris(json.images), unusedImages: [...notUsed].filter((u) => !inUse.has(u)) };
}

/**
 * A name from a URI of a glTF, decoded once (`50%25.png` is `50%.png`). An export may also write a name without encoding
 * (`50%.png`), which `decodeURIComponent` refuses with an error that made the whole model "not readable": what is no valid
 * encoding is taken as it is. The query (`?v=1`) is not part of the name.
 */
export function decodeName(uri) {
  const name = uri.split("?")[0];
  try {
    return decodeURIComponent(name);
  } catch {
    return name;
  }
}

/** The key a file is found under when the loader asks for a URL: the last part of the path, decoded once, lowercase. */
export const urlKey = (url) => decodeName(url.split("?")[0].split("/").pop()).toLowerCase();

/** The same for a name that was decoded already (`item.missingTextures`): it is not decoded a second time. */
export const plainKey = (name) => name.split("/").pop().toLowerCase();

/** The entry a `uri` of a glTF in `dir` points to (URL-decoded, relative), or undefined. */
function resolveRef(index, dir, uri) {
  const parts = [];
  for (const p of ((dir ? dir + "/" : "") + decodeName(uri)).split("/")) {
    if (p === "..") parts.pop();
    else if (p && p !== ".") parts.push(p);
  }
  return index.byPath.get(parts.join("/").toLowerCase());
}

/**
 * The checks of a model item against its glTF: sets `item.files` (what the handler needs), adds
 * `item.warnings` (a missing texture: it will be drawn grey) and returns a function that makes the reason when the
 * model cannot be imported (a missing data file, no animation that fits a slot), else null. `later(fn)` registers what
 * makes a text again in the language of the moment (see `planImport`: `plan.relabel()`).
 */
function checkModel(item, summary, index, later) {
  item.summary = summary;
  item.files = [item.entry];
  const missingFiles = [];
  for (const uri of summary.buffers) {
    const e = resolveRef(index, item.entry.dir, uri);
    if (e) item.files.push(e); else missingFiles.push(uri);
  }
  if (missingFiles.length) {
    return () => {
      const more = missingFiles.length > 3 ? t("ignore_and_more", { count: missingFiles.length - 3 }) : "";
      return t("ignore_file_missing", { files: missingFiles.slice(0, 3).join(", "), more });
    };
  }
  item.missingTextures = [];
  for (const uri of summary.images) {
    if (item.skipUnusedTextures && summary.unusedImages.includes(uri)) continue;
    const e = resolveRef(index, item.entry.dir, uri);
    if (e) item.files.push(e); else item.missingTextures.push(decodeName(uri));
  }
  if (item.missingTextures.length) {
    const warning = () => t("warn_texture_missing", { names: item.missingTextures.join(", ") });
    const at = item.warnings.length;
    item.warnings.push(warning());
    later(() => { item.warnings[at] = warning(); });
  }
  const model = item.params.model;
  // without a standing animation there is no common picture section: a model needs at least one
  const standing = STAGES[model.stage].slots.filter((s) => !s.option && !s.apart);
  if (!standing.some((s) => pickClip(summary.animations, s))) {
    return () => t("ignore_no_clip", { clip: standing[0].clip, count: summary.animations.length });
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
  return { files: slots.length + meta, bytes: Math.round(frames * stage.bytesPerFrame) + meta * 200, frames, slots, missing };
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
 * The texts of the plan (labels, titles, notes, warnings, reasons) are in the language of the moment. A change of the
 * language does not need the folder to be read again: `plan.relabel()` writes them once more in the current language,
 * from the data the plan keeps (the names, the counts), without touching a file.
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
  // what writes a text again in the current language: `later(fn)`; `text(row, field, make)` sets a text and registers it
  const relabelers = [];
  const later = (fn) => relabelers.push(fn);
  const text = (row, field, make) => { row[field] = make(); later(() => { row[field] = make(); }); };
  // a model that is ignored takes its own files along (`dir/stem` -> its row)
  const stems = new Map();
  const ignoreModel = (e, makeReason) => {
    const row = { path: e.path, count: 1, bytes: e.size };
    text(row, "reason", makeReason);
    ignored.push(row);
    used.add(e);
    stems.set(`${e.dir}/${e.stem}`, row);
  };

  onProgress(t("p_reading_folder"));
  for (const e of sorted) {
    if (JUNK.has(e.lname)) { used.add(e); continue; }
    let found = null;
    for (const rule of rules) {
      if (!rule.ext.includes(e.ext)) continue;
      const m = rule.match(e);
      if (m) { found = { rule, m }; break; }
    }
    if (!found) {
      if (e.ext === ".gltf") ignoreModel(e, () => t("ignore_no_rule"));
      continue;
    }
    if (found.m.ignore) {
      const reason = () => found.rule.match(e).ignore; // asked again for the new language
      if (e.ext === ".gltf") ignoreModel(e, reason);
      else { const row = { path: e.path, count: 1, bytes: e.size }; text(row, "reason", reason); ignored.push(row); used.add(e); }
      continue;
    }
    const item = {
      id: e.path, rule: found.rule.id, kind: found.rule.kind, title: found.rule.title, handler: found.rule.handler,
      label: found.m.label, entry: e, files: [e], group: found.m.group, rank: found.m.rank ?? 0, params: found.m.params,
      note: found.m.note, warnings: [], checked: true, needsGltf: !!found.rule.needsGltf, skipUnusedTextures: !!found.rule.skipUnusedTextures,
    };
    later(() => { const again = found.rule.match(e); item.title = found.rule.title; item.label = again.label; item.note = again.note; });
    items.push(item);
    used.add(e);
  }

  // the models: read the glTF, find the files it needs, check it can make something
  const kept = [];
  let n = 0;
  for (const item of items) {
    if (item.needsGltf) {
      onProgress(t("p_checking_model", { n: ++n, name: item.entry.name }));
      let reason = null;
      try {
        const summary = summarizeGltf(JSON.parse(await readText(item.entry)));
        reason = checkModel(item, summary, index, later);
      } catch (err) {
        reason = () => t("ignore_gltf_unreadable", { message: err.message });
      }
      for (const f of item.files ?? []) used.add(f);
      if (reason) {
        // (the label of the item is made again before this row is: `later` keeps the order)
        const row = { path: item.entry.path, count: item.files.length, bytes: item.files.reduce((s, f) => s + f.size, 0) };
        text(row, "reason", () => `${item.label}: ${reason()}`);
        ignored.push(row);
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
    if (!g) {
      groups.set(key, (g = { path: `${e.dir ? e.dir + "/" : ""}*${e.ext}`, count: 0, bytes: 0 }));
      const ext = e.ext;
      text(g, "reason", () => reasonForExt(ext));
    }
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
    text(item, "note", () => t("note_same_place", { name: owner.entry.name }));
  }
  const order = { creature: 0, icon: 1, font: 2 };
  kept.sort((a, b) => (order[a.kind] ?? 9) - (order[b.kind] ?? 9) || (a.entry.path < b.entry.path ? -1 : 1));

  const folders = new Set(sorted.map((e) => e.dir));
  const plan = {
    items: kept,
    ignored,
    index,
    stats: { files: sorted.length, folders: folders.size, bytes: sorted.reduce((s, e) => s + e.size, 0) },
  };
  Object.defineProperty(plan, "relabel", { value: () => { for (const fn of relabelers) fn(); } });
  return plan;
}
