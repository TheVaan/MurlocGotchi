// What the importer measures on the rendered pictures of a creature, for the meta file the game reads
// (`spr/<stage><skin>meta.mgm`, crates/ui/src/creature_meta.rs): the mouth, the boxes of the body and
// of everything an animation draws, the ground between the feet, the top of the head (standing, lying,
// sick), the shield and the list of slots. Pure functions on RGBA arrays (`rgba` holds `frames` pictures
// of `size` x `size` pixels, top row first, 4 bytes a pixel, alpha last), no DOM and no three.js, so node
// can test them (tools/importer/measure.test.mjs). A thing that cannot be measured reliably is left
// out (null): the file then has no line for it and the game takes its own default.

/** A pixel counts for the box of a creature above this alpha (a faint edge of the antialiasing does not). */
export const BOX_ALPHA = 24;
/** A pixel counts for the shape of the creature (the top of its head, its feet) above this alpha. */
export const SOLID_ALPHA = 128;

/**
 * The slots the game knows in a `slots` line, in the order of `SLOTS` in crates/ui/src/creature_meta.rs
 * (a test compares the two). `hatch` and the egg are not in it.
 */
export const META_SLOTS = ["idle", "eat", "play", "sleep", "sad", "stun", "evolve", "attack", "hurt", "defend", "cast", "defeat"];

const alphaAt = (rgba, size, frame, x, y) => rgba[frame * size * size * 4 + (y * size + x) * 4 + 3];

/** The smallest box (x0, y0, x1, y1, end exclusive) around the visible pixels of all the frames, or null. */
export function alphaBox(rgba, frames, size) {
  let box = null;
  for (let f = 0; f < frames; f++) {
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        if (alphaAt(rgba, size, f, x, y) <= BOX_ALPHA) continue;
        if (!box) box = { x0: x, y0: y, x1: x + 1, y1: y + 1 };
        else {
          if (x < box.x0) box.x0 = x;
          if (y < box.y0) box.y0 = y;
          if (x + 1 > box.x1) box.x1 = x + 1;
          if (y + 1 > box.y1) box.y1 = y + 1;
        }
      }
    }
  }
  return box;
}

export const unionBox = (a, b) => ({ x0: Math.min(a.x0, b.x0), y0: Math.min(a.y0, b.y0), x1: Math.max(a.x1, b.x1), y1: Math.max(a.y1, b.y1) });

/**
 * Where the mouth is, from the picture of the first idle frame: these creatures face right, the
 * head is the upper middle part of the figure, its front (the snout) is the right-most visible
 * pixel in those rows, and the mouth sits a little inside of it, about half way down the figure.
 * A guess from the picture, not a measurement: the importer page shows it as a red dot so a
 * wrong one is seen at once.
 */
export function mouthFromPicture(rgba, box, size) {
  const h = box.y1 - box.y0;
  let front = -1;
  for (let y = box.y0 + Math.round(0.3 * h); y < box.y0 + Math.round(0.62 * h); y++) {
    for (let x = size - 1; x > front; x--) {
      if (rgba[(y * size + x) * 4 + 3] > BOX_ALPHA) { front = x; break; }
    }
  }
  return front < 0 ? { x: null, y: null } : { x: Math.max(0, front - 8), y: box.y0 + Math.round(0.5 * h) };
}

/**
 * The ground between the feet of the standing creature: the middle of the pixels in the lowest rows of
 * the figure (its feet), averaged over the frames. Only `x` is measured; the row is the feet row of the
 * picture section (every standing picture rests on it). Null without a solid pixel.
 */
export function feetFromPictures(rgba, frames, size, band = 8) {
  let sum = 0;
  let n = 0;
  for (let f = 0; f < frames; f++) {
    let bottom = -1;
    for (let y = size - 1; y >= 0 && bottom < 0; y--) {
      for (let x = 0; x < size; x++) if (alphaAt(rgba, size, f, x, y) > SOLID_ALPHA) { bottom = y; break; }
    }
    if (bottom < 0) continue;
    for (let y = Math.max(0, bottom - band + 1); y <= bottom; y++) {
      for (let x = 0; x < size; x++) if (alphaAt(rgba, size, f, x, y) > SOLID_ALPHA) { sum += x; n++; }
    }
  }
  return n ? Math.round(sum / n) : null;
}

/**
 * The top of the head from a point of the head that is known (the bone of the head, in picture
 * pixels `bx`, `by`): from there straight up while the picture is solid within `half` pixels to either
 * side, so a crest beside the head does not count but the crest on it does. If the point lies in an empty
 * place (a bone in a thin part) the nearest solid row within 24 pixels is the start. Null when the
 * point is outside the picture or there is nothing solid near it.
 */
export function headTopNear(rgba, frame, size, bx, by, half = 10) {
  const px = Math.round(bx);
  if (!(px >= 0 && px < size) || !(by >= -24 && by < size + 24)) return null;
  const x0 = Math.max(0, px - half);
  const x1 = Math.min(size - 1, px + half);
  const solid = (y) => {
    if (y < 0 || y >= size) return false;
    for (let x = x0; x <= x1; x++) if (alphaAt(rgba, size, frame, x, y) > SOLID_ALPHA) return true;
    return false;
  };
  let y = Math.round(by);
  if (!solid(y)) {
    let found = null;
    for (let d = 1; d <= 24 && found === null; d++) {
      if (solid(y - d)) found = y - d;
      else if (solid(y + d)) found = y + d;
    }
    if (found === null) return null;
    y = found;
  }
  while (solid(y - 1)) y--;
  return { x: px, y };
}

