// Tests of installer/usb-flow.js: what the start page and the importer page share around the copy. Web Serial
// is not in node, so the port, the browser and fetch are fakes. Run with `node --test installer/test/`.
import assert from "node:assert/strict";
import test from "node:test";
import { tIn } from "../i18n.js";
import "../text-common.js";
import { copyOverUsb, failureOf, loadFileList, progressView, serialProblem } from "../usb-flow.js";
import { TransferError } from "../usb-copy.js";

// ---- a fake browser with a port that remembers what was done to it ----

function fakePort({ openFails = null, closeFails = false } = {}) {
  const port = {
    state: "closed",
    calls: [],
    async open(options) {
      port.calls.push("open");
      if (openFails) throw openFails;
      port.state = "open";
      port.options = options;
    },
    async close() {
      port.calls.push("close");
      if (closeFails) throw new DOMException("already closed", "InvalidStateError");
      port.state = "closed";
    },
  };
  return port;
}

function fakeNav(port, { pickError = null } = {}) {
  const nav = {
    dialogs: 0,
    serial: {
      async requestPort() {
        nav.dialogs += 1;
        if (pickError) throw pickError;
        return port;
      },
    },
  };
  return nav;
}

const file = (path, size = 3) => ({ path, size, load: async () => new Uint8Array(size) });

// ---- the browser ----

test("serialProblem: no Web Serial is unsupported, a page that is not secure is not allowed", () => {
  assert.equal(serialProblem({ serial: {} }, true), null);
  assert.equal(serialProblem({}, true), "unsupported");
  assert.equal(serialProblem({}, false), "unsupported");
  assert.equal(serialProblem({ serial: {} }, false), "not_allowed");
  assert.equal(serialProblem(undefined, true), "unsupported");
});

// ---- the error and the progress as the pages show them ----

test("failureOf: the details of the error win over its message, which is only the code", () => {
  // the file that did not load: the page showed "...: fetch" instead of "bg/x.mgi: 404"
  const f = failureOf(new TransferError("fetch", { message: "bg/x.mgi: 404" }));
  assert.equal(f.code, "fetch");
  assert.equal(f.details.message, "bg/x.mgi: 404");
  assert.equal(tIn("en", "usb_fail_" + f.code, f.details), "A file could not be loaded from this page: bg/x.mgi: 404");
  // the board's complaint keeps the path and the reason
  const b = failureOf(new TransferError("board", { path: "bg/a0d.mgi", reason: "crc" }));
  assert.equal(b.code, "board");
  assert.match(tIn("de", "usb_fail_board", b.details), /bg\/a0d\.mgi \(crc\)/);
  // a code with no text of its own and an error that is no TransferError are "other" with their message
  assert.deepEqual(failureOf(new TransferError("new_code")), { code: "other", details: { message: "new_code" } });
  assert.deepEqual(failureOf(new Error("boom")), { code: "other", details: { message: "boom" } });
  assert.deepEqual(failureOf("text"), { code: "other", details: { message: "text" } });
  assert.equal(failureOf(new TransferError("no_answer")).code, "no_answer");
});

test("every refusal of the list has a text with its numbers, in both languages", () => {
  for (const lang of ["en", "de"]) {
    const bad = failureOf(new TransferError("bad_path", { path: "bg/BIG.mgi" }));
    assert.ok(tIn(lang, "usb_fail_" + bad.code, bad.details).includes("bg/BIG.mgi"));
    const big = failureOf(new TransferError("file_too_big", { path: "a", size: 5, max: 4 }));
    assert.ok(tIn(lang, "usb_fail_" + big.code, big.details).includes("5"));
    const total = failureOf(new TransferError("total_too_big", { total: 9, max: 8 }));
    assert.ok(tIn(lang, "usb_fail_" + total.code, total.details).includes("9"));
    const many = failureOf(new TransferError("too_many_files", { count: 1001, max: 1000 }));
    assert.ok(tIn(lang, "usb_fail_" + many.code, many.details).includes("1001"));
    for (const code of ["unsupported", "not_allowed"]) assert.notEqual(tIn(lang, "usb_fail_" + code), "usb_fail_" + code);
  }
});

