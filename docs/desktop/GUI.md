# Phase 2B GUI Implementation Contract

Local Linux implementation under desktop/gui. Windows and release qualification pending. See QA.md for tested scope.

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

## 3. Build and run from checkout root

Use Node 22.18+ with npm, the core Rust toolchain, GTK3, WebKitGTK 4.1, pkg-config, librsvg and OpenSSL on Linux. Windows requires MSVC and WebView2. No global Tauri CLI is needed.

```sh
(cd desktop/gui/ui && npm ci && node --test model.test.mjs && npm run build)
cargo build --locked -j2 --manifest-path desktop/gui/src-tauri/Cargo.toml
desktop/gui/src-tauri/target/debug/maglev-desktop
```

For disposable testing prefix the last command with `MAGLEV_STATE_DIR="$(mktemp -d)"` and choose a separate temporary download directory in Preferences. Reuse that state path to test recovery. Rebuild the embedded UI before Cargo after frontend edits.

## 4. Lifecycle and controls

The main window registers its listener before invoking snapshot. The first invocation opens the HTTP adapter and starts one pump. The host sends sequenced desktop-update snapshots when the watch value changes. Focus or F5 refreshes state. Close drains and exits. If the CLI owns the state, close it and refresh. No tray or daemon. Capabilities allow event listen and unlisten. Rust handles folder selection, explicit clipboard reads, expected digest lookup and tagged apply operations. Reveal accepts a job ID only.

Ctrl+N adds direct links, Ctrl+F searches, Ctrl+, opens Preferences. Space pauses or resumes a selection. Delete confirms completed history removal. Cancel keeps partial files. Right-click a package to manage membership and transfers. Queue assigns lowest priority and may start immediately if capacity permits. Duplicate detection covers repeated lines within a submission.

Settings and package membership use desktop.json under the ownership lock. Layout preferences use WebView local storage. The speed graph retains up to 60 one-second samples while the inspector is mounted. Activity shows up to 100 observed state changes. Before redistribution review linked native dependencies including mp3lame-sys.

## Torrent workspace · MD-040–042

Ctrl+1 through Ctrl+4 open Downloads, LinkGrabber, Torrents and Settings. Ctrl+N in Torrents invokes the local picker. LinkGrabber routes explicit magnet submissions to a resolution dialog. Local paths still require a picker grant. HTTP .torrent URLs download as ordinary metadata files.

Choose Add file or Magnet, inspect the tree, select files and choose an existing parent and unused child name. A paused add writes local records without requesting payload. Start can upload pieces. Default behavior stops at completion. On restart choose Load saved torrents paused and Start explicitly. The inspector offers General, Files, anonymized Peers, tracker hosts, piece bins and up to 100 recent transitions. Select one row before opening torrent preferences for its limits, first file and optional seeding target. Selection changes are pre-add only. Remove keeps data.

To reproduce offline QA run `python3 scripts/desktop/torrent-fixture.py` and leave it running. It prints the generated folder, loopback magnet and HTTP URL. Launch the built GUI with disposable MAGLEV_STATE_DIR and use an empty temporary parent. Use separate states for file and magnet transfers as both identify the same content.
MD-045 Linux uses native GTK chrome in a modal child. Return closes all pages. Ctrl+L/T/W/Tab/R, Alt+Left/Right and Escape are scoped to it.

## MD-061 / MD-062 / MD-032 additions (hosted verified at `74611ebb0`)

- **Bandwidth (`Settings → Bandwidth` & footer button):** aggregate global HTTP download limit (`0` or `16 kB/s–1000 MB/s`, decimal SI) plus temporary alt-speed toggle (`toggle_alt_speed`, warns when unset). Torrent global down/up caps remain separate in `Torrents → Preferences` (not a combined HTTP+torrent cap).
- **Extraction (`Settings → Extraction` & `Inspector → Extraction`):** `auto_extract` defaults **OFF**, destination mode (`subfolder`/`beside`/`custom`), manual `Extract archive` / `Cancel extraction` / `Retry extraction`, live `ArchiveManager::subscribe()` updates while downloads are idle, independent from download completion. See [ARCHIVES.md](ARCHIVES.md).
- **Torrents:** virtualized searchable file tree (`All`/`None`/`Invert`/extension filter, empty-filter state), opt-in DHT/incoming port/seed duration in `Torrent preferences`, `Reannounce`, and non-private tracker add/remove (clears input on selection switch; host-level removal tooltip) in `Inspector → Trackers`.

## MD-064 / MD-065
Settings lists ZIP, TAR and gzip TAR. The inspector shows streaming byte and file counts without estimating a TAR total. New package and Edit package expose a comment, default priority for new Add Links selections, automatic extraction override, destination and optional whole-package gate. Queue mode still explicitly selects lowest priority. No password input or scheduler controls are exposed.

## Queue operations · MD-069–074

See [Queue rules](QUEUE.md). Downloads uses HTTP controls by default. The scope menu beside Stop includes live torrents. Ctrl+L adds links, Space toggles selected work, Shift+F10 opens actions, arrow keys move in action menus and Escape dismisses them. Use Alt+Up/Down or Alt+Home/End to move selections. More actions includes cleanup. LinkGrabber Start All and Add All Paused include hidden candidates, with a second eligibility check in Rust. The staged context menu applies the chosen target and can clear existing-history duplicates. Automatic clipboard monitoring remains off.

### Browser integration (Linux developer preview)

Enable **Allow external browser review** and save. **Check listener** reports the desktop endpoint only. Confirm end-to-end connectivity in the [extension popup](EXTENSION.md). Unknown staged rows require explicit review and Recheck. No clipboard monitoring or automatic download interception.
