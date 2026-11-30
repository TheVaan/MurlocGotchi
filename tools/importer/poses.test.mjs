// Tests of the poses the importer writes (sick = slot stun, evolve), the options time compression
// and reverse, and of what it measures for the meta file the game reads (head, feet, shield, slots).
// Plain JS, no browser, no game files: the pictures are made up here. Run: `node --test tools/importer/`
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { useLang, tIn } from "../../installer/i18n.js";
import { OPTIONS, STAGES, defaultOptions, pickClip, reversibleSlots, sampleAt, slotFrames, slotPath, slotsFor, speedOf, tuned } from "../../installer/import-slots.js";
import { TEXTS } from "../../installer/text-import.js";
import { META_SLOTS, alphaBox, boxRect, creatureMeta, feetFromPictures, headFromTopRows, headTopNear, lyingHeadFromPicture, meanPoint, metaSlots, shieldFromBody } from "../../installer/import-measure.js";

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const slot = (stage, name) => STAGES[stage].slots.find((s) => s.slot === name);

// ---- the slot tables ----

test("stun is made for every baby and grown up (not only with the fight), evolve only for the grown up", () => {
  for (const st of ["b", "a"]) {
    const stun = slot(st, "stun");
    assert.ok(stun && !stun.option, `${st}: stun without an option`);
    assert.equal(stun.kind, "loop", "the last picture leads into the first");
    assert.ok(stun.apart, "its bowed pose does not make the standing pictures smaller");
    assert.ok(slotsFor(st, {}).some((s) => s.slot === "stun"));
  }
  assert.ok(slot("a", "evolve") && !slot("a", "evolve").option);
  assert.equal(slot("b", "evolve"), undefined, "a baby plays in its new form: no evolve");
  // the clips of the real export: stun is the Stun clip; evolve the dance, and the others when the model has no dance
  const real = (...names) => names.map((name) => ({ name, duration: 2 }));
  assert.equal(pickClip(real("Stand (ID 0 variation 0)", "Stun (ID 14 variation 0)"), slot("a", "stun")).name, "Stun (ID 14 variation 0)");
  assert.equal(pickClip(real("EmoteDance (ID 69 variation 0)", "SpecialUnarmed (ID 118 variation 0)"), slot("a", "evolve")).name, "EmoteDance (ID 69 variation 0)");
  assert.equal(pickClip(real("SpecialUnarmed (ID 118 variation 0)"), slot("a", "evolve")).name, "SpecialUnarmed (ID 118 variation 0)", "the leap, when there is no dance");
  assert.equal(pickClip(real("Stand (ID 0 variation 0)"), slot("a", "evolve")), undefined, "no clip: no slot, the game takes play");
  // a baby without a Stun clip takes the cower
  assert.equal(pickClip(real("Cower (ID 225 variation 0)"), slot("b", "stun")).name, "Cower (ID 225 variation 0)");
});

test("the evolve pose runs at most 2.4 s, also compressed; the file names have at most 8 characters", () => {
  for (const options of [{}, { compact: true }]) {
    const evolve = slotsFor("a", options).find((s) => s.slot === "evolve");
    assert.ok(evolve.count >= 8 || options.compact, "8 to 12 pictures");
    assert.ok(evolve.count / evolve.fps <= 2.4, `${JSON.stringify(options)}: ${evolve.count / evolve.fps} s`);
    assert.ok(evolve.fps >= 3 && evolve.fps <= 8);
  }
  assert.equal(slotPath({ stage: "a", skin: 4 }, "evolve"), "spr/a4evolve.mgi");
  assert.equal("a4evolve".length, 8);
});

test("every row of a stage with a compact preset has fewer or equal pictures in the same time or less", () => {
  for (const st of ["b", "a"]) {
    for (const s of STAGES[st].slots.filter((r) => r.compact)) {
      const clipSeconds = 1.33; // the longest Stand of the models is a 1.33 s loop; the others are shorter or longer, the number of pictures is what counts
      const normal = s.count ?? Math.round(clipSeconds * s.fps);
      assert.ok(s.compact.count <= Math.max(normal, 6), `${st} ${s.slot}: compact ${s.compact.count} pictures`);
      assert.ok(s.compact.count >= 3 && s.compact.fps >= 3 && s.compact.fps <= 10, `${st} ${s.slot}`);
    }
  }
});

// ---- the options time compression and reverse ----

