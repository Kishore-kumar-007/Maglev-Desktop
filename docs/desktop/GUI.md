# Phase 2B GUI Implementation Contract

Status: contract & readiness audit only (no frontend code, no mockups, no GUI dependencies installed). Supersedes the Phase 1 pre-refactor assessment; the Phase 2A `Desktop` adapter now provides multi-download queueing, budgets, and bounded events.

## 1. Available `Desktop` adapter operations

Module: `maglev_core::http_dl::driver::desktop::Desktop` (`desktop/engine/{mod,events,format}.rs`, feature `desktop-cli`; consider aliasing `desktop-engine` later to avoid `tokio/signal` in GUI builds).

| Operation | Behavior |
|---|---|
| `open(handle)` / `open_with_config(handle, DesktopConfig)` | Canonicalizes state dir (`0700` on Unix), acquires exclusive `owner.lock`, constructs HTTP-only `Downloads`, sets `ConcurrencyLimits` (defaults: `3` active, `4` conns/job, `12` global, `12` per host) |
| `validate_url(url)` | Enforces `http`/`https` (case-insensitive `scheme://`, no `:///`, host required, no embedded credentials) |
| `add_request(AddRequest)` | Validates URL, folder outside state dir, connection count (`1..=32`), optional 64-hex SHA-256, `priority: i32`, `start_paused: bool`; returns job ID |
| `start(id)` / `resume(id)` / `retry(id)` | Per-job start/resume (paused/queued) or retry (failed); respects queue budgets |
| `pause(id)` | Pauses one job, drains only that job's `turn.lock()`, syncs sidecar `rec.held`, saves, advances queue |
| `cancel(id, delete_files)` | Refuses `finished`; pauses/drains job; deletes partial/sidecar only when `delete_files == true` |
| `remove_completed(id)` | Removes history entry for `finished` jobs only; never deletes files on disk |
| `pause_all()` / `resume_all()` | Pauses active/resolving/verifying/queued jobs and drains; `resume_all` resumes only `Paused(User)` in priority/FIFO order |
| `set_priority(id, priority)` / `set_limits(ConcurrencyLimits)` | Updates scheduling priority or active/global/per-host budgets live and calls `govern()` |
| `snapshot()` / `list()` / `info(id)` / `limits()` | Immediate read of authoritative in-memory snapshot/job state |
| `tick()` / `start_pump()` | Advances accounting, collision auto-naming, `govern()`, and event publishing (`200 ms` active, `1 s` idle backoff) |
| `subscribe()` | Returns `EventSubscription` (bounded `mpsc` + `watch` snapshot) |
| `shutdown()` | Idempotent: stops new work, halts pump, shuts down `Downloads`, drains all `turn.lock()`, syncs sidecars, saves, emits `Shutdown`, releases `owner.lock` on drop |

## 2. Event subscription & snapshot structures

- `EventSubscription { events: mpsc::Receiver<EngineEvent>, snapshot: watch::Receiver<DesktopSnapshot> }`
- `DesktopSnapshot { jobs: Vec<JobSnapshot>, stats: AggregateStats, limits: ConcurrencyLimits }`
- `JobSnapshot`: `id`, `name`, `state`, `downloaded`, `size`, `down_bps`, `eta`, `segments_active`, `segments_requested`, `queue_position`, `priority`, `checked`, `verified`, `verification_state`, `error` (`DlErrInfo`), `paused_by`, `notice`, `added_at`, `finished_at`, `active_secs`, `folder`, `destination_path`, `url_display`.
- `AggregateStats`: `total_jobs`, `active_jobs`, `resolving_jobs`, `verifying_jobs`, `queued_jobs`, `paused_jobs`, `needs_link_jobs`, `failed_jobs`, `finished_jobs`, `active_connections`, `total_down_bps`, `total_downloaded`, `total_known_bytes`, `active_eta_secs`, `shutting_down`.
- `EngineEvent { seq: u64, missed: u64, kind: EventKind, job_id: Option<String>, job: Option<JobSnapshot>, stats: AggregateStats }` where `EventKind` is `added | state_changed | progress | completed | failed | removed | shutdown`.
- Backpressure: default `event_buffer = 64`, `event_interval = 200 ms` (~5 Hz max). Up to `(buffer / 4).clamp(1, 8)` tail slots are reserved so slow consumers drop `progress` (incrementing `missed`) before losing terminal/state transitions, and `try_send` never blocks the engine or shutdown. Consumers seeing `missed > 0` re-sync from `snapshot`.

## 3. Tauri 2 commands & frontend event payloads

Expose thin `#[tauri::command]` wrappers returning `Result<T, GuiError>` (`{ code, message, retryable }`):

