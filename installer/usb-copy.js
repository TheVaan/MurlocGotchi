// Copy the asset files to the SD card in the board over the USB serial line (Web Serial).
// The protocol is the one of crates/transfer (and of tools/installer/usb-copy.py): a hello line,
// then for every file `PUT path size`, the data and its CRC-32, and the board answers `OK` or
// `ERR reason` after each file (it writes the file, reads it back from the card and compares).
// No DOM in here, so it can be tested in Node with a fake port.

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

/** CRC-32 (zip, png) of a byte array, as an unsigned number. */
export function crc32(bytes) {
  let c = 0xFFFFFFFF;
  for (let i = 0; i < bytes.length; i++) c = CRC_TABLE[(c ^ bytes[i]) & 0xFF] ^ (c >>> 8);
  return (c ^ 0xFFFFFFFF) >>> 0;
}

const encoder = new TextEncoder();

/** The hello line. */
export function helloLine(files, bytes) {
  return encoder.encode(`MGXFER1 ${files} ${bytes}\n`);
}

/** The pieces of one file on the wire: the header line, the data, the CRC (4 bytes, little endian). */
export function frameFile(path, data) {
  const crc = crc32(data);
  const trailer = new Uint8Array([crc & 0xFF, (crc >>> 8) & 0xFF, (crc >>> 16) & 0xFF, (crc >>> 24) & 0xFF]);
  return [encoder.encode(`PUT ${path} ${data.length}\n`), data, trailer];
}

// The limits of the board (crates/transfer: MAX_FILE, MAX_TOTAL, MAX_FILES, valid_path). A list that breaks them
// is refused here, before one byte is sent: the board would refuse the PUT, and a firmware without the
// swallowing of a refused file (0.1.2) would read the data as commands.
export const MAX_FILE = 4 * 1024 * 1024;
export const MAX_TOTAL = 64 * 1024 * 1024;
export const MAX_FILES = 1000;
/** folder/name.ext: the folder one of the asset folders, 1 to 8 of a-z 0-9 _ for the name, 1 to 3 of a-z 0-9 for the extension. */
const PATH = /^(?:bg|spr|icons|snd|font)\/[a-z0-9_]{1,8}\.[a-z0-9]{1,3}$/;

/** Something went wrong; `code` says what (the page has a text for each). */
export class TransferError extends Error {
  constructor(code, details = {}) {
    super(code);
    this.code = code;
    this.details = details;
  }
}

/**
 * Checks `files` ([{ path, size }]) against the rules of the board. Throws a [`TransferError`]: `too_many_files`
 * ({ count, max }), `bad_path` ({ path }), `file_too_big` ({ path, size, max }), `total_too_big` ({ total, max }).
 */
export function checkFiles(files) {
  if (files.length > MAX_FILES) throw new TransferError("too_many_files", { count: files.length, max: MAX_FILES });
  let total = 0;
  for (const f of files) {
    if (!PATH.test(f.path)) throw new TransferError("bad_path", { path: f.path });
    if (f.size > MAX_FILE) throw new TransferError("file_too_big", { path: f.path, size: f.size, max: MAX_FILE });
    total += f.size;
  }
  if (total > MAX_TOTAL) throw new TransferError("total_too_big", { total, max: MAX_TOTAL });
}

const sleep = ms => new Promise(r => setTimeout(r, ms));
const ANSWER = /^(MGOK|MGNOCARD|OK|ERR)\b/;

/** A serial port with reading of answer lines (the game's own log lines in between are skipped). */
export class Link {
  constructor(port) {
    this.port = port;
    this.reader = port.readable.getReader();
    try {
      this.writer = port.writable.getWriter();
    } catch (e) {
      // a port that cannot be written to (its stream is missing or locked): do not keep the reader locked, or
      // the port can not be closed afterwards
      this.reader.releaseLock();
      throw e;
    }
    this.text = "";
    this.wake = null;
    this.ended = false;
    this.decoder = new TextDecoder("latin1");
    this.pump();
  }

  async pump() {
    try {
      for (;;) {
        const { value, done } = await this.reader.read();
        if (done) break;
        this.text += this.decoder.decode(value, { stream: true });
        this.notify();
      }
    } catch (e) {
      /* the port went away: lines() ends */
    }
    this.ended = true;
    this.notify();
  }

  notify() {
    if (this.wake) {
      const w = this.wake;
      this.wake = null;
      w();
    }
  }