test("the options: compact is a checkbox, reverse is a set of slot names, both off by default", () => {
  assert.ok(OPTIONS.some((o) => o.id === "compact"));
  assert.deepEqual(defaultOptions().reverse, {});
  assert.equal(defaultOptions().compact, false);
  assert.ok(reversibleSlots().includes("stun") && reversibleSlots().includes("evolve"));
  assert.ok(!reversibleSlots().includes("defend"), "a still picture has no direction");
  assert.ok(!reversibleSlots().includes("sleep"), "the lying slot is one moment of the clip");
  for (const lang of ["en", "de"]) {
    for (const key of ["opt_compact", "opt_reverse_h", "opt_reverse_p", "note_seconds", "note_speed", "note_compacted", "note_reversed", "warn_evolve_long", "th_note"]) {
      assert.ok(TEXTS[lang][key], `${lang}: ${key}`);
    }
  }
  useLang("en");
  assert.match(OPTIONS.find((o) => o.id === "compact").label, /compression/i);
});

test("compact swaps in the count and the fps of the row, a plain slot becomes a loop over the whole clip", () => {
  const idle = slot("b", "idle");
  assert.equal(idle.kind, undefined);
  const c = tuned(idle, { compact: true });
  assert.deepEqual([c.count, c.fps, c.kind, c.compacted], [5, 4, "loop", true]);
  // without the option nothing changes, a row without a preset stays as it is
  assert.equal(tuned(idle, {}), idle);
  assert.equal(tuned(slot("b", "sleep"), { compact: true }), slot("b", "sleep"));
  // a row that is a sweep stays a sweep (a one-shot clip: the last picture is its end)
  assert.equal(tuned(slot("a", "evolve"), { compact: true }).kind, "sweep");
  assert.equal(slotFrames(c, 1.33), 5, "the count of the row, not the duration times fps");
  // the whole list with the option: fewer pictures in total
  const all = (o) => slotsFor("b", o).reduce((n, s) => n + (s.count ?? Math.round(1.33 * s.fps)), 0);
  assert.ok(all({ compact: true }) < all({}), `${all({ compact: true })} < ${all({})}`);
});

test("reverse turns the order of the pictures, a still picture and the others are not touched", () => {
  const s = { slot: "x", kind: "sweep", count: 5, fps: 5 };
  const T = 2;
  const forward = [0, 1, 2, 3, 4].map((i) => sampleAt(s, i, T).t);
  const back = [0, 1, 2, 3, 4].map((i) => sampleAt({ ...s, reverse: true }, i, T).t);
  assert.deepEqual(back, [...forward].reverse());
  // by the option: only the named slot, and a second time round turns it again
  const row = tuned(slot("b", "play"), { reverse: { play: true } });
  assert.equal(row.reverse, true);
  assert.equal(tuned(slot("b", "idle"), { reverse: { play: true } }).reverse, undefined);
  assert.equal(tuned({ ...slot("b", "play"), reverse: true }, { reverse: { play: true } }).reverse, false);
  assert.equal(tuned(slot("b", "defend"), { reverse: { defend: true } }).reverse, undefined, "a still picture");
  assert.equal(slotsFor("b", { reverse: { stun: true } }).find((r) => r.slot === "stun").reverse, true);
  const still = { slot: "d", kind: "still", at: 0.2, count: 1, fps: 0 };
  assert.equal(sampleAt({ ...still, reverse: true }, 0, 1).t, 0.2);
});

test("the times of the pictures: the plain slot, the sweep to the end of the clip, the loop without its end", () => {
  // plain: one picture every 1 / fps
  assert.deepEqual([0, 1, 2].map((i) => sampleAt({ count: 3, fps: 4 }, i, 1).t), [0, 0.25, 0.5]);
  // sweep: the last picture is the end of the clip (a hair before it, so the mixer does not wrap)
  const sweep = [0, 1, 2, 3].map((i) => sampleAt({ kind: "sweep", count: 4, fps: 4 }, i, 3.9).t);
  assert.equal(sweep[0], 0);
  assert.ok(Math.abs(sweep[3] - 3.89) < 1e-9);
  // loop: T * i / count, the end is the start again
  assert.deepEqual([0, 1, 2, 3].map((i) => sampleAt({ kind: "loop", count: 4, fps: 4 }, i, 2).t), [0, 0.5, 1, 1.5]);
  // lying: the end of the clip with a breathing scale; grow: small to full size; wobble: a tilt
  assert.ok(Math.abs(sampleAt({ kind: "lying", count: 4, fps: 2 }, 2, 3.87).k - 1.03) < 1e-12);
  assert.ok(sampleAt({ kind: "grow", count: 12, fps: 8 }, 0, 1).k < 0.2 && Math.abs(sampleAt({ kind: "grow", count: 12, fps: 8 }, 11, 1).k - 1) < 1e-12);
  assert.ok(sampleAt({ kind: "wobble", count: 6, fps: 6 }, 1, 1).tilt > 0);
});

