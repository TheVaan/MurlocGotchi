// Tests of installer/usb-copy.js against a fake board: run with `node --test installer/test/`.
import assert from "node:assert/strict";
import test from "node:test";
import zlib from "node:zlib";
import { copyFiles, crc32, frameFile, helloLine, TransferError } from "../usb-copy.js";

const text = bytes => new TextDecoder().decode(bytes);

test("the CRC is the standard CRC-32 and the same as the one of zlib", () => {
  assert.equal(crc32(new TextEncoder().encode("123456789")), 0xCBF43926);
  const bytes = Uint8Array.from({ length: 256 }, (_, i) => i);
  assert.equal(crc32(bytes), 0x29058C73); // zlib.crc32(bytes(range(256))) in Python
  const big = Uint8Array.from({ length: 100000 }, (_, i) => (i * 31 + 7) & 255);
  if (zlib.crc32) assert.equal(crc32(big), zlib.crc32(big));
  assert.equal(crc32(new Uint8Array(0)), 0);
});

test("a file goes on the wire as a header line, the data and the CRC little endian", () => {
  const data = new Uint8Array([1, 2, 3, 4, 5]);
  const [header, body, trailer] = frameFile("bg/a0d.mgi", data);
  assert.equal(text(header), "PUT bg/a0d.mgi 5\n");
  assert.deepEqual([...body], [1, 2, 3, 4, 5]);
  const crc = crc32(data);
  assert.deepEqual([...trailer], [crc & 255, (crc >>> 8) & 255, (crc >>> 16) & 255, crc >>> 24]);
  assert.equal(text(helloLine(69, 6591112)), "MGXFER1 69 6591112\n");
});

/**
 * A fake serial port with a board behind it: it understands the protocol the way the firmware
 * does and answers like it. `options` change its behaviour:
 *   noise: lines of log text it sends first, `dropHellos`: how many hellos it ignores,
 *   noCard: answer the hello with MGNOCARD, `failFile`: the n-th file (1-based) gets `ERR crc`,
 *   `dieAfterFiles`: the port goes away after that many files.
 */
function fakeBoard(options = {}) {
  const received = { hellos: 0, files: [], lines: [], done: false, aborted: false };
  const queue = [];
  let waiting = null;
  let closed = false;
  const push = s => {
    queue.push(new TextEncoder().encode(s));
    if (waiting) { const w = waiting; waiting = null; w(); }
  };
  let buffer = [];
  let file = null; // { path, size, got: [] }
  let dropped = options.dropHellos ?? 0;
  const lineOf = () => {
    const i = buffer.indexOf(10);
    if (i < 0) return null;
    const line = text(Uint8Array.from(buffer.slice(0, i)));
    buffer = buffer.slice(i + 1);
    return line;
  };
  const feed = bytes => {
    buffer.push(...bytes);
    for (;;) {
      if (file) {
        if (buffer.length < file.size + 4) return;
        const data = Uint8Array.from(buffer.slice(0, file.size));
        const crc = Uint8Array.from(buffer.slice(file.size, file.size + 4));
        buffer = buffer.slice(file.size + 4);
        const sent = (crc[0] | (crc[1] << 8) | (crc[2] << 16) | (crc[3] << 24)) >>> 0;
        const ok = sent === crc32(data) && !(options.failFile === received.files.length + 1);
        received.files.push({ path: file.path, data, crcOk: sent === crc32(data) });
        file = null;
        push(ok ? "OK total=1 sd=1 draw=1 verify=1\n" : "ERR crc\n");
        if (options.dieAfterFiles === received.files.length) { closed = true; push(""); }
        continue;
      }
      const line = lineOf();
      if (line === null) return;
      received.lines.push(line);
      const words = line.split(" ");
      if (words[0] === "MGXFER1") {
        received.hellos++;
        if (dropped > 0) { dropped--; continue; }
        push(options.noCard ? "MGNOCARD\n" : "MGOK 1\n");
      } else if (words[0] === "PUT") {
        file = { path: words[1], size: Number(words[2]) };
      } else if (words[0] === "DONE") {
        received.done = true;
        push("OK\n");
      } else if (words[0] === "ABORT") {
        received.aborted = true;
      } else {
        push("ERR bad\n");
      }
    }
  };
  if (options.noise) push(options.noise);
  const port = {
    readable: {
      getReader: () => ({
        async read() {
          for (;;) {
            if (queue.length) { const value = queue.shift(); if (value.length) return { value, done: false }; }
            if (closed) return { value: undefined, done: true };
            await new Promise(r => { waiting = r; });
          }
        },
        async cancel() { closed = true; if (waiting) { const w = waiting; waiting = null; w(); } },
        releaseLock() {},
      }),
    },
    writable: { getWriter: () => ({ async write(bytes) { if (closed) throw new Error("gone"); feed(bytes); }, releaseLock() {} }) },
    async close() { closed = true; },
  };
  return { port, received };
}

