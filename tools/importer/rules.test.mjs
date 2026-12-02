// Tests of the plain JS logic of the importer (no browser, no dependencies): the rules that tell
// what a file of a wow.export folder is, the plan of an import, the slot tables, the ZIP file and
// the helpers that read a dropped folder and write a folder. Run: `node --test tools/importer/`
// The names and the structure are those of a real export (C:/Users/Janva/wow.export), the contents
// are made up here: no game file is needed.
import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  RULES, decodeName, describeModel, entriesFromFiles, estimateItem, makeEntry, parseEnemyName, parseMurlocName, planImport, plainKey, summarizeGltf, totals, urlKey,
} from "../../installer/import-rules.js";
import { useLang } from "../../installer/i18n.js";
import { COLORS, SKIN_NAMES, ENEMY_KINDS, OPTIONS, STAGES, clipMatches, defaultOptions, metaPath, pickClip, slotFrames, slotPath, slotsFor } from "../../installer/import-slots.js";
import { makeZip, readEntryTree, readZip, writeFilesToDirectory } from "../../installer/import-files.js";

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");

// ---- a made-up export ----

/** A glTF as JSON text with the animations `[name, seconds]` and the files it refers to. */
function gltf({ animations = [], buffers = [], images = [] } = {}) {
  const accessors = animations.map(([, seconds]) => ({ max: [seconds] }));
  return JSON.stringify({
    asset: { version: "2.0" },
    accessors,
    animations: animations.map(([name], i) => ({ name, samplers: [{ input: i, output: i }] })),
    buffers: buffers.map((uri) => ({ uri })),
    images: images.map((uri) => ({ uri })),
  });
}
const clips = (...names) => names.map((n) => [n, 2]);
const MURLOC_CLIPS = clips(
  "Stand (ID 0 variation 0)", "Stand (ID 0 variation 1)", "Stand (ID 0 variation 3)", "EmoteDance (ID 69 variation 0)",
  "Cower (ID 225 variation 0)", "Death (ID 1 variation 0)", "SpecialUnarmed (ID 118 variation 0)", "Stun (ID 41 variation 0)",
);

/** Files of a model: the glTF, its data and texture, and the extra animation files. */
function model(dir, stem, text, extra = []) {
  const files = { [`${dir}/${stem}.gltf`]: text, [`${dir}/${stem}.bin`]: "", [`${dir}/${stem}_anim0-0.bin`]: "" };
  for (const e of extra) files[`${dir}/${e}`] = "";
  return files;
}
const standard = (stem, animations = MURLOC_CLIPS, image = `${stem}.png`) => gltf({ animations, buffers: [`${stem}.bin`, `${stem}_anim0-0.bin`], images: [image] });

/** A whole folder as `{ path: content }` -> the entries and the reader the plan uses. */
function folder(files) {
  const entries = Object.entries(files).map(([p, content]) => makeEntry(p, content.length));
  const text = new Map(Object.entries(files));
  return { entries, readText: async (e) => text.get(e.path) };
}
const plan = (files, opts = {}) => { const f = folder(files); return planImport(f.entries, { readText: f.readText, ...opts }); };

// ---- names ----

test("a murloc name gives stage and color, the real names of the export included", () => {
  const cases = [
    ["babymurloc_murlocbabyblue", "b", "blue", 0],
    ["babymurloc_murlocbabypink", "b", "pink", 3],
    ["babymurloc_murlocbabywhite", "b", "white", 5],
    ["murloc_sahauginskin", "a", "green", 1],
    ["murloc_sahauginskinblue", "a", "blue", 0],
    ["Murloc_SahauginSkinOrange", "a", "orange", 2],
    // the retail models: the adult names differ from the baby names for skins 3 and 4
    ["babymurloc_murlocbabypurple", "b", "purple", 4],
    ["murloc2_blue", "a", "blue", 0],
    ["murloc2_green", "a", "green", 1],
    ["murloc2_orange", "a", "orange", 2],
    ["murloc2_purple", "a", "purple", 3],
    ["murloc2_darkpurple", "a", "darkpurple", 4],
    ["Murloc2_DarkPurple", "a", "darkpurple", 4],
    ["murloc2_white", "a", "white", 5],
  ];
  for (const [stem, stage, color, skin] of cases) {
    const m = parseMurlocName(stem);
    assert.deepEqual([m.stage, m.color, m.skin], [stage, color, skin], stem);
  }
});

test("a murloc of a color the game does not have is known and ignored with a reason, a baby without color too", () => {
  assert.match(parseMurlocName("murlocgolem").ignore, /Skin not used by the game: “golem”/);
  assert.match(parseMurlocName("babymurloc_murlocbaby").ignore, /without a color/);
  assert.equal(parseMurlocName("boar"), null);
  assert.equal(parseMurlocName("eggcreature01"), null);
});