test("the speed of the time compression: the clip over the time its pictures take", () => {
  // the example of the plan: the death, 3.9 s, in 10 pictures at 5 per second, is 2 s
  assert.ok(Math.abs(speedOf({ kind: "sweep", count: 10, fps: 5 }, 3.9) - 1.95) < 1e-12);
  assert.equal(speedOf({ count: 8, fps: 8 }, 1), 1, "a plain slot plays at the speed of the model");
  assert.equal(speedOf({ kind: "still", count: 1, fps: 0 }, 1), 1);
  // the stun slot: a 2 s clip in a 1 s loop
  assert.equal(speedOf(slot("a", "stun"), 2), 2);
});

// ---- what is measured ----

/** A picture of `frames` frames, size x size, with the pixels `paint(frame, x, y)` solid (alpha 255). */
function picture(size, frames, paint) {
  const rgba = new Uint8Array(size * size * 4 * frames);
  for (let f = 0; f < frames; f++) {
    for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) if (paint(f, x, y)) rgba[f * size * size * 4 + (y * size + x) * 4 + 3] = 255;
  }
  return rgba;
}
const S = 240;

test("the head: from the bone straight up to the top of the figure, a crest beside the head does not count", () => {
  // a body 40..100 wide, 80..220 tall, a head 90..130, 50..90 with a crest on it up to row 30 (x 100..110); a spike far away to row 5
  const pic = picture(S, 1, (_, x, y) => (x >= 40 && x < 100 && y >= 80 && y < 220) || (x >= 90 && x < 130 && y >= 50 && y < 90) || (x >= 100 && x < 110 && y >= 30 && y < 50) || (x >= 200 && x < 204 && y >= 5 && y < 60));
  // the bone is in the middle of the head
  assert.deepEqual(headTopNear(pic, 0, S, 110, 70), { x: 110, y: 30 });
  // a bone at the side of the head finds the head, not the crest (its window of +-10 px does not reach the crest at x 100..110 from x 125)
  assert.deepEqual(headTopNear(pic, 0, S, 125, 70), { x: 125, y: 50 });
  // the bone in an empty place near the figure: the nearest solid row is the start
  assert.deepEqual(headTopNear(pic, 0, S, 110, 95), { x: 110, y: 30 });
  // nothing near, or outside the picture: no point (so no line)
  assert.equal(headTopNear(pic, 0, S, 170, 150), null);
  assert.equal(headTopNear(pic, 0, S, -3, 70), null);
  // without a bone: the highest row, the middle of its top 8 rows
  assert.deepEqual(headFromTopRows(pic, 0, S), { x: 202, y: 5 });
  assert.equal(headFromTopRows(picture(S, 1, () => false), 0, S), null);
});

test("the lying head without a bone is the end of the figure that is farther from the feet", () => {
  // a body lying from x 30 to 200, feet in the middle at 120: the right end is the farther one (80 against 90? no: the left is 90 away)
  const pic = picture(S, 1, (_, x, y) => x >= 30 && x < 200 && y >= 150 && y < 200);
  const p = lyingHeadFromPicture(pic, 0, S, 120);
  assert.equal(p.x, 38, "the left end is 90 from the feet, the right one 80: the left one, 8 inside");
  assert.equal(p.y, 150);
  const right = lyingHeadFromPicture(picture(S, 1, (_, x, y) => x >= 60 && x < 230 && y >= 150 && y < 200), 0, S, 120);
  assert.equal(right.x, 221);
});

test("the feet: the middle of the lowest rows, averaged over the frames", () => {
  // two feet at x 80..90 and 130..140, bottom row 219; a taller body above
  const pic = picture(S, 2, (f, x, y) => (y >= 212 && y < 220 && ((x >= 80 && x < 90) || (x >= 130 && x < 140))) || (x >= 85 && x < 135 && y >= 100 && y < 212));
  assert.equal(feetFromPictures(pic, 2, S), 110);
  assert.equal(feetFromPictures(picture(S, 1, () => false), 1, S), null);
});

test("the mean of the points of the frames needs at least half of them", () => {
  assert.deepEqual(meanPoint([{ x: 10, y: 20 }, { x: 12, y: 22 }, null]), { x: 11, y: 21 });
  assert.equal(meanPoint([{ x: 1, y: 1 }, null, null, null]), null);
  assert.equal(meanPoint([]), null);
});

