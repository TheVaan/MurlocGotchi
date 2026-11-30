// The importer: a wow.export folder (glTF with animations and textures) to the sprite files of the
// game (`spr/<stage><skin><animation>.mgi`). Everything happens in the browser and nothing leaves
// it: the model is read from the files the player chose, the frames are rendered offscreen with
// three.js and encoded by the same Rust code the firmware reads them with (importer.wasm).
// No DOM in here, so a test can drive it (tools/importer/render-check.mjs).
import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { COLORS, SHEETS, STAGES, SLOTS_BY_STAGE, pickClip, slotFrames, slotPath, slotsFor, metaPath } from "./import-slots.js";
import { describeModel } from "./import-rules.js";
import { t } from "./i18n.js";
import "./text-import.js";

// The slot tables (which animation fills which picture), the colors and the names of the files are
// in import-slots.js, the rules that tell what a file is in import-rules.js; kept exported from here
// as before.
export { COLORS, SLOTS_BY_STAGE, describeModel };

/** Size of a creature frame in the game and the row its feet stand on (crates/ui layout). */
export const SIZE = SHEETS.creature.size;
export const FEET_ROW = SHEETS.creature.feetRow;

const baseName = (path) => decodeURIComponent(path.split("?")[0].split("/").pop()).toLowerCase();

/** The encoder as WebAssembly: `encode(rgba, width, height, frames, fps)` returns the .mgi bytes. */
export async function loadEncoder(url) {
  const { instance } = await WebAssembly.instantiateStreaming(fetch(url));
  const x = instance.exports;
  return {
    encode(rgba, width, height, frames, fps) {
      const input = x.mg_alloc(rgba.length);
      new Uint8Array(x.memory.buffer, input, rgba.length).set(rgba);
      const lenAt = x.mg_alloc(4);
      const out = x.mg_encode_animation(input, width, height, frames, fps, 1, lenAt);
      const len = new Uint32Array(x.memory.buffer, lenAt, 1)[0];
      x.mg_free(input, rgba.length);
      x.mg_free(lenAt, 4);
      if (!out) throw new Error("the encoder refused the frames");
      const bytes = new Uint8Array(x.memory.buffer, out, len).slice();
      x.mg_free(out, len);
      return bytes;
    },
  };
}

/** Which model files are in the chosen files (a Map of file name to Blob): the .gltf files. */
export function findModels(files) {
  return [...files.keys()].filter((n) => n.toLowerCase().endsWith(".gltf"));
}

/** Materials that are accessories (hat, stick): hidden unless the player asks for them. */
export const ACCESSORY_MATERIALS = ["tophat"];

/** Materials that are effects of the model (the dark ground plate and the water blobs of the egg): never drawn. */
export const EFFECT_MATERIALS = ["waterblobs1", "shockwave1"];

/** A 1x1 grey picture: stands in for a texture the export lacks, so one missing file does not lose the model. */
let greyPng = null;
function grey() {
  if (!greyPng) {
    const c = Object.assign(document.createElement("canvas"), { width: 1, height: 1 });
    const g = c.getContext("2d");
    g.fillStyle = "#9a9a9a";
    g.fillRect(0, 0, 1, 1);
    greyPng = c.toDataURL("image/png");
  }
  return greyPng;
}

/**
 * Let the page breathe: the work of a model is one long loop, so now and then (at most every 40 ms of
 * work) the loop gives the browser a turn to paint the progress and to answer clicks.
 */
let lastBreath = 0;
async function breathe() {
  const now = performance.now();
  if (now - lastBreath < 40) return;
  await new Promise((resolve) => setTimeout(resolve, 0));
  lastBreath = performance.now();
}