  /** The next answer line, or null after `timeoutMs`. Throws `lost` if the port went away. */
  async line(timeoutMs) {
    const end = Date.now() + timeoutMs;
    for (;;) {
      let i;
      while ((i = this.text.indexOf("\n")) >= 0) {
        const raw = this.text.slice(0, i).replace(/\r/g, "");
        this.text = this.text.slice(i + 1);
        if (ANSWER.test(raw)) return raw;
      }
      if (this.ended) throw new TransferError("lost");
      const left = end - Date.now();
      if (left <= 0) return null;
      await Promise.race([new Promise(r => { this.wake = r; }), sleep(left)]);
    }
  }

  /**
   * The answer to a file (or to DONE), or null after `timeoutMs`. MGOK lines are skipped: a hello that was asked
   * again while the board was slow is answered by the board once for each time, and the extra MGOK come
   * in between (the board has answered the hello long ago, this is not the answer to what was sent after it).
   */
  async answer(timeoutMs) {
    const end = Date.now() + timeoutMs;
    for (;;) {
      const line = await this.line(Math.max(0, end - Date.now()));
      if (line === null || !line.startsWith("MGOK")) return line;
    }
  }

  async write(bytes) {
    try {
      for (let at = 0; at < bytes.length; at += 16384) await this.writer.write(bytes.subarray(at, at + 16384));
    } catch (e) {
      throw new TransferError("lost");
    }
  }

  async close() {
    try { await this.reader.cancel(); } catch (e) { /* ignore */ }
    try { this.reader.releaseLock(); } catch (e) { /* ignore */ }
    try { this.writer.releaseLock(); } catch (e) { /* ignore */ }
    try { await this.port.close(); } catch (e) { /* ignore */ }
  }
}

/**
 * Copy `files` ([{ path, size, load: async () => Uint8Array }]) over `port` (already open).
 * `hooks.waiting()` is called while the board is asked to answer, `hooks.progress({ index, count,
 * path, bytesDone, bytesTotal })` after every file and while data is sent. Throws a
 * [`TransferError`]: `no_answer`, `no_card`, `board` ({ path, reason }), `lost`, and before anything is sent the
 * ones of [`checkFiles`].
 */
export async function copyFiles(port, files, hooks = {}, timing = {}) {
  const helloWaitMs = timing.helloWaitMs ?? 25000;
  const fileWaitMs = timing.fileWaitMs ?? 90000;
  const helloRetryMs = timing.helloRetryMs ?? 1500;
  checkFiles(files);
  const total = files.reduce((n, f) => n + f.size, 0);
  const link = new Link(port);
  try {
    // The hello: the game answers within a frame, but the board may be restarting (opening the port
    // can reset it) and the game's log lines get in the way, so ask again every 1.5 s.
    if (hooks.waiting) hooks.waiting();
    let answer = null;
    const until = Date.now() + helloWaitMs;
    while (!answer && Date.now() < until) {
      await link.write(helloLine(files.length, total));
      answer = await link.line(helloRetryMs);
    }
    if (!answer) throw new TransferError("no_answer");
    if (answer.startsWith("MGNOCARD")) throw new TransferError("no_card");

    let done = 0;
    for (let index = 0; index < files.length; index++) {
      const f = files[index];
      const data = await f.load();
      // the size is what the page announced; the data is what goes out: a file bigger than the board takes stops here
      if (data.length > MAX_FILE) throw new TransferError("file_too_big", { path: f.path, size: data.length, max: MAX_FILE });
      const [header, body, trailer] = frameFile(f.path, data);
      await link.write(header);
      // the data in pieces, so the progress moves while a big file is on its way
      for (let at = 0; at < body.length; at += 65536) {
        const piece = body.subarray(at, at + 65536);
        await link.write(piece);
        if (hooks.progress) hooks.progress({ index, count: files.length, path: f.path, bytesDone: done + at + piece.length, bytesTotal: total });
      }
      await link.write(trailer);
      const reply = await link.answer(fileWaitMs);
      if (!reply || !reply.startsWith("OK")) {
        try { await link.write(encoder.encode("ABORT\n")); } catch (e) { /* ignore */ }
        throw new TransferError("board", { path: f.path, reason: reply ? reply.replace(/^ERR\s*/, "") : "timeout" });
      }
      done += data.length;
      if (hooks.progress) hooks.progress({ index: index + 1, count: files.length, path: f.path, bytesDone: done, bytesTotal: total });
    }
    await link.write(encoder.encode("DONE\n"));
    await link.answer(10000); // the board restarts after this, the answer may not come
  } finally {
    await link.close();
  }
}
