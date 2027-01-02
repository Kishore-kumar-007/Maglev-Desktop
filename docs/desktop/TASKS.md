# Desktop work queue

Use pending, active, blocked or done. Link evidence in QA.md. Separate partial results from completion.

| ID | State | Completion evidence |
|---|---|---|
| MD-001 | Done | Checkout and branch recorded in QA.md |
| MD-002 | Done | Record toolchain, remotes, CI triggers and dependency audit |
| MD-003 | Done | Original parallel failure D-001 addressed by MD-010 |
| MD-004 | Done | Script guarded on Linux. Native Windows blocked pending Windows session |
| MD-005 | Done | Fixture and HDD checkpoint-f393b70d6 verified, see QA.md |
| MD-006 | Done | Four shared skills and standalone commands validated |
| MD-007 | Done | Antigravity resumed on feature/desktop-foundation (a51581135) and verified test-backup.py fixture HEAD/restored SHA match (96a013ee7); shared HEAD unchanged, see QA.md |
| MD-008 | Done | Phase 1 qualified as local annotated tag desktop-v0.1.0-alpha (4d5c843b8); hosted Linux & Windows CLI + live HTTPS + external backup verified, hardware limits retained in QA.md |
| MD-009 | Done | Review MD-007, rerun recovery fixture and audit foundation tag triggers |
| MD-010 | Done | Boost isolated in test engine startup. Both parallel retests passed D-001 |
| MD-011 | Done | Linux storage tests passed. Cross-check E0463, native Windows pending |
| MD-012 | Done | Gate JNI, compare Cargo trees and default build |
| MD-013 | Done | Evaluate session-free HTTP and exercise real driver |
| MD-014 | Done | Design checksum and recovery contract |
| MD-015 | Done | Locked npm install. Engine checks green except .so skip |
| MD-016 | Done | Linux regression and both internal tag restores verified in QA.md |
| MD-017 | Done | Reproduce startup hold setup in foreign-file fixture, retest in parallel |
| MD-018 | Done | Hosted MSVC 1257 passed at 3ae4169d2. Hardware checks pending |
| MD-019 | Done | Direct HTTP-only SHA-256 verified on Linux. See QA for recovery tests and MD-018 for Windows |
| MD-020 | Done | Antigravity independently verified external HDD desktop-v0.0.2-alpha (`backup.py verify` exit 0, fsck 52502 objects); restored SHA matches tag and expected 1eec6abfb59ca3034606239b0e35f5e7af8bf2ad; shared HEAD unchanged at 40d5f81dd, see QA.md |
| MD-021 | Done | Audit inherited Actions, pin hosted jobs, validate workflow and native storage fixtures |
| MD-022 | Done | Read-only gh helpers and shared skill, exercise errors and SHA checks |
| MD-023 | Done | Linux and fixture checks passed, HDD checkpoint-db0e8f511 recovered. Local push review only |
| MD-024 | Done | Sanitized publication, hosted checks and checkpoint-49ffb3d79 verified |
| MD-025 | Open | D-004 fault coverage added. Retain hard links until durable destination ownership and restart reconciliation are proven. |
| MD-008a | Done | HTTP adapter and foreground CLI. Build and exercise locked state |
| MD-008b | Done | Linux process suite and release packaging passed. Workflow lint passed |
| MD-008c | Done | Push 4d5c843b8 to desktop-dev, run 52335739921 green on Ubuntu 24.04 & Windows 2025, artifacts/checksums/live HTTPS/external backup verified, local tag desktop-v0.1.0-alpha created (unpushed), see QA.md |
| MD-026 | Done | Phase 2A CLI fixes (single TTY/redirected completion, no empty `reason -`, split-pause `rec.held` sync at 6,553,600 B, SI units, media-link explanation); unit 5/5 & `test-cli.py` pass, see QA.md |
| MD-027 | Done | Multi-download `Desktop` adapter, optional core `ConnBudget` & priority sort, bounded `EventSubscription`, 9/9 `desktop::` tests, `1281/1281` desktop-cli & `1272/1272` no-default pass, see QA.md |
| MD-028 | Done | Phase 2A qualified as local annotated tag `desktop-v0.1.1-alpha` (`ec439dbc7`); run `52356741951` green on Ubuntu 24.04 (`1272/1272`, `1283/1283`, CLI `5/5`, `test-cli.py`) & Windows 2025 (`1257/1257`, `1268/1268`, CLI `5/5`, `test-cli.py`), hosted `v0.1.0-alpha` compat, benchmark root cause, external backup (89 MiB) & Phase 2B GUI contract verified, see QA.md |
| MD-029 | Done | Local Tauri host and logical packages, lock and restart smoke in QA.md |
| MD-030 | Done | Local Graphite Classic GUI, settings, table, inspector and job controls. See QA limits |
| MD-031 | Done | Phase 2B qualified as local annotated tag `desktop-v0.2.0-alpha` (`ddbc928f1`); `Desktop Rust` `52538224806` & `Desktop GUI` `52538224994` green on Ubuntu 24.04 & Windows Server 2025, `128M` external backup verified, KDE Wayland/Xvfb QA & `D-005` baseline recorded; Windows GUI runtime pending hardware |
| MD-032 | Slice 1 hosted verified | `a4cd3a1ff`/`2e501ae49`/`ef32d6050`/`7656f0872`: [ARCHIVES.md](ARCHIVES.md), pure-Rust ZIP (Stored/Deflate/Zip64/data descriptors/CRC-32) behind `desktop-cli` only (Android unaffected), 13 split `archives::tests::*` tests passed on Ubuntu 24.04 & Windows Server 2025 CI (`52985775788`), live `ArchiveManager::subscribe()` UI updates, `write_private_atomic` `0o600`, partial-promotion rollback, forged-header size cap, real Xvfb GUI extraction cross-checked byte-for-byte vs Python `zipfile` manifest (`completed`/`password_required`/`failed`, source archives preserved); encrypted ZIP/7z/RAR/TAR/multipart extraction stay honestly unsupported |
| MD-033 | Done | Qualified in local tag `desktop-v0.2.2-alpha` (`a3143eec2`): horizontal tabs (`Downloads`/`LinkGrabber`/`Settings`), 3 persisted densities (`29` rows at `1366×768` Compact, zero clipping at `960×600`), persistent queue movement, 15 columns with choose/reorder/resize, bottom Overview, deduplicated status bar, toolbar contrast & `aria-label`s, progress visibility; `model.test.mjs` `5/5` on Linux & Windows CI |
| MD-034 | Done | Qualified in local tag `desktop-v0.2.2-alpha` (`a3143eec2`): separate `linkgrabber.json`, explicit paste + `Ctrl+V`, lazy `OnceLock<Client>`, bounded cancellable `HEAD` → 1-byte `Range` probes, `share_link` reuse, redirects/unknown-length/Standalone-clear/failed-candidate tests; **`16/16` `desktop::` tests passed on both Ubuntu 24.04 and Windows Server 2025 CI** |
| MD-035 | Done | `v0.3.0-alpha` core priority: torrent architecture audit & exact verified `MaglevEngine` / `source.rs` entry points in `docs/desktop/TORRENTS.md` (overlap at `engine.rs:1098` `Downloads::new` flagged) |
| MD-036 | Done | `v0.4.0-alpha`/`v0.4.1-alpha` core priority: browser architecture audit written in `docs/desktop/BROWSER.md` (implementation follows torrents) |
| MD-037 | Done | Qualified in `desktop-v0.2.2-alpha` (`a3143eec2`): empty WebKitGTK 4.1 floor (`224.9 MiB` PSS), `0/100/500/1000` profiling, table windowing + lazy `LinkGrabber` client (`-90.9 MiB` at `1000` jobs, `WebKitWebProcess` flat `164.4–166.6 MiB`), 10-cycle leak probe noted; `D-005` stays open |
| MD-038 | Done | Codex Apex assets and T1 lazy session, verify build, loopback and restart |
| MD-039 | Done | T2 local preview, cancellable resolution, selected paused staging, collision and duplicate checks, paused restart |
| MD-040 | Done | Torrent workspace and native dialog, verify real local transfer |
| MD-041 | Done | Torrent lifecycle, metrics and policy, verify limits and removal |
| MD-042 | Done | External checkpoint-bffebb4b5 verified. Both Linux reruns passed. Windows readiness reviewed locally, hosted execution pending. D-006 remains open. |
| MD-043 | Done | Qualify native torrents, verify Windows boundary writes, hosted artifacts and external recovery |
| MD-044 | PEX verified locally | Codex desktop-dev · discovery controls and selection safety, loopback checks |
| MD-045 | Linux fixture passed | Native browser isolation and safe LinkGrabber handoff, fixture and GTK checks |
| MD-046 | Linux smoke passed | Local site library, privacy and regression checks |
| MD-047 | Linux passed, Windows exp built (runtime gated) | Shared policy/persistence (`MD-054`), experimental `windows-browser-exp` host (`MD-055`), and downloadable Windows test bundle (`MD-056`) compile/pass hosted policy tests on `44c67511a`; `browser::supported()` stays disabled by default on Windows until physical Windows 10/11 WebView2 runtime gates pass |
| MD-048 | Linux passed, Windows gated | Xvfb `smoke.sh` (HTTP & `--torrent`) and physical KDE Wayland (`wayland-1`, KWin `6.8.4`, Radeon 610M, `1.0→1.25→1.0` scale, focus/shortcuts/`Sites`, handoff, close, restart) passed at `5153cee22`; `checkpoint-5153cee22` verified; Windows WebView2 remains disabled pending `MD-047` gates; `D-004`/`D-005`/`D-006` open, see QA.md |
| MD-049 | Linux passed, Windows gated | Fixed torrent restart history (`history.json` + legacy fallback, `22/22` `desktop::`), unified address/search bar, tab controls & reopen, non-modal browser lifecycle, native WebKitGTK content blocking (`--blocking` ok), user-local install/uninstall scripts (disposable test ok; live `~/.local/` untouched), bounded `smoke.sh` waits, 5-cycle Wayland soak flat (`308.2 MiB` closed), WebView2 blueprint in `BROWSER.md`; `D-004`/`D-005`/`D-006` open |
| MD-050 | Linux release passed, CI ready | Fixed `browser::web` Windows `cfg` bug, extracted shared policy helpers (`10/10` release `browser::`), excepted-site status label, `verify-windows-webview2.py`, `desktop-ci.yml` torrent history check; full `check.sh` (`1272/1272`, `1294/1294`) + default JNI check ok; release GUI (`42.3 MB`) passed all 3 `smoke.sh` modes & 5-cycle Wayland soak (`306.9 MiB` closed); `D-004`/`D-005`/`D-006` open |
| MD-051 | Published | desktop-dev default at 209c976ca. Both hosted runs passed, artifacts verified, KDE launcher installed and external checkpoint restored. Social preview and visual icon check remain manual. |
| MD-052 | Hosted verified | Publication faults, D-006 diagnostics and desktop error guidance verified on Linux & Windows `Desktop Rust` `52826033139` (`44c67511a`); `D-004`/`D-006` remain open |
| MD-053 | Hosted verified | D-007 fixed in `a22daa140` (lead probe in `segments.rs`) + `98249297a` CI race yield; passed on both Linux (`1,275/1,275`, `1,298/1,298`) and Windows MSVC (`1,260/1,260`, `1,283/1,283`) in `Desktop Rust` `52826033139` (`44c67511a`), see QA.md and BUGS.md |
| MD-054 | Hosted verified | Extracted cross-platform `browser_sites.rs`, `browser_provenance.rs`, `maglev_core::filters::NetworkEngine`, and shared `browser_filters.rs` network compilation + `check_webview2_env_vars` (`b0d8eba7a`); `15/15` `browser::` tests on both Linux & Windows (`52826033207`), Linux `smoke.sh` & 10-cycle soak passed |
| MD-055 | Exp compiled, runtime pending | Native Win32/WebView2 host (`browser_windows.rs`, `2,186` lines, zero stubs) behind non-default `windows-browser-exp` compiles cleanly on `windows-2025` MSVC (`44c67511a`, `52826033207`, `15/15` tests, `pe_icon_present=True`, `hosted_webview2_runtime=158.0.4370.61`); zero new crates (`Cargo.lock` `+3` edges); physical Windows 10/11 runtime verification unrun |
| MD-056 | Hosted verified | Self-contained `desktop-windows-webview2-test-44c67511a86cfc0d3f79b0d8b283f1846610fa68-1` bundle (both normal & experimental `.exe`, `fixture.py`, `verify-windows-webview2.py`, `run-webview2-tests.ps1`, `WINDOWS-CHECKLIST.md`, `build.txt`, `runtime-deps.txt`, `SHA256SUMS` OK); `SELF_TEST_OK`; physical run pending |
| MD-057 | Kit verified on Linux, physical pending | Windows launcher, embedded interpreter, automatic restarts and loopback QA transferred. Await manual results. |
| MD-058 | Linux verified | Physical baseline recorded, local changes at 35d78fbd2. Windows retest MD-059 pending. |
| MD-059 | Hosted & R2 verified, physical pending | `95c940aaa` passed `Desktop Rust` `52975425419` and `Desktop GUI` `52975425484` incl. Windows Server 2025 startup probe (`browser_exited`, `profile_removed`, `exit: 0`, `profile_remaining: false`). R2 ZIP (`32,732,448` B) built, tamper-checked and verified; physical Windows 10 retest pending. |
| MD-060 | Pending | Measure close and restart transitions and reproduce active torrent recovery with controlled peers on Windows. |
| MD-061 | Hosted verified | `a7749567b`/`ee2f9e1fe`/`7656f0872`: `16,384`-file torrent bounds, compact v2 receipts (v1 compat), `DirCache`, `16 TiB` cap, actionable `EMFILE` message, virtualized searchable `TreeView` (sub-16 ms at `16,384` files, empty-filter state), opt-in DHT/listen/port (default OFF, zero UPnP), `seed_minutes`, rate-limited reannounce, non-private tracker add/remove (clears input on torrent switch); all required `storage::`/`policy::`/`torrent_*` checks passed on Ubuntu 24.04 & Windows Server 2025 (`52985775788`); post-add file selection stays guarded pre-add only (`TORRENTS.md`) |
| MD-062 | Hosted verified | `992581cc1`/`7656f0872`: standalone `http_limiter` (`Downloads::http_only`, zero torrent networking), decimal SI `Settings → Bandwidth`, footer alt-speed toggle (guards unset temp limit), per-job `set_job_http_limit`; `global_http_limit_throttles_aggregate_and_updates_live` passed on both Ubuntu 24.04 & Windows Server 2025 (`52985775788`) |
| MD-063 | Hosted & R2B verified, physical pending | Independent audit fixes (`7656f0872`), maintained repository-relative Windows QA packager (`74611ebb0`: `scripts/desktop/package-windows-qa.py`, `test-package-windows-qa.py`, `scripts/desktop/windows-qa/` 0–10 menu + offline fixtures), hosted CI green (`Desktop Rust` `52985775788`, `Desktop GUI` `52985775789`, Server 2025 probe passed), and `Maglev-Windows-Live-Test-R2B-74611ebb0.zip` (`33,043,974` B, `69` entries) verified & delivered; physical Windows 10 R2B testing pending |
| MD-064 | Linux archive tests passed | Codex desktop-dev, archive safety and streaming formats, targeted regressions, GUI build and recovery. |
| MD-065 | Linux package and GUI checks passed | Codex desktop-dev, package extraction policy and persistence, validate catalog and GUI. |
| MD-066 | Linux verified, Windows CI pending | Antigravity desktop-dev: fail-closed `archives.json` (`symlink_metadata`, `take(4 MiB + 1)`, `MAX_HISTORY_RECORDS = 10_000`, key/message checks, persist error rollback, GUI `extraction_error`), `ExtractRecord.staging_dir` ownership retention without auto-delete, `promote_no_replace` link-cleanup fix, `tar_stream` checked offset/padding math, 5 new deterministic recovery tests (`archives::` + `catalog::` `23/23`), `archive-smoke.sh` passed (`202` exact files, `2` stable receipts, `shutdown 109 ms`), encrypted-ZIP evaluation in `ARCHIVES.md` (deferred offline). |
| MD-067 | Foundation landed, decoding planned | Added bounded `validate_multipart_set()` (`MAX_DIR_SCAN = 20_000`, non-symlink regular volumes, gap detection, `16 GiB` cap, deduplication key) + unit coverage. Multi-volume decoding, `7z`, and `XZ` remain pending reader/memory review. |
| MD-068 | Hosted verified (Linux + Windows `Desktop GUI`, Linux `Desktop Rust`; Windows `desktop-cli` `scheduler::*` + adapter integration test passed inside `1,317/1,318`) | Pure evaluator `desktop/engine/scheduler.rs`, `Desktop::apply_schedule_http`, `scheduler_applies_reverts_and_respects_user_stop_across_restart`, compact `Settings → Schedule` UI. All scheduler tests passed on both Linux and Windows Server 2025 MSVC. |
| MD-069 | Linux verified | Persistent HTTP queue gates and batched GUI controls (`MAGLEV_QUEUE_SMOKE=1`, loopback tests). |
| MD-070 | Linux verified | LinkGrabber eligible-only bulk promotion and context actions (`MAGLEV_QUEUE_SMOKE=1`). |
| MD-071 | Linux verified | Mixed package selection and guarded history cleanup (`model.test.mjs` `12/12`, Xvfb). |
| MD-072 | Linux verified | Fresh replacement link with separate empty destination and inherited integrity; `Dialog.tsx` focus fix verified in Xvfb. |
| MD-073 | Linux verified | Combined transfer controls and session-owned torrent holds (`1,333/1,333` `desktop-cli`). |
| MD-074 | Linux verified | Manual hold refinements (`disabled`, `skipped`, `stopped`) and queue promotion. |
| MD-075 | Blocked on Windows `stopmark` test (`stopmark_holds` local fix ready, unpushed) | `EventHub` terminal-slot fix (`bbb1bcb22`) verified passed on Windows (`slow_consumer`). `stopmark_persists_triggers_stopped_and_clears_safely` failed on Windows (`!out.join("second.bin").exists()`) during `State::Verifying`/`ProbeOk`. Local unpushed `stopmark_holds` fix committed for Codex. |
| MD-076 | Linux regression passed, Windows pending | Stopmark revalidation, event recovery and scheduler ownership. D-010 open. |
| MD-077 | Linux GUI verified | Disposable Xvfb release GUI test at `dade9d411`: active `speed_cap`+`pause_all` -> manual `Resume All` clears `applied_pause` -> restart stays `running` with `Cap: 300.0 kB/s` -> `Stop All` persists `stopped`. |
| MD-078 | Linux verified, Windows disabled by default | Bounded `browser_discovery.rs` (`500` items / `1 MiB` budget, opaque IDs, generation & method gating, redirect taint, segment suppression) + trusted GTK `Files (N)` popover + `Review` handoff (`browser::` `21/21`, loopback Xvfb `Files (4)`, `7 == 7` zero hidden probes, zero query leaks). |
| MD-079 | Linux verified | `torrentSpaceStatus()` (`unknown`/`empty`/`ok`/`tight`/`insufficient`), `aria-checked="mixed"`, inline free-space status in `TorrentDialog.tsx` (`model.test.mjs` `13/13`, Vite/TS build). |
| MD-080 | Hosted verified | `533691b52` passed `Desktop Rust` [`53172575562`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53172575562) (Linux `1,275/1,275` core, `1,336/1,336` `desktop-cli`; Windows Server 2025 MSVC `1,260/1,260` core, `1,320/1,320` `desktop-cli`) and `Desktop GUI` [`53172575415`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53172575415) (both OSes + WebView2 probe `status: passed`, `profile_remaining: false`, all 5 `SHA256SUMS` manifests verified); `D-010` marked hosted verified |
| MD-081 | Linux verified | `03457bc2f` + `24ed06780` + `9298204dd` + `6a8799570`: bounded request/response identity, nullable WebKit `connect_sent_request` fix, category counts, multi-select, guarded `Get Info`, bulk LinkGrabber staging, and compact `960×600` layout verified via release `browser/smoke.sh --discovery` (`DISCOVERY_SMOKE_OK`, screenshots inspected) |
| MD-082 | Linux verified, Windows compile pending | `e8ddf478d`: opt-in native system tray (`tray.rs`, Tauri `tray-icon`, defaults OFF, safe fallback on missing status notifier, single-instance restore, decimal SI speed, `md.quit` reset on close error + `owner.lock` release); release `tray-smoke.sh` (`TRAY_SMOKE_OK`) |
| MD-083 | Linux verified, Windows no-op pending | `01c998312`: opt-in Linux DBus notifications (`notify.rs`, zero new crates via `gtk::gio`, quiet mode, batch grouping, dedup cooldown, no startup history replay, filename-only sanitization); `notify::` + `browser::` `26/26`, release `notify-smoke.sh` (`NOTIFY_SMOKE_OK`) |

MD-084 · Active · Codex on desktop-dev. Bounded native messaging and owner-only IPC. Verify frame, caller and retry handling.
MD-085 · Planned · Shared Firefox / Chromium popup, scoped discovery and review. Test in disposable profiles.
MD-086 · Planned · Integration preferences, clipboard feasibility and alpha readiness.