async function loadGltf(files, gltfName, greyFor = []) {
  const urls = new Map([...files].map(([name, blob]) => [name.toLowerCase(), URL.createObjectURL(blob)]));
  for (const name of greyFor) if (!urls.has(name.toLowerCase())) urls.set(baseName(name), grey());
  const manager = new THREE.LoadingManager();
  manager.setURLModifier((u) => urls.get(baseName(u)) ?? u);
  try {
    return await new GLTFLoader(manager).parseAsync(await files.get(gltfName).text(), "");
  } finally {
    // the loader has read everything when parseAsync is done
    for (const u of urls.values()) if (u !== greyPng) URL.revokeObjectURL(u);
  }
}

/** The space the visible meshes take in the current pose (a hidden accessory must not count). */
function visibleBox(root) {
  const box = new THREE.Box3();
  root.traverse((o) => { if (o.isMesh && o.visible) box.expandByObject(o, true); });
  return box;
}

/**
 * Render the frames of every slot the model can fill and encode them.
 * `options`: `{ accessories: boolean, battle: boolean, onProgress(text, done, total), model, missingTextures }`.
 * Any option of `OPTIONS` (import-slots.js) switches on the slots that name it, `battle` adds the
 * fight animations (attack, hurt, defend, cast, defeat, stun). `model` is what the rules made of
 * the file name (`{ stage, skin, index }`; else `describeModel(gltfName)` decides) and
 * `missingTextures` the names of textures the export lacks (drawn grey). `done` and `total` count
 * the pictures of both passes (the picture section, then the rendering).
 * The files are named after the model: `spr/<stage><skin><slot>.mgi` (see `slotPath`).
 * Returns `{ files: Map(path -> Uint8Array), previews: Map(slot -> { rgba, width, height }), report: [...] }`.
 */
