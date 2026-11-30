// File helpers of the importer page that need neither the DOM nor three.js (node tests them with
// fakes, tools/importer/rules.test.mjs): reading a dropped folder, a ZIP file of the result and
// writing the result into a folder of the computer (File System Access API).
import { crc32 } from "./usb-copy.js";

// ---- a dropped folder ----

/**
 * The files of a dropped item: a `FileSystemEntry` (from `DataTransferItem.webkitGetAsEntry()`).
 * Reads folders recursively and returns `[{ path, file }]` (`path` starts with the dropped folder's
 * name like `webkitRelativePath` does, so `entriesFromFiles` of import-rules.js can take it).
 * `entry.file` and `readEntries` are callback based; a folder is read until it says it is empty
 * (one call gives at most about 100 entries).
 */
export async function readEntryTree(entry, prefix = "") {
  const path = prefix + entry.name;
  if (entry.isFile) {
    const file = await new Promise((resolve, reject) => entry.file(resolve, reject));
    return [{ path, file }];
  }
  if (!entry.isDirectory) return [];
  const reader = entry.createReader();
  const children = [];
  for (;;) {
    const batch = await new Promise((resolve, reject) => reader.readEntries(resolve, reject));
    if (!batch.length) break;
    children.push(...batch);
  }
  const out = [];
  for (const child of children) out.push(...(await readEntryTree(child, path + "/")));
  return out;
}

/** Give dropped files the `relativePath` that `entriesFromFiles` reads (a File has a read-only `webkitRelativePath`). */
export const droppedFiles = (found) => found.map(({ path, file }) => Object.assign(file, { relativePath: path }));

// ---- ZIP ----

const u16 = (v, o, n) => v.setUint16(o, n, true);
const u32 = (v, o, n) => v.setUint32(o, n >>> 0, true);

/**
 * A ZIP file with the files stored (not compressed: the sprites are RLE coded already and do not
 * shrink): `files` is a Map or a list of `[path, Uint8Array]`. Paths are UTF-8 with `/`.
 * `date` is the time of the files (default: now); the ZIP format has 2 s steps from 1980.
 */
export function makeZip(files, date = new Date()) {
  const dosTime = (date.getHours() << 11) | (date.getMinutes() << 5) | (date.getSeconds() >> 1);
  const dosDate = ((date.getFullYear() - 1980) << 9) | ((date.getMonth() + 1) << 5) | date.getDate();
  const enc = new TextEncoder();
  const parts = [];
  const central = [];
  let offset = 0;
  for (const [path, bytes] of files) {
    const name = enc.encode(path);
    const crc = crc32(bytes);
    const local = new Uint8Array(30 + name.length);
    const lv = new DataView(local.buffer);
    u32(lv, 0, 0x04034b50);
    u16(lv, 4, 20); // version needed
    u16(lv, 6, 0x0800); // flags: UTF-8 names
    u16(lv, 8, 0); // method: stored
    u16(lv, 10, dosTime);
    u16(lv, 12, dosDate);
    u32(lv, 14, crc);
    u32(lv, 18, bytes.length);
    u32(lv, 22, bytes.length);
    u16(lv, 26, name.length);
    u16(lv, 28, 0);
    local.set(name, 30);
    const head = new Uint8Array(46 + name.length);
    const hv = new DataView(head.buffer);
    u32(hv, 0, 0x02014b50);
    u16(hv, 4, 20); // made by
    u16(hv, 6, 20); // needed
    u16(hv, 8, 0x0800);
    u16(hv, 10, 0);
    u16(hv, 12, dosTime);
    u16(hv, 14, dosDate);
    u32(hv, 16, crc);
    u32(hv, 20, bytes.length);
    u32(hv, 24, bytes.length);
    u16(hv, 28, name.length);
    u32(hv, 42, offset); // offset of the local header
    head.set(name, 46);
    parts.push(local, bytes);
    central.push(head);
    offset += local.length + bytes.length;
  }
  const centralSize = central.reduce((n, c) => n + c.length, 0);
  const end = new Uint8Array(22);
  const ev = new DataView(end.buffer);
  u32(ev, 0, 0x06054b50);
  u16(ev, 8, central.length);
  u16(ev, 10, central.length);
  u32(ev, 12, centralSize);
  u32(ev, 16, offset);
  const all = new Uint8Array(offset + centralSize + 22);
  let at = 0;
  for (const p of [...parts, ...central, end]) { all.set(p, at); at += p.length; }
  return all;
}

/** The files of a ZIP made by `makeZip` (stored only): `Map(path -> bytes)`; throws when it is not valid. For tests. */
export function readZip(zip) {
  const v = new DataView(zip.buffer, zip.byteOffset, zip.byteLength);
  const end = zip.length - 22;
  if (v.getUint32(end, true) !== 0x06054b50) throw new Error("not a ZIP file");
  const count = v.getUint16(end + 10, true);
  let at = v.getUint32(end + 16, true);
  const out = new Map();
  for (let i = 0; i < count; i++) {
    if (v.getUint32(at, true) !== 0x02014b50) throw new Error("ZIP central directory is broken");
    const crc = v.getUint32(at + 16, true);
    const size = v.getUint32(at + 24, true);
    const nameLength = v.getUint16(at + 28, true);
    const local = v.getUint32(at + 42, true);
    const name = new TextDecoder().decode(zip.subarray(at + 46, at + 46 + nameLength));
    const dataAt = local + 30 + v.getUint16(local + 26, true) + v.getUint16(local + 28, true);
    const bytes = zip.slice(dataAt, dataAt + size);
    if (crc32(bytes) !== crc) throw new Error(`${name}: CRC does not match`);
    out.set(name, bytes);
    at += 46 + nameLength;
  }
  return out;
}

// ---- a folder of the computer ----

/**
 * Write the files below a directory handle (`showDirectoryPicker()` of the File System Access API;
 * Chrome and Edge): `files` as for `makeZip`. Folders are made as needed, existing files are
 * replaced. Returns the number of files written.
 */
export async function writeFilesToDirectory(root, files) {
  let n = 0;
  for (const [path, bytes] of files) {
    const parts = path.split("/");
    let dir = root;
    for (const p of parts.slice(0, -1)) dir = await dir.getDirectoryHandle(p, { create: true });
    const handle = await dir.getFileHandle(parts[parts.length - 1], { create: true });
    const w = await handle.createWritable();
    await w.write(bytes);
    await w.close();
    n += 1;
  }
  return n;
}
