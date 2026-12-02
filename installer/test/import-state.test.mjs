// The one "busy" state of the importer page (installer/import-state.js).
import assert from "node:assert/strict";
import test from "node:test";
import { makeBusy } from "../import-state.js";

test("a job can start when nothing runs; a second one is turned away until the first has left", () => {
  const seen = [];
  const busy = makeBusy((kind) => seen.push(kind));
  assert.equal(busy.busy, false);
  const first = busy.enter("converting");
  assert.ok(first);
  assert.equal(busy.kind, "converting");
  assert.equal(busy.enter("copying"), null, "no second job, whatever its kind");
  assert.equal(busy.enter("converting"), null);
  assert.equal(busy.kind, "converting", "the refused job changed nothing");
  assert.equal(busy.leave(first), true);
  assert.equal(busy.busy, false);
  assert.ok(busy.enter("copying"));
  assert.deepEqual(seen, ["converting", null, "copying"], "the page is told about every real change only");
});

test("only the job that holds the current token may set the state or unlock the page", () => {
  const busy = makeBusy();
  const old = busy.enter("reading");
  busy.leave(old);
  const current = busy.enter("converting");
  assert.notEqual(old, current);
  assert.equal(busy.isCurrent(old), false, "an older job is not current");
  assert.equal(busy.leave(old), false, "a late older job cannot unlock the page under the newer one");
  assert.equal(busy.kind, "converting");
  assert.equal(busy.isCurrent(current), true);
  assert.equal(busy.leave(current), true);
  assert.equal(busy.isCurrent(current), false, "a job that has left is not current");
  assert.equal(busy.leave(current), false, "leaving twice is harmless");
  assert.equal(busy.isCurrent(null), false);
  assert.equal(busy.leave(null), false);
});
