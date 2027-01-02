# desktop-dev · MD-084..086 Linux verified · writer released

Completed local MD-084..086 audit, fixes (`323a8677d`), release builds/smokes, and live disposable Firefox `162.0.1` + Brave Origin Nightly (`Chrome/160.0.8195.60`, MV3) verification. Docs receipt commit immediately follows `323a8677d`. No pushes, tags, releases, or CI triggered; Windows browsing remains disabled by default; `v0.5.0-alpha` stays **Blocked**.

- **Checkpoints:** Pre-fix `checkpoint-dda91cffb` verified (`84M`, `54,652` objects, `test-backup.py` `1/1`). Verify the new `checkpoint-<doc-short-sha>` created after this receipt commit via `maglev.backupDir`.
- **Verified at `323a8677d`:** Audit `0 Crit · 0 High · 7 Med · 7 Low · 5 Info` (Mediums fixed & reviewed clean); `shared.test.cjs` `8/8`, `test_register.py` `5/5`, `native-host` `3` + `1`, GUI `bridge:: notify:: browser::` `29/29`, `model.test.mjs` `13/13`, `tsc && vite build`; release `maglev-native` `920,064` B (`0` warnings) & `maglev-desktop` `44,334,488` B (`0` new warnings); 8/8 release smokes + 3/3 targeted re-run; idle PSS `250.2 MB` disabled vs `254.2 MB` enabled (`+4.0 MB`); `3.25 ms` 100-link release `stage`; Firefox `162.0.1` (`6/6`) and Brave Origin Nightly MV3 (all checks) passed with zero peer discovery on magnet review and clean socket/lock exit. See `QA.md`, `EXTENSION.md`, `BUGS.md`.
- **Open defects:** `D-004`, `D-005` (`250.2–254.2 MB` idle release PSS), `D-006`, `D-008`, `D-009` remain open; `D-010` stays hosted verified. Automatic download interception and clipboard monitoring stay OFF / deferred post-alpha.
- **Next action:** Check `git log -2` and `maglev.backupDir` for `checkpoint-<doc-short-sha>`. When authorized for the next push, qualify `e8ddf478d` (`tray-icon`), `01c998312` (`notify.rs`), and `323a8677d` (`native-host`/bridge) on hosted CI, or work through `V0.5-READINESS.md` packaging/licensing items; physical Windows 10 R2B and Windows native-messaging transport remain pending.

## Prior receipt

# desktop-dev · MD-084..086 · writer released

Linux external browser review through a67901ecf (verified checkpoint-a67901ecf) and batch regression 60db83d18. See EXTENSION.md and QA.md. Local only, tracking ref 533691b52. Screenshots outside checkout in ../desktop-package/md085-firefox relative to repository root.

Next verify the latest docs receipt checkpoint on the mounted external HDD or create it if missing. Then test Chromium MV3 in a disposable profile if available, Firefox context activation and magnet review. No personal profiles, automatic interception, clipboard monitoring, Windows enablement or publication. Keep two Cargo jobs. Further release smoke and resource testing pending.

## Prior receipt

# desktop-dev · MD-080..083 verified · writer released

Resumed from Codex at `ae129d680` (`origin/desktop-dev` at `533691b5267266e47cc3e7f0bde984b864dc73d0`). No new pushes, tags, releases, or PRs performed. Windows browsing remains disabled by default; R1/R2/R2B untouched.

