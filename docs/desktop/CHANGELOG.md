# Desktop changelog

## Local development · MD-084..086 hardening & live browser verification (`323a8677d`)

- **Audit & fixes (`323a8677d`):** Resolved all 7 Medium findings from the MD-084..086 review (`0 Crit · 0 High · 7 Med · 7 Low · 5 Info`): `bridge.rs` caches `magnet` (`"review_requested"`) and `stage` (`"ok"`) for replay/conflict detection, retries transient `accept()` errors, returns `"disconnected"` while closing, and guards response frame size; `main.rs` restarts a dead listener via `Server::is_alive()`; `native-host/src/lib.rs` and `shared.js` align ASCII case-insensitive `MAGNET:?`/`URN:BTIH:` and multi-`xt` validation; `TorrentDialog.tsx` updates its input and drops prior previews when a second magnet arrives while idle-open; `background.js`/`popup.js`/`shared.js` switch to per-nonce `pending:<id>` keys with click-time `pageUrl`/`origin` capture, 60s expiry sweep, stale-result clearing, non-mutating UTF-8 byte-budget checks, and extensionless-path fixes; `register.py` adds `brave-origin`/`brave-origin-nightly`, honors absolute `XDG_CONFIG_HOME`, checks `st_uid == os.getuid()`, and handles unreadable manifests cleanly (`test_register.py` `5/5`, `shared.test.cjs` `8/8`, `build.py` prunes `dist/`); `notify.rs` formatted with `rustfmt`.
- **Live Linux release verification:** Passed release builds (`maglev-native` `920,064` B, `maglev-desktop` `44,334,488` B), 8/8 release smokes + 3/3 targeted re-run, idle memory `250.2 MB` disabled vs `254.2 MB` enabled (`+4.0 MB` PSS), `3.25 ms` 100-link release `stage`, Firefox `162.0.1` (`6/6`), and Brave Origin Nightly MV3 (`Chrome/160.0.8195.60`, all checks). Automatic download interception and clipboard monitoring remain OFF / deferred post-alpha.

## Local development · MD-080..083

- **MD-080 (D-010 hosted verified):** `533691b52` passed both `Desktop Rust` (`53172575562`: Linux `1,275/1,275` core, `1,336/1,336` `desktop-cli`; Windows Server 2025 MSVC `1,260/1,260` core, `1,320/1,320` `desktop-cli`) and `Desktop GUI` (`53172575415`: both platforms + WebView2 probe passed, all 5 `SHA256SUMS` manifests verified). Closed `D-010` as hosted verified.
- **MD-081:** Bounded discovery request/response identity hardening, nullable WebKit `connect_sent_request` fix, category counts, multi-select, guarded `Get Info`, bulk LinkGrabber staging, and compact `960×600` layout verified via `scripts/desktop/browser/smoke.sh --discovery` (`DISCOVERY_SMOKE_OK`).
- **MD-082 (`e8ddf478d`):** Opt-in native system tray (`tray.rs`, Tauri `tray-icon` feature, `Close`/`Minimize`/`Start hidden` defaults OFF, safe fallback on missing status notifier, single-instance restore, decimal SI speed label, graceful `Quit` releasing `owner.lock` + reset on close error). Verified via isolated `scripts/desktop/tray-smoke.sh` (`TRAY_SMOKE_OK`).
- **MD-083 (`01c998312`):** Opt-in Linux DBus desktop notifications (`notify.rs`, zero new crates via `gtk::gio`, quiet mode, batch grouping, dedup cooldown, no startup history replay, filename-only sanitization). Verified via `notify::` unit tests and isolated `scripts/desktop/notify-smoke.sh` (`NOTIFY_SMOKE_OK`).

## Local development · MD-077..079

- **MD-077:** Verified MD-076 scheduler manual `Resume All` override, same-window HTTP cap restoration across restart, and `Stop All` persistence in disposable Xvfb release GUI.
- **MD-078:** Added bounded tab-local browser resource discovery (`browser_discovery.rs`, `500` items / `1 MiB` budget, opaque IDs, navigation generation & HTTP method gating, tainted redirect & segment suppression) and floating trusted GTK `Files (N)` popover with type/ext/sort/`Hide <100 kB`, `Refresh`, `Clear`, and URL-only `Review` handoff.
- **MD-079:** Added `torrentSpaceStatus()` free-space comparison and `aria-checked="mixed"` folder checkboxes in `TorrentDialog.tsx`.

