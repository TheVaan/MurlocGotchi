// The serial line of the developer console (console.html): open the port, read what the board prints, send a line,
// and let go of everything again in the order Web Serial wants it. A port can only be closed when its reader and its
// writer are released, the reader only after it was cancelled; leaving one of them out makes `port.close()` fail
// (the page then still said "not connected" while it read on, and connecting again failed). No DOM in here, so
// node tests it with a fake port (installer/test/console-session.test.mjs).

const encoder = new TextEncoder();

/**
 * Open `port` and start reading. `hooks.text(string)` gets what the board prints and what the console echoes;
 * `hooks.lost(reason)` is called once when the line ended without the page having asked for it (the board was
 * unplugged); the session has let go of the port by then. Returns a `ConsoleSession`; a port that cannot be
 * opened (or has no streams) throws and is left closed.
 */
export async function openConsole(port, hooks, options = { baudRate: 115200, bufferSize: 65536 }) {
  await port.open(options);
  let writer = null;
  let reader = null;
  try {
    writer = port.writable.getWriter();
    reader = port.readable.getReader();
  } catch (e) {
    try { writer?.releaseLock(); } catch { /* ignore */ }
    try { await port.close(); } catch { /* ignore */ }
    throw e;
  }
  return new ConsoleSession(port, reader, writer, hooks);
}

export class ConsoleSession {
  constructor(port, reader, writer, hooks) {
    this.port = port;
    this.reader = reader;
    this.writer = writer;
    this.hooks = hooks;
    this.decoder = new TextDecoder();
    this.closed = false; // the port is let go of
    this.closing = false; // the page asked for it (so the end of the reading is no loss)
    this.loop = this.readLoop();
  }

  /** What the board prints, until the line ends. */
  async readLoop() {
    let reason = "";
    try {
      for (;;) {
        const { value, done } = await this.reader.read();
        if (done) break;
        // what the board prints: answers to commands (and, in a development build, its status log)
        this.hooks.text(this.decoder.decode(value, { stream: true }));
      }
    } catch (e) {
      reason = e?.message || String(e);
    }
    if (!this.closing) await this.lose(reason);
  }

  /** The line is gone without being asked: let go, then tell the page. */
  async lose(reason) {
    const wasOpen = !this.closed;
    await this.release();
    if (wasOpen) this.hooks.lost?.(reason);
  }

  /** Cancel the reader, release both locks, close the port. Safe to call twice; never throws. */
  async release() {
    if (this.closed) return;
    this.closed = true;
    try { await this.reader.cancel(); } catch { /* the stream is broken already */ }
    try { this.reader.releaseLock(); } catch { /* ignore */ }
    try { this.writer.releaseLock(); } catch { /* ignore */ }
    try { await this.port.close(); } catch { /* ignore */ }
  }

  /** The person pressed "disconnect": everything is let go of when this returns. */
  async close() {
    this.closing = true;
    await this.release();
    await this.loop;
  }

  /**
   * Send one line (trimmed, with a newline, in one write: a fragmented write can lose bytes). Returns false when nothing
   * was sent: an empty line, a session that is closed, or a write that failed (the board is gone: the page is told
   * through `hooks.lost`, the error does not escape).
   */
  async send(line) {
    const text = String(line).trim();
    if (!text || this.closed) return false;
    this.hooks.text(`> ${text}\n`);
    try {
      await this.writer.write(encoder.encode(text + "\n"));
      return true;
    } catch (e) {
      this.hooks.text(`[Fehler beim Senden: ${e?.message || e}]\n`);
      await this.lose(e?.message || String(e));
      return false;
    }
  }
}