Completed and verified:
- **MD-080 (`D-010` hosted verified):** `533691b52` passed **both** `Desktop Rust` [`53172575562`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53172575562) (Linux `1,275/1,275` core, `1,336/1,336` `desktop-cli`; Windows Server 2025 MSVC `1,260/1,260` core, `1,320/1,320` `desktop-cli`, incl. both `D-010` stopmark tests, `concurrent_queue_advancement_collisions_and_events`, scheduler, EventHub, archives, linkgrabber, and torrents) and `Desktop GUI` [`53172575415`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53172575415) (both OSes, `model.test.mjs` `13/13`, WebView2 probe `status: passed`, `profile_remaining: false`, all 5 `SHA256SUMS` manifests `OK`).
- **MD-081 (Browser `Files` discovery & `Get Info`):** Verified release `scripts/desktop/browser/smoke.sh --discovery` (`DISCOVERY_SMOKE_OK`, screenshots inspected at `1366×768` & `960×600`).
- **MD-082 (`e8ddf478d`, opt-in system tray):** Reviewed & refined Codex's `tray.rs` (`md.quit` reset on close error, decimal SI speed formatting, `tray-smoke.sh` cleanup, `rustfmt`); verified `TRAY_SMOKE_OK` on both debug and release builds.
- **MD-083 (`01c998312`, opt-in Linux DBus notifications):** Zero new crates (`gtk::gio`, `NO_AUTO_START`), defaults OFF, quiet mode, batch grouping, dedup cooldown, zero startup history replay, filename-only sanitization; `notify::` + `browser::` `26/26`, release `NOTIFY_SMOKE_OK`.
- **Full local regression at `01c998312` (`-j 2`, offline/locked):** `check.sh` (core `1,275/1,275`, `desktop-cli` `1,337/1,337`), JNI `cargo check` exit `0`, CLI `5/5`, `model.test.mjs` `13/13`, `tsc && vite build`, release `maglev-desktop` (`44,193,920` B) passed **all 8 smoke modes** (`tray`, `notify`, `browser` HTTP/blocking/torrent/discovery, `queue`, `archive` `202` files/`108 ms`), `test-backup.py` `1/1`, `test-package-windows-qa.py` `2/2`, `WINDOWS-DEVELOPMENT.md` privacy check clean.

Open: `D-004`, `D-005` (`250.5 MiB` idle / `300.3 MiB` browser+torrent release PSS), `D-006`, `D-008`, `D-009` (`D-010` is hosted verified). Physical Windows 10 testing remains deferred.

Next: inspect `git log -1` and `maglev.backupDir` for the latest `checkpoint-<short-sha>`; when ready for the next authorized push, verify `e8ddf478d` (`tray-icon`) and `01c998312` (`notify.rs`) on hosted Windows MSVC (`Desktop GUI`), or review `V0.5-READINESS.md` prerelease packaging/licensing items.

# MD-082 · Codex writing desktop-dev · opt-in native tray. Check builds and unavailable-host fallback.

# MD-081 · Codex writing desktop-dev · Files selection, guarded inspection and review staging. Verify loopback and GTK build.

# MD-080 · Codex writing desktop-dev · audit queue and Files, test locally and qualify Windows through reviewed CI.

# desktop-dev · MD-077..079 local Linux verified · writer released

Resumed from Codex at `dade9d411394b22ff7f965389dcf317d39512844` (verified `checkpoint-dade9d411`). Published `origin/desktop-dev` remains `b46c9e303` (no pushes, workflow triggers, tags, releases, or physical Windows tests). Windows browsing remains disabled by default.

