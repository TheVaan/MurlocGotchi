// The slot tables of the importer: which pictures of the game a model fills, from which animation
// of the model, how many pictures at which speed. Pure data and small helpers, no DOM and no
// three.js, so node can load it (tools/importer/rules.test.mjs) and the rules (import-rules.js)
// can predict what a model will make before anything is rendered.
//
// HOW TO EXTEND (new slots, new options)
// - A new picture for a creature: add a row to the `slots` of its stage in `STAGES`.
// - A new option (a checkbox on the page, for example "time compressed" or "reverse"): add a row
//   to `OPTIONS`, give the slots it switches on `option: "<id>"`, and read the option where the
//   pictures are made (`pose` in importer.js). The page builds its checkboxes from `OPTIONS`.
// - A new kind of model (a new stage): add a row to `STAGES`, a rule to `RULES` in import-rules.js.
// - Texts the page shows (option labels, reasons, notes) are keys in text-import.js, in English and German (i18n.js).
import { t } from "./i18n.js";
import "./text-import.js";

/**
 * The six skins of the game (`SKIN_COUNT` in crates/core), the same number for the baby and the
 * grown up (the file `spr/b3idle.mgi` is the pink baby, `spr/a3idle.mgi` its grown up). The index
 * in the list is the skin number; the names are the ones of the retail models (`babymurloc_murlocbaby<color>`,
 * `murloc2_<color>`). The grown up of the pink baby is the game's "purple" one, the grown up of the
 * purple baby its "darkpurple"; that is why the lists differ. A skin of a model that is in neither
 * list (`fel`, `murk`, `red`, `yellow`, ...) is not used by the game. The firmware hatches only
 * colors that are on the card, and draws another one when a stage lacks a color.
 */
export const SKIN_NAMES = {
  b: ["blue", "green", "orange", "pink", "purple", "white"],
  a: ["blue", "green", "orange", "purple", "darkpurple", "white"],
};

/** Every color name of `SKIN_NAMES` once (the page names a color by it, see `color_<name>` in text-import.js). */
export const COLORS = [...new Set([...SKIN_NAMES.b, ...SKIN_NAMES.a])];

/**
 * The sizes of a picture: `size` is the width and height in pixels, `feetRow` the row the feet
 * stand on, `pad` free space around the creature, `mirror` flips the pictures left to right (the
 * models face right; the enemy of the fight faces left, towards the player). `view` is the
 * direction the camera looks from: the vector (sin yaw, height, cos yaw) toward the model, `yaw` in
 * radians around the vertical axis, `height` how far above (a few tenths: a slightly raised view).
 * `centered` puts the model in the middle of the picture, as large as it fits (an icon), instead of
 * standing it on the feet row; `fitWidth` (with `centered`) fits the width only and shows the top of
 * a tall model (the rest runs out at the bottom).
 */
export const SHEETS = {
  creature: { size: 240, feetRow: 220, pad: 8, mirror: false, view: { yaw: 0.5, height: 0.25 } },
  enemy: { size: 160, feetRow: 140, pad: 6, mirror: true, view: { yaw: 0.5, height: 0.25 } },
  // an icon of the buttons (`icons/<name>.mgi`, 48 x 48 like the placeholders of crates/gen-assets); the
  // action buttons are round, so the pad keeps the picture inside the circle
  icon: { size: 48, feetRow: 43, pad: 5, mirror: false, centered: true, fitWidth: true, view: { yaw: 1.3, height: 0.2 } },
};

/**
 * The kinds of enemy in the order of `EnemyKind::ALL` in crates/core (the index is in the file
 * name: `spr/e<index><slot>.mgi`, as the placeholders of crates/gen-assets/src/enemies.rs).
 * `words` are what a model name has to contain (compact, lowercase) to be this kind.
 */
export const ENEMY_KINDS = [
  { name: "boar", words: ["boar"] },
  { name: "wolf", words: ["wolf"] },
  { name: "kobold", words: ["kobold"] },
  { name: "crab", words: ["crab"] },
  { name: "spider", words: ["spider"] },
];

/**
 * The options of the importer (checkboxes on the page). `battle` and `accessories` are known to
 * the slot tables below (`option: "battle"`) and to the model loader (`accessories`).
 */
export const OPTIONS = [
  { id: "accessories", get label() { return t("opt_accessories"); }, default: false },
  { id: "battle", get label() { return t("opt_battle"); }, default: false },
];

/** The defaults of all options as `{ id: boolean }`. */
export const defaultOptions = () => Object.fromEntries(OPTIONS.map((o) => [o.id, o.default]));

