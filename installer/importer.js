// The importer: a wow.export folder (glTF with animations and textures) to the sprite files of the
// game (`spr/<stage><skin><animation>.mgi`). Everything happens in the browser and nothing leaves
// it: the model is read from the files the player chose, the frames are rendered offscreen with
// three.js and encoded by the same Rust code the firmware reads them with (importer.wasm).
// No DOM in here, so a test can drive it (tools/importer/render-check.mjs).
import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { COLORS, SHEETS, STAGES, SLOTS_BY_STAGE, pickClip, sampleAt, slotFrames, slotPath, slotsFor, speedOf, metaPath } from "./import-slots.js";
import { alphaBox, unionBox, mouthFromPicture, feetFromPictures, headTopNear, headFromTopRows, lyingHeadFromPicture, meanPoint, shieldFromBody, boxRect, creatureMeta } from "./import-measure.js";
import { describeModel, plainKey, urlKey } from "./import-rules.js";
import { t } from "./i18n.js";
import "./text-import.js";

// The slot tables (which animation fills which picture), the colors and the names of the files are
// in import-slots.js, the rules that tell what a file is in import-rules.js; kept exported from here
// as before.
export { COLORS, SLOTS_BY_STAGE, describeModel };

/** Size of a creature frame in the game and the row its feet stand on (crates/ui layout). */
export const SIZE = SHEETS.creature.size;
export const FEET_ROW = SHEETS.creature.feetRow;

/** How long the pose of the evolution lasts in the game (`EVOLVE_MS` in crates/ui/src/app.rs): what is longer is cut off. */
export const EVOLVE_SECONDS = 2.4;

/**
 * The encoder as WebAssembly: `encode(rgba, width, height, frames, fps)` returns the .mgi bytes. `source` is the address of
 * importer.wasm or an instance of it that is made already (the font encoder can share it).
 */
export async function loadEncoder(source) {
  const instance = typeof source === "string" ? (await WebAssembly.instantiateStreaming(fetch(source))).instance : source;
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
  for (const name of greyFor) if (!urls.has(name.toLowerCase())) urls.set(plainKey(name), grey());
  const manager = new THREE.LoadingManager();
  manager.setURLModifier((u) => urls.get(urlKey(u)) ?? u);
  try {
    return await new GLTFLoader(manager).parseAsync(await files.get(gltfName).text(), "");
  } finally {
    // the loader has read everything when parseAsync is done
    for (const u of urls.values()) if (u !== greyPng) URL.revokeObjectURL(u);
  }
}

/**
 * The bone of the head of a model: a node with "head" in its name (the retail murlocs have
 * `bone_Head`, and `bone_Head_p` above it, the pivot), the one that is no pivot. Null if the model has none.
 */
export function findHeadBone(root) {
  let best = null;
  root.traverse((o) => {
    if (!/head/i.test(o.name || "")) return;
    if (!best || (/_p$/i.test(best.name) && !/_p$/i.test(o.name))) best = o;
  });
  return best;
}

/** A point of the scene in the pixels of the picture the camera sees (top row first), or null if the camera does not see it. */
function toPicture(point, camera, size) {
  const p = point.clone().project(camera);
  const x = ((p.x + 1) / 2) * size;
  const y = ((1 - p.y) / 2) * size;
  return p.z > 1 || !Number.isFinite(x) || !Number.isFinite(y) ? null : { x, y };
}

/** The space the visible meshes take in the current pose (a hidden accessory must not count). */
function visibleBox(root) {
  const box = new THREE.Box3();
  root.traverse((o) => { if (o.isMesh && o.visible) box.expandByObject(o, true); });
  return box;
}

/**
 * Let go of what a loaded model holds: geometries, materials, textures, the skeletons, and the decoded pictures of the
 * textures (an ImageBitmap keeps its pixels until it is closed, and a page converts many models one after the other).
 */