Completed locally (all verified on Linux, `-j 2`, offline/locked):
- **MD-077 (scheduler GUI override + restart verification):** Xvfb release GUI test (`dade9d411`) confirmed active `speed_cap` + `pause_all` window -> manual `Resume All` clears `applied_pause` while keeping `applied_http_cap` -> restart stays `"running"` and restores `Cap: 300.0 kB/s` -> manual `Stop All` persists `"stopped"` across restart.
- **MD-078 (Browser `Files` discovery & LinkGrabber handoff):** Pure bounded `desktop/gui/src-tauri/src/browser_discovery.rs` (`MAX_DISCOVERED_ITEMS = 500`, `MAX_DISCOVERED_BYTES = 1 MiB`, navigation generation invalidation, exact method tracking, tainted redirect rejection, segment/chrome suppression, opaque UI IDs, exact query-preserving dedup, `None` for unknown sizes) wired into `browser_linux.rs` with native `WebResource` observers attached before navigation and a floating trusted GTK `Files (N)` popover (type/ext/sort/`Hide <100 kB`, `Refresh`, `Clear`, per-row `Review` sending URL-only to LinkGrabber/review banner without cookies or probing).
- **MD-079 (torrent mixed folder selection & free-space check):** `torrentSpaceStatus()` in `model.ts` + `aria-checked="mixed"` + inline `Selected vs Available` status in `TorrentDialog.tsx` (`unknown`, `empty`, `ok`, `tight`, `insufficient` — never treating unknown space as zero).
- **Verified:** `model.test.mjs` `13/13`, `tsc && vite build`, `maglev-desktop` `browser::` + `restart_restores_only` `21/21` (zero new warnings), release `maglev-desktop` (`1m46s`), loopback Browser `Files` Xvfb fixture (`Files (4)` exact, duplicate `file.zip` distinct queries kept with zero query leaks, `POST /export.zip` & `seg01.m4s` suppressed, chunked `Unknown` size, `Hide <100 kB` + `Clear`, `7 == 7` zero hidden probes), `browser/smoke.sh` (`HTTP_SMOKE_OK`, `BLOCKING_SMOKE_OK`, `TORRENT_SMOKE_OK`), `MAGLEV_QUEUE_SMOKE=1`, `archive-smoke.sh` (`202` exact files, `2` stable receipts, `shutdown ms: 110`), `test-backup.py` `1/1`.

Open: `D-004`, `D-005`, `D-006`, `D-008`, `D-009`, `D-010` (keep `D-010` open pending authorized Windows CI). Check `scripts/desktop/workspace.sh` and `maglev.backupDir` for the latest `checkpoint-<short-sha>`.

Next: wire an explicit `Get Info` guarded probe button (opt-in only, no cookies) inside the Browser `Files` popover if desired, or review `V0.5-READINESS.md` prerelease checklist before authorizing a single clean `desktop-dev` CI run covering `D-010` + `MD-077..079`.

# MD-076 · Linux reliability checkpoint · writer released

Local desktop-dev. Read MD-076 in QA.md. No pushes. Next inspect the scheduler ownership changes and exercise manual pause plus restart against the GUI. Then implement the bounded tab-local resource model in BROWSER-DISCOVERY.md. Files UI and torrent selection work remain pending. Keep D-010 open until authorized Windows CI. Older receipt below.

# desktop-dev · Writer released for Codex · stopmark_holds local fix pending Windows CI

Stopped pushing/rerunning CI per user instruction. Published `origin/desktop-dev` is `b46c9e3036b8bf23a815c3208ba594c1d4cf4937` (no further pushes, tags, or releases).

## Hosted CI state (exact SHAs)
- **`69d68967f`** (`MD-068` + `MD-075` + `apply_schedule_http` + required CI list):
  - `Desktop GUI` [`53117238006`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53117238006): **success** (Linux & Windows Server 2025 MSVC, incl. Windows `LocalClock` and WebView2 probe).
  - `Desktop Rust` [`53117238057`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53117238057): Linux **success**; Windows **1,317/1,318** (`slow_consumer_receives_terminal_events_and_never_blocks_shutdown` dropped `Shutdown` because `Added`+`StateChanged` filled the reserved 4 slots of `buffer=16`).
- **`bbb1bcb22`** (8-line `EventHub::send_event` terminal-slot reservation fix):
  - `Desktop GUI` [`53119150354`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53119150354): **success** (Linux & Windows).
  - `Desktop Rust` [`53119150391`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53119150391): Linux **success**; Windows **1,317/1,318** (`slow_consumer` **fixed & passed**; `stopmark_persists_triggers_stopped_and_clears_safely` failed at `assert!(!out.join("second.bin").exists())`).
- **`f44ce5a5c`** (`stopmark_id` checked for `Finished` in `govern.rs`):
  - `Desktop GUI` [`53121187459`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53121187459): **success** (Linux & Windows).
  - `Desktop Rust` [`53121187428`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53121187428): Linux **success**; Windows **1,317/1,318** (same `stopmark` assertion).