export async function convert(files, gltfName, encoder, options = {}) {
  const { accessories = false, onProgress = () => {}, missingTextures = [] } = options;
  const model = options.model ?? describeModel(gltfName);
  if (!model) throw new Error(t("err_model_unsupported", { name: gltfName }));
  const stage = STAGES[model.stage];
  // the size of a picture, the feet row, the margin and the facing (a model of the fight faces left)
  const { size: SIZE, feetRow: FEET_ROW, pad: PAD, mirror, centered, fitWidth, view: VIEW } = SHEETS[stage.sheet];
  const SLOTS = slotsFor(model.stage, options);
  onProgress(t("p_reading_model"), 0, 1);
  const gltf = await loadGltf(files, gltfName, missingTextures);
  const root = gltf.scene;
  const materialName = (o) => (o.material && o.material.name ? o.material.name.toLowerCase() : "");
  root.traverse((o) => {
    if (!o.isMesh) return;
    o.frustumCulled = false;
    // the textures of the fins have holes: cut at half alpha like the game's own art
    o.material.alphaTest = 0.5;
    o.material.transparent = false;
    if (!accessories && ACCESSORY_MATERIALS.includes(materialName(o))) o.visible = false;
    if (EFFECT_MATERIALS.includes(materialName(o))) o.visible = false;
  });

  const canvas = document.createElement("canvas");
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true, preserveDrawingBuffer: true });
  renderer.setPixelRatio(1);
  renderer.setSize(SIZE, SIZE, false);
  renderer.setClearColor(0x000000, 0);
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  const scene = new THREE.Scene();
  scene.add(new THREE.HemisphereLight(0xffffff, 0x334455, 2.2));
  const sun = new THREE.DirectionalLight(0xffffff, 2.0);
  sun.position.set(2, 3, 4);
  scene.add(sun);
  scene.add(root);

  const mixer = new THREE.AnimationMixer(root);
  const slots = SLOTS.map((s) => ({ ...s, source: pickClip(gltf.animations, s) })).filter((s) => s.source);
  const missing = SLOTS.filter((s) => !pickClip(gltf.animations, s)).map((s) => s.slot);
  if (!slots.length) throw new Error(t("err_no_animation", { name: gltfName }));
  for (const s of slots) s.count = slotFrames(s, s.source.duration);
  // the work of both passes in pictures, for the progress
  const total = 2 * slots.reduce((n, s) => n + s.count, 0);
  let done = 0;

  // One fixed picture section for the whole creature (not per animation): the union of the
  // space it takes in any frame of any animation, seen from the 3/4 view the game uses.
  const dir = new THREE.Vector3(Math.sin(VIEW.yaw), VIEW.height, Math.cos(VIEW.yaw)).normalize();
  const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.01, 200);
  // A slot is a clip played from the start, or: `lying` (the last picture of the clip, with a
  // slow breathing), `grow` (the clip while the creature grows from small, with a little
  // overshoot, to its size: the hatching).
  const pose = (s, i) => {
    mixer.stopAllAction();
    mixer.clipAction(s.source).reset().play();
    let t = i / s.fps;
    let k = 1;
    if (s.kind === "sweep") {
      // evenly over the whole clip, the last picture is the end of it
      t = s.count > 1 ? (i / (s.count - 1)) * Math.max(0, s.source.duration - 0.01) : 0;
    } else if (s.kind === "loop") {
      // evenly over the clip without its end (which is its start again): a loop with no stutter
      t = (i / s.count) * s.source.duration;
    } else if (s.kind === "still") {
      t = s.at;
    } else if (s.kind === "wobble") {
      // an egg that hardly moves in the model: it rocks a little from side to side
      root.rotation.z = 0.07 * Math.sin((2 * Math.PI * i) / s.count);
    } else if (s.kind === "lying") {
      t = Math.max(0, s.source.duration - 0.01);
      k = 1 + 0.03 * [0, 0.5, 1, 0.5][i % 4];
    } else if (s.kind === "grow") {
      const u = i / (s.count - 1) - 1;
      const c1 = 1.70158;
      k = 0.12 + 0.88 * (1 + (c1 + 1) * u * u * u + c1 * u * u);
    }
    if (s.kind !== "wobble") root.rotation.z = 0;
    mixer.setTime(t);
    // the model stands on its origin, so scaling about it keeps the feet on the ground
    root.scale.setScalar(k);
    root.updateMatrixWorld(true);
  };
  pose(slots[0], 0);
  const center = visibleBox(root).getCenter(new THREE.Vector3());
  camera.position.copy(center).addScaledVector(dir, 50);
  camera.lookAt(center);
  camera.updateMatrixWorld(true);
  const view = camera.matrixWorldInverse;
  const emptyExtent = () => ({ minX: Infinity, maxX: -Infinity, minY: Infinity, maxY: -Infinity });
  const extent = emptyExtent();
  // The vertices that belong to the visible meshes (a mesh uses part of a shared buffer).
  const parts = [];
  root.traverse((o) => {
    if (!o.isMesh || !o.visible) return;
    const used = new Set(o.geometry.index ? o.geometry.index.array : []);
    parts.push({ mesh: o, vertices: Uint32Array.from(used) });
  });
  const vertex = new THREE.Vector3();
  const perSlot = {};
  for (const s of slots) {
    perSlot[s.slot] = emptyExtent();
    for (let i = 0; i < s.count; i++) {
      onProgress(t("p_section", { slot: s.slot, index: i + 1, count: s.count }), ++done, total);
      await breathe();
      pose(s, i);
      for (const { mesh, vertices } of parts) {
        for (const v of vertices) {
          // the real, animated position of the vertex, seen from the camera
          (mesh.isSkinnedMesh ? mesh.getVertexPosition(v, vertex) : vertex.fromBufferAttribute(mesh.geometry.attributes.position, v))
            .applyMatrix4(mesh.matrixWorld).applyMatrix4(view);
          // the common section follows the standing animations; a lying creature and a growing
          // one get their place from those (the growing one ends as the standing one)
          for (const q of s.kind === "lying" || s.kind === "grow" || s.option || s.apart ? [perSlot[s.slot]] : [extent, perSlot[s.slot]]) {
            if (vertex.x < q.minX) q.minX = vertex.x;
            if (vertex.x > q.maxX) q.maxX = vertex.x;
            if (vertex.y < q.minY) q.minY = vertex.y;
            if (vertex.y > q.maxY) q.maxY = vertex.y;
          }
        }
      }
    }
  }
  // an icon fills the picture with the whole model; a creature stands on the feet row
  const fit = (q) => (centered
    ? (SIZE - 2 * PAD) / (fitWidth ? q.maxX - q.minX : Math.max(q.maxX - q.minX, q.maxY - q.minY))
    : Math.min((SIZE - 2 * PAD) / (q.maxX - q.minX), (FEET_ROW - PAD) / (q.maxY - q.minY)));
  const scale = fit(extent);
  // The section of a slot: the standing animations share one (same scale, same middle, feet on
  // the same row); a lying creature keeps the scale but is centered on itself and rests on that
  // row (smaller only if it would not fit).
  const framing = (s) => {
    // `own`: a clip that ends lying down (Death) is placed by its own extent too
    const alone = s.kind === "lying" || s.own;
    const q = alone ? perSlot[s.slot] : extent;
    return { scale: alone ? Math.min(scale, fit(q)) : scale, cx: (q.minX + q.maxX) / 2, cy: (q.minY + q.maxY) / 2, minY: q.minY, maxY: q.maxY };
  };
  const frame = (f) => {
    camera.left = f.cx - SIZE / 2 / f.scale;
    camera.right = f.cx + SIZE / 2 / f.scale;
    // fitWidth: a tall model (a banner on a long pole) fills the width and shows its top: the pole runs out at the bottom
    camera.bottom = fitWidth ? f.maxY + PAD / f.scale - SIZE / f.scale : centered ? f.cy - SIZE / 2 / f.scale : f.minY - (SIZE - FEET_ROW) / f.scale;
    camera.top = camera.bottom + SIZE / f.scale;
    camera.updateProjectionMatrix();
  };

  const gl = renderer.getContext();
  const raw = new Uint8Array(SIZE * SIZE * 4);
  const out = { files: new Map(), previews: new Map(), report: [], missing, scale, extent, perSlot };
  // What the game needs to know about this creature besides its pictures (spr/<stage><skin>meta.mgm):
  // where the mouth is (the food flies there), the box of the standing creature (what a stroke
  // touches) and the box of everything an animation draws (what the screen redraws).
  const boxes = { idle: null, all: null };
  const mouth = { x: null, y: null };
  for (const s of slots) {
    frame(framing(s));
    const all = new Uint8Array(SIZE * SIZE * 4 * s.count);
    for (let i = 0; i < s.count; i++) {
      onProgress(t("p_frames", { slot: s.slot, index: i + 1, count: s.count }), ++done, total);
      await breathe();
      pose(s, i);
      renderer.render(scene, camera);
      gl.readPixels(0, 0, SIZE, SIZE, gl.RGBA, gl.UNSIGNED_BYTE, raw);
      // WebGL reads from the bottom row up, the file wants the top row first
      for (let y = 0; y < SIZE; y++) {
        const at = (i * SIZE + y) * SIZE * 4;
        all.set(raw.subarray((SIZE - 1 - y) * SIZE * 4, (SIZE - y) * SIZE * 4), at);
        if (mirror) {
          // left to right (the picture section is the same on both sides of its middle)
          for (let x = 0; x < SIZE >> 1; x++) {
            for (let c = 0; c < 4; c++) {
              const a = at + x * 4 + c;
              const b = at + (SIZE - 1 - x) * 4 + c;
              const keep = all[a];
              all[a] = all[b];
              all[b] = keep;
            }
          }
        }
      }
    }
    const bytes = encoder.encode(all, SIZE, SIZE, s.count, s.fps);
    // the boxes and the mouth are for the creatures of the home screen (the 240 pictures); not for the egg or an enemy
    const box = stage.meta ? alphaBox(all, s.count) : null;
    if (box && s.slot === "idle") {
      boxes.idle = box;
      Object.assign(mouth, mouthFromPicture(all, box));
    }
    if (box && s.slot !== "hatch") boxes.all = boxes.all ? unionBox(boxes.all, box) : box;
    out.previews.set(s.slot, { rgba: all.slice(0, SIZE * SIZE * 4), width: SIZE, height: SIZE });
    const path = slotPath(model, s.slot);
    out.files.set(path, bytes);
    out.report.push({ slot: s.slot, clip: s.source.name, frames: s.count, fps: s.fps, bytes: bytes.length, path });
  }
  if (stage.meta && boxes.idle && boxes.all) {
    out.meta = creatureMeta(mouth, boxes);
    out.mouth = mouth;
    out.files.set(metaPath(model), new TextEncoder().encode(out.meta));
  }
  renderer.dispose();
  // a page makes a context for every model: let go of it now, the browser allows only a few at once
  renderer.forceContextLoss();
  return out;
}