test("progressView: the number of the file never goes above the count (copyFiles reports index + 1 after a file)", () => {
  const at = (index, bytesDone) => progressView({ index, count: 3, path: "p", bytesDone, bytesTotal: 200 });
  assert.deepEqual(at(0, 50), { index: 1, count: 3, path: "p", pct: 25 });
  assert.equal(at(1, 100).index, 2);
  assert.equal(at(2, 150).index, 3);
  // after the last file copyFiles reports index = count
  assert.deepEqual(at(3, 200), { index: 3, count: 3, path: "p", pct: 100 });
  assert.equal(progressView({ index: 0, count: 0, path: "", bytesDone: 0, bytesTotal: 0 }).pct, 100); // nothing to copy: no NaN
  assert.equal(at(0, 999).pct, 100);
});

// ---- the list of the standard files ----

function fakeFetch(routes) {
  const seen = [];
  const fn = async (url) => {
    seen.push(url);
    const r = routes[url];
    if (r === undefined) return { ok: false, status: 404 };
    if (r instanceof Error) throw r;
    return r;
  };
  fn.seen = seen;
  return fn;
}
const json = (value) => ({ ok: true, status: 200, json: async () => value, arrayBuffer: async () => new ArrayBuffer(0) });

test("loadFileList: the list is read, a file is loaded when its turn comes", async () => {
  const fetchFn = fakeFetch({
    "assets/files.json": json([{ path: "bg/a0d.mgi", size: 3 }]),
    "assets/bg/a0d.mgi": { ok: true, status: 200, arrayBuffer: async () => Uint8Array.of(1, 2, 3).buffer },
  });
  const list = await loadFileList(fetchFn);
  assert.deepEqual(fetchFn.seen, ["assets/files.json"]);
  assert.equal(list[0].path, "bg/a0d.mgi");
  assert.equal(list[0].size, 3);
  assert.deepEqual([...(await list[0].load())], [1, 2, 3]);
});

test("loadFileList: an answer that is not ok, no network and a list that is none are fetch errors that say what and why", async () => {
  const fail = async (fetchFn) => loadFileList(fetchFn).then(() => assert.fail("no error"), (e) => e);
  // offline: fetch rejects
  let e = await fail(fakeFetch({ "assets/files.json": new TypeError("Failed to fetch") }));
  assert.ok(e instanceof TransferError && e.code === "fetch");
  assert.equal(e.details.message, "assets/files.json: Failed to fetch");
  // 404: the old code read the body of the error page as JSON and failed with a SyntaxError (or went on)
  e = await fail(fakeFetch({}));
  assert.equal(e.code, "fetch");
  assert.equal(e.details.message, "assets/files.json: 404");
  // the body is not JSON
  e = await fail(fakeFetch({ "assets/files.json": { ok: true, status: 200, json: async () => { throw new SyntaxError("Unexpected token <"); } } }));
  assert.equal(e.code, "fetch");
  assert.match(e.details.message, /^assets\/files\.json: Unexpected token/);
  // JSON, but no list of files
  for (const bad of [{}, [{ path: "a" }], [{ path: 5, size: 1 }], [{ path: "a/b.c", size: -1 }], [null]]) {
    e = await fail(fakeFetch({ "assets/files.json": json(bad) }));
    assert.equal(e.code, "fetch", JSON.stringify(bad));
  }
});

test("loadFileList: a file that does not load names the file and the status", async () => {
  const list = await loadFileList(fakeFetch({ "assets/files.json": json([{ path: "bg/x.mgi", size: 1 }]) }));
  const e = await list[0].load().then(() => assert.fail("no error"), (err) => err);
  assert.equal(e.code, "fetch");
  assert.equal(e.details.message, "bg/x.mgi: 404"); // the code of the error is "fetch": the message of the page was "…: fetch"
  assert.equal(tIn("en", "usb_fail_fetch", failureOf(e).details), "A file could not be loaded from this page: bg/x.mgi: 404");
});

// ---- the whole path ----

test("a copy opens the port once, hands it to copyFiles and closes it", async () => {
  const port = fakePort();
  const nav = fakeNav(port);
  const files = [file("bg/a.mgi"), file("bg/b.mgi")];
  let handed;
  const out = await copyOverUsb({
    nav, secure: true, files,
    hooks: { waiting() {} },
    deps: { copy: async (p, list, hooks) => { handed = { p, list, hooks, state: p.state }; } },
  });
  assert.deepEqual(out, { cancelled: false, count: 2 });
  assert.equal(handed.p, port);
  assert.equal(handed.state, "open");
  assert.equal(handed.list, files);
  assert.equal(typeof handed.hooks.waiting, "function");
  assert.deepEqual(port.calls, ["open", "close"]);
  assert.equal(port.state, "closed");
  assert.deepEqual(port.options, { baudRate: 115200, bufferSize: 65536 });
});