- **`b46c9e303`** (test waits for `first` to hold slot 1 with `40 ms`/chunk before queueing `second`):
  - `Desktop Rust` [`53122396462`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53122396462): Linux **success**; Windows **1,260/1,260** core, **1,317/1,318** `desktop-cli` (still `stopmark` line 2236: `assert!(!out.join("second.bin").exists())`).
  - `Desktop GUI` [`53122396437`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53122396437): Linux **success**, Windows was `in_progress` at handoff.

## Root cause found & local unpushed fix for Codex
- **Root cause (confirmed in source):**
  1. `Downloads::active_count()` (`native/maglev-core/src/http_dl/driver/dispatch.rs:190`) counts `State::Downloading` **only**, NOT `State::Verifying`.
  2. When the stopmarked job (`first.bin`, which has `sha256: Some(...)`) finishes downloading and enters `State::Verifying`, slot 1 frees immediately.
  3. Previously `govern.rs` only checked `State::Finished`, and `Event::ProbeOk` (`native/maglev-core/src/http_dl/driver/transfer.rs:53`) did not check `stopmark_id` at all — so on Windows `second.bin` won slot 1 while `first.bin` was hashing and finished before `check_stopmark()` ran!
- **Local unpushed fix (committed locally above `b46c9e303`):** `Downloads::stopmark_holds(&self, id)` (`#[cfg(feature = "desktop-cli")]`) checks `t != id && matches!(self.state_of(&t), Some(State::Verifying | State::Finished))` under `start_lock` in both `govern.rs` and `transfer.rs`.
- **Also double-check if Codex still sees `second.bin` on Windows:** confirm whether `out.join("second.bin")` is actually created by `queued` OR by `second` (before `cancel`) OR by any `start_task` path that bypasses `govern.rs`/`transfer.rs`, AND check `second.bin.part` / `db.info(&queued)` in diagnostics if needed.

Open: `D-004`, `D-005`, `D-006`, `D-008`, `D-009` (physical Windows 10 testing deferred; R1/R2/R2B untouched; Windows browsing disabled by default). Run `scripts/desktop/workspace.sh` and check `maglev.backupDir` for the latest `checkpoint-<short-sha>`.

Next for Codex: review the local `stopmark_holds` commit above `b46c9e303`, verify `53122396437` final status, run one full check (note: `second.bin` URL path is also used by both cancelled `second` and `queued` — consider distinct filenames `/queued.bin` and `/cancelled.bin` for diagnostics!), and only push when approved.

# desktop-dev · MD-068 & MD-075 local Linux verified · writer released

Took over from Codex at `a747b13a9` (after verifying `3c0e5c08f` release GUI in Xvfb). Published `origin/desktop-dev` remains `74611ebb0` (no pushes, releases, or milestone tags).

Completed locally (all verified on Linux, `-j 2`, offline/locked):
- **MD-075 (stopmark + UI polish):** persistent `http-stopmark.json` in `desktop/engine/queue.rs` (triggers `QueueMode::Stopped` when target completes, clears on cancel/remove, fails closed on corrupt policy), row `■` badge + clickable status bar pill + context menu toggle, `Dialog.tsx` initial input focus fix (fixes `Restart with new URL…` typing into Close button) & version alignment (`0.4.0-dev.1`), taller context menu (`min(540px, calc(100vh - 16px))`), compact 2-column `Keyboard shortcuts` reference in `SettingsPane.tsx`.
- **MD-068 (persistent in-process scheduler):** pure evaluator `desktop/engine/scheduler.rs` (midnight wrap, multi-rule precedence, DST spring-forward/fall-back, `next_transition`, zero new Cargo deps), Tauri integration using `control_queue` / `set_global_http_limit` / `configure_torrents` (only when live) with persisted `scheduler-state.json` ownership & `baseline_torrent_rate` so manual pauses/disabled/skipped/user Stop/stopmarks always take precedence, and compact `Settings → Schedule` UI (`"Active only while Maglev Desktop is open."`).
- **Verified:** `scripts/desktop/check.sh` (core `1,275/1,275`, `desktop-cli` `1,333/1,333`), Android/JNI `cargo check` exit `0`, CLI `5/5` + `scripts/desktop/test-cli.py` (all 12 acceptance stages), GUI `browser::` `17/17`, `model.test.mjs` `12/12`, `tsc && vite build`, release `maglev-desktop` (`43,355,112` B), `MAGLEV_QUEUE_SMOKE=1` & `archive-smoke.sh` (`202` exact files, `2` stable receipts, `shutdown ms: 108`), `browser/smoke.sh` (`HTTP_SMOKE_OK`, `BLOCKING_SMOKE_OK`, `TORRENT_SMOKE_OK`, `alongside 12 315.1 14.79`), targeted Xvfb E2E (`stopmark`, replacement dialog focus, `Settings → Schedule`), `test-backup.py` `1/1`, `test-package-windows-qa.py` `2/2`.