## Local development · MD-068 & MD-075

- **MD-075:** persistent HTTP stopmark (`http-stopmark.json`, row `■` badge, clickable status bar pill, context menu toggle), `Dialog.tsx` initial input focus fix (`Restart with new URL…`) & `0.4.0-dev.1` About alignment, taller context menu (`min(540px, calc(100vh - 16px))`), compact 2-column `Keyboard shortcuts` reference in `SettingsPane.tsx`.
- **MD-068:** in-process persistent scheduler (`desktop/engine/scheduler.rs`, midnight wrap, multi-rule precedence, DST guards, `scheduler-state.json` ownership & `baseline_torrent_rate`, compact `Settings → Schedule` UI). No daemon or OS power actions.

## Local development · MD-069–074

HTTP queue holds, scoped live torrent controls, batch selection and package checkboxes, queue promotion, LinkGrabber eligibility checks, confirmed history cleanup and replacement downloads in separate empty folders. See [queue rules](QUEUE.md). No new release or qualification.

## Local development · MD-066 / MD-067 foundation / MD-068 spec

- MD-066: fail-closed `archives.json` validation (`symlink_metadata`, bounded `4 MiB` read, `10,000` record cap, key/message checks, persist error rollback, GUI `extraction_error` alert), `staging_dir` ownership retention without auto-delete, `promote_no_replace` link-cleanup fix, `tar_stream` checked offset/padding math, 5 new deterministic recovery tests, encrypted-ZIP evaluation in `ARCHIVES.md` (deferred offline).
- MD-067 foundation: bounded `validate_multipart_set()` manifest validator + test (multi-volume/7z/XZ decoding pending).
- MD-068 spec: added `SCHEDULER.md` (in-process Tokio pump contract; no daemon/power ops).

## Local development · MD-064 and MD-065

- Added bounded TAR and gzip TAR reading, no-replace folder publication, linked-parent rejection, and extraction draining on shutdown.
- Added package extraction overrides, completion gating, comments and default Add Links priority. Split and encrypted archives remain detection-only.

## Unreleased · desktop-dev (hosted verified at `74611ebb0`)

- MD-063 (`7656f0872`, `74611ebb0`): hardened ZIP extraction (`ArchiveManager::subscribe()` live UI updates, promotion rollback, Zip64/forged-header bounds, `Ready -> Interrupted`, `0o600` state writes, 13 split `archives::tests::*`), mapped Unix `EMFILE` to an actionable message in torrent storage, fixed stale tracker input and `ToggleAltSpeed` guard, expanded required CI checks on both platforms, and added maintained repository-relative Windows QA R2B packager (`scripts/desktop/package-windows-qa.py`, `scripts/desktop/windows-qa/`). Hosted CI passed (`52985775788`, `52985775789`); consolidated R2B ZIP delivered; physical Windows 10 testing pending.

