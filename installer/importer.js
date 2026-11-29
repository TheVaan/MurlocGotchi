// The importer: a wow.export folder (glTF with animations and textures) to the sprite files of the
// game (`spr/<stage><skin><animation>.mgi`). Everything happens in the browser and nothing leaves
// it: the model is read from the files the player chose, the frames are rendered offscreen with
// three.js and encoded by the same Rust code the firmware reads them with (importer.wasm).
// No DOM in here, so a test can drive it (tools/importer/render-check.mjs).
import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";

/** Size of a creature frame in the game and the row its feet stand on (crates/ui layout). */
export const SIZE = 240;
export const FEET_ROW = 220;
/** Free space kept around the creature. */
const PAD = 8;

/**
 * The animations of the game and which animation of the model fills them. `clip` is the name
 * wow.export gives (`Stand (ID 0 variation 0)` is `Stand` and variation 0). A slot without a clip
 * in the model stays as the placeholder.
 */
export const SLOTS_BY_STAGE = {
  // baby murloc: it dances for joy and cowers when sad; it has no eating, sleeping or hatching
  // clip, so eating is the Stand variation in which the mouth opens, sleeping the last picture of
  // Death (lying on its side, breathing a little) and hatching a growing Stand
  b: [
    { slot: "idle", clip: "Stand", variation: 0, fps: 6 },
    { slot: "eat", clip: "Stand", variation: 3, fps: 6 },
    { slot: "play", clip: "EmoteDance", variation: 0, fps: 10 },
    { slot: "sad", clip: "Cower", variation: 0, fps: 4 },
    { slot: "sleep", clip: "Death", variation: 0, fps: 2, kind: "lying", count: 4 },
    { slot: "hatch", clip: "Stand", variation: 0, fps: 8, kind: "grow", count: 12 },
  ],
  // grown murloc: no dance in the model (a leap instead), and its Cower is a hasty run, so Stun
  // (hunched over) is the sad one; no eating clip either (its Stand variation 1 has to do)
  a: [
    { slot: "idle", clip: "Stand", variation: 0, fps: 4 },
    { slot: "eat", clip: "Stand", variation: 1, fps: 4 },
    { slot: "play", clip: "SpecialUnarmed", variation: 0, fps: 8 },
    { slot: "sad", clip: "Stun", variation: 0, fps: 3 },
    { slot: "sleep", clip: "Death", variation: 0, fps: 2, kind: "lying", count: 4 },
  ],
};

/**
 * The skin colors of the game and their fixed numbers (the file `spr/b3idle.mgi` is the pink
 * baby): the same list as `SKIN_COUNT` in crates/core. The firmware hatches only colors that are
 * on the card, and draws another one when a stage lacks a color.
 */
// The egg: a creature model of its own. `egg` is the wobbling egg of the start, `egg1` and `egg2`
// the egg after the first and the second tap; the model has no cracks of its own, so those are
// two moments of its hatching clip (Despawn: the lid lifts off). The files are named without a
// skin: `spr/egg.mgi`, `spr/egg1.mgi`, `spr/egg2.mgi`.
SLOTS_BY_STAGE.e = [
  { slot: "egg", clip: "Stand", variation: 0, fps: 6, kind: "wobble", count: 6 },
  { slot: "egg1", clip: "Despawn", variation: 0, fps: 0, kind: "still", at: 0.05, count: 1 },
  { slot: "egg2", clip: "Despawn", variation: 0, fps: 0, kind: "still", at: 0.1, count: 1 },
];

export const COLORS = ["blue", "green", "orange", "pink", "purple", "white", "gray", "black"];

/** Materials that are accessories (hat, stick): hidden unless the player asks for them. */
export const ACCESSORY_MATERIALS = ["tophat"];

/** Materials that are effects of the model (the dark ground plate and the water blobs of the egg): never drawn. */
export const EFFECT_MATERIALS = ["waterblobs1", "shockwave1"];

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

/**
 * What a model file is: `{ stage: "b" | "a", color, skin }`, or null when this importer does not
 * know it. `babymurloc_murlocbabypink.gltf` is the pink baby (`b`, skin 3); `murloc_sahauginskinblue.gltf`
 * the blue grown one (`a`); `murloc_sahauginskin.gltf` has no color in its name and is the green one.
 */
export function describeModel(gltfName) {
  const name = gltfName.toLowerCase();
  let stage = null;
  let color = null;
  let m;
  if ((m = /^babymurloc_murlocbaby([a-z]+)\.gltf$/.exec(name))) [stage, color] = ["b", m[1]];
  else if ((m = /^murloc_sahauginskin([a-z]*)\.gltf$/.exec(name))) [stage, color] = ["a", m[1] || "green"];
  if (name === "eggcreature01.gltf") return { stage: "e", color: null, skin: null };
  const skin = COLORS.indexOf(color);
  return stage && skin >= 0 ? { stage, color, skin } : null;
}

async function loadGltf(files, gltfName) {
  const urls = new Map([...files].map(([name, blob]) => [name.toLowerCase(), URL.createObjectURL(blob)]));
  const manager = new THREE.LoadingManager();
  manager.setURLModifier((u) => urls.get(baseName(u)) ?? u);
  try {
    return await new GLTFLoader(manager).parseAsync(await files.get(gltfName).text(), "");
  } finally {
    // the loader has read everything when parseAsync is done
    for (const u of urls.values()) URL.revokeObjectURL(u);
  }
}

/** The space the visible meshes take in the current pose (a hidden accessory must not count). */
function visibleBox(root) {
  const box = new THREE.Box3();
  root.traverse((o) => { if (o.isMesh && o.visible) box.expandByObject(o, true); });
  return box;
}

