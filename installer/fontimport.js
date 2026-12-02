// The font importer: a TrueType file to the font files of the game (`font/f16.mgf` to `font/f48.mgf`,
// format `.mgf` version 2, see crates/assets-format/src/font2.rs). Everything happens in the
// browser and nothing leaves it: the font is loaded with the FontFace API, every character of
// the game is drawn with Canvas 2D (white on transparent, the alpha channel is the glyph), and the
// glyph lists are encoded by the Rust code the firmware reads the files with (importer.wasm).
// No DOM in here except for a canvas (`makeCanvas` can be replaced), so a test can drive it
// (tools/importer/font-check.mjs).
import { t } from "./i18n.js";
import "./text-import.js";

/** The pixel sizes of the font files (the em size the glyphs are drawn at). */
export const FONT_SIZES = [16, 24, 32, 48];

/** Path of the font file of a size on the card (a FAT 8.3 name in the folder `font`). */
export const fontPath = (size) => `font/f${size}.mgf`;

/**
 * The characters of the game: ASCII 0x20 to 0x7E, the Latin-1 supplement 0xA0 to 0xFF (umlauts,
 * ß, accents) and the typographic signs „ “ ” ‚ ‘ ’ – — … €.
 */
export const CHARSET = (() => {
  const out = [];
  for (let c = 0x20; c <= 0x7e; c++) out.push(c);
  for (let c = 0xa0; c <= 0xff; c++) out.push(c);
  out.push(0x201e, 0x201c, 0x201d, 0x201a, 0x2018, 0x2019, 0x2013, 0x2014, 0x2026, 0x20ac);
  return out;
})();

/** A line to show what the font looks like (the preview of the importer page). */
export const SAMPLE_TEXT = "Hallo, Murlocs! Äöüß 0123456789";

/** Which font files are in the chosen files (a Map of file name to Blob): the .ttf files. */
export function findFonts(files) {
  return [...files.keys()].filter((n) => n.toLowerCase().endsWith(".ttf"));
}

/** The encoder as WebAssembly (the same importer.wasm as the creatures, an address or an instance as for `loadEncoder`): `encodeFont(...)` returns the .mgf bytes. */
export async function loadFontEncoder(source) {
  const instance = typeof source === "string" ? (await WebAssembly.instantiateStreaming(fetch(source))).instance : source;
  const x = instance.exports;
  return {
    /**
     * `glyphs`: `{ cp, advance, bearingX, bearingY, width, height, alpha }`, alpha being
     * `width * height` bytes (empty for a glyph without a picture). `opts.rle` (default true) and
     * `opts.snap` (default false, it saves 2 % and changes the alpha) as in `mg_encode_font` of crates/importer-wasm.
     * Memory layout of the call: 9 bytes a glyph (code point u32 LE, advance u8, bearing x i8,
     * bearing y i8, width u8, height u8) and all alpha bitmaps one after the other.
     */
    encodeFont({ size, lineHeight, ascent, glyphs }, opts = {}) {
      const { rle = true, snap = false } = opts;
      const records = new Uint8Array(glyphs.length * 9);
      const view = new DataView(records.buffer);
      let total = 0;
      glyphs.forEach((g, i) => {
        view.setUint32(i * 9, g.cp, true);
        view.setUint8(i * 9 + 4, g.advance);
        view.setInt8(i * 9 + 5, g.bearingX);
        view.setInt8(i * 9 + 6, g.bearingY);
        view.setUint8(i * 9 + 7, g.width);
        view.setUint8(i * 9 + 8, g.height);
        total += g.alpha.length;
      });
      const alpha = new Uint8Array(total);
      let at = 0;
      for (const g of glyphs) {
        alpha.set(g.alpha, at);
        at += g.alpha.length;
      }
      const recPtr = x.mg_alloc(records.length);
      new Uint8Array(x.memory.buffer, recPtr, records.length).set(records);
      const alphaPtr = x.mg_alloc(alpha.length);
      new Uint8Array(x.memory.buffer, alphaPtr, alpha.length).set(alpha);
      const lenAt = x.mg_alloc(4);
      // (the memory may have grown while allocating: the views above were made after each call)
      const out = x.mg_encode_font(size, lineHeight, ascent, (rle ? 1 : 0) | (snap ? 2 : 0), glyphs.length, recPtr, alphaPtr, alpha.length, lenAt);
      const len = new Uint32Array(x.memory.buffer, lenAt, 1)[0];
      x.mg_free(recPtr, records.length);
      x.mg_free(alphaPtr, alpha.length);
      x.mg_free(lenAt, 4);
      if (!out) throw new Error(t("err_font_encoder"));
      const bytes = new Uint8Array(x.memory.buffer, out, len).slice();
      x.mg_free(out, len);
      return bytes;
    },
  };
}

