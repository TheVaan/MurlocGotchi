// The serial line of the developer console (installer/console-session.js) against a fake port made of real streams,
// so the lock rules of Web Serial hold: a port cannot be closed while its reader or writer is locked.
import assert from "node:assert/strict";
import test from "node:test";
import { openConsole } from "../console-session.js";

/** A fake port. `board.say(text)` prints something, `board.unplug()` makes the line fail like a pulled cable. */
function fakePort({ failOpen = false, failSend = false } = {}) {
  const board = { sent: [], opens: 0, closes: 0, state: "closed", closeError: null };
  const enc = new TextEncoder();
  let controller;
  const port = {
    board,
    async open() {
      board.opens += 1;
      if (failOpen) throw new DOMException("Failed to open serial port.", "NetworkError");
      board.state = "open";
      this.readable = new ReadableStream({ start: (c) => { controller = c; } });
      this.writable = new WritableStream({
        write: (chunk) => {
          if (failSend) throw new DOMException("The device has been lost.", "NetworkError");
          board.sent.push(new TextDecoder().decode(chunk));
        },
      });
    },
    async close() {
      board.closes += 1;
      if (board.state !== "open") throw new DOMException("The port is not open.", "InvalidStateError");
      // Web Serial: close() fails while a reader or a writer is locked
      if (this.readable?.locked || this.writable?.locked) {
        board.closeError = "locked";
        throw new TypeError("Cannot close a port with locked streams");
      }
      board.state = "closed";
    },
  };
  board.say = (text) => controller.enqueue(enc.encode(text));
  board.unplug = () => controller.error(new DOMException("The device has been lost.", "NetworkError"));
  return port;
}

const collect = () => {
  const seen = { text: "", lost: [] };
  return { seen, hooks: { text: (s) => { seen.text += s; }, lost: (why) => seen.lost.push(why) } };
};
const settle = () => new Promise((r) => setTimeout(r, 10));

test("what the board prints is passed on, a line is sent trimmed with its newline in one write", async () => {
  const port = fakePort();
  const { seen, hooks } = collect();
  const session = await openConsole(port, hooks);
  port.board.say("help: status, level N\n");
  await settle();
  assert.equal(seen.text, "help: status, level N\n");
  assert.equal(await session.send("  level 5 "), true);
  assert.deepEqual(port.board.sent, ["level 5\n"]);
  assert.equal(seen.text, "help: status, level N\n> level 5\n");
  assert.equal(await session.send("   "), false, "an empty line is not sent");
  assert.deepEqual(port.board.sent, ["level 5\n"]);
  await session.close();
});

test("disconnect lets go of the reader and the writer and closes the port, and nothing reads on", async () => {
  const port = fakePort();
  const { seen, hooks } = collect();
  const session = await openConsole(port, hooks);
  await session.close();
  assert.equal(port.board.state, "closed");
  assert.equal(port.board.closeError, null, "close() was not refused because of a lock");
  assert.equal(port.readable.locked, false);
  assert.equal(port.writable.locked, false);
  assert.deepEqual(seen.lost, [], "a disconnect the person asked for is no loss");
  assert.equal(await session.send("status"), false, "no sending after disconnect");
  await session.close(); // twice is harmless
  assert.equal(port.board.closes, 1);
});

test("after a disconnect the port can be connected again (the old page failed here)", async () => {
  const port = fakePort();
  const first = await openConsole(port, collect().hooks);
  await first.close();
  const second = await openConsole(port, collect().hooks);
  assert.equal(port.board.state, "open");
  assert.equal(await second.send("status"), true);
  await second.close();
  assert.equal(port.board.state, "closed");
});

test("a board that vanishes: the page is told once, everything is let go of, connecting again works", async () => {
  const port = fakePort();
  const { seen, hooks } = collect();
  const session = await openConsole(port, hooks);
  port.board.unplug();
  await settle();
  assert.equal(seen.lost.length, 1);
  assert.match(seen.lost[0], /device has been lost/);
  assert.equal(port.board.closeError, null);
  assert.equal(port.board.state, "closed");
  assert.equal(await session.send("status"), false);
  await session.close(); // the page may press disconnect meanwhile
  assert.equal(seen.lost.length, 1);
  const again = await openConsole(port, collect().hooks);
  assert.equal(await again.send("status"), true);
  await again.close();
});

test("a send that fails is handled: no error escapes, the page is told, the port is let go of", async () => {
  const port = fakePort({ failSend: true });
  const { seen, hooks } = collect();
  const session = await openConsole(port, hooks);
  assert.equal(await session.send("level 5"), false);
  await settle();
  assert.match(seen.text, /\[Fehler beim Senden: The device has been lost\.\]/);
  assert.equal(seen.lost.length, 1, "told once, not by the send and again by the reading that ended");
  assert.equal(port.board.state, "closed");
  assert.equal(port.board.closeError, null);
  assert.equal(await session.send("level 6"), false);
});

test("a port that cannot be opened throws and nothing is left locked or open", async () => {
  const port = fakePort({ failOpen: true });
  await assert.rejects(openConsole(port, collect().hooks), /Failed to open/);
  assert.equal(port.board.state, "closed");
  // a port that opens but has no readable (a fatal error before): the port is closed again
  const broken = fakePort();
  const open = broken.open.bind(broken);
  broken.open = async () => { await open(); broken.readable = null; };
  await assert.rejects(openConsole(broken, collect().hooks), TypeError);
  assert.equal(broken.board.state, "closed");
  assert.equal(broken.writable.locked, false, "the writer that was taken is released again");
});
