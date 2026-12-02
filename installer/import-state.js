// What the importer page does at any one time, as ONE state (reading a folder, converting, copying to the
// board): while one of them runs, every input of the page is locked and a second one cannot start. No DOM in
// here; the page paints the lock (import.html `applyLock`), node tests the rules (installer/test/import-state.test.mjs).

/**
 * `busy.enter("copying")` starts a job and returns its token, or null when another job runs (the caller does
 * nothing then). `busy.leave(token)` ends it; only the job that holds the current token can end it, so a job that was
 * left behind (an older one that finishes late) cannot unlock the page under a newer one, and
 * `busy.isCurrent(token)` tells a job whether it may still set the state of the page. `onChange(kind)` is called
 * with the new kind (null when idle) after every change.
 */
export function makeBusy(onChange = () => {}) {
  let kind = null;
  let last = 0;
  return {
    get kind() { return kind; },
    get busy() { return kind !== null; },
    enter(next) {
      if (kind !== null) return null;
      kind = next;
      last += 1;
      onChange(kind);
      return last;
    },
    isCurrent(token) { return token !== null && token === last && kind !== null; },
    leave(token) {
      if (!this.isCurrent(token)) return false;
      kind = null;
      onChange(null);
      return true;
    },
  };
}