// ---- which characters the font has ----

/**
 * The code points of `codes` that the cmap table of a TrueType file maps to a glyph (formats 4
 * and 12, the ones fonts use for Latin text). Returns a Set, or null when the file has no table
 * this reads; then `missingByRendering` is the fallback.
 */
export function coveredByCmap(bytes, codes) {
  try {
    const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const tag = (o) => String.fromCharCode(v.getUint8(o), v.getUint8(o + 1), v.getUint8(o + 2), v.getUint8(o + 3));
    if (tag(0) === "ttcf") return null;
    let cmap = -1;
    for (let i = 0, n = v.getUint16(4); i < n; i++) {
      if (tag(12 + 16 * i) === "cmap") cmap = v.getUint32(12 + 16 * i + 8);
    }
    if (cmap < 0) return null;
    const covered = new Set();
    let readable = false;
    for (let i = 0, n = v.getUint16(cmap + 2); i < n; i++) {
      const sub = cmap + v.getUint32(cmap + 4 + 8 * i + 4);
      const format = v.getUint16(sub);
      if (format === 4) {
        readable = true;
        const segs = v.getUint16(sub + 6) / 2;
        const end = sub + 14, start = end + 2 * segs + 2, delta = start + 2 * segs, range = delta + 2 * segs;
        for (const cp of codes) {
          if (cp > 0xffff) continue;
          for (let s = 0; s < segs; s++) {
            if (cp > v.getUint16(end + 2 * s)) continue;
            if (cp < v.getUint16(start + 2 * s)) break;
            const ro = v.getUint16(range + 2 * s);
            let gid;
            if (ro === 0) gid = (cp + v.getInt16(delta + 2 * s)) & 0xffff;
            else {
              gid = v.getUint16(range + 2 * s + ro + 2 * (cp - v.getUint16(start + 2 * s)));
              if (gid) gid = (gid + v.getInt16(delta + 2 * s)) & 0xffff;
            }
            if (gid) covered.add(cp);
            break;
          }
        }
      } else if (format === 12) {
        readable = true;
        for (let g = 0, groups = v.getUint32(sub + 12); g < groups; g++) {
          const o = sub + 16 + 12 * g;
          const [a, b, gid] = [v.getUint32(o), v.getUint32(o + 4), v.getUint32(o + 8)];
          for (const cp of codes) if (cp >= a && cp <= b && gid + cp - a !== 0) covered.add(cp);
        }
      }
    }
    return readable ? covered : null;
  } catch {
    return null;
  }
}

// ---- drawing the glyphs ----

/** A canvas of a size, in a page or without one. */
export function makeCanvas(width, height) {
  if (typeof document !== "undefined") return Object.assign(document.createElement("canvas"), { width, height });
  return new OffscreenCanvas(width, height);
}

/** Free space (px) around a glyph while it is drawn, so the soft edge is never cut. */
const MARGIN = 3;

/**
 * Draw one character with the font `cssFont` and return `{ advance, ink }`: the advance in pixels
 * (rounded) and the picture cut to what is drawn: `{ x, y, width, height, alpha }` with x the pixels
 * from the pen to the left side and y the pixels from the baseline UP to the top; null for a
 * character without ink (the space).
 */