/**
 * The top of the head without a bone: the highest row with a solid pixel in the picture, the x is the
 * middle of the solid pixels in its top 8 rows. Null for an empty picture.
 */
export function headFromTopRows(rgba, frame, size) {
  let top = -1;
  for (let y = 0; y < size && top < 0; y++) {
    for (let x = 0; x < size; x++) if (alphaAt(rgba, size, frame, x, y) > SOLID_ALPHA) { top = y; break; }
  }
  if (top < 0) return null;
  let sum = 0;
  let n = 0;
  for (let y = top; y < Math.min(size, top + 8); y++) {
    for (let x = 0; x < size; x++) if (alphaAt(rgba, size, frame, x, y) > SOLID_ALPHA) { sum += x; n++; }
  }
  return { x: Math.round(sum / n), y: top };
}

/**
 * The head of a creature that lies (or is bowed) without a bone: it is the end of the figure that
 * lies farther from the middle of the feet (`footX`), taken a little inside the edge of the solid pixels
 * with the highest solid pixel of the columns there as the point. Null for an empty picture.
 */
export function lyingHeadFromPicture(rgba, frame, size, footX) {
  let left = size;
  let right = -1;
  let top = size;
  let bottom = -1;
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      if (alphaAt(rgba, size, frame, x, y) <= SOLID_ALPHA) continue;
      if (x < left) left = x;
      if (x > right) right = x;
      if (y < top) top = y;
      bottom = y;
    }
  }
  if (right < 0) return null;
  const x = Math.abs(left - footX) > Math.abs(right - footX) ? left + 8 : right - 8;
  return headTopNear(rgba, frame, size, Math.min(size - 1, Math.max(0, x)), (top + bottom) / 2, 8);
}

/** The mean of the points that exist, rounded; null if fewer than half of the `total` have one. */
export function meanPoint(points, total = points.length) {
  const have = points.filter(Boolean);
  if (!have.length || have.length * 2 < total) return null;
  return { x: Math.round(have.reduce((s, p) => s + p.x, 0) / have.length), y: Math.round(have.reduce((s, p) => s + p.y, 0) / have.length) };
}

const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));

/**
 * The shield of a fight, in the picture of the murloc, from its body box `b` (`{ x, y, w, h }`): in front
 * of the body on the side of the enemy (the murloc faces right), its middle at 0.85 of the width and 0.6
 * of the height of the body, as large as a shield of the fight is (at least 48 x 60, else 0.45 and 0.6 of
 * the height of the body), kept inside the picture.
 */
export function shieldFromBody(b, size = 240) {
  const w = clamp(Math.round(Math.max(48, 0.45 * b.h)), 24, size);
  const h = clamp(Math.round(Math.max(60, 0.6 * b.h)), 24, size);
  const cx = b.x + 0.85 * b.w;
  const cy = b.y + 0.6 * b.h;
  return { x: clamp(Math.round(cx - w / 2), 0, size - w), y: clamp(Math.round(cy - h / 2), 0, size - h), w, h };
}

/** The box `{ x, y, w, h }` of a measured extent, `margin` pixels larger on every side, kept inside the picture. */
export function boxRect(b, margin, size) {
  const x = Math.max(0, b.x0 - margin);
  const y = Math.max(0, b.y0 - margin);
  return { x, y, w: Math.min(size, b.x1 + margin) - x, h: Math.min(size, b.y1 + margin) - y };
}

/** The slots of a `slots` line: those the importer wrote that the game knows, in the game's order. */
export const metaSlots = (written) => META_SLOTS.filter((s) => written.includes(s));

const sane = (v) => Number.isInteger(v) && v >= 0 && v <= 240;
const point = (name, p) => (p && sane(p.x) && sane(p.y) ? [`${name} ${p.x} ${p.y}`] : []);

/**
 * The text of the meta file. `m`: `{ mouth, body, anim, feet, head, headSleep, headSick, shield, slots }`;
 * the boxes as `{ x, y, w, h }`, the points as `{ x, y }`, `slots` the names written (see `metaSlots`). A
 * thing that is null or not a number of 0 to 240 gets no line (the game reads only the lines it finds).
 */
export function creatureMeta(m) {
  const box = (name, r) => (r && [r.x, r.y, r.w, r.h].every(sane) && r.w > 0 && r.h > 0 ? [`${name} ${r.x} ${r.y} ${r.w} ${r.h}`] : []);
  const lines = [
    "MGM1",
    ...point("mouth", m.mouth && m.mouth.x !== null ? m.mouth : null),
    ...box("body", m.body),
    ...box("anim", m.anim),
    ...point("feet", m.feet),
    ...point("head", m.head),
    ...point("head.sleep", m.headSleep),
    ...point("head.sick", m.headSick),
    ...box("shield", m.shield),
  ];
  const slots = metaSlots(m.slots ?? []);
  if (slots.length) lines.push(`slots ${slots.join(" ")}`);
  return lines.join("\n") + "\n";
}
