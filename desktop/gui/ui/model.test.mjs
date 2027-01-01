import test from "node:test";
import assert from "node:assert/strict";
import {
  torrentSource,
  torrentSelection,
  torrentSpaceStatus,
  torrentExtensions,
  filterTorrentFiles,
  invertTorrentSelection,
  progress,
  duration,
  bytes,
  formatRateBps,
  can,
  toggleMembers, removable,
  compareJobs,
  computeOverview,
  availability,
  reorderCols,
  jobEquals,
} from "./src/model.ts";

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

test("overview aggregates known and unknown sizes honestly without fake totals", () => {
  const groups = { p1: { name: "Alpha", folder: "/tmp" }, p2: { name: "Empty", folder: "/tmp" } };
  const membership = { a: "p1", b: "p1" };
  const jobs = [
    { id: "a", state: "downloading", size: 1000, downloaded: 400, down_bps: 100, segments_active: 2 },
    { id: "b", state: "queued", size: null, downloaded: 50, down_bps: 0, segments_active: 0 },
    { id: "c", state: "finished", size: 500, downloaded: 500, down_bps: 0, segments_active: 0 },
  ];
  const ov = computeOverview(jobs, groups, membership);
  assert.equal(ov.packages, 2);
  assert.equal(ov.links, 3);
  assert.equal(ov.knownTotal, 1500);
  assert.equal(ov.unknownCount, 1);
  assert.equal(ov.downloaded, 950);
  assert.equal(ov.knownRemaining, 600);
  assert.equal(ov.active, 1);
  assert.equal(ov.queued, 1);
  assert.equal(ov.connections, 2);
  assert.equal(ov.eta, 6);

  const allUnknown = computeOverview([{ id: "u", state: "paused", size: null, downloaded: 10, down_bps: 0, segments_active: 0 }], {}, {});
  assert.equal(allUnknown.knownTotal, null);
  assert.equal(allUnknown.knownRemaining, null);
  assert.equal(allUnknown.unknownCount, 1);
});

test("availability, column reordering, comment sort, and shallow row equality", () => {
  assert.equal(availability({ state: "finished" }), "Online");
  assert.equal(availability({ state: "error", error: { http_status: 404, message: "" } }), "Unavailable");
  assert.equal(availability({ state: "error", error: { http_status: 403, message: "" } }), "Auth required");
  assert.equal(availability({ state: "paused" }), "Unknown");
  assert.deepEqual(reorderCols(["name", "size", "eta"], "eta", -1), ["name", "eta", "size"]);
  assert.deepEqual(reorderCols(["name", "size", "eta"], "name", -1), ["name", "size", "eta"]);
  assert.equal(
    compareJobs({ id: "1" }, { id: "2" }, "comment", 1, { "1": "zeta", "2": "alpha" }),
    1,
  );
  assert.equal(
    jobEquals(
      { id: "1", name: "a", state: "paused", downloaded: 5 },
      { id: "1", name: "a", state: "paused", downloaded: 5 },
    ),
    true,
  );
  assert.equal(
    jobEquals(
      { id: "1", name: "a", state: "paused", downloaded: 5 },
      { id: "1", name: "a", state: "paused", downloaded: 6 },
    ),
    false,
  );
});

test("torrent candidates stay separate from direct and share links", () => {
  assert.equal(torrentSource("  MAGNET:?xt=urn:btih:... "), "magnet");
  assert.equal(torrentSource("C:\\Media\\example.TORRENT"), "local");
  assert.equal(torrentSource("/tmp/example.torrent"), "local");
  assert.equal(torrentSource("https://example.test/data.torrent?key=x"), "metadata-url");
  assert.equal(torrentSource("https://example.test/file?name=x.torrent"), null);
  assert.equal(torrentSource("https://example.test/share/1"), null);
});

test("selection uses stable file indices, including gaps left by padding", () => {
  const files = [{index: 3, length: 100}, {index: 0, length: 20}];
  assert.equal(torrentSelection(files, [3]), 100);
  assert.equal(torrentSelection(files, [0, 3]), 120);
  assert.equal(torrentSelection(files, []), 0);
});

test("torrent file filtering, extension listing, and invert selection scale cleanly", () => {
  const files = Array.from({ length: 10000 }, (_, i) => ({
    index: i,
    path: `dir_${Math.floor(i / 100)}/item_${i}.${i % 3 === 0 ? "bin" : "dat"}`,
    length: 10,
  }));
  assert.deepEqual(torrentExtensions(files), [".dat", ".bin"]);
  const filtered = filterTorrentFiles(files, "dir_42/", ".bin");
  assert.ok(filtered.length > 0 && filtered.every((f) => f.path.startsWith("dir_42/") && f.path.endsWith(".bin")));
  const inv = invertTorrentSelection([filtered[0].index], filtered);
  assert.equal(inv.length, filtered.length - 1);
  assert.ok(!inv.includes(filtered[0].index));
});

test("bandwidth rate formatting uses decimal SI units", () => {
  assert.equal(formatRateBps(0), "Unlimited");
  assert.equal(formatRateBps(null), "Unlimited");
  assert.equal(formatRateBps(500_000), "500.0 kB/s");
  assert.equal(formatRateBps(2_500_000), "2.5 MB/s");
});

test("package selection preserves other rows and removes overlap", () => {
  const members = Array.from({length:5000}, (_, i) => String(i));
  const expanded = toggleMembers(["outside", "17"], members);
  assert.equal(expanded.length, 5001);
  assert.deepEqual(toggleMembers(expanded, members), ["outside"]);
});

test("cleanup preserves unfinished, undated, and pending extraction records", () => {
  const job = {id:"a", state:"finished", finished_at:12};
  assert.ok(removable(job, {}, 13));
  assert.ok(!removable(job, {}, 12));
  assert.ok(!removable({...job, finished_at:null}, {}, 13));
  assert.ok(!removable({...job, state:"paused"}, {}));
  assert.ok(!removable(job, {extraction_error:"unreadable"}));
  for (const state of ["waiting_for_parts","extracting","interrupted","failed"])
    assert.ok(!removable(job, {extractions:{a:{state}}}));
});

test("disabled rows need enable before explicit admission", () => {
  const job = {state:"paused", paused_by:"disabled"};
  for (const op of ["resume","force","disable","skip"]) assert.equal(can(op,job), false);
  assert.ok(can("enable",job));
  assert.ok(can("skip",{state:"queued"}));
  assert.ok(can("pause",{state:"paused", paused_by:"desktop_queue"}));
});

test("torrent space comparison distinguishes unknown, empty, tight, and insufficient", () => {
  assert.equal(torrentSpaceStatus(0, 1000).level, "empty");
  assert.equal(torrentSpaceStatus(500, null).level, "unknown");
  assert.equal(torrentSpaceStatus(500, 1000).level, "tight");
  assert.equal(torrentSpaceStatus(500, 500_000_000).level, "ok");
  assert.equal(torrentSpaceStatus(2000, 1000).level, "insufficient");
  assert.match(torrentSpaceStatus(2000, 1000).text, /Exceeds/);
});