test("the port is closed when the copy fails, so the next click does not meet an open port", async () => {
  const port = fakePort();
  const boom = new TransferError("no_answer");
  await assert.rejects(copyOverUsb({ nav: fakeNav(port), secure: true, files: [file("bg/a.mgi")], deps: { copy: async () => { throw boom; } } }), (e) => e === boom);
  assert.deepEqual(port.calls, ["open", "close"]);
  assert.equal(port.state, "closed");
});

test("a port that copyFiles closed already, or that cannot be closed, does not hide the result", async () => {
  const port = fakePort({ closeFails: true });
  const out = await copyOverUsb({ nav: fakeNav(port), secure: true, files: [file("bg/a.mgi")], deps: { copy: async () => {} } });
  assert.equal(out.cancelled, false);
  // and the error of the copy is the one that is thrown, not the one of close()
  const boom = new Error("lost");
  await assert.rejects(copyOverUsb({ nav: fakeNav(fakePort({ closeFails: true })), secure: true, files: [file("bg/a.mgi")], deps: { copy: async () => { throw boom; } } }), (e) => e === boom);
});

test("the list is loaded after the dialog and before the port is opened: a list that fails leaves no port open", async () => {
  for (const failure of [new TransferError("fetch", { message: "assets/files.json: 404" }), new TypeError("Failed to fetch")]) {
    const port = fakePort();
    const nav = fakeNav(port);
    await assert.rejects(copyOverUsb({ nav, secure: true, files: async () => { throw failure; }, deps: { copy: async () => assert.fail("no copy") } }), (e) => e === failure);
    assert.equal(nav.dialogs, 1);
    assert.deepEqual(port.calls, [], "the port was never opened");
    assert.equal(port.state, "closed");
  }
});

test("a list that breaks the rules of the board is refused before the port is opened (and a given list before the dialog)", async () => {
  const bad = [file("bg/WRONG.mgi")];
  const given = fakePort();
  const nav = fakeNav(given);
  await assert.rejects(copyOverUsb({ nav, secure: true, files: bad }), (e) => e instanceof TransferError && e.code === "bad_path");
  assert.equal(nav.dialogs, 0, "no dialog for a list that is refused anyway");
  assert.deepEqual(given.calls, []);
  const loaded = fakePort();
  const nav2 = fakeNav(loaded);
  await assert.rejects(copyOverUsb({ nav: nav2, secure: true, files: async () => bad }), (e) => e.code === "bad_path");
  assert.equal(nav2.dialogs, 1);
  assert.deepEqual(loaded.calls, [], "not opened");
});

test("a dialog that was closed without a choice is no error; other errors of the dialog are", async () => {
  const nav = fakeNav(fakePort(), { pickError: new DOMException("No port selected by the user.", "NotFoundError") });
  assert.deepEqual(await copyOverUsb({ nav, secure: true, files: [file("bg/a.mgi")], deps: { copy: async () => assert.fail("no copy") } }), { cancelled: true });
  // the list is not even loaded then
  let loaded = false;
  assert.deepEqual(await copyOverUsb({ nav, secure: true, files: async () => { loaded = true; return []; } }), { cancelled: true });
  assert.equal(loaded, false);
  const other = new DOMException("blocked", "SecurityError");
  await assert.rejects(copyOverUsb({ nav: fakeNav(fakePort(), { pickError: other }), secure: true, files: [file("bg/a.mgi")] }), (e) => e === other);
});

test("a port that cannot be opened is an open error; there is nothing to close", async () => {
  const port = fakePort({ openFails: new DOMException("Failed to open serial port.", "NetworkError") });
  const error = await copyOverUsb({ nav: fakeNav(port), secure: true, files: [file("bg/a.mgi")], deps: { copy: async () => assert.fail("no copy") } }).then(() => assert.fail("no error"), (e) => e);
  assert.ok(error instanceof TransferError);
  assert.equal(error.code, "open");
  assert.equal(failureOf(error).details.message, "Failed to open serial port.");
  assert.deepEqual(port.calls, ["open"]);
});

test("a browser without Web Serial or a page that is not secure: an error with its own text and no dialog", async () => {
  await assert.rejects(copyOverUsb({ nav: {}, secure: true, files: [] }), (e) => e.code === "unsupported");
  const nav = fakeNav(fakePort());
  await assert.rejects(copyOverUsb({ nav, secure: false, files: [] }), (e) => e.code === "not_allowed");
  assert.equal(nav.dialogs, 0);
});