function findClip(gltf, { clip, variation }) {
  const want = `${clip} (ID `;
  return gltf.animations.find((a) => a.name.startsWith(want) && a.name.endsWith(`variation ${variation})`));
}

/**
 * Render the frames of every slot the model can fill and encode them.
 * `options`: `{ accessories: boolean, onProgress(text) }`. The files are named after the model:
 * `spr/<stage><skin><slot>.mgi` (see [`describeModel`]).
 * Returns `{ files: Map(path -> Uint8Array), previews: Map(slot -> { rgba, width, height }), report: [...] }`.
 */
export async function convert(files, gltfName, encoder, options = {}) {
  const { accessories = false, onProgress = () => {} } = options;
  const model = describeModel(gltfName);
  if (!model) throw new Error(`${gltfName}: Modell wird noch nicht unterstützt`);
  const SLOTS = SLOTS_BY_STAGE[model.stage];
  onProgress("Modell wird gelesen");
  const gltf = await loadGltf(files, gltfName);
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
  const slots = SLOTS.map((s) => ({ ...s, source: findClip(gltf, s) })).filter((s) => s.source);
  const missing = SLOTS.filter((s) => !findClip(gltf, s)).map((s) => s.slot);
  for (const s of slots) s.count = s.count ?? Math.max(2, Math.round(s.source.duration * s.fps));

  // One fixed picture section for the whole creature (not per animation): the union of the
  // space it takes in any frame of any animation, seen from the 3/4 view the game uses.
  const dir = new THREE.Vector3(Math.sin(0.5), 0.25, Math.cos(0.5)).normalize();
  const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.01, 200);
  // A slot is a clip played from the start, or: `lying` (the last picture of the clip, with a
  // slow breathing), `grow` (the clip while the creature grows from small, with a little
  // overshoot, to its size: the hatching).
  const pose = (s, i) => {
    mixer.stopAllAction();
    mixer.clipAction(s.source).reset().play();
    let t = i / s.fps;
    let k = 1;
    if (s.kind === "still") {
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
      onProgress(`Ausschnitt: ${s.slot} ${i + 1}/${s.count}`);
      pose(s, i);
      for (const { mesh, vertices } of parts) {
        for (const v of vertices) {
          // the real, animated position of the vertex, seen from the camera
          (mesh.isSkinnedMesh ? mesh.getVertexPosition(v, vertex) : vertex.fromBufferAttribute(mesh.geometry.attributes.position, v))
            .applyMatrix4(mesh.matrixWorld).applyMatrix4(view);
          // the common section follows the standing animations; a lying creature and a growing
          // one get their place from those (the growing one ends as the standing one)
          for (const q of s.kind === "lying" || s.kind === "grow" ? [perSlot[s.slot]] : [extent, perSlot[s.slot]]) {
            if (vertex.x < q.minX) q.minX = vertex.x;
            if (vertex.x > q.maxX) q.maxX = vertex.x;
            if (vertex.y < q.minY) q.minY = vertex.y;
            if (vertex.y > q.maxY) q.maxY = vertex.y;
          }
        }
      }
    }
  }
  const fit = (q) => Math.min((SIZE - 2 * PAD) / (q.maxX - q.minX), (FEET_ROW - PAD) / (q.maxY - q.minY));
  const scale = fit(extent);
  // The section of a slot: the standing animations share one (same scale, same middle, feet on
  // the same row); a lying creature keeps the scale but is centered on itself and rests on that
  // row (smaller only if it would not fit).
  const framing = (s) => {
    const q = s.kind === "lying" ? perSlot[s.slot] : extent;
    return { scale: s.kind === "lying" ? Math.min(scale, fit(q)) : scale, cx: (q.minX + q.maxX) / 2, minY: q.minY };
  };
  const frame = (f) => {
    camera.left = f.cx - SIZE / 2 / f.scale;
    camera.right = f.cx + SIZE / 2 / f.scale;
    camera.bottom = f.minY - (SIZE - FEET_ROW) / f.scale;
    camera.top = camera.bottom + SIZE / f.scale;
    camera.updateProjectionMatrix();
  };

  const gl = renderer.getContext();
  const raw = new Uint8Array(SIZE * SIZE * 4);
  // the files of the egg have no stage and skin in their names
  const fileFor = (slot) => (model.stage === "e" ? `spr/${slot}.mgi` : `spr/${model.stage}${model.skin}${slot}.mgi`);
  const out = { files: new Map(), previews: new Map(), report: [], missing, scale, extent, perSlot };
  for (const s of slots) {
    frame(framing(s));
    const all = new Uint8Array(SIZE * SIZE * 4 * s.count);
    for (let i = 0; i < s.count; i++) {
      onProgress(`Bilder: ${s.slot} ${i + 1}/${s.count}`);
      pose(s, i);
      renderer.render(scene, camera);
      gl.readPixels(0, 0, SIZE, SIZE, gl.RGBA, gl.UNSIGNED_BYTE, raw);
      // WebGL reads from the bottom row up, the file wants the top row first
      for (let y = 0; y < SIZE; y++) {
        all.set(raw.subarray((SIZE - 1 - y) * SIZE * 4, (SIZE - y) * SIZE * 4), (i * SIZE + y) * SIZE * 4);
      }
    }
    const bytes = encoder.encode(all, SIZE, SIZE, s.count, s.fps);
    out.previews.set(s.slot, { rgba: all.slice(0, SIZE * SIZE * 4), width: SIZE, height: SIZE });
    const path = fileFor(s.slot);
    out.files.set(path, bytes);
    out.report.push({ slot: s.slot, clip: s.source.name, frames: s.count, fps: s.fps, bytes: bytes.length, path });
  }
  renderer.dispose();
  return out;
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