test("the skins the game does not use are ignored: the other retail skins, gray and black, a name of the other stage", () => {
  for (const stem of ["murloc2_fel", "murloc2_murk", "murloc2_red", "murloc2_yellow", "murloc_sahauginskingray", "murlocblueblack_3987167", "babymurloc_murlocbabygray", "babymurloc_murlocbabyblack"]) {
    const m = parseMurlocName(stem);
    assert.match(m.ignore, /^Skin not used by the game: “\w+” \(the game uses: blue, green, orange, /, stem);
    assert.equal(m.skin, undefined, stem);
  }
  // the names are per stage: "pink" is a baby, "darkpurple" a grown up only
  assert.equal(parseMurlocName("murloc2_pink").ignore.includes("purple, darkpurple, white"), true);
  assert.equal(parseMurlocName("babymurloc_murlocbabydarkpurple").ignore.includes("pink, purple, white"), true);
});

test("the six skins: the baby and the grown up have the same numbers, 3 and 4 under other names", () => {
  assert.equal(SKIN_NAMES.b.length, 6);
  assert.equal(SKIN_NAMES.a.length, 6);
  for (const stage of ["b", "a"]) SKIN_NAMES[stage].forEach((name, skin) => assert.equal(parseMurlocName(stage === "b" ? `babymurloc_murlocbaby${name}` : `murloc2_${name}`).skin, skin, `${stage} ${name}`));
  assert.deepEqual(SKIN_NAMES.b.filter((n, i) => SKIN_NAMES.a[i] !== n), ["pink", "purple"]);
  assert.deepEqual(SKIN_NAMES.a.filter((n, i) => SKIN_NAMES.b[i] !== n), ["purple", "darkpurple"]);
});

test("describeModel still answers like the first importer for its names (and knows more now)", () => {
  assert.deepEqual(describeModel("babymurloc_murlocbabypink.gltf"), { stage: "b", color: "pink", skin: 3 });
  assert.deepEqual(describeModel("murloc_sahauginskin.gltf"), { stage: "a", color: "green", skin: 1 });
  assert.deepEqual(describeModel("murloc_sahauginskinwhite.gltf"), { stage: "a", color: "white", skin: 5 });
  assert.deepEqual(describeModel("eggcreature01.gltf"), { stage: "e", color: null, skin: null });
  assert.equal(describeModel("tophat.gltf"), null);
  assert.equal(describeModel("murlocgolem.gltf"), null);
  assert.equal(describeModel("babymurloc_murlocbabyred.gltf"), null);
  assert.deepEqual(describeModel("murloc2_darkpurple.gltf"), { stage: "a", color: "darkpurple", skin: 4 });
  assert.equal(describeModel("murlocblueblack_3987167.gltf"), null);
  assert.deepEqual([describeModel("boar.gltf").stage, describeModel("boar.gltf").index], ["enemy", 0]);
});

test("an enemy kind comes from the name or the folder, any case", () => {
  assert.deepEqual(parseEnemyName("Boar_Male"), { name: "boar", index: 0 });
  assert.deepEqual(parseEnemyName("direWolf"), { name: "wolf", index: 1 });
  assert.deepEqual(parseEnemyName("kobold"), { name: "kobold", index: 2 });
  assert.deepEqual(parseEnemyName("CRAB"), { name: "crab", index: 3 });
  assert.deepEqual(parseEnemyName("thing", "Spider"), { name: "spider", index: 4 });
  assert.equal(parseEnemyName("stag", "deer"), null);
});

// ---- the tables ----

test("the enemy kinds are the ones of the placeholders, in the same order (crates/gen-assets/src/enemies.rs)", () => {
  const rust = fs.readFileSync(path.join(repo, "crates/gen-assets/src/enemies.rs"), "utf8");
  const names = /pub const NAMES: \[&str; KINDS\] = \[([^\]]*)\]/.exec(rust)[1].split(",").map((s) => s.trim().replace(/"/g, ""));
  assert.deepEqual(ENEMY_KINDS.map((k) => k.name), names);
  // the slots of an enemy are the animations of the placeholders
  assert.deepEqual(STAGES.enemy.slots.map((s) => s.slot), ["idle", "attack", "hurt", "defeat"]);
});

test("the file names of every slot are FAT 8.3 names the card accepts", () => {
  for (const [stage, def] of Object.entries(STAGES)) {
    for (const s of def.slots) {
      for (const skin of [0, 5]) {
        const p = slotPath({ stage, skin, index: 4 }, s.slot);
        assert.match(p, stage === "icon" ? /^icons\/[a-z0-9]{1,8}\.mgi$/ : /^spr\/[a-z0-9]{1,8}\.mgi$/, p);
      }
    }
    const meta = metaPath({ stage, skin: 5 });
    if (meta) assert.match(meta, /^spr\/[a-z0-9]{1,8}\.mgm$/);
  }
  assert.equal(slotPath({ stage: "b", skin: 3 }, "idle"), "spr/b3idle.mgi");
  assert.equal(slotPath({ stage: "e" }, "egg1"), "spr/egg1.mgi");
  assert.equal(slotPath({ stage: "enemy", index: 2 }, "attack"), "spr/e2attack.mgi");
  assert.equal(metaPath({ stage: "a", skin: 1 }), "spr/a1meta.mgm");
  assert.equal(metaPath({ stage: "enemy", index: 1 }), null);
});

test("the options switch on the slots that name them, the colors are the six of the game", () => {
  assert.equal(COLORS.length, 7, "six skins, the grown up of skin 4 is called darkpurple");
  const plain = slotsFor("b", {}).map((s) => s.slot);
  assert.deepEqual(plain, ["idle", "eat", "play", "sad", "sleep", "stun", "hatch"], "the sick slot is not an option of the fight");
  assert.deepEqual(slotsFor("a", {}).map((s) => s.slot), ["idle", "eat", "play", "sad", "sleep", "stun", "evolve"], "only the grown up evolves");
  assert.equal(slotsFor("b", { battle: true }).length, 12);
  assert.equal(slotsFor("a", { battle: true }).length, 12);
  assert.deepEqual(defaultOptions(), { accessories: false, battle: false, compact: false, reverse: {} });
  assert.ok(OPTIONS.every((o) => o.id && o.label));
  // every option a slot names exists
  for (const def of Object.values(STAGES)) for (const s of def.slots) if (s.option) assert.ok(OPTIONS.some((o) => o.id === s.option), s.slot);
});

test("a clip is found by its name and variation, an enemy slot tries alternatives", () => {
  assert.ok(clipMatches("Stand (ID 0 variation 3)", { clip: "Stand", variation: 3 }));
  assert.ok(!clipMatches("Stand (ID 0 variation 3)", { clip: "Stand", variation: 0 }));
  assert.ok(!clipMatches("Standup (ID 9 variation 0)", { clip: "Stand", variation: 0 }));
  const attack = STAGES.enemy.slots.find((s) => s.slot === "attack");
  assert.equal(pickClip([{ name: "Attack1H (ID 17 variation 0)" }], attack).name, "Attack1H (ID 17 variation 0)");
  assert.equal(pickClip([{ name: "Walk (ID 4 variation 0)" }], attack), undefined);
  // the number of pictures: fixed, or the length of the clip times the speed (at least 2)
  assert.equal(slotFrames({ count: 6, fps: 6 }, 9), 6);
  assert.equal(slotFrames({ fps: 6 }, 1.5), 9);
  assert.equal(slotFrames({ fps: 2 }, 0.1), 2);
});

// ---- the glTF ----

test("a glTF is summed up: its animations with their length, its files without embedded data", () => {
  const s = summarizeGltf(JSON.parse(gltf({ animations: [["Stand (ID 0 variation 0)", 3.5]], buffers: ["a.bin", "b.bin"], images: ["t.png"] })));
  assert.deepEqual(s.animations, [{ name: "Stand (ID 0 variation 0)", duration: 3.5 }]);
  assert.deepEqual(s.buffers, ["a.bin", "b.bin"]);
  assert.deepEqual(s.images, ["t.png"]);
  const embedded = summarizeGltf({ buffers: [{ uri: "data:application/octet-stream;base64,AAAA" }], images: [{ bufferView: 0 }] });
  assert.deepEqual([embedded.buffers, embedded.images, embedded.animations], [[], [], []]);
});

// ---- the plan ----

const REAL_SHAPE = {
  ...model("creature/egg", "eggcreature01", standard("eggcreature01", clips("Stand (ID 0 variation 0)", "Despawn (ID 157 variation 0)"))),
  "creature/egg/eggcreature01.png": "",
  ...model("creature/murloc", "babymurloc_murlocbabypink", standard("babymurloc_murlocbabypink", MURLOC_CLIPS, "murlocbabypink.png")),
  "creature/murloc/murlocbabypink.png": "",
  ...model("creature/murloc", "murloc_sahauginskin", standard("murloc_sahauginskin", MURLOC_CLIPS, "sahauginskin.png")),
  "creature/murloc/sahauginskin.png": "",
  ...model("creature/murloc2", "murloc2_darkpurple", standard("murloc2_darkpurple")),
  "creature/murloc2/murloc2_darkpurple.png": "",
  "fonts/frizqt__.ttf": "ttf",
};

test("a folder like the real export becomes one item per model and one for the font, nothing is ignored", async () => {
  const p = await plan(REAL_SHAPE);
  assert.deepEqual(p.items.map((i) => [i.rule, i.label, i.checked]), [
    ["egg", "Egg", true],
    ["murloc", "Baby murloc, pink (color 3)", true],
    ["murloc", "Adult murloc, green (color 1)", true],
    ["murloc", "Adult murloc, dark purple (color 4)", true],
    ["font", "Font (TrueType): frizqt__.ttf", true],
  ]);
  assert.deepEqual(p.ignored, []);
  assert.equal(p.stats.files, Object.keys(REAL_SHAPE).length);
  // the files an item needs: the glTF, its data files and its texture
  const baby = p.items.find((i) => i.label.startsWith("Baby"));
  assert.deepEqual(baby.files.map((f) => f.name).sort(), ["babymurloc_murlocbabypink.bin", "babymurloc_murlocbabypink.gltf", "babymurloc_murlocbabypink_anim0-0.bin", "murlocbabypink.png"]);
});

test("the report speaks the language that is set: German too", async () => {
  useLang("de");
  try {
    const p = await plan({ ...REAL_SHAPE, "sounds/a.ogg": "" });
    assert.deepEqual(p.items.map((i) => i.label), ["Ei", "Baby-Murloc, rosa (Farbe 3)", "Erwachsener Murloc, grün (Farbe 1)", "Erwachsener Murloc, dunkellila (Farbe 4)", "Schrift (TrueType): frizqt__.ttf"]);
    assert.match(p.ignored.find((r) => r.path === "sounds/*.ogg").reason, /^Ton/);
    assert.equal(p.items[1].title, "Murloc (Baby oder Erwachsener, Farbe aus dem Namen)");
    assert.match(parseMurlocName("murloc2_fel").ignore, /Skin wird vom Spiel nicht verwendet: „fel“/);
    assert.ok(OPTIONS.every((o) => /[äöü]|Zubehör|Kampf/.test(o.label)));
  } finally {
    useLang("en");
  }
  // back in English
  assert.equal(OPTIONS[0].label, "Accessories (hat, staff)");
});

test("a change of the language writes the texts of a plan again from its data, without reading the folder again", async () => {
  const egg = (d) => model(d, "eggcreature01", standard("eggcreature01", clips("Stand (ID 0 variation 0)")));
  const files = {
    ...REAL_SHAPE,
    ...egg("creature/egg2"), // a second egg: "same place" note
    ...model("creature/stag", "stag", gltf({ buffers: ["stag.bin"] }), ["stag.png"]), // no rule
    ...model("creature/fel", "murloc2_fel", standard("murloc2_fel")), // a rule that ignores it, with a reason that has numbers in it
    "creature/a/murloc_sahauginskinwhite.gltf": gltf({ animations: MURLOC_CLIPS, buffers: ["gone1.bin", "gone2.bin", "gone3.bin", "gone4.bin"], images: [] }), // data files missing (and more)
    "creature/b/murloc_sahauginskinorange.gltf": "{ nope", // not readable
    "creature/c/murloc2_purple.gltf": gltf({ buffers: [], images: [] }), // no fitting clip
    ...model("creature/m", "murloc_sahauginskinwhite", standard("murloc_sahauginskinwhite", MURLOC_CLIPS, "missing.png")), // a texture is missing: a warning
    "sounds/a.ogg": "", "readme.txt": "", "dump.bin": "", "x.png": "",
  };
  const f = folder(files);
  let reads = 0;
  const p = await planImport(f.entries, { readText: async (e) => { reads += 1; return f.readText(e); } });
  const readsBefore = reads;
  const texts = (q) => ({
    items: q.items.map((i) => [i.id, i.label, i.title, i.note, i.warnings]),
    ignored: q.ignored.map((r) => [r.path, r.count, r.reason]),
  });
  assert.ok(p.items.some((i) => i.note) && p.items.some((i) => i.warnings.length) && p.ignored.length > 6, "the fixture has every kind of text");
  // what the person did meanwhile stays: the ticks, the items themselves
  const first = p.items[0];
  first.checked = !first.checked;
  const ticked = first.checked;
  const english = texts(p);
  useLang("de");
  try {
    p.relabel();
    assert.deepEqual(texts(p), texts(await plan(files)), "as if the folder had been read in German");
    assert.notDeepEqual(texts(p), english);
    assert.equal(reads, readsBefore, "relabel() read no file (the German plan above has a reader of its own)");
  } finally {
    useLang("en");
  }
  assert.equal(p.items[0], first);
  assert.equal(first.checked, ticked);
  p.relabel();
  assert.deepEqual(texts(p), english, "and back to the English texts");
  assert.equal(reads, readsBefore);
});

test("a literal % in a file name is no error: names of a glTF are decoded once, and what is no valid encoding stays as it is", async () => {
  assert.equal(decodeName("a%20b.png"), "a b.png");
  assert.equal(decodeName("50%25.png"), "50%.png");
  assert.equal(decodeName("50%.png"), "50%.png"); // written without encoding: decodeURIComponent throws on it
  assert.equal(decodeName("100%zz"), "100%zz");
  // the key a file is found under when the loader asks for a URL: the last part, decoded once, lowercase
  assert.equal(urlKey("blob:x/Models/50%.PNG?v=1"), "50%.png");
  assert.equal(urlKey("tex/a%20B.png"), "a b.png");
  assert.equal(urlKey("tex/a%2541.png"), "a%41.png");
  assert.equal(urlKey("50%.png"), "50%.png");
  // a name that was decoded already (the missing textures) gets no second decoding: "a%41.png" is not "aA.png"
  assert.equal(plainKey("tex/a%41.png"), "a%41.png");
  assert.equal(plainKey("Tex/50%.PNG"), "50%.png");
  assert.equal(plainKey("a?b.png"), "a?b.png");
  // the plan: a texture called 50%.png is found and the model stays importable (it was "glTF not readable")
  const stem = "murloc_sahauginskinwhite";
  const withImage = (image, extra = {}) => plan({ ...model("creature/m", stem, standard(stem, MURLOC_CLIPS, image)), ...extra });
  const found = await withImage("50%.png", { "creature/m/50%.png": "" });
  assert.equal(found.items.length, 1);
  assert.deepEqual(found.ignored, []);
  assert.deepEqual(found.items[0].missingTextures, []);
  assert.ok(found.items[0].files.some((f) => f.name === "50%.png"));
  // missing: the name once decoded, the warning shows it
  const lost = await withImage("a%2541.png");
  assert.deepEqual(lost.items[0].missingTextures, ["a%41.png"]);
  assert.match(lost.items[0].warnings[0], /a%41\.png/);
  const literal = await withImage("50%.png");
  assert.deepEqual(literal.items[0].missingTextures, ["50%.png"]);
  const queried = await withImage("tex/b%20c.png?v=2");
  assert.deepEqual(queried.items[0].missingTextures, ["tex/b c.png"], "the query of a URI is not part of the name");
});

test("the picked folder's own name is dropped from the paths, loose files stay in the root", () => {
  const file = (rel, name) => ({ name, size: 1, webkitRelativePath: rel });
  const a = entriesFromFiles([file("wow.export/creature/egg/x.gltf", "x.gltf"), file("wow.export/fonts/f.ttf", "f.ttf")]);
  assert.deepEqual(a.map((e) => e.path), ["creature/egg/x.gltf", "fonts/f.ttf"]);
  const b = entriesFromFiles([file("murloc/a.gltf", "a.gltf"), file("murloc/a.bin", "a.bin")]);
  assert.deepEqual(b.map((e) => [e.path, e.dir]), [["a.gltf", ""], ["a.bin", ""]]);
  const c = entriesFromFiles([file("", "a.gltf"), file("", "f.ttf")]);
  assert.deepEqual(c.map((e) => e.path), ["a.gltf", "f.ttf"]);
});

test("what no rule knows is ignored with the reason, files of an ignored model go with it, the rest is grouped", async () => {
  const p = await plan({
    ...REAL_SHAPE,
    ...model("creature/stag", "stag", gltf({ buffers: ["stag.bin"] }), ["stag.png"]),
    "sounds/a.ogg": "", "sounds/b.ogg": "", "sounds/c.mp3": "",
    "interface/icons/x.png": "", "interface/icons/y.png": "",
    "readme.txt": "", "creature/egg/.DS_Store": "", "dump.bin": "",
    "creature/egg/shockwave1.png": "",
  });
  const byPath = Object.fromEntries(p.ignored.map((r) => [r.path, r]));
  assert.equal(byPath["creature/stag/stag.gltf"].count, 4); // stag.gltf, stag.bin, stag_anim0-0.bin, stag.png
  assert.match(byPath["creature/stag/stag.gltf"].reason, /No rule/);
  assert.equal(byPath["sounds/*.ogg"].count, 2);
  assert.match(byPath["sounds/*.ogg"].reason, /Sound/);
  assert.equal(byPath["sounds/*.mp3"].count, 1);
  assert.equal(byPath["interface/icons/*.png"].count, 2);
  assert.match(byPath["interface/icons/*.png"].reason, /Texture/);
  assert.match(byPath["*.txt"].reason, /Text file/);
  assert.match(byPath["*.bin"].reason, /Model data/);
  assert.equal(byPath["creature/egg/*.png"].count, 1); // the texture nobody uses
  assert.ok(!Object.keys(byPath).some((k) => k.includes("DS_Store")), "system files are dropped without a line");
  assert.equal(p.items.length, 5);
});

test("a model with a problem is ignored with the reason, the others go on", async () => {
  const p = await plan({
    ...REAL_SHAPE,
    // data file missing
    "creature/a/murloc_sahauginskinwhite.gltf": gltf({ animations: MURLOC_CLIPS, buffers: ["gone.bin"], images: [] }),
    // not json
    "creature/b/murloc_sahauginskinorange.gltf": "{ nope",
    // no animation
    "creature/c/murloc2_purple.gltf": gltf({ buffers: [], images: [] }),
    // a clip, but none the stage uses
    "creature/d/murloc_sahauginskinblue.gltf": gltf({ animations: clips("Walk (ID 4 variation 0)"), buffers: [], images: [] }),
  });
  assert.equal(p.items.length, 5);
  const reasons = Object.fromEntries(p.ignored.map((r) => [r.path, r.reason]));
  assert.match(reasons["creature/a/murloc_sahauginskinwhite.gltf"], /File missing: gone\.bin/);
  assert.match(reasons["creature/b/murloc_sahauginskinorange.gltf"], /not readable/);
  assert.match(reasons["creature/c/murloc2_purple.gltf"], /no fitting clip/);
  assert.match(reasons["creature/d/murloc_sahauginskinblue.gltf"], /no fitting clip/);
});

test("a missing texture is a warning, the model stays importable and the texture is named", async () => {
  const p = await plan({
    ...model("creature/m", "murloc_sahauginskinwhite", standard("murloc_sahauginskinwhite", MURLOC_CLIPS, "sahauginskinwhite.png")),
  });
  assert.equal(p.items.length, 1);
  assert.equal(p.items[0].checked, true);
  assert.match(p.items[0].warnings[0], /Texture missing.*sahauginskinwhite\.png/);
  assert.deepEqual(p.items[0].missingTextures, ["sahauginskinwhite.png"]);
});

test("a name in another case or another place goes through the same rule", async () => {
  const p = await plan({
    ...model("Creature/Murloc2", "Murloc2_DarkPurple", standard("Murloc2_DarkPurple")),
    "Creature/Murloc2/Murloc2_DarkPurple.png": "",
    ...model("creature/Wolf", "WOLF", standard("WOLF", clips("Stand (ID 0 variation 0)", "Death (ID 1 variation 0)"))),
    "creature/Wolf/WOLF.png": "",
  });
  assert.deepEqual(p.items.map((i) => [i.rule, i.params.model.stage, i.params.model.skin ?? i.params.model.index]).sort(), [["enemy", "enemy", 1], ["murloc", "a", 4]]);
  assert.deepEqual(p.ignored, []);
});

test("only one of a group can be ticked: two eggs, two fonts, two models of one color", async () => {
  const egg = (d) => model(d, "eggcreature01", standard("eggcreature01", clips("Stand (ID 0 variation 0)")));
  const p = await plan({
    ...egg("creature/egg"), ...egg("creature/egg2"),
    "fonts/arialn.ttf": "x", "fonts/frizqt__.ttf": "y", "fonts/morpheus.ttf": "z",
    ...model("a", "murloc_sahauginskin", standard("murloc_sahauginskin")),
    ...model("b", "murloc_sahauginskingreen", standard("murloc_sahauginskingreen")),
  });
  const ticked = p.items.filter((i) => i.checked).map((i) => i.entry.path).sort();
  assert.deepEqual(ticked, ["a/murloc_sahauginskin.gltf", "creature/egg/eggcreature01.gltf", "fonts/frizqt__.ttf"]);
  const off = p.items.filter((i) => !i.checked);
  assert.equal(off.length, 4);
  assert.ok(off.every((i) => /Same place/.test(i.note)));
});

test("an enemy is found by the name of the model or of its folder and gets the slot of its kind", async () => {
  const anim = clips("Stand (ID 0 variation 0)", "AttackUnarmed (ID 16 variation 0)", "CombatWound (ID 9 variation 0)", "Death (ID 1 variation 0)");
  const p = await plan({
    ...model("creature/boar", "boar", standard("boar", anim)),
    ...model("creature/spider", "arachnid", standard("arachnid", anim)),
    ...model("creature/wolf", "dog", standard("dog", anim)),
  });
  assert.deepEqual(p.items.map((i) => i.params.model.index).sort(), [0, 1, 4]);
  const e = estimateItem(p.items.find((i) => i.params.model.index === 0), defaultOptions());
  assert.deepEqual(e.slots.map((s) => s.path), ["spr/e0idle.mgi", "spr/e0attack.mgi", "spr/e0hurt.mgi", "spr/e0defeat.mgi"]);
  assert.equal(e.frames, 4 + 4 + 3 + 4);
});

test("the estimate counts the pictures the slots will make, the options add slots, the sums follow the ticks", async () => {
  const p = await plan(REAL_SHAPE);
  const baby = p.items.find((i) => i.label.startsWith("Baby"));
  const e = estimateItem(baby, { battle: false });
  // 2 s clips: idle 12, eat 12, play 20, sad 8, sleep 4 (fixed), hatch 12 (fixed); the clips of the fight are not there
  assert.deepEqual(e.slots.map((s) => [s.slot, s.frames]), [["idle", 12], ["eat", 12], ["play", 20], ["sad", 8], ["sleep", 4], ["stun", 4], ["hatch", 12]]);
  assert.equal(e.files, 8);
  assert.ok(e.bytes > 0);
  const withBattle = estimateItem(baby, { battle: true });
  // (the clips of the made-up model lack the attack, the wound and the spell)
  assert.deepEqual(withBattle.missing, ["attack", "hurt", "cast"]);
  assert.equal(estimateItem(p.items.find((i) => i.rule === "font")).files, 4);
  const all = totals(p.items, defaultOptions());
  assert.equal(all.items, 5);
  for (const i of p.items) i.checked = false;
  assert.deepEqual(totals(p.items), { items: 0, files: 0, bytes: 0, frames: 0, convertSeconds: 0, copySeconds: 0 });
});

// ---- the dueling flag (the picture of the fight button) ----

/** The files of a made-up dueling flag: two materials on meshes (the pole and the banner), two particle materials on none. */
function flagFolder(dir = "world/generic/passivedoodads/duelingflag", stem = "duelingflag") {
  const names = ["bm_troll_supports01", "flag12", "partrock", "dust2b"];
  const text = JSON.stringify({
    asset: { version: "2.0" },
    accessors: [{ max: [0.167] }],
    animations: [["Spawn (ID 145 variation 0)"], ["Stand (ID 0 variation 0)"], ["Despawn (ID 157 variation 0)"]].map(([name]) => ({ name, samplers: [{ input: 0, output: 0 }] })),
    buffers: [{ uri: `${stem}.bin` }, { uri: `${stem}_anim0-0.bin` }],
    images: names.map((n) => ({ uri: `${n}.png` })),
    textures: names.map((_, i) => ({ source: i })),
    materials: names.map((name, i) => ({ name, pbrMetallicRoughness: { baseColorTexture: { index: i } } })),
    meshes: [{ primitives: [{ material: 1 }] }, { primitives: [{ material: 0 }] }],
  });
  const files = { [`${dir}/${stem}.gltf`]: text, [`${dir}/${stem}.bin`]: "", [`${dir}/${stem}_anim0-0.bin`]: "" };
  for (const n of names) files[`${dir}/${n}.png`] = "x";
  return files;
}

test("the dueling flag is the fight icon: one item, icons/afight.mgi, one still picture", async () => {
  const p = await plan({ ...flagFolder(), ...REAL_SHAPE });
  const flag = p.items.find((i) => i.rule === "fightflag");
  assert.equal(flag.label, "Fight icon: dueling flag (icons/afight.mgi)");
  assert.equal(flag.checked, true);
  assert.deepEqual(flag.params.model, { stage: "icon", color: null, skin: null });
  const e = estimateItem(flag, defaultOptions());
  assert.deepEqual(e.slots.map((s) => [s.slot, s.clip, s.frames, s.path]), [["afight", "Stand (ID 0 variation 0)", 1, "icons/afight.mgi"]]);
  assert.equal(e.files, 1);
  // the picture does not need the particle textures: they stay in the list of the ignored files
  assert.deepEqual(flag.files.map((f) => f.name).sort(), ["bm_troll_supports01.png", "duelingflag.bin", "duelingflag.gltf", "duelingflag_anim0-0.bin", "flag12.png"]);
  const rest = p.ignored.find((r) => r.path === "world/generic/passivedoodads/duelingflag/*.png");
  assert.equal(rest.count, 2);
  assert.match(rest.reason, /Texture/);
  assert.equal(p.ignored.length, 1);
  // after the creatures, before the font
  assert.deepEqual(p.items.map((i) => i.rule), ["egg", "murloc", "murloc", "murloc", "fightflag", "font"]);
});

test("the flag is found by the name of its folder too, any case; other flags and doodads are not it", async () => {
  const p = await plan({ ...flagFolder("World/Generic/PassiveDoodads/DuelingFlag", "flagmodel") });
  assert.deepEqual(p.items.map((i) => i.rule), ["fightflag"]);
  const q = await plan({ ...flagFolder("world/generic/passivedoodads/banner", "banner") });
  assert.equal(q.items.length, 0);
  assert.match(q.ignored.find((r) => r.path.endsWith("banner.gltf")).reason, /No rule/);
});

test("a flag without a Stand clip is ignored with the reason, a missing texture of the flag is a warning", async () => {
  const files = flagFolder();
  const key = "world/generic/passivedoodads/duelingflag/duelingflag.gltf";
  const noStand = JSON.parse(files[key]);
  noStand.animations = noStand.animations.filter((a) => !a.name.startsWith("Stand"));
  const p = await plan({ ...files, [key]: JSON.stringify(noStand) });
  assert.equal(p.items.length, 0);
  assert.match(p.ignored.find((r) => r.path.endsWith("duelingflag.gltf")).reason, /Fight icon.*no fitting clip.*Stand/);
  const lacking = { ...files };
  delete lacking["world/generic/passivedoodads/duelingflag/flag12.png"];
  const w = await plan(lacking);
  assert.match(w.items[0].warnings[0], /Texture missing.*flag12\.png/);
});

test("the flag is named in German too, and an unused texture is only left out by a rule that says so", async () => {
  useLang("de");
  try {
    const p = await plan(flagFolder());
    assert.equal(p.items[0].label, "Kampf-Symbol: Duellflagge (icons/afight.mgi)");
    assert.match(p.items[0].title, /Duellflagge/);
  } finally {
    useLang("en");
  }
  const s = summarizeGltf(JSON.parse(flagFolder()["world/generic/passivedoodads/duelingflag/duelingflag.gltf"]));
  assert.deepEqual(s.unusedImages.sort(), ["dust2b.png", "partrock.png"]);
  // the egg keeps the textures it names, used or not (as before)
  const egg = await plan(flagFolder("creature/egg", "eggcreature01"));
  assert.deepEqual(egg.items.map((i) => i.rule), ["egg"]);
  assert.deepEqual(egg.ignored, []);
});

test("a new kind of export is added with a rule alone (icons as the example of the comment in import-rules.js)", async () => {
  const icon = {
    id: "icon", kind: "icon", ext: [".png"], handler: "icon", title: "Symbol",
    match: (e) => (e.dir.includes("icons") ? { label: `Symbol ${e.stem}`, group: `icon-${e.stem}`, params: { name: e.stem } } : null),
  };
  const files = { "interface/icons/heart.png": "", "interface/icons/skull.png": "", "creature/egg/tex.png": "" };
  const f = folder(files);
  const p = await planImport(f.entries, { readText: f.readText, rules: [icon, ...RULES] });
  assert.deepEqual(p.items.map((i) => [i.rule, i.label]), [["icon", "Symbol heart"], ["icon", "Symbol skull"]]);
  assert.deepEqual(p.ignored.map((r) => r.path), ["creature/egg/*.png"]);
  // and without the rule they are only ignored
  const without = await planImport(f.entries, { readText: f.readText });
  assert.equal(without.items.length, 0);
});

test("a big folder is planned fast and only the glTF of the recognised models are read", async () => {
  const files = {};
  for (let i = 0; i < 400; i++) {
    files[`creature/c${i}/c${i}.gltf`] = "{}";
    for (let k = 0; k < 40; k++) files[`creature/c${i}/c${i}_anim${k}-0.bin`] = "";
  }
  Object.assign(files, model("creature/murloc", "murloc_sahauginskin", standard("murloc_sahauginskin")));
  const f = folder(files);
  let reads = 0;
  const t0 = performance.now();
  const p = await planImport(f.entries, { readText: async (e) => { reads += 1; return f.readText(e); } });
  const ms = performance.now() - t0;
  assert.equal(reads, 1);
  assert.equal(p.items.length, 1);
  assert.equal(p.ignored.length, 400); // each ignored model with its 40 files, no row per file
  assert.ok(p.ignored.every((r) => r.count === 41));
  assert.ok(ms < 2000, `${ms} ms`);
});

// ---- ZIP and folders ----

test("the ZIP file holds the files stored with the right CRC and reads back", () => {
  const files = new Map([
    ["spr/b0idle.mgi", Uint8Array.from({ length: 5000 }, (_, i) => (i * 7) & 255)],
    ["spr/b0meta.mgm", new TextEncoder().encode("MGM1\nmouth 1 2\n")],
    ["font/f16.mgf", new Uint8Array(0)],
  ]);
  const zip = makeZip(files, new Date(2026, 10, 30, 12, 0, 0));
  assert.deepEqual([...zip.subarray(0, 4)], [0x50, 0x4b, 0x03, 0x04]);
  const back = readZip(zip);
  assert.deepEqual([...back.keys()], [...files.keys()]);
  for (const [p, b] of files) assert.deepEqual(back.get(p), b);
  // a flipped byte in the data is caught by the CRC
  zip[50] ^= 0xff;
  assert.throws(() => readZip(zip));
});

test("a dropped folder is read to the end, a file after the other, and gets the path of the dropped folder", async () => {
  const file = (name) => ({ isFile: true, isDirectory: false, name, file: (ok) => ok({ name, size: 1 }) });
  // a folder gives its children in batches and an empty one at the end
  const dir = (name, kids, batch = 2) => ({
    isFile: false, isDirectory: true, name,
    createReader() {
      let at = 0;
      return { readEntries: (ok) => { const out = kids.slice(at, at + batch); at += batch; ok(out); } };
    },
  });
  const tree = dir("wow.export", [dir("creature", [dir("egg", [file("a.gltf"), file("a.bin"), file("a.png")]), file("x.txt")]), dir("fonts", [file("f.ttf")]), dir("empty", [])]);
  const found = await readEntryTree(tree);
  assert.deepEqual(found.map((f) => f.path), ["wow.export/creature/egg/a.gltf", "wow.export/creature/egg/a.bin", "wow.export/creature/egg/a.png", "wow.export/creature/x.txt", "wow.export/fonts/f.ttf"]);
});

test("files are written below a directory handle, folders made as needed", async () => {
  const tree = {};
  const handle = (node) => ({
    async getDirectoryHandle(name, { create }) { if (!node[name] && create) node[name] = {}; return handle(node[name]); },
    async getFileHandle(name, { create }) {
      if (!node[name] && create) node[name] = null;
      return { async createWritable() { return { async write(b) { node[name] = b; }, async close() {} }; } };
    },
  });
  const n = await writeFilesToDirectory(handle(tree), new Map([["spr/b0idle.mgi", Uint8Array.of(1, 2)], ["font/f16.mgf", Uint8Array.of(3)], ["spr/b0meta.mgm", Uint8Array.of(4)]]));
  assert.equal(n, 3);
  assert.deepEqual(Object.keys(tree).sort(), ["font", "spr"]);
  assert.deepEqual(tree.spr["b0idle.mgi"], Uint8Array.of(1, 2));
  assert.deepEqual(Object.keys(tree.spr).sort(), ["b0idle.mgi", "b0meta.mgm"]);
});
