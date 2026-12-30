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
| MD-032 | Pending | `v0.5.0-alpha`: safe manual and automatic archive extraction and multipart sets |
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
| MD-047 | Linux checks, Windows gated | Validate native Linux desktop interactions, permission and POST fixtures and WebView2 isolation contract before enabling Windows browsing |
| MD-048 | Linux passed, Windows gated | Xvfb `smoke.sh` (HTTP & `--torrent`) and physical KDE Wayland (`wayland-1`, KWin `6.8.4`, Radeon 610M, `1.0→1.25→1.0` scale, focus/shortcuts/`Sites`, handoff, close, restart) passed at `5153cee22`; `checkpoint-5153cee22` verified; Windows WebView2 remains disabled pending `MD-047` gates; `D-004`/`D-005`/`D-006` open, see QA.md |
| MD-049 | Linux passed, Windows gated | Fixed torrent restart history (`history.json` + legacy fallback, `22/22` `desktop::`), unified address/search bar, tab controls & reopen, non-modal browser lifecycle, native WebKitGTK content blocking (`--blocking` ok), user-local install/uninstall scripts (disposable test ok; live `~/.local/` untouched), bounded `smoke.sh` waits, 5-cycle Wayland soak flat (`308.2 MiB` closed), WebView2 blueprint in `BROWSER.md`; `D-004`/`D-005`/`D-006` open |
| MD-050 | Linux release passed, CI ready | Fixed `browser::web` Windows `cfg` bug, extracted shared policy helpers (`10/10` release `browser::`), excepted-site status label, `verify-windows-webview2.py`, `desktop-ci.yml` torrent history check; full `check.sh` (`1272/1272`, `1294/1294`) + default JNI check ok; release GUI (`42.3 MB`) passed all 3 `smoke.sh` modes & 5-cycle Wayland soak (`306.9 MiB` closed); `D-004`/`D-005`/`D-006` open |
| MD-051 | Published | desktop-dev default at 209c976ca. Both hosted runs passed, artifacts verified, KDE launcher installed and external checkpoint restored. Social preview and visual icon check remain manual. |
| MD-052 | Local pass complete | Publication faults, D-006 diagnostics and desktop error guidance. See QA for the initial core failure. |
| MD-053 | Local fix complete | D-007 root cause reproduced/fixed locally (`segments.rs` lead probe + `MAGLEV_TRACE_EXPIRY` hook + 2 deterministic `share_tests`); `14/14` share, `10/10`+`5/5` repeats, `1,275/1,275` core, `1,298/1,298` desktop-cli, both `cargo check`s (5 baseline warnings); Windows CI pending |
