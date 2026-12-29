import test from "node:test";
import assert from "node:assert/strict";
import { progress, duration, bytes, can, compareJobs } from "./src/model.ts";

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

test("table sorting keeps missing values last and compares numbers/names consistently", () => {
  const rows = [
    { id: "c", name: "file10.bin", size: null, priority: 0, downloaded: 5, state: "downloading" },
    { id: "a", name: "B.bin", size: 500, priority: -10, downloaded: 250, state: "paused" },
    { id: "b", name: "file2.bin", size: 0, priority: 10, downloaded: 0, state: "queued" },
  ];
  assert.deepEqual(
    [...rows].sort((x, y) => compareJobs(x, y, "size", 1)).map((j) => j.id),
    ["b", "a", "c"],
  );
  assert.deepEqual(
    [...rows].sort((x, y) => compareJobs(x, y, "size", -1)).map((j) => j.id),
    ["a", "b", "c"],
  );
  assert.deepEqual(
    [...rows].sort((x, y) => compareJobs(x, y, "progress", 1)).map((j) => j.id),
    ["a", "b", "c"],
  );
  assert.deepEqual(
    [...rows].sort((x, y) => compareJobs(x, y, "name", 1)).map((j) => j.id),
    ["a", "b", "c"],
  );
  assert.deepEqual(
    [...rows].sort((x, y) => compareJobs(x, y, "priority", 1)).map((j) => j.id),
    ["a", "c", "b"],
  );
});
