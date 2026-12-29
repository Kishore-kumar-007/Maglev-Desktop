import test from "node:test";
import assert from "node:assert/strict";
import { progress, duration, bytes, can } from "./src/model.ts";

test("missing measurements stay distinct from zero", () => {
  assert.equal(bytes(null), "—");
  assert.equal(bytes(0), "0 B");
  assert.equal(duration(null), "—");
  assert.equal(duration(0), "0s");
  assert.equal(progress({ size: null, downloaded: 50 }), null);
  assert.equal(progress({ size: 100, downloaded: 50 }), 50);
  assert.equal(progress({ state: "finished", size: null }), 100);
});

test("history removal is distinct from cancellation and retry", () => {
  for (const state of ["downloading", "queued", "paused", "verifying", "error"]) {
    assert.equal(can("remove", { state }), false);
    assert.equal(can("retry", { state }), state === "error");
  }
  assert.equal(can("cancel", { state: "finished" }), false);
  assert.equal(can("remove", { state: "finished" }), true);
});