/**
 * The stages of a model and their slots. `clip` is the name wow.export gives (`Stand (ID 0 variation 0)`
 * is `Stand` and variation 0); `alt` are other clips to try when the model has not that one. A slot
 * without a clip in the model stays as the placeholder. `fps` the pictures per second; `kind` how
 * the pictures are posed (see `pose` in importer.js: none = the clip played from the start,
 * `sweep` evenly over the whole clip, `loop` evenly over the clip without its end, `still` one
 * moment, `wobble`, `lying`, `grow`), `count` their number (else duration * fps), `option` the
 * option that has to be on, `apart` a slot that is not part of the picture section the standing
 * animations share, `own` a slot that is placed by its own extent (a clip that ends lying down).
 * `bytesPerFrame`: what a picture takes in the file, measured, for the estimate on the page.
 */
export const STAGES = {
  // baby murloc: it dances for joy and cowers when sad; it has no eating, sleeping or hatching
  // clip, so eating is the Stand variation in which the mouth opens, sleeping the last picture of
  // Death (lying on its side, breathing a little) and hatching a growing Stand
  b: {
    label: "Baby murloc",
    sheet: "creature",
    meta: true,
    bytesPerFrame: 18150,
    slots: [
      { slot: "idle", clip: "Stand", variation: 0, fps: 6 },
      { slot: "eat", clip: "Stand", variation: 3, fps: 6 },
      { slot: "play", clip: "EmoteDance", variation: 0, fps: 10 },
      { slot: "sad", clip: "Cower", variation: 0, fps: 4 },
      { slot: "sleep", clip: "Death", variation: 0, fps: 2, kind: "lying", count: 4 },
      { slot: "hatch", clip: "Stand", variation: 0, fps: 8, kind: "grow", count: 12 },
      // the fight (only with the option "battle"; the game does not use them yet): `sweep` takes the
      // pictures evenly over the whole clip, so a long clip (Death: 3.9 s) is shown in a few pictures
      { slot: "attack", clip: "AttackUnarmed", variation: 1, fps: 10, kind: "sweep", count: 8, option: "battle" },
      { slot: "hurt", clip: "CombatWound", variation: 0, fps: 10, kind: "sweep", count: 5, option: "battle" },
      { slot: "defend", clip: "Cower", variation: 0, fps: 0, kind: "still", at: 0.2, count: 1, option: "battle" },
      { slot: "cast", clip: "SpellCast", variation: 0, fps: 8, kind: "sweep", count: 6, option: "battle" },
      { slot: "defeat", clip: "Death", variation: 0, fps: 5, kind: "sweep", count: 10, option: "battle", own: true },
      { slot: "stun", clip: "Stun", variation: 0, fps: 4, kind: "sweep", count: 4, option: "battle" },
    ],
  },
  // grown murloc: no dance in the model (a leap instead), and its Cower is a hasty run, so Stun
  // (hunched over) is the sad one; no eating clip either (its Stand variation 1 has to do)
  a: {
    label: "Adult murloc",
    sheet: "creature",
    meta: true,
    bytesPerFrame: 14600,
    slots: [
      { slot: "idle", clip: "Stand", variation: 0, fps: 4 },
      { slot: "eat", clip: "Stand", variation: 1, fps: 4 },
      { slot: "play", clip: "SpecialUnarmed", variation: 0, fps: 8 },
      { slot: "sad", clip: "Stun", variation: 0, fps: 3 },
      { slot: "sleep", clip: "Death", variation: 0, fps: 2, kind: "lying", count: 4 },
      { slot: "attack", clip: "AttackUnarmed", variation: 1, fps: 10, kind: "sweep", count: 8, option: "battle" },
      { slot: "hurt", clip: "CombatWound", variation: 0, fps: 10, kind: "sweep", count: 5, option: "battle" },
      { slot: "defend", clip: "CombatWound", variation: 0, fps: 0, kind: "still", at: 0.15, count: 1, option: "battle" },
      { slot: "cast", clip: "SpellCast", variation: 0, fps: 8, kind: "sweep", count: 6, option: "battle" },
      { slot: "defeat", clip: "Death", variation: 0, fps: 5, kind: "sweep", count: 10, option: "battle", own: true },
      { slot: "stun", clip: "Stun", variation: 0, fps: 4, kind: "sweep", count: 4, option: "battle" },
    ],
  },
  // The egg: a creature model of its own. `egg` is the wobbling egg of the start, `egg1` and `egg2`
  // the egg after the first and the second tap; the model has no cracks of its own, so those are
  // two moments of its hatching clip (Despawn: the lid lifts off). The files are named without a
  // skin: `spr/egg.mgi`, `spr/egg1.mgi`, `spr/egg2.mgi`.
  e: {
    label: "Egg",
    sheet: "creature",
    meta: false,
    bytesPerFrame: 41300,
    slots: [
      { slot: "egg", clip: "Stand", variation: 0, fps: 6, kind: "wobble", count: 6 },
      { slot: "egg1", clip: "Despawn", variation: 0, fps: 0, kind: "still", at: 0.05, count: 1 },
      { slot: "egg2", clip: "Despawn", variation: 0, fps: 0, kind: "still", at: 0.1, count: 1 },
    ],
  },
  // An enemy of the fight: the four animations of the placeholders (crates/gen-assets/src/enemies.rs),
  // 160 x 160, looking left. The clips of an enemy vary a lot between models, so each slot tries
  // a few. Like the fight animations of the murlocs, the lunge of an attack and the lying of the
  // defeat are `apart` from the standing section, so they do not make the enemy smaller.
  enemy: {
    label: "Enemy",
    sheet: "enemy",
    meta: false,
    bytesPerFrame: 9500,
    slots: [
      { slot: "idle", clip: "Stand", variation: 0, fps: 5, kind: "loop", count: 4 },
      {
        slot: "attack", clip: "AttackUnarmed", variation: 0, fps: 8, kind: "sweep", count: 4, apart: true,
        alt: [{ clip: "AttackUnarmed", variation: 1 }, { clip: "Attack1H", variation: 0 }, { clip: "Attack2H", variation: 0 }, { clip: "SpecialUnarmed", variation: 0 }],
      },
      { slot: "hurt", clip: "CombatWound", variation: 0, fps: 8, kind: "sweep", count: 3, apart: true },
      { slot: "defeat", clip: "Death", variation: 0, fps: 5, kind: "sweep", count: 4, apart: true, own: true },
    ],
  },
  // The picture of a button (`icons/<slot>.mgi`, 48 x 48), made from a model that is not a creature:
  // the dueling flag of the world is the fight button (`afight`). One still picture of the model
  // standing; its Stand clip is a pose of 0.17 s with one key per track (the flag does not wave in it),
  // so there is nothing to animate, and a still keeps the file small (about 2 KB).
  icon: {
    label: "Icon",
    sheet: "icon",
    meta: false,
    bytesPerFrame: 1900,
    slots: [
      { slot: "afight", clip: "Stand", variation: 0, fps: 0, kind: "still", at: 0, count: 1 },
    ],
  },
};