function drawGlyph(canvas, cssFont, ch) {
  let ctx = canvas.getContext("2d", { willReadFrequently: true });
  ctx.font = cssFont;
  const m = ctx.measureText(ch);
  const left = Math.ceil(m.actualBoundingBoxLeft) + MARGIN;
  const right = Math.max(Math.ceil(m.actualBoundingBoxRight), Math.ceil(m.width)) + MARGIN;
  const ascent = Math.ceil(m.actualBoundingBoxAscent) + MARGIN;
  const descent = Math.ceil(m.actualBoundingBoxDescent) + MARGIN;
  const width = Math.max(1, left + right);
  const height = Math.max(1, ascent + descent);
  // Changing the size clears the canvas and resets the state of its context.
  canvas.width = width;
  canvas.height = height;
  ctx = canvas.getContext("2d", { willReadFrequently: true });
  ctx.font = cssFont;
  ctx.textBaseline = "alphabetic";
  ctx.textAlign = "left";
  ctx.fillStyle = "#fff";
  ctx.fillText(ch, left, ascent);
  const rgba = ctx.getImageData(0, 0, width, height).data;
  let [x0, y0, x1, y1] = [width, height, -1, -1];
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (rgba[(y * width + x) * 4 + 3] === 0) continue;
      if (x < x0) x0 = x;
      if (x > x1) x1 = x;
      if (y < y0) y0 = y;
      if (y > y1) y1 = y;
    }
  }
  const advance = Math.round(m.width);
  if (x1 < 0) return { advance, ink: null };
  const w = x1 - x0 + 1;
  const h = y1 - y0 + 1;
  const alpha = new Uint8Array(w * h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) alpha[y * w + x] = rgba[((y0 + y) * width + x0 + x) * 4 + 3];
  }
  return { advance, ink: { x: x0 - left, y: ascent - y0, width: w, height: h, alpha } };
}

/** A hash of what `drawGlyph` made: equal pictures and advances give equal keys. */
function key({ advance, ink }) {
  if (!ink) return `${advance}:empty`;
  let h = 2166136261;
  for (const a of ink.alpha) h = Math.imul(h ^ a, 16777619) >>> 0;
  return `${advance}:${ink.x},${ink.y},${ink.width},${ink.height}:${h}`;
}

/**
 * The code points the font does not have, found by drawing: a character the font lacks is drawn by
 * the browser with a fallback font, so it looks exactly like the same character in the fallback
 * alone (characters without ink cannot be told apart and count as present). Only used when the
 * cmap table could not be read.
 */
export function missingByRendering(canvas, family, size, codes) {
  const missing = new Set();
  for (const cp of codes) {
    const ch = String.fromCodePoint(cp);
    const own = drawGlyph(canvas, `${size}px "${family}", serif`, ch);
    // (a space or another character without ink looks the same in any font: nothing to tell)
    if (!own.ink) continue;
    if (key(own) === key(drawGlyph(canvas, `${size}px serif`, ch))) missing.add(cp);
  }
  return missing;
}

/** Load a TrueType file (a Blob) as a font of the page; returns `{ family, face, bytes }`. */
export async function loadFont(blob) {
  const bytes = new Uint8Array(await blob.arrayBuffer());
  const family = `mgfont${Math.random().toString(36).slice(2, 8)}`;
  const face = new FontFace(family, bytes.slice().buffer);
  await face.load();
  document.fonts.add(face);
  return { family, face, bytes };
}

/**
 * Draw the characters of the game at one size. Returns
 * `{ size, lineHeight, ascent, glyphs, skipped }`; `glyphs` as `encodeFont` wants them (sorted by
 * code point), `skipped` the code points the font does not have.
 * `have(cp)` says whether the font has a character; without it everything counts as present.
 */