test("the shield sits in front of the body on the side of the enemy, at least 48 x 60, inside the picture", () => {
  // the body box of the real baby pink: x 64 y 46 w 127 h 176
  assert.deepEqual(shieldFromBody({ x: 64, y: 46, w: 127, h: 176 }), { x: 132, y: 99, w: 79, h: 106 });
  // a small creature: the least size; a box at the edge is moved into the picture
  const small = shieldFromBody({ x: 150, y: 100, w: 80, h: 90 });
  assert.deepEqual([small.w, small.h], [48, 60]);
  assert.ok(small.x + small.w <= 240 && small.y + small.h <= 240 && small.x >= 0 && small.y >= 0);
  const huge = shieldFromBody({ x: 0, y: 0, w: 240, h: 240 });
  assert.ok(huge.x + huge.w <= 240 && huge.y + huge.h <= 240);
});

test("the meta file has the lines the game reads, numbers in the picture, nothing for what is not measured", () => {
  const body = { x: 64, y: 46, w: 127, h: 176 };
  const full = creatureMeta({
    mouth: { x: 176, y: 134 }, body, anim: { x: 2, y: 2, w: 236, h: 224 }, feet: { x: 129, y: 220 }, head: { x: 160, y: 71 },
    headSleep: { x: 153, y: 121 }, headSick: { x: 156, y: 97 }, shield: shieldFromBody(body), slots: ["idle", "eat", "hatch", "stun", "evolve", "sleep"],
  });
  assert.equal(full, "MGM1\nmouth 176 134\nbody 64 46 127 176\nanim 2 2 236 224\nfeet 129 220\nhead 160 71\nhead.sleep 153 121\nhead.sick 156 97\nshield 132 99 79 106\nslots idle eat sleep stun evolve\n");
  // the old three lines stay as they were; a thing that is not measured has no line; numbers out of range have none
  const less = creatureMeta({ mouth: { x: null, y: null }, body, anim: body, feet: { x: 120, y: 220 }, head: null, headSleep: null, headSick: { x: 300, y: 5 }, slots: [] });
  assert.equal(less, "MGM1\nbody 64 46 127 176\nanim 64 46 127 176\nfeet 120 220\n");
  assert.equal(boxRect({ x0: 0, y0: 0, x1: 240, y1: 240 }, 6, S).w, 240);
  assert.deepEqual(boxRect({ x0: 68, y0: 50, x1: 187, y1: 218 }, 4, S), body);
});

test("the slots line is what was written, in the game's order, without hatch and the egg", () => {
  assert.deepEqual(metaSlots(["hatch", "stun", "idle", "egg", "defeat", "evolve"]), ["idle", "stun", "evolve", "defeat"]);
  assert.deepEqual(metaSlots([]), []);
  // what the real tables write for a grown up with the fight and for a baby without it
  const names = (st, o) => slotsFor(st, o).map((s) => s.slot);
  assert.deepEqual(metaSlots(names("a", { battle: true })), ["idle", "eat", "play", "sleep", "sad", "stun", "evolve", "attack", "hurt", "defend", "cast", "defeat"]);
  assert.deepEqual(metaSlots(names("b", {})), ["idle", "eat", "play", "sleep", "sad", "stun"]);
});

test("the list of slots of the importer is the one of the game (crates/ui/src/creature_meta.rs)", () => {
  const rust = fs.readFileSync(path.join(repo, "crates/ui/src/creature_meta.rs"), "utf8");
  const list = rust.match(/pub const SLOTS: \[&str; \d+\] = \[([^\]]*)\]/);
  assert.ok(list, "the SLOTS constant");
  const game = [...list[1].matchAll(/"(\w+)"/g)].map((m) => m[1]);
  assert.deepEqual(META_SLOTS, game);
});

test("the report text of a slot: both languages have the texts and the same placeholders", () => {
  for (const key of ["note_seconds", "note_speed", "warn_evolve_long"]) {
    const en = tIn("en", key, { n: 1, factor: 2, seconds: 3 });
    const de = tIn("de", key, { n: 1, factor: 2, seconds: 3 });
    assert.ok(en && de && !/\{\w+\}/.test(en) && !/\{\w+\}/.test(de), key);
  }
});

test("a box around visible pixels over all the frames", () => {
  const pic = picture(S, 2, (f, x, y) => (f === 0 && x === 10 && y === 20) || (f === 1 && x === 50 && y === 60));
  assert.deepEqual(alphaBox(pic, 2, S), { x0: 10, y0: 20, x1: 51, y1: 61 });
  assert.equal(alphaBox(picture(S, 1, () => false), 1, S), null);
});
