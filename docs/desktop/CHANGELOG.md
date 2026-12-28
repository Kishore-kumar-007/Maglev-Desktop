# Desktop changelog

## desktop-v0.1.0-alpha · Phase 1 CLI milestone (local tag, unpushed)

- Verified foreground `maglev` CLI on hosted Ubuntu 24.04 (`x86_64-unknown-linux-gnu`) and Windows Server 2025 (`x86_64-pc-windows-msvc`) at `4d5c843b8` (run `52335739921`): core suites `1272/1272` and `1257/1257`, CLI unit tests `3/3`, all 10 process acceptance scenarios, artifact `SHA256SUMS`, and live HTTPS smoke tests on Linux (including non-zero pause/resume of `gh_2.108.0_linux_amd64.tar.gz`).
- Validated HTTP(S) URL parsing (including uppercase schemes, rejecting malformed/empty-authority/credentialed URLs), rejected duplicate CLI flags, pinned `actions/setup-python@v7` in `desktop-ci.yml`, and made `package-cli.sh` repeatable and dirty-tree-safe.
- External version backup `desktop-v0.1.0-alpha` verified with both platform executables and CI evidence. Known limits retained: `D-004` exFAT/FAT32 checked downloads, physical Windows 10, multi-drive, real power loss, and disk exhaustion.

## Unreleased · desktop-dev · Phase 2A (target desktop-v0.1.1-alpha, untagged, unpushed)

- Fixed five user-reported CLI issues: single completion line on interactive TTY and redirected output, eliminated empty `reason -` suffixes, synced `rec.held` after worker drain on split-connection pauses, consistent decimal SI formatting (`B`/`KB`/`MB`/`GB`/`TB`, speed, ETA, elapsed, %) with raw integers in `--json`, and clear direct-file-only explanation for webpages and streaming playlists (no `yt-dlp`).
- Refactored `desktop/engine/` into a multi-download `Desktop` adapter over the existing HTTP-only `Downloads` manager: separate per-job lifecycle and global graceful `shutdown()`, FIFO + signed `priority` scheduling (`#[serde(default)]` for `v0.1.0-alpha` compatibility), configurable active/global/per-host budgets (defaults: 3 active, 4 connections/job, 12 global, 12 per host; Android unchanged), and bounded `EventSubscription` snapshots/events (~5 Hz progress throttle with `missed` counter).
- Extended `maglev` CLI (`0.1.1-alpha`) with `batch`, `queue`, `pause`, `pause-all`, `resume-all`, `cancel [--delete-files]`, `remove`, `--paused`, `--priority`, `--max-active`, `--max-global-conns`, `--max-per-host`, and `--json`, keeping single-owner locking and explicit file deletion.
- Added `desktop/engine/tests.rs` (7 integration tests + 2 format tests), expanded `desktop/cli/main.rs` unit tests (`5/5`) and `scripts/desktop/test-cli.py` (PTY TTY test, split-pause exact byte sync, concurrent `batch`, abrupt concurrent kill + `queue` recovery, `pause-all`/`resume-all`, `cancel`/`remove`), and verified real hosted `v0.1.0-alpha` → `v0.1.1-alpha` resume compatibility. Windows CI for Phase 2A remains pending until an approved push; `D-004` (`MD-025`) remains open.
- Phase 2 GUI technical assessment added in `docs/desktop/GUI.md` (design only, no UI code or dependencies).

## desktop-v0.0.2-alpha · Internal engine checkpoint

- Isolated Boost fixtures and made the foreign-file test release its startup hold.
- Added HTTP-only construction and excluded JNI from no-default builds.
- Added Windows storage code and guarded copy fallback against target collisions. Windows builds and native checks remain pending.
- Designed SHA-256 verification. No checksum implementation, CLI, GUI or distributable builds.

## desktop-v0.0.1-alpha · Internal foundation

No desktop application. Linux serial baseline passes, parallel D-001 open. Windows and three Node checks pending.

- Added shared desktop planning, recovery and agent handoff instructions.

- Added locked Rust host checks, a disposable recovery drill, external checkpoint tooling and four shared skills. Windows execution pending.