export function renderSize(canvas, family, size, codes, have = () => true) {
  const cssFont = `${size}px "${family}"`;
  const probe = canvas.getContext("2d", { willReadFrequently: true }); // the same options as drawGlyph: they count from the first call
  probe.font = cssFont;
  const m = probe.measureText("Mg");
  const glyphs = [];
  const skipped = [];
  for (const cp of codes) {
    if (!have(cp)) {
      skipped.push(cp);
      continue;
    }
    const { advance, ink } = drawGlyph(canvas, cssFont, String.fromCodePoint(cp));
    if (ink && (ink.width > 255 || ink.height > 255 || Math.abs(ink.x) > 127 || ink.y > 127 || ink.y < -127)) {
      skipped.push(cp);
      continue;
    }
    glyphs.push({
      cp,
      advance: Math.min(255, advance),
      bearingX: ink ? ink.x : 0,
      bearingY: ink ? ink.y : 0,
      width: ink ? ink.width : 0,
      height: ink ? ink.height : 0,
      alpha: ink ? ink.alpha : new Uint8Array(0),
    });
  }
  // The line: the ascent and descent of the font as the browser measures them (a bounding box
  // around "Mg" when it does not know them).
  const ascent = Math.round(m.fontBoundingBoxAscent ?? m.actualBoundingBoxAscent);
  const descent = Math.round(m.fontBoundingBoxDescent ?? m.actualBoundingBoxDescent);
  return { size, ascent, lineHeight: ascent + descent, glyphs, skipped };
}

// ---- reading a made file again (for the preview) ----

/**
 * Decode a `.mgf` version 2 file the way the firmware does (see font2.rs): `{ size, lineHeight,
 * ascent, glyphs: Map(code point -> { advance, bearingX, bearingY, width, height, alpha }) }`.
 * Throws on a file that is not valid.
 */
export function decodeFont(bytes) {
  const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const fail = (why) => { throw new Error(t("err_font_invalid", { why })); };
  if (bytes.length < 16 || String.fromCharCode(...bytes.subarray(0, 4)) !== "MGFN") fail("Kopf");
  if (v.getUint8(4) !== 2) fail("Version");
  const count = v.getUint16(8, true);
  const rle = v.getUint8(10) === 1;
  const bitmapLen = v.getUint32(12, true);
  const tableEnd = 16 + 13 * count;
  if (bytes.length !== tableEnd + bitmapLen) fail("length");
  const glyphs = new Map();
  for (let i = 0; i < count; i++) {
    const e = 16 + 13 * i;
    const g = {
      advance: v.getUint8(e + 4), bearingX: v.getInt8(e + 5), bearingY: v.getInt8(e + 6),
      width: v.getUint8(e + 7), height: v.getUint8(e + 8), alpha: null,
    };
    const start = tableEnd + v.getUint32(e + 9, true);
    const end = i + 1 < count ? tableEnd + v.getUint32(e + 13 + 9, true) : bytes.length;
    const n = g.width * g.height;
    const data = bytes.subarray(start, end);
    if (!rle) {
      if (data.length !== n) fail("Bitmap");
      g.alpha = data;
    } else {
      g.alpha = new Uint8Array(n);
      let at = 0, pos = 0;
      while (pos < n) {
        const t = data[at++];
        if (t === undefined) fail("run length");
        if (t & 0x80) {
          const c = (t & 0x3f) + 1;
          if (t & 0x40) g.alpha.fill(255, pos, pos + c);
          pos += c;
        } else {
          const c = (t & 0x7f) + 1;
          g.alpha.set(data.subarray(at, at + c), pos);
          at += c;
          pos += c;
        }
      }
      if (pos !== n || at !== data.length) fail("run length");
    }
    glyphs.set(v.getUint32(e, true), g);
  }
  return { size: v.getUint8(5), lineHeight: v.getUint8(6), ascent: v.getUint8(7), glyphs };
}

/** The width of a text in a decoded font: the sum of the advances, `?` for a missing character. */
export function textWidth(font, text) {
  let w = 0;
  for (const ch of text) w += (font.glyphs.get(ch.codePointAt(0)) ?? font.glyphs.get(0x3f))?.advance ?? font.size >> 1;
  return w;
}