/** The smallest box (x0, y0, x1, y1, end exclusive) around the visible pixels of all the frames, or null. */
function alphaBox(rgba, frames) {
  const frameBytes = SIZE * SIZE * 4;
  let box = null;
  for (let f = 0; f < frames; f++) {
    for (let y = 0; y < SIZE; y++) {
      for (let x = 0; x < SIZE; x++) {
        if (rgba[f * frameBytes + (y * SIZE + x) * 4 + 3] <= 24) continue;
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

const unionBox = (a, b) => ({ x0: Math.min(a.x0, b.x0), y0: Math.min(a.y0, b.y0), x1: Math.max(a.x1, b.x1), y1: Math.max(a.y1, b.y1) });

/**
 * Where the mouth is, from the picture of the first idle frame: these creatures face right, the
 * head is the upper middle part of the figure, its front (the snout) is the right-most visible
 * pixel in those rows, and the mouth sits a little inside of it, about half way down the figure.
 * A guess from the picture, not a measurement: the importer page shows it as a red dot so a
 * wrong one is seen at once.
 */
function mouthFromPicture(rgba, box) {
  const h = box.y1 - box.y0;
  let front = -1;
  for (let y = box.y0 + Math.round(0.3 * h); y < box.y0 + Math.round(0.62 * h); y++) {
    for (let x = SIZE - 1; x > front; x--) {
      if (rgba[(y * SIZE + x) * 4 + 3] > 24) { front = x; break; }
    }
  }
  return front < 0 ? { x: null, y: null } : { x: Math.max(0, front - 8), y: box.y0 + Math.round(0.5 * h) };
}

/** The text of the meta file: `mouth X Y`, `body X Y W H`, `anim X Y W H` in picture pixels. */
function creatureMeta(mouth, boxes) {
  const rect = (b, margin) => {
    const x0 = Math.max(0, b.x0 - margin);
    const y0 = Math.max(0, b.y0 - margin);
    return `${x0} ${y0} ${Math.min(SIZE, b.x1 + margin) - x0} ${Math.min(SIZE, b.y1 + margin) - y0}`;
  };
  const lines = ["MGM1"];
  if (mouth.x !== null) lines.push(`mouth ${mouth.x} ${mouth.y}`);
  lines.push(`body ${rect(boxes.idle, 4)}`, `anim ${rect(boxes.all, 6)}`);
  return lines.join("\n") + "\n";
}

/** A frame with straight alpha for a canvas (WebGL gives colors multiplied with alpha). */
export function toStraight(rgba) {
  const out = new Uint8ClampedArray(rgba.length);
  for (let i = 0; i < rgba.length; i += 4) {
    const a = rgba[i + 3];
    out[i + 3] = a;
    for (let c = 0; c < 3; c++) out[i + c] = a ? Math.min(255, Math.round((rgba[i + c] * 255) / a)) : 0;
  }
  return out;
}