- MD-061 (`a7749567b`, `ee2f9e1fe`): raised torrent safe file limit from `512` to `16,384` (compact v2 ownership receipts with v1 restore compatibility, `DirCache`, `16 TiB` cap, virtualized searchable `TreeView` with extension filter and `Invert`), added opt-in DHT & incoming TCP port (default OFF, zero UPnP), seeding duration limit, rate-limited manual reannounce, and tracker add/remove (refused on private torrents).
- MD-062 (`992581cc1`): added standalone aggregate global HTTP download limiter (`http_only`, zero torrent networking), decimal SI `Settings → Bandwidth`, footer alt-speed toggle, and per-job HTTP limit API.
- MD-032 (`a4cd3a1ff`, `2e501ae49`, `ef32d6050`): added [ARCHIVES.md](ARCHIVES.md) and pure-Rust ZIP extractor (Stored/Deflate/Zip64/CRC-32, safety guards, staging + no-replace promotion, 9-state `archives.json`, multipart detector) gated behind `desktop-cli` (Android unaffected), plus `Settings → Extraction` (default OFF) and `Inspector → Extraction`.
- MD-059 adds opt-in Windows startup diagnostics, bounded callback waits, a loopback probe and process-aware profile cleanup. Hosted `95c940aaa` and R2 package verified; physical Windows 10 retest pending.
- MD-053 (D-007): fixed intermittent split fallback after share-link expiry with a one-shot lead probe in `segments.rs` (hosted verified on Linux and Windows MSVC).
- MD-054: extracted shared cross-platform `browser_sites.rs`, `browser_provenance.rs`, `maglev_core::filters::NetworkEngine`, and shared `browser_filters.rs` network-rule compilation + WebView2 env guards.
- MD-055 / MD-056: added opt-in experimental native Windows WebView2 host (`browser_windows.rs`, feature `windows-browser-exp`, disabled by default) and downloadable hosted `desktop-windows-webview2-test` bundle (`run-webview2-tests.ps1`, `WINDOWS-CHECKLIST.md`, `verify-windows-webview2.py --self-test`). Hosted MSVC compile and policy tests passed; physical Windows 10/11 runtime testing pending.
- MD-052 adds desktop storage and checksum recovery guidance, tests competing checked-file publishers and observes pending torrent worker completion. Checked downloads still require hard links.

- Added a persistent torrent peer exchange block and Linux temporary browser with explicit URL review.
- Added local bookmarks, optional origin history and per-tab image and script switches on Linux.

## desktop-v0.3.0-alpha · Hosted qualification at 3085f95e2

- Applied Apex 05 branding and corrected the Wayland app ID.
- Added the Torrents workspace with local file selection, explicit tracker-assisted magnet inspection, paused staging, live statistics, recheck, bandwidth and seeding controls. Restore is opt-in and paused. Removal keeps all data.
- Kept HTTP startup independent. Added loopback peer, storage safety, recovery and coexistence coverage. Hosted MSVC passed. Windows GUI hardware testing pending.

## desktop-v0.2.2-alpha · Phase 2C workspace, LinkGrabber & release GUI CI (local tag, unpushed)

- Qualified on hosted Ubuntu 24.04 & Windows Server 2025 at exact commit `a3143eec2`: `Desktop Rust` [52555172455](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52555172455) (core `1272/1272` & `1257/1257`, `desktop-cli` `1288/1288` & `1273/1273`, all `16/16` `desktop::` tests explicit on both) and `Desktop GUI` [52555172400](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52555172400) (`model.test.mjs` `5/5`, release GUI binaries + `runtime-deps.txt` + `SHA256SUMS`). Note: Windows GUI runtime is NOT executed on CI.
- Focused UI refinements (`86374e6ce`): stronger enabled toolbar icon contrast, clearer progress bar fill/text, responsive `.status-filter` (no truncation on `All downloads (100)`), `aria-label` tooltips on icon buttons, simplified `LinkGrabber` placeholder, explicit `Ctrl+V` paste in `LinkGrabber` when no editable control has focus, deduplicated status bar when `Overview` is open, `0.2.2-alpha` version metadata, and clean `960×600` minimum-window layout.
- Added `LinkGrabber` regression coverage for redirects (`302` and blocked `file://`), unknown `Content-Length`, `Standalone` target clearing, and failed-candidate retention; fixed pre-existing timing race in `spread_tests.rs:248` (`a3143eec2`).
- Verified exact `MaglevEngine` / `source.rs` entry points in `TORRENTS.md` (flagging `engine.rs:1098` `Downloads::new` overlap for milestone T1). External version backup `desktop-v0.2.2-alpha` verified with all 4 release executables, metadata, runtime deps, and CI reports.

