// What the two pages that copy to the board (index.html and import.html) share around `copyFiles` of
// usb-copy.js: whether this browser can do it, the list of the standard files, the whole path from
// the port dialog to the closed port, and how an error and the progress are shown. No DOM in here, so node
// tests it with a fake port; the texts are `usb_*` in text-common.js.
import { checkFiles, copyFiles, TransferError } from "./usb-copy.js";

/** Why this browser cannot copy: `"unsupported"` (no Web Serial), `"not_allowed"` (not HTTPS or localhost), else null. */
export function serialProblem(nav, secure) {
  if (!nav || !("serial" in nav)) return "unsupported";
  return secure ? null : "not_allowed";
}

/** Codes with their own text (`usb_fail_<code>`); every other code is shown as `other`. */
export const KNOWN_FAILURES = [
  "no_answer", "no_card", "board", "lost", "fetch", "open", "unsupported", "not_allowed",
  "bad_path", "file_too_big", "total_too_big", "too_many_files",
];

/**
 * What an error of the copy says: `{ code, details }`, the text is `t("usb_fail_" + code, details)`. A
 * `TransferError` keeps its own `details` (`path`, `reason`, the `message` of a file that did not load);
 * its `message` is only the code, so it is the fallback and never wins over a message in `details`.
 */
export function failureOf(e) {
  if (e instanceof TransferError) {
    return { code: KNOWN_FAILURES.includes(e.code) ? e.code : "other", details: { message: e.message, ...e.details } };
  }
  return { code: "other", details: { message: e?.message || String(e) } };
}

/** What a progress report of `copyFiles` shows: the number of the file (never above the count), its path and the percent. */
export function progressView(p) {
  const count = p.count;
  return {
    index: Math.min(p.index + 1, count),
    count,
    path: p.path,
    pct: p.bytesTotal > 0 ? Math.min(100, Math.round((100 * p.bytesDone) / p.bytesTotal)) : 100,
  };
}

/**
 * The list of the standard files of this site: `[{ path, size, load }]` from `assets/files.json`. Fails with a
 * `TransferError("fetch", { message })` that names the file and the reason (a status, or what the network said).
 */
export async function loadFileList(fetchFn = globalThis.fetch.bind(globalThis), listUrl = "assets/files.json", root = "assets/") {
  const get = async (url, name = url) => {
    let response;
    try {
      response = await fetchFn(url);
    } catch (e) {
      throw new TransferError("fetch", { message: `${name}: ${e?.message || e}` });
    }
    if (!response.ok) throw new TransferError("fetch", { message: `${name}: ${response.status}` });
    return response;
  };
  let list;
  try {
    list = await (await get(listUrl)).json();
  } catch (e) {
    if (e instanceof TransferError) throw e;
    throw new TransferError("fetch", { message: `${listUrl}: ${e?.message || e}` });
  }
  if (!Array.isArray(list) || list.some((f) => typeof f?.path !== "string" || !Number.isInteger(f.size) || f.size < 0)) {
    throw new TransferError("fetch", { message: `${listUrl}: not a list of files` });
  }
  return list.map((f) => ({
    path: f.path,
    size: f.size,
    load: async () => {
      const response = await get(root + f.path, f.path);
      try {
        return new Uint8Array(await response.arrayBuffer());
      } catch (e) {
        throw new TransferError("fetch", { message: `${f.path}: ${e?.message || e}` });
      }
    },
  }));
}

/**
 * Copy `files` to the board: the port dialog, the list, the port opened, `copy`, and the port closed again in every
 * case (an open port that nobody closes would refuse the next click and the flash button of the page: "already
 * open"). `files` is the list `[{ path, size, load }]`, or an async function that makes it (it runs after the dialog:
 * the dialog needs the click that is still fresh then, and a list that cannot be loaded does not leave a port open).
 * A list that is given is checked before the dialog is shown. Returns `{ cancelled: true }` when nothing was picked
 * in the dialog, else `{ cancelled: false, count }`. Throws a `TransferError` (see `failureOf`).
 * `deps` are for tests: `{ copy, check }`.
 */
export async function copyOverUsb({ nav = globalThis.navigator, secure = globalThis.isSecureContext, files, hooks = {}, deps = {} }) {
  const copy = deps.copy ?? copyFiles;
  const check = deps.check ?? checkFiles;
  const problem = serialProblem(nav, secure);
  if (problem) throw new TransferError(problem);
  let list = typeof files === "function" ? null : files;
  if (list) check(list);
  let port;
  try {
    port = await nav.serial.requestPort();
  } catch (e) {
    if (e?.name === "NotFoundError") return { cancelled: true }; // nothing picked
    throw e;
  }
  if (!list) {
    list = await files();
    check(list);
  }
  try {
    await port.open({ baudRate: 115200, bufferSize: 65536 });
  } catch (e) {
    throw new TransferError("open", { message: e?.message || String(e) });
  }
  try {
    await copy(port, list, hooks);
  } finally {
    // copyFiles lets go of the streams and closes the port itself; this is for a copy that stopped before it had
    // the streams (and a port that is closed already refuses, which is fine)
    try { await port.close(); } catch { /* closed already */ }
  }
  return { cancelled: false, count: list.length };
}
