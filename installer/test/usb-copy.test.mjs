// Tests of installer/usb-copy.js against a fake board: run with `node --test installer/test/`.
import assert from "node:assert/strict";
import test from "node:test";
import zlib from "node:zlib";
import { checkFiles, copyFiles, crc32, frameFile, helloLine, Link, MAX_FILE, MAX_FILES, MAX_TOTAL, TransferError } from "../usb-copy.js";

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
 *   `dieAfterFiles`: the port goes away after that many files,
 *   `helloAnswerDelayMs` / `fileAnswerDelayMs`: the answers come that long after the line they answer
 *   (a board that is slow or still starting: the sender asks the hello again and gets several MGOK).
 */
function fakeBoard(options = {}) {
  const received = { hellos: 0, files: [], lines: [], done: false, aborted: false, bytesWritten: 0 };
  const queue = [];
  let waiting = null;
  let closed = false;
  const push = s => {
    queue.push(new TextEncoder().encode(s));
    if (waiting) { const w = waiting; waiting = null; w(); }
  };
  const pushAfter = (ms, s) => (ms ? setTimeout(() => push(s), ms).unref() : push(s));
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
        pushAfter(options.fileAnswerDelayMs ?? 0, ok ? "OK total=1 sd=1 draw=1 verify=1\n" : "ERR crc\n");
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
        pushAfter(options.helloAnswerDelayMs ?? 0, options.noCard ? "MGNOCARD\n" : "MGOK 1\n");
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
    writable: { getWriter: () => ({ async write(bytes) { if (closed) throw new Error("gone"); received.bytesWritten += bytes.length; feed(bytes); }, releaseLock() {} }) },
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

// --- the checks before the first byte (the board would refuse these, and an older firmware would read the data as commands) ---

const list = (n, size) => Array.from({ length: n }, (_, i) => ({ path: `bg/f${i}.mgi`, size, load: async () => { throw new Error("must not be loaded"); } }));

test("the limits are the ones of the board", () => {
  assert.equal(MAX_FILE, 4 * 1024 * 1024);
  assert.equal(MAX_TOTAL, 64 * 1024 * 1024);
  assert.equal(MAX_FILES, 1000);
});

test("checkFiles accepts what the board accepts, right up to the limits", () => {
  for (const path of ["bg/a0d.mgi", "spr/b0hatch.mgi", "icons/nenergy.mgi", "snd/menu.mgs", "font/default.mgf", "snd/a_b.mgs", "bg/12345678.abc"]) {
    checkFiles([{ path, size: 1 }]);
  }
  checkFiles(list(16, MAX_FILE)); // 64 MiB in 16 files of 4 MiB
  checkFiles(list(MAX_FILES, 0));
  checkFiles([]);
});

test("checkFiles refuses what the board would refuse, with an error of its own", () => {
  const fails = (files, code, details) =>
    assert.throws(() => checkFiles(files), (e) => e instanceof TransferError && e.code === code && Object.entries(details).every(([k, v]) => e.details[k] === v), code);
  for (const path of ["bg/TOOLONGNAME.mgi", "bg/toolongname.mgi", "../x.mgi", "bg/A0D.mgi", "other/a0d.mgi", "bg/a0d.mgif", "bg/a0d", "a0d.mgi", "bg/a b.mgi", "bg/a.b.mgi", "bg/sub/a0d.mgi", "/bg/a0d.mgi", "bg/ä.mgi", "bg/a0d.mgi\n", ""]) {
    fails([{ path, size: 1 }], "bad_path", { path });
  }
  fails([{ path: "bg/a0d.mgi", size: MAX_FILE + 1 }], "file_too_big", { path: "bg/a0d.mgi", size: MAX_FILE + 1, max: MAX_FILE });
  fails(list(17, MAX_FILE), "total_too_big", { total: 17 * MAX_FILE, max: MAX_TOTAL });
  fails(list(MAX_FILES + 1, 0), "too_many_files", { count: MAX_FILES + 1, max: MAX_FILES });
});

test("a list the board would refuse is reported before one byte is sent, not as 'no answer' after 25 seconds", async () => {
  for (const [files, code] of [
    [[sample("bg/TOOLONGNAME.mgi", 20, 1)], "bad_path"],
    [list(1, MAX_FILE + 1), "file_too_big"],
    [list(17, MAX_FILE), "total_too_big"],
    [list(MAX_FILES + 1, 0), "too_many_files"],
  ]) {
    const { port, received } = fakeBoard();
    await assert.rejects(copyFiles(port, files, {}, quick), (e) => e instanceof TransferError && e.code === code, code);
    assert.equal(received.bytesWritten, 0, `${code}: nothing was sent`);
    assert.equal(received.hellos, 0);
  }
});

test("a file whose data is bigger than announced is refused before its header goes out", async () => {
  const { port, received } = fakeBoard();
  const lie = { path: "bg/a0d.mgi", size: 10, load: async () => new Uint8Array(MAX_FILE + 1) };
  await assert.rejects(copyFiles(port, [sample("spr/egg.mgi", 100, 3), lie], {}, quick), (e) => e.code === "file_too_big" && e.details.path === "bg/a0d.mgi");
  assert.deepEqual(received.files.map((f) => f.path), ["spr/egg.mgi"]);
  assert.ok(!received.lines.some((l) => l.startsWith("PUT bg/a0d.mgi")), "no header of the refused file");
});

// --- a hello that is asked again and answered late ---

const slowBoard = { helloAnswerDelayMs: 250, fileAnswerDelayMs: 600 };
const slowTiming = { helloWaitMs: 3000, fileWaitMs: 5000, helloRetryMs: 100 };

test("a late and doubled MGOK is not taken for the answer to a file (a slow board that was asked the hello several times)", async () => {
  // the hello goes out at 0, 100 and 200 ms; the answers come at 250, 350 and 450 ms; the answer to the file 600 ms after the file
  const { port, received } = fakeBoard(slowBoard);
  const progress = [];
  await copyFiles(port, [sample("bg/a0d.mgi", 1000, 7), sample("spr/egg.mgi", 500, 11)], { progress: (p) => progress.push(p) }, slowTiming);
  assert.ok(received.hellos >= 2, "the hello was asked again");
  assert.deepEqual(received.files.map((f) => f.path), ["bg/a0d.mgi", "spr/egg.mgi"]);
  assert.ok(received.done);
  assert.ok(!received.aborted, "no ABORT because of an MGOK");
  assert.equal(progress.at(-1).index, 2);
});

test("stray MGOK lines do not hide the real answer: an error for a file is still reported with its reason", async () => {
  const { port, received } = fakeBoard({ ...slowBoard, failFile: 1 });
  await assert.rejects(copyFiles(port, [sample("bg/a0d.mgi", 1000, 7)], {}, slowTiming), (e) => e.code === "board" && e.details.reason === "crc");
  assert.ok(received.aborted);
});

test("while it waits for the answer to a file, a board that says nothing but MGOK is a timeout, not a hang", async () => {
  const { port } = fakeBoard({ helloAnswerDelayMs: 0, fileAnswerDelayMs: 100000 });
  await assert.rejects(copyFiles(port, [sample("bg/a0d.mgi", 10, 7)], {}, { helloWaitMs: 2000, fileWaitMs: 400, helloRetryMs: 100 }), (e) => e.code === "board" && e.details.reason === "timeout");
});

test("a port whose writer cannot be taken does not keep the reader locked", async () => {
  // real streams: a stream refuses to be released or closed while it is locked, as the ones of Web Serial do
  const readable = new ReadableStream();
  const writable = new WritableStream();
  const holder = writable.getWriter(); // the writer is taken already, so getWriter() in the Link throws
  assert.throws(() => new Link({ readable, writable }), TypeError);
  assert.equal(readable.locked, false, "the reader is let go of, the port can be closed");
  holder.releaseLock();
});