Open: `D-004`, `D-005`, `D-006`, `D-008`, `D-009` (physical Windows 10 testing deferred; R1/R2/R2B untouched; Windows browsing disabled by default). Run `scripts/desktop/workspace.sh` to see the exact local commit SHA and verify the matching `checkpoint-<short-sha>` on the backup volume.

Next: run a Windows CI check on `desktop-dev` when publication is approved (verifying Windows `LocalClock` and scheduler/stopmark tests on MSVC), or add a deterministic scheduler-tick integration test with injected clocks against `Desktop` adapter and multi-rule active torrent cap reversion.

## Earlier Codex work · MD-069–074

[Codex implementation, QA and recovery receipt through 3c0e5c08f](CODEX-QUEUE-RECEIPT.md). Codex released the writer role. Later Antigravity records take precedence.

# desktop-dev · MD-066 local Linux verified · writer released

Resumed from `77fb35bb3` (verified `checkpoint-77fb35bb3`). Published `origin/desktop-dev` remains `74611ebb0` (no pushes, releases, or milestone tags). Run `scripts/desktop/workspace.sh` to see the exact local MD-066 commit SHA and verify the matching external checkpoint on the backup volume.

Completed locally:
- **MD-066:** Fail-closed `archives.json` recovery (corrupt/oversized/symlink/dir/key-mismatch/message bounds), persist error propagation & rollback, `staging_dir` ownership retention without auto-delete, `promote_no_replace` link-cleanup fix, `tar_stream` checked offset/padding math, GUI `extraction_error` alert in `Inspector → Extraction`, 5 new deterministic recovery tests, local `desktop-ci.yml` check expansion, encrypted-ZIP evaluation in [ARCHIVES.md](ARCHIVES.md) (deferred offline).
- **MD-067 foundation:** bounded `validate_multipart_set()` + unit test (decoding pending).
- **MD-068 spec:** [SCHEDULER.md](SCHEDULER.md) contract (in-process only, no daemon/power ops).
- **Verified (Linux, `-j 2`):** `archives::`+`catalog::` `23/23`, `check.sh` (`1,275/1,275` core, `1,324/1,324` `desktop-cli`), Android check exit `0`, CLI `5/5`, `browser::` `17/17`, `model.test.mjs` `9/9`, Vite/TS build, release GUI + `scripts/desktop/archive-smoke.sh` (`202` exact files, `2` stable receipts, `shutdown 109 ms`), `test-backup.py`.

Open: `D-004`, `D-005`, `D-006`, `D-008`, `D-009` (physical Windows 10 testing deferred; R1/R2/R2B untouched; Windows browsing disabled by default).

Next: implement MD-068 pure-Rust scheduler evaluator + unit tests (or fetch/audit `zip` or `sevenz-rust2` once network/dependency approval is given for encrypted ZIP / MD-067 decoding), then verify via `check.sh`, `archive-smoke.sh`, and external checkpoint.