const sample = (path, n, seed) => ({ path, size: n, load: async () => Uint8Array.from({ length: n }, (_, i) => (i * seed + 3) & 255) });
const files = () => [sample("bg/a0d.mgi", 100000, 7), sample("spr/egg.mgi", 1234, 11), sample("icons/heart.mgi", 0, 1), sample("font/default.mgf", 764, 5)];
const quick = { helloWaitMs: 6000, fileWaitMs: 3000 };

test("all files arrive complete, in order, with a good CRC, and the transfer ends with DONE", async () => {
  const { port, received } = fakeBoard({ noise: "boot: ESP-IDF\r\nI (1) game start: loaded\r\n" });
  const progress = [];
  await copyFiles(port, files(), { progress: p => progress.push(p) }, quick);
  assert.equal(received.hellos, 1);
  assert.equal(received.lines[0], "MGXFER1 4 101998");
  assert.deepEqual(received.files.map(f => f.path), ["bg/a0d.mgi", "spr/egg.mgi", "icons/heart.mgi", "font/default.mgf"]);
  for (const [i, f] of files().entries()) {
    assert.deepEqual([...received.files[i].data], [...(await f.load())]);
    assert.ok(received.files[i].crcOk);
  }
  assert.ok(received.done);
  const last = progress.at(-1);
  assert.deepEqual([last.index, last.count, last.bytesDone, last.bytesTotal], [4, 4, 101998, 101998]);
  for (let i = 1; i < progress.length; i++) assert.ok(progress[i].bytesDone >= progress[i - 1].bytesDone, "the progress never goes back");
});

test("a hello that gets lost (or the board is still starting) is asked again", async () => {
  const { port, received } = fakeBoard({ dropHellos: 2 });
  await copyFiles(port, [sample("snd/tap.mgs", 972, 3)], {}, { helloWaitMs: 12000, fileWaitMs: 3000 });
  assert.equal(received.hellos, 3);
  assert.equal(received.files.length, 1);
});

test("a board without a card is reported and no file is sent", async () => {
  const { port, received } = fakeBoard({ noCard: true });
  await assert.rejects(copyFiles(port, files(), {}, quick), e => e instanceof TransferError && e.code === "no_card");
  assert.equal(received.files.length, 0);
});

test("a board that never answers is reported", async () => {
  const { port } = fakeBoard({ dropHellos: 1000 });
  await assert.rejects(copyFiles(port, files(), {}, { helloWaitMs: 2000, fileWaitMs: 1000 }), e => e.code === "no_answer");
});

test("an error from the board stops the transfer, names the file and sends ABORT", async () => {
  const { port, received } = fakeBoard({ failFile: 2 });
  await assert.rejects(copyFiles(port, files(), {}, quick), e => e.code === "board" && e.details.path === "spr/egg.mgi" && e.details.reason === "crc");
  assert.equal(received.files.length, 2);
  assert.ok(received.aborted);
  assert.ok(!received.done);
});

test("a port that goes away in the middle is reported", async () => {
  const { port } = fakeBoard({ dieAfterFiles: 1 });
  await assert.rejects(copyFiles(port, files(), {}, quick), e => e.code === "lost");
});