- Queries: `get_snapshot() -> DesktopSnapshot`, `get_job(id) -> JobSnapshot`, `get_limits() -> ConcurrencyLimits`.
- Mutations: `add_download(AddDownloadInput) -> String`, `pause_job(id) -> JobSnapshot`, `resume_job(id)`, `retry_job(id)`, `cancel_job(id, delete_files: bool)`, `remove_completed(id)`, `pause_all() -> DesktopSnapshot`, `resume_all() -> Vec<String>`, `set_priority(id, priority: i32) -> JobSnapshot`, `set_limits(ConcurrencyLimits)`.
- System helpers: `pick_download_folder()` (via `tauri-plugin-dialog`), `reveal_in_folder(id)` (safe validated path only, never shell strings).
- Emit two frontend events from one Rust forwarder task consuming `EventSubscription`:
  - `maglev://event` → serialized `EngineEvent` (exact raw byte integers; UI formats decimal SI units matching CLI).
  - `maglev://snapshot` → serialized `DesktopSnapshot` (sent on startup, consumer resync, and `missed > 0`).

## 4. Lifecycle, state ownership, CLI coexistence & errors

- **Startup:** Initialize `tauri-plugin-single-instance` first; second GUI launch focuses the existing window. Open `Desktop` inside `setup()`, call `start_pump()`, spawn the single `EventSubscription` → `app.emit(...)` forwarder, then show the window.
- **Shutdown:** Window close hides to tray while active work runs (or quits if tray disabled/unavailable). Explicit Quit or OS exit calls `desktop.shutdown().await` before exiting so all workers drain, sidecars sync, and `owner.lock` releases cleanly.
- **Exclusive ownership & CLI coexistence:** One `owner.lock` guards `MAGLEV_STATE_DIR` (or `ProjectDirs` local data). If CLI holds the lock when GUI starts, surface a plain-English error dialog (`STATE_LOCKED`: close the running `maglev` CLI process or pick a separate `MAGLEV_STATE_DIR`) and offer Retry / Quit. Do not add daemon IPC or auto-steal locks.
- **Errors:** Map `Desktop` errors (`NOT_A_FILE`, `CHECKSUM`, `PERMISSION`, `STATE_LOCKED`, `INVALID_URL`, `SHUTTING_DOWN`) to plain-English UI messages and actions (Retry, Pick folder, Resume, Copy details). Keep `D-004` (`MD-025`) closed-fail behavior visible for checked downloads on exFAT/FAT32. Direct HTTP(S) only (explain no `yt-dlp`).
- **Filesystem permissions:** Restrict Tauri capabilities to least privilege (`core:default`, `event:default`, `dialog:allow-open`). Do not enable unrestricted shell execution. Never place `MAGLEV_STATE_DIR` inside the user's download folder. Keep `remove` (history only) and `cancel --delete-files` (explicit confirmation dialog) distinct.

## 5. System tray & platform dependencies

- **Tray:** `TrayIconBuilder` + `Menu` (`Show`, `Pause all`, `Resume all`, `Quit`). Guard against absent StatusNotifierItem hosts on Linux so the app falls back to normal close-to-quit instead of panicking or hiding invisibly.
- **Linux runtime/build deps:** `webkit2gtk-4.1`, `gtk3`, `libayatana-appindicator` (tray), `openssl`, `librsvg`, `pkgconf`, `base-devel`, `nodejs`, `npm`, `patchelf` + `xdotool` (AppImage/bundle tooling).
- **Windows runtime/build deps:** MSVC Build Tools, Rust `x86_64-pc-windows-msvc`, WebView2 Evergreen Runtime (bundled via bootstrapper in NSIS/MSI). Code signing stays separate.
- **Arch Linux host audit (2026-12-28, read-only, nothing installed):**
  - Installed: `webkit2gtk-4.1 2.54.5-1`, `gtk3 1:3.24.52-2`, `openssl 4.1.1-1`, `librsvg 2:2.63.5-1`, `pkgconf 3.0.11-1`, `base-devel 1-2`, `nodejs 26.15.1-1`, `npm 12.2.3-1`, `curl 8.24.0-1`, `rustc`/`cargo 1.100.1`. `pkg-config` OK for `webkit2gtk-4.1`, `gtk+-3.0`, `openssl`, `librsvg-2.0`.
  - Missing (not installed by agent): **`libayatana-appindicator`** (`ayatana-appindicator3-0.1`, needed for tray), **`patchelf`** (AppImage bundling), **`xdotool`** (optional UI automation).
  - Note: `--no-default-features` still links `librqbit`, `adblock`, and `mp3lame-sys` (LGPL C build); evaluate gating non-HTTP modules before public GUI redistribution.

## 6. Recommended GUI project structure

```
desktop/gui/
  src-tauri/          # Cargo crate depending on maglev-core (--no-default-features --features desktop-cli)
    Cargo.toml        # Isolated from Android crate & Cargo.lock impact
    tauri.conf.json
    capabilities/default.json
    src/main.rs       # Single-instance, Desktop lifecycle, tray, commands, event forwarder
  ui/                 # Standalone Vite + React + TypeScript app (isolated package.json & lockfile)
    src/api/maglev.ts # Typed invoke/listen wrappers matching DesktopSnapshot / EngineEvent
    src/format.ts     # Decimal SI formatting matching desktop/engine/format.rs
    src/...           # Screens deferred until visual design is provided
```

Do not touch the root React Native / Expo `package.json`, `package-lock.json`, or Android modules.