/** `SLOTS_BY_STAGE` as it was before the tables above: the slot rows of a stage. */
export const SLOTS_BY_STAGE = Object.fromEntries(Object.entries(STAGES).map(([k, v]) => [k, v.slots]));

/** The slots of a stage that the options switch on (`options`: `{ battle: true }`). */
export const slotsFor = (stage, options = {}) => STAGES[stage].slots.filter((s) => !s.option || options[s.option]);

/** The clips a slot may play: its own first, then the alternatives. */
export const clipCandidates = (slot) => [{ clip: slot.clip, variation: slot.variation }, ...(slot.alt ?? [])];

/** Does the animation name `Stand (ID 0 variation 0)` belong to a clip and variation? */
export const clipMatches = (name, { clip, variation }) => name.startsWith(`${clip} (ID `) && name.endsWith(`variation ${variation})`);

/** The animation of a model (`animations`: `[{ name, ... }]`) that fills a slot, or undefined. */
export function pickClip(animations, slot) {
  for (const c of clipCandidates(slot)) {
    const a = animations.find((x) => clipMatches(x.name, c));
    if (a) return a;
  }
  return undefined;
}

/** How many pictures a slot makes from a clip of `duration` seconds. */
export const slotFrames = (slot, duration) => slot.count ?? Math.max(2, Math.round(duration * slot.fps));

/**
 * The path of the file of a slot on the card. The descriptor `model` is what the rules make
 * (`{ stage, skin, index }`): the egg has no skin in its name, an enemy its kind's index.
 */
export function slotPath(model, slot) {
  if (model.stage === "e") return `spr/${slot}.mgi`;
  if (model.stage === "icon") return `icons/${slot}.mgi`;
  if (model.stage === "enemy") return `spr/e${model.index}${slot}.mgi`;
  return `spr/${model.stage}${model.skin}${slot}.mgi`;
}

/** The path of the meta file of a creature (where its mouth is...), or null for a stage without one. */
export const metaPath = (model) => (STAGES[model.stage].meta ? `spr/${model.stage}${model.skin}meta.mgm` : null);