/**
 * Draw lines of text (`lines`: `[{ font, text }]`, each decoded as above) into an RGBA picture:
 * light text on a dark ground, blended by the alpha of the glyphs like the device does.
 * Returns `{ rgba: Uint8ClampedArray, width, height }`.
 */
export function renderLines(lines, { text = [255, 244, 214], ground = [28, 42, 66], pad = 8 } = {}) {
  const width = Math.max(1, ...lines.map((l) => textWidth(l.font, l.text))) + 2 * pad;
  const height = lines.reduce((h, l) => h + l.font.lineHeight, 0) + 2 * pad;
  const rgba = new Uint8ClampedArray(width * height * 4);
  for (let i = 0; i < rgba.length; i += 4) rgba.set([...ground, 255], i);
  let top = pad;
  for (const { font, text: line } of lines) {
    let pen = pad;
    for (const ch of line) {
      const g = font.glyphs.get(ch.codePointAt(0)) ?? font.glyphs.get(0x3f);
      if (!g) { pen += font.size >> 1; continue; }
      for (let y = 0; y < g.height; y++) {
        for (let x = 0; x < g.width; x++) {
          const a = g.alpha[y * g.width + x];
          const px = pen + g.bearingX + x;
          const py = top + font.ascent - g.bearingY + y;
          if (!a || px < 0 || py < 0 || px >= width || py >= height) continue;
          const o = (py * width + px) * 4;
          for (let c = 0; c < 3; c++) rgba[o + c] = Math.round((text[c] * a + rgba[o + c] * (255 - a)) / 255);
        }
      }
      pen += g.advance;
    }
    top += font.lineHeight;
  }
  return { rgba, width, height };
}

// ---- the whole conversion ----

/**
 * Make the font files from a TrueType file of the chosen files.
 * `options`: `{ sizes, encode: { rle, snap }, onProgress(text) }`. Returns
 * `{ files: Map(path -> Uint8Array), report, preview, skipped, family }`: `report` has one row per
 * file (`{ path, detail, bytes }`), `preview` the sample text in all sizes read back from the
 * made files (`{ rgba, width, height }`), `skipped` the characters the font does not have.
 */
export async function convertFont(files, ttfName, encoder, options = {}) {
  const { sizes = FONT_SIZES, encode = {}, onProgress = () => {} } = options;
  onProgress(t("p_reading_font"));
  const font = await loadFont(files.get(ttfName));
  try {
    const canvas = makeCanvas(64, 64);
    const covered = coveredByCmap(font.bytes, CHARSET);
    let missing = covered ? new Set(CHARSET.filter((cp) => !covered.has(cp))) : null;
    if (!missing) {
      onProgress(t("p_checking_chars"));
      missing = missingByRendering(canvas, font.family, 32, CHARSET);
    }
    const out = { files: new Map(), report: [], skipped: [...missing], family: font.family, sizes: [] };
    const decoded = [];
    for (const size of sizes) {
      onProgress(t("p_drawing_chars", { size }));
      const r = renderSize(canvas, font.family, size, CHARSET, (cp) => !missing.has(cp));
      if (!r.glyphs.length) throw new Error(t("err_font_no_chars"));
      const bytes = encoder.encodeFont(r, encode);
      const path = fontPath(size);
      out.files.set(path, bytes);
      out.report.push({ path, detail: t("font_detail", { size, count: r.glyphs.length }), bytes: bytes.length });
      out.sizes.push({ size, glyphs: r.glyphs.length, lineHeight: r.lineHeight, ascent: r.ascent, bytes: bytes.length });
      decoded.push(decodeFont(bytes));
    }
    out.preview = renderLines(decoded.map((f) => ({ font: f, text: SAMPLE_TEXT })));
    return out;
  } finally {
    document.fonts.delete(font.face);
  }
}