- Added horizontal workspace tabs (`Downloads`, `LinkGrabber`, `Settings`; no fake `Torrents`/`Browser` tabs) preserving per-tab state/scroll, 3 persisted density presets (`Compact` `21px`, `Standard` `27px`, `Comfortable` `34px`), persistent queue movement (`Move top/up/down/bottom` backed by `Desktop::move_queue` priority ranks), 15 choose/reorder/resize columns with local file icons and host-only URLs, compact collapsible bottom Download Overview, multi-field search/status filter with clear action, and editable per-job `Comment` in Inspector.
- Added initial `LinkGrabber` (`desktop/engine/linkgrabber.rs` + `LinkGrabber.tsx`) with separate `linkgrabber.json` staging store, lazy `OnceLock<reqwest::Client>`, bounded cancellable `HEAD` → 1-byte `Range: bytes=0-0` probes (never unbounded reads), `share_link` reuse, status classification (`available`, `unavailable`, `unknown`, `auth_required`, `unsupported_webpage`, `checking`, `failed`), expiring/secret query hint without leaking raw URLs, duplicate detection, package/folder assignment, selective transfer to `Downloads`, and persistence across restarts.
- Added Downloads table viewport windowing and shallow `jobEquals` memo check (`D-005`/`MD-037`), cutting `1000`-job release PSS from `405.5 MiB` to `314.6 MiB` (`-90.9 MiB`, `WebKitWebProcess` flat at `164.4–166.6 MiB`); measured empty WebKitGTK 4.1 floor at `224.9 MiB` PSS. Fixed `<select>` vertical text clipping in `style.css` and confirm-dialog auto-focus in `Dialog.tsx`.
- Verified locally (`desktop::` `15/15`, `model.test.mjs` `5/5`, release build zero new warnings, Xvfb `1366×768` + native KDE Wayland). Local only; no push, tag, or remote CI run.

## desktop-v0.2.0-alpha · Phase 2B initial desktop GUI qualification (local tag, unpushed)

- Hosted CI verified at `ddbc928f1` on Ubuntu 24.04 (`x86_64-unknown-linux-gnu`) and Windows Server 2025 (`x86_64-pc-windows-msvc`): `Desktop Rust` run `52538224806` (core `1272/1272` & `1257/1257`, `desktop-cli` `1284/1284` & `1269/1269` incl. `catalog::` + 11 `desktop::`, CLI artifacts verified) and `Desktop GUI` run `52538224994` (`model.test.mjs` `3/3`, debug GUI binaries packaged with `SHA256SUMS`). Note: Windows GUI verification covers compilation and UI unit tests only; Windows runtime remains pending.
- Local KDE Wayland QA verified live `System` theme switching, exclusive `owner.lock`, active concurrent transfers, release `D-005` PSS (`233.5–256.5 MiB`, open), and isolated Xvfb verified sorting fix (`compareJobs`), package rename/move/dissolve, cancel keeping `.part`, and Preferences persistence.
- External version backup `desktop-v0.2.0-alpha` (`128M`, `fsck` `52,975` objects) verified with both CLI and GUI executables, metadata, and CI reports.
- Promoted native torrent management (`v0.3.0-alpha`) and integrated browser (`v0.4.0-alpha`) to core priorities in `ROADMAP.md`, with source-backed audits in `TORRENTS.md` and `BROWSER.md`.

## desktop-v0.1.0-alpha · Phase 1 CLI milestone (local tag, unpushed)

- Verified foreground `maglev` CLI on hosted Ubuntu 24.04 (`x86_64-unknown-linux-gnu`) and Windows Server 2025 (`x86_64-pc-windows-msvc`) at `4d5c843b8` (run `52335739921`): core suites `1272/1272` and `1257/1257`, CLI unit tests `3/3`, all 10 process acceptance scenarios, artifact `SHA256SUMS`, and live HTTPS smoke tests on Linux (including non-zero pause/resume of `gh_2.108.0_linux_amd64.tar.gz`).
- Validated HTTP(S) URL parsing (including uppercase schemes, rejecting malformed/empty-authority/credentialed URLs), rejected duplicate CLI flags, pinned `actions/setup-python@v7` in `desktop-ci.yml`, and made `package-cli.sh` repeatable and dirty-tree-safe.
- External version backup `desktop-v0.1.0-alpha` verified with both platform executables and CI evidence. Known limits retained: `D-004` exFAT/FAT32 checked downloads, physical Windows 10, multi-drive, real power loss, and disk exhaustion.

## desktop-v0.1.1-alpha · Phase 2A CLI refinement & multi-download engine (local tag, unpushed)

