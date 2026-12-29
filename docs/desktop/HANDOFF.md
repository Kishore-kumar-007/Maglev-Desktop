Apex verified checkpoint-0dbc352ab. b90ebb54b corrected KWin app ID. T1 edit desktop/engine and vendor restore hold, then run desktop::tests::torrent.
Codex MD-038 from b957ad8e9. Verify Apex build then T1 lazy session with disposable peers and HTTP regression.
# desktop-dev · post desktop-v0.2.2-alpha (ready for Codex milestone T1)

No active writer (Antigravity released after qualifying `desktop-v0.2.2-alpha` on hosted Ubuntu 24.04 & Windows Server 2025, creating the versioned external backup, and finalizing `TORRENTS.md` entry points).

- **Branch:** `desktop-dev`
- **Qualified published commit & local tag:** `desktop-v0.2.2-alpha` → `a3143eec2756845418d4a82ae5b6d57a0de3a50f` (`origin/desktop-dev`, tag unpushed; no GitHub Release)
- **Prior tags (all unpushed):** `desktop-v0.0.1-alpha`, `desktop-v0.0.2-alpha`, `desktop-v0.1.0-alpha` (`4d5c843b8`), `desktop-v0.1.1-alpha` (`ec439dbc7`), `desktop-v0.2.0-alpha` (`ddbc928f1`), `desktop-v0.2.2-alpha` (`a3143eec2`).
- **Hosted artifacts (gitignored):** `desktop-package/hosted-a3143eec2/{cli,gui}` (plus prior `hosted-4d5c843b8`, `hosted-ec439dbc7`, `hosted-ddbc928f1` preserved).
- **CI runs at `a3143eec2`:**
  - `Desktop Rust` [52555172455](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52555172455) (`success`): Linux `1272/1272` + `1288/1288` (`16/16` `desktop::`), Windows `1257/1257` + `1273/1273` (`16/16` `desktop::`).
  - `Desktop GUI` [52555172400](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52555172400) (`success`, compile + `model.test.mjs` `5/5`; Windows GUI runtime NOT executed on CI): release `maglev-desktop-linux-x86_64` (`30,055,920` B) & `maglev-desktop-windows-x86_64.exe` (`17,908,224` B).

## Design & scope status

- **Phase 2C UI design is finalized** — do not redesign, do not add a new app icon yet, keep native window decorations and all 5 themes.
- **Confirmed core priorities:** Native torrent management (`v0.3.0-alpha`, `docs/desktop/TORRENTS.md`) → Integrated browser (`v0.4.0-alpha`, `docs/desktop/BROWSER.md`) → Archive extraction (`v0.5.0-alpha`, `MD-032`).

## Open defects & limitations

- `D-004` (`MD-025`): exFAT/FAT32 checked download publication.
- `D-005`: GUI memory budget (`224.9 MiB` empty WebKitGTK 4.1 floor; `314.6 MiB` at `1000` virtualized jobs; 10-cycle tab/dialog probe `+21.4 MiB` in `WebKitWebProcess`; `150 MiB` aspirational on WebKitGTK; Windows WebView2 profiling pending).
- `MD-032`: archive extraction / multipart (`v0.5.0-alpha`).
- Unverified / absent: Windows GUI runtime, physical Windows 10, multi-drive transfers, real power loss, physical disk exhaustion, clean-target binary portability tests, and local `actionlint` (not installed).

## Codex takeover instructions · Milestone T1 (Native Torrent Management)

Read `docs/desktop/TORRENTS.md` (exact verified entry points) before editing. **Do not** begin browser or extraction work yet.

1. **Prevent duplicate HTTP manager (`native/maglev-core/src/engine.rs:1098`):**
   - `MaglevEngine::new` (`engine.rs:939`) unconditionally calls `Downloads::new(..., &session_dir, ...)` against `maglev-downloads.json` and starts `StreamServer::start` (`:1090`) + `DebridJobs::load`.
   - Add a `torrents_only` option/constructor so desktop skips `Downloads::new`, `StreamServer::start`, and `DebridJobs::load`, AND store torrent session state under **`<state_dir>/torrents/`** (never `<state_dir>/`).
2. **Implement lazy `desktop/engine/torrents.rs` (`TorrentAdapter`):**
   - Wrap `tokio::sync::OnceCell<Arc<MaglevEngine>>` so HTTP-only sessions never start DHT/UPnP/TCP/uTP sockets or extra threads.
   - Reuse existing entry points: `source::{parse_source, check_supported, normalize_btih}`, `MaglevEngine::{resolve_metadata, resolve_activity, cancel_resolve, add_torrent, resolve_files, pause, resume, resume_anyway, recheck, delete, set_included_files, set_file_priorities, remove_files, set_torrent_limits, set_torrent_stop_when_done, set_global_limits, set_transfers_allowed, list, detail, piece_bitfield, reannounce, add_trackers, remove_tracker, export_torrent, shutdown}`.
   - Explicitly release `STARTUP_HOLD` (`engine.rs:116`) via `set_transfers_allowed(true, STARTUP_HOLD)` after applying limits/policy.
3. **Verify T1 before touching GUI:**
   - Test zero torrent sockets/threads before first torrent is added.
   - Add a local loopback two-peer transfer test (no public swarm required) plus clean shutdown with active HTTP + active torrent simultaneously.
   - Preserve `owner.lock` single-owner protection and all existing `desktop::` (`16/16`) and core tests.

T1 sources in desktop/engine/{mod,torrents,tests}.rs and vendor/librqbit/src/session.rs. Initial two tests passed before admission guard. Full rerun logs /tmp/t1-* on this host. Check grep FAILED /tmp/t1-desktop and rerun cargo test -j2 --locked --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --lib desktop::tests::torrent.
