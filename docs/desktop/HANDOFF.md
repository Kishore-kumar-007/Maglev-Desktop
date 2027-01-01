# desktop-dev · MD-068 & MD-075 local Linux verified · writer released

Took over from Codex at `a747b13a9` (after verifying `3c0e5c08f` release GUI in Xvfb). Published `origin/desktop-dev` remains `74611ebb0` (no pushes, releases, or milestone tags).

Completed locally (all verified on Linux, `-j 2`, offline/locked):
- **MD-075 (stopmark + UI polish):** persistent `http-stopmark.json` in `desktop/engine/queue.rs` (triggers `QueueMode::Stopped` when target completes, clears on cancel/remove, fails closed on corrupt policy), row `■` badge + clickable status bar pill + context menu toggle, `Dialog.tsx` initial input focus fix (fixes `Restart with new URL…` typing into Close button) & version alignment (`0.4.0-dev.1`), taller context menu (`min(540px, calc(100vh - 16px))`), compact 2-column `Keyboard shortcuts` reference in `SettingsPane.tsx`.
- **MD-068 (persistent in-process scheduler):** pure evaluator `desktop/engine/scheduler.rs` (midnight wrap, multi-rule precedence, DST spring-forward/fall-back, `next_transition`, zero new Cargo deps), Tauri integration using `control_queue` / `set_global_http_limit` / `configure_torrents` (only when live) with persisted `scheduler-state.json` ownership & `baseline_torrent_rate` so manual pauses/disabled/skipped/user Stop/stopmarks always take precedence, and compact `Settings → Schedule` UI (`"Active only while Maglev Desktop is open."`).
- **Verified:** `scripts/desktop/check.sh` (core `1,275/1,275`, `desktop-cli` `1,333/1,333`), Android/JNI `cargo check` exit `0`, CLI `5/5` + `scripts/desktop/test-cli.py` (all 12 acceptance stages), GUI `browser::` `17/17`, `model.test.mjs` `12/12`, `tsc && vite build`, release `maglev-desktop` (`43,355,112` B), `MAGLEV_QUEUE_SMOKE=1` & `archive-smoke.sh` (`202` exact files, `2` stable receipts, `shutdown ms: 108`), `browser/smoke.sh` (`HTTP_SMOKE_OK`, `BLOCKING_SMOKE_OK`, `TORRENT_SMOKE_OK`, `alongside 12 315.1 14.79`), targeted Xvfb E2E (`stopmark`, replacement dialog focus, `Settings → Schedule`), `test-backup.py` `1/1`, `test-package-windows-qa.py` `2/2`.

Open: `D-004`, `D-005`, `D-006`, `D-008`, `D-009` (physical Windows 10 testing deferred; R1/R2/R2B untouched; Windows browsing disabled by default). Run `scripts/desktop/workspace.sh` to see the exact local commit SHA and verify the matching `checkpoint-<short-sha>` on the backup volume.

Next: run a Windows CI check on `desktop-dev` when publication is approved (verifying Windows `LocalClock` and scheduler/stopmark tests on MSVC), or add a deterministic scheduler-tick integration test with injected clocks against `Desktop` adapter and multi-rule active torrent cap reversion.

# desktop-dev · MD-066 local Linux verified · writer released

Resumed from `77fb35bb3` (verified `checkpoint-77fb35bb3`). Published `origin/desktop-dev` remains `74611ebb0` (no pushes, releases, or milestone tags). Run `scripts/desktop/workspace.sh` to see the exact local MD-066 commit SHA and verify the matching external checkpoint on the backup volume.

Completed locally:
- **MD-066:** Fail-closed `archives.json` recovery (corrupt/oversized/symlink/dir/key-mismatch/message bounds), persist error propagation & rollback, `staging_dir` ownership retention without auto-delete, `promote_no_replace` link-cleanup fix, `tar_stream` checked offset/padding math, GUI `extraction_error` alert in `Inspector → Extraction`, 5 new deterministic recovery tests, local `desktop-ci.yml` check expansion, encrypted-ZIP evaluation in [ARCHIVES.md](ARCHIVES.md) (deferred offline).
- **MD-067 foundation:** bounded `validate_multipart_set()` + unit test (decoding pending).
- **MD-068 spec:** [SCHEDULER.md](SCHEDULER.md) contract (in-process only, no daemon/power ops).
- **Verified (Linux, `-j 2`):** `archives::`+`catalog::` `23/23`, `check.sh` (`1,275/1,275` core, `1,324/1,324` `desktop-cli`), Android check exit `0`, CLI `5/5`, `browser::` `17/17`, `model.test.mjs` `9/9`, Vite/TS build, release GUI + `scripts/desktop/archive-smoke.sh` (`202` exact files, `2` stable receipts, `shutdown 109 ms`), `test-backup.py`.

Open: `D-004`, `D-005`, `D-006`, `D-008`, `D-009` (physical Windows 10 testing deferred; R1/R2/R2B untouched; Windows browsing disabled by default).

Next: implement MD-068 pure-Rust scheduler evaluator + unit tests (or fetch/audit `zip` or `sevenz-rust2` once network/dependency approval is given for encrypted ZIP / MD-067 decoding), then verify via `check.sh`, `archive-smoke.sh`, and external checkpoint.