- Qualified on hosted Ubuntu 24.04 (`x86_64-unknown-linux-gnu`) and Windows Server 2025 (`x86_64-pc-windows-msvc`) at `ec439dbc7` (run `52356741951`, attempt 1): core suites `1272/1272` and `1257/1257`, `desktop-cli` core + `desktop::` suites `1283/1283` and `1268/1268` (all 11 `desktop::` tests on both), release CLI unit tests `5/5`, full `test-cli.py` acceptance on both platforms, and hosted `v0.1.0-alpha` → `v0.1.1-alpha` resume compatibility (`4,194,304` B reused).
- Fixed five user-reported CLI issues: single completion line on interactive TTY and redirected output, eliminated empty `reason -` suffixes, synced `rec.held` after worker drain on split-connection pauses, consistent decimal SI formatting (`B`/`KB`/`MB`/`GB`/`TB`, speed, ETA, elapsed, %) with raw integers in `--json`, and clear direct-file-only explanation for webpages and streaming playlists (no `yt-dlp`).
- Refactored `desktop/engine/` into a multi-download `Desktop` adapter over the existing HTTP-only `Downloads` manager: separate per-job lifecycle and global graceful `shutdown()`, FIFO + signed `priority` scheduling (`#[serde(default)]` for `v0.1.0-alpha` compatibility), configurable active/global/per-host budgets (defaults: 3 active, 4 connections/job, 12 global, 12 per host; Android unchanged), and bounded `EventSubscription` snapshots/events (~5 Hz progress throttle, reserved tail slots for terminal/state transitions, `missed` counter).
- Extended `maglev` CLI (`0.1.1-alpha`) with `batch`, `queue`, `pause`, `pause-all`, `resume-all`, `cancel [--delete-files]`, `remove`, `--paused`, `--priority`, `--max-active`, `--max-global-conns`, `--max-per-host`, and `--json`, keeping single-owner locking and explicit file deletion.
- Added `check.sh`, `check.ps1`, and `desktop-ci.yml` execution of `--features desktop-cli --lib` on both platforms; fixed scheduling races in two new desktop tests (`a4ef08288`), POSIX `tty.bin` guard on Windows (`641c700e4`), and pre-existing `STARTUP_HOLD` race in `engine::tests::rules_apply_promptly_to_other_torrents_while_a_move_runs` (`ec439dbc7`).
- External version backup `desktop-v0.1.1-alpha` (89 MiB) verified with both platform executables and CI evidence. Known limits retained: `D-004` (`MD-025`) exFAT/FAT32 checked downloads, physical Windows 10, multi-drive, real power loss, and disk exhaustion.
- Phase 2B GUI implementation contract & Arch Linux prerequisite audit added in `docs/desktop/GUI.md` (no UI code or dependencies installed).

## desktop-v0.0.2-alpha · Internal engine checkpoint

- Isolated Boost fixtures and made the foreign-file test release its startup hold.
- Added HTTP-only construction and excluded JNI from no-default builds.
- Added Windows storage code and guarded copy fallback against target collisions. Windows builds and native checks remain pending.
- Designed SHA-256 verification. No checksum implementation, CLI, GUI or distributable builds.

## desktop-v0.0.1-alpha · Internal foundation

No desktop application. Linux serial baseline passes, parallel D-001 open. Windows and three Node checks pending.

- Added shared desktop planning, recovery and agent handoff instructions.

- Added locked Rust host checks, a disposable recovery drill, external checkpoint tooling and four shared skills. Windows execution pending.

## desktop-v0.2.0-alpha · in development

Added the Graphite Classic desktop manager with five appearance modes, logical packages, direct-link batches, queue controls, live progress and inspector. Linux debug smoke passed. Isolated GUI build workflow prepared. No release or tag.

### MD-076 · local
- Recheck HTTP stopmarks at admission. Retain the latest snapshot for late subscribers.
- Restore owned HTTP speed limits at startup and respect manual queue overrides.

### Unreleased · external browser developer preview

- Added optional Linux native messaging, manual Firefox link discovery and review in LinkGrabber. Generated an unpacked Chromium variant for testing.
- Fixed notification redaction for multibyte filenames. Browser downloads and clipboard behavior remain unchanged.