function disposeModel(root) {
  const seen = new Set();
  root.traverse((o) => {
    o.geometry?.dispose();
    o.skeleton?.dispose();
    for (const m of [].concat(o.material ?? [])) {
      if (seen.has(m)) continue;
      seen.add(m);
      for (const v of Object.values(m)) {
        if (!v?.isTexture) continue;
        v.dispose();
        v.source?.data?.close?.();
      }
      m.dispose();
    }
  });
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
  // Whatever happens below (a model without animation, an encoder that refuses, a bug): the WebGL context and what the
  // model holds are let go of at the end. A page makes a context for every model and the browser allows only a few at once.
  let renderer = null;
  try {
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
    renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true, preserveDrawingBuffer: true });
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
    // A slot is a clip played from the start, or spread over the whole clip (`sweep`, `loop`: the time
    // compression), one moment (`still`), `lying` (the last picture of the clip, with a slow breathing),
    // `grow` (the hatching: the model grows from small to its size). Which time, scale and tilt picture
    // `i` gets, and the reversing, is `sampleAt` (import-slots.js).
    const pose = (s, i) => {
      mixer.stopAllAction();
      mixer.clipAction(s.source).reset().play();
      const { t, k, tilt } = sampleAt(s, i, s.source.duration);
      root.rotation.z = tilt;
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
    // widen an extent by a point (the hottest loop of the import: every vertex of every picture, so nothing is allocated here)
    const include = (q, p) => {
      if (p.x < q.minX) q.minX = p.x;
      if (p.x > q.maxX) q.maxX = p.x;
      if (p.y < q.minY) q.minY = p.y;
      if (p.y > q.maxY) q.maxY = p.y;
    };
    const perSlot = {};
    for (const s of slots) {
      const own = (perSlot[s.slot] = emptyExtent());
      // the common section follows the standing animations; a lying creature and a growing
      // one get their place from those (the growing one ends as the standing one)
      const shared = s.kind === "lying" || s.kind === "grow" || s.option || s.apart ? null : extent;
      for (let i = 0; i < s.count; i++) {
        onProgress(t("p_section", { slot: s.slot, index: i + 1, count: s.count }), ++done, total);
        await breathe();
        pose(s, i);
        for (const { mesh, vertices } of parts) {
          for (const v of vertices) {
            // the real, animated position of the vertex, seen from the camera
            (mesh.isSkinnedMesh ? mesh.getVertexPosition(v, vertex) : vertex.fromBufferAttribute(mesh.geometry.attributes.position, v))
              .applyMatrix4(mesh.matrixWorld).applyMatrix4(view);
            if (shared) include(shared, vertex);
            include(own, vertex);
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
    // The top of the head in the slots where the game wants it (the standing head, the lying one, the
    // bowed one): from the bone of the head of the model, seen by the same camera as the picture, then
    // straight up to the top of the figure (`headTopNear`); a model without such a bone: the picture alone.
    const headBone = stage.meta ? findHeadBone(root) : null;
    const HEAD_LINE = { idle: "head", sleep: "headSleep", stun: "headSick" };
    const heads = { head: null, headSleep: null, headSick: null };
    let feetX = null;
    const boneAt = new THREE.Vector3();
    for (const s of slots) {
      frame(framing(s));
      const all = new Uint8Array(SIZE * SIZE * 4 * s.count);
      const headPoints = [];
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
        if (headBone && HEAD_LINE[s.slot]) {
          const p = toPicture(headBone.getWorldPosition(boneAt), camera, SIZE);
          headPoints.push(p && headTopNear(all, i, SIZE, p.x, p.y));
        }
      }
      const bytes = encoder.encode(all, SIZE, SIZE, s.count, s.fps);
      // the boxes and the mouth are for the creatures of the home screen (the 240 pictures); not for the egg or an enemy
      const box = stage.meta ? alphaBox(all, s.count, SIZE) : null;
      if (box && s.slot === "idle") {
        boxes.idle = box;
        Object.assign(mouth, mouthFromPicture(all, box, SIZE));
        feetX = feetFromPictures(all, s.count, SIZE);
      }
      if (box && s.slot !== "hatch") boxes.all = boxes.all ? unionBox(boxes.all, box) : box;
      if (box && HEAD_LINE[s.slot]) {
        // the bone gives it; where it does not (no bone, or it hides), the picture of the first frame
        const fallback = s.slot === "sleep" ? lyingHeadFromPicture(all, 0, SIZE, feetX ?? SIZE / 2) : headFromTopRows(all, 0, SIZE);
        heads[HEAD_LINE[s.slot]] = meanPoint(headPoints, s.count) ?? fallback;
      }
      out.previews.set(s.slot, { rgba: all.slice(0, SIZE * SIZE * 4), width: SIZE, height: SIZE });
      const path = slotPath(model, s.slot);
      out.files.set(path, bytes);
      out.report.push({
        slot: s.slot, clip: s.source.name, frames: s.count, fps: s.fps, bytes: bytes.length, path,
        seconds: s.fps > 0 ? s.count / s.fps : 0, speed: speedOf(s, s.source.duration), reversed: !!s.reverse, compacted: !!s.compacted,
      });
    }
    // The pose of the evolution lasts 2.4 s (EVOLVE_MS in crates/ui): what is longer is cut off by the game.
    out.warnings = out.report.filter((r) => r.slot === "evolve" && r.seconds > EVOLVE_SECONDS).map((r) => t("warn_evolve_long", { seconds: r.seconds.toFixed(1) }));
    if (stage.meta && boxes.idle && boxes.all) {
      const body = boxRect(boxes.idle, 4, SIZE);
      const measure = {
        mouth, body, anim: boxRect(boxes.all, 6, SIZE),
        // the ground between the feet: the middle of the feet when standing (the section of the standing pictures is
        // centered on the figure, so about the middle of the picture), the feet row of the section (also for the lying one)
        feet: { x: feetX ?? SIZE / 2, y: FEET_ROW },
        head: heads.head, headSleep: heads.headSleep, headSick: heads.headSick,
        shield: shieldFromBody(body, SIZE),
        slots: out.report.map((r) => r.slot),
      };
      out.meta = creatureMeta(measure);
      out.mouth = mouth;
      out.measure = measure;
      out.files.set(metaPath(model), new TextEncoder().encode(out.meta));
    }
    return out;
  } finally {
    disposeModel(root);
    if (renderer) {
      renderer.dispose();
      renderer.forceContextLoss();
    }
  }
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
