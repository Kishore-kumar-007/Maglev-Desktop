# Desktop Torrent Integration Architecture Audit (Core Priority)

The GUI uses the lazy desktop adapter. CLI remains HTTP-only. Sections 1–7 preserve the initial audit and proposals. The implementation record below supersedes those proposals, including the suggested MaglevEngine constructor and startup behavior.
Target milestone: `v0.3.0-alpha` (directly after `v0.2.2-alpha` LinkGrabber; promoted ahead of cosmetic polish, archive extraction, and media extraction).

## 1. Existing reusable components (`native/maglev-core`)

Inspected at `ddbc928f1` (`native/maglev-core/Cargo.toml`, `src/engine.rs`, `src/engine/*.rs`, `src/source.rs`, `vendor/librqbit/MAGLEV_PATCH.md`).

- **`librqbit = "=9.1.0"` & `librqbit-core = "=9.1.0"` (vendored, `[patch.crates-io]`):**
  - Default features disabled; `rust-tls` selected (no OpenSSL dependency inside `librqbit`, `ring` SHA-1, `http-api`/`webui`/`upnp-serve-adapter` off).
  - Documented patches (`vendor/librqbit/MAGLEV_PATCH.md`):
    - Hunks 1–6: runtime `set_file_priority_order` (`ManagedTorrentShared::file_priority_order`).
    - Hunks 7–11: runtime per-torrent `set_ratelimits` (`ratelimits_override`).
    - Hunk 12: strict `governor` `burst_for` (`min(bps, max(16 KiB, bps / 8))`).
    - Hunks 13–23: BEP 19 web seeds (`url-list`, `ws=`, `name.utf8`/`path.utf8`, up to 4 concurrent mirror workers, JSON persistence).
    - Hunks 24–25: `remove_files_data`, `forget_files_data`, lazy `OpenedFile::new_lazy`, and `close_file` (never create 0-byte skipped files).
    - Hunk 26: `ensure_file_length` skips redundant `ftruncate` so mtime stays intact for `file_health.rs`.
    - Hunks T1–T4: runtime tracker list override (`trackers_override`, persisted in `maglev-trackers.json`).
    - Hunk 27+: lost-while-closed guard (stops in `HEALTH_FILES_MISSING` instead of recreating deleted files).
- **`MaglevEngine` (`src/engine.rs`, `src/engine/*.rs`):**
  - **Zero `jni` or `android` `#[cfg]` gates** inside `engine.rs` or `engine/*.rs`; already builds and passes `1272`/`1257` tests on Linux and Windows.
  - Reusable public methods already verified in source (`native/maglev-core/src/engine.rs`, `engine/*.rs`, `source.rs`):
    - Lifecycle: `MaglevEngine::new` (`engine.rs:939`), `init_result` (`:1180`), `shutdown` (`:1227`), `apply_config` (`engine/settings.rs:133`), `effective_config` (`:181`), `set_network_off` (`engine.rs:123`).
    - Add / resolve: `resolve_metadata(&self, source: &str, timeout_ms: i64)` (`engine/add.rs:278`), `resolve_activity` (`:311`), `cancel_resolve` (`:317`), `add_torrent` (`:576`), `resolve_files` (`:983`) (magnet metadata + `.torrent` file loading + file selection).
    - Control: `pause` (`engine/control.rs:10`), `resume` (`:47`), `resume_anyway` (`:53`), `recheck` (`:363`), `delete(id, delete_files)` (`:475`), `set_included_files` (`:517`), `set_file_priorities` (`:579`), `remove_files` (`:639`).
    - Limits & seeding: `set_torrent_limits` (`engine/settings.rs:53`), `set_torrent_stop_when_done` (`:79`), `set_global_limits` (`:117`), `set_transfers_allowed` (`:235`), `set_network_metered` (`:256`), `network_changed` (`:263`).
    - Trackers & export: `reannounce` (`engine/trackers.rs:72`), `add_trackers` (`:230`), `remove_tracker` (`:276`), `export_torrent` (`:299`).
    - Snapshots & telemetry: `list` (`engine/snapshot.rs:296` — per-file bytes, `down_bps`, `up_bps`, `peers_live`, `peers_seen`, `seeds_live`, `uploaded_bytes`, `ratio`, `eta_secs`), `detail` (`:354` — files, peers, web seeds, trackers), `piece_bitfield` (`:525`, `MATRIX_SIZE`), `stream_url` (`:541`).
  - Pure source parser (`src/source.rs`): `is_fetchable_https` (`:35`), `parse_source` (`:57`), `check_supported` (`:96`), `normalize_btih` (`:168`), `MAX_MAGNET_LINKS = 8`.
  - Existing Rust unit coverage: `engine/tests.rs` (`2198` lines), `trackers.rs`, `takeover.rs`, `relocate.rs`, `priority.rs`, `torrent_limits.rs`, `file_health.rs`, `storage_guard.rs`.
  - **Android-specific code is already isolated outside `engine.rs`:** `src/jni.rs` and `src/filters/jni.rs` are gated under `#[cfg(feature = "jni-bridge")]`; `android_log.rs` has host fallback; `boost.rs`/`boost_torrent.rs` stay inert unless mobile relay is activated.

## 2. Key blocker for direct embedding: eager initialization

`MaglevEngine::new()` currently:
1. Spawns its own 2-thread Tokio runtime (`maglev-rt`).
2. Eagerly calls `Session::new_with_opts(...)` (binds TCP/uTP/DHT/UPnP/LSD sockets immediately).
3. Eagerly starts `StreamServer::start(...)` (local HTTP streaming helper).
4. Eagerly starts `debrid_loop` and `tick_loop` and creates a second `Downloads` manager (`Downloads::new(...)`).
5. Imposes `STARTUP_HOLD` until the host calls `set_transfers_allowed(true, STARTUP_HOLD)`.

**Critical overlap warning (`engine.rs:1098`):**
`MaglevEngine::new(config_json, session_dir, default_download_dir)` unconditionally constructs **`Downloads::new(..., &session_dir, ...)`**, which reads/writes **`<session_dir>/maglev-downloads.json`**. Passing `Desktop`'s root `state_dir` into `MaglevEngine::new` **would create a second `Downloads` manager against the exact same persistent HTTP state file!**

**Smallest maintainable path (no `librqbit` replacement, no external daemon):**
- Add a thin `desktop/engine/torrents.rs` adapter behind `tokio::sync::OnceCell<Arc<MaglevEngine>>` (owned by `Host` / `Desktop`, sharing `owner.lock`).
- Always isolate torrent session state under **`<state_dir>/torrents/`** (never `<state_dir>/`), AND add a `torrents_only` constructor option in `native/maglev-core/src/engine.rs` that skips `Downloads::new`, `StreamServer::start`, and `DebridJobs::load` when hosted inside `Desktop` (zero duplicate HTTP manager, zero duplicate `tick_loop` HTTP writes, zero stray localhost stream listener).
- Keep `torrents` **uninitialized (`None`)** when only HTTP downloads exist — zero DHT traffic, zero listening sockets, zero `StreamServer`, zero extra threads.
- Initialize lazily on the first of: (a) user adds a magnet or `.torrent` file, (b) user opens the `Torrents` workspace when a non-empty persisted torrent session exists under `<state_dir>/torrents/`, or (c) startup detects existing `<state_dir>/torrents/session.json` with saved torrents.
- Release `STARTUP_HOLD` (`engine.rs:116`, via `set_transfers_allowed(true, STARTUP_HOLD)` at `engine/settings.rs:235`) explicitly inside the desktop torrent adapter once policy/limits are applied.

## 3. Proposed Rust interfaces (`desktop/engine/torrents.rs`)

- `TorrentSummary`: `id`, `name`, `state`, `progress_bytes`, `total_bytes`, `held_bytes`, `uploaded_bytes`, `ratio`, `down_bps`, `up_bps`, `eta_secs`, `peers_live`, `peers_seen`, `seeds_live`, `web_seeds`, `queue_position`, `paused_by`, `error`, `folder`, `stop_when_done`.
- `TorrentDetail`: summary + `files` (index, path, length, progress, included, priority), `peers` (addr, client, down/up bps, flags), `trackers` (url, status, peers), `bitfield`.
- `TorrentAdapter` (owned by `Desktop` or sibling `Host` field sharing `owner.lock`):
  - `has_saved_session(&self) -> bool`
  - `ensure_started(&self) -> Result<Arc<MaglevEngine>>` (lazy)
  - `resolve(&self, source: &str) -> Result<ResolvedTorrent>` (feeds `LinkGrabber` or Add dialog)
  - `add(&self, req: AddTorrentRequest) -> Result<String>`
  - `list(&self) -> Vec<TorrentSummary>` (returns `vec![]` while uninitialized!)
  - `detail(&self, id: &str) -> Result<TorrentDetail>`
  - `pause` / `resume` / `recheck` / `delete(id, delete_files)`
  - `set_included_files` / `set_file_priorities` / `set_limits` / `set_stop_when_done`
  - `add_trackers` / `remove_tracker` / `reannounce` / `export_torrent`
  - `shutdown(&self) -> Result<()>` (only shuts down if initialized!)

## 4. Proposed Tauri commands & UI integration

- Tauri commands (exposed only to trusted main window capability):
  - `torrent_list`, `torrent_detail`, `torrent_resolve`, `torrent_add`, `torrent_op` (`pause`, `resume`, `recheck`, `delete`, `reannounce`), `torrent_files` (`included`, `priorities`, `remove_files`), `torrent_limits`, `torrent_trackers`, `torrent_export`.
- **Workspace UI (`Torrents` tab — added only once functional):**
  - Reuses existing horizontal tabs, density presets (`Compact`/`Standard`/`Comfortable`), column chooser/reorder/resize, bottom `Download Overview` (now including live **Upload speed** and seeding counts!), and resizable bottom inspector (`Details`, `Files`, `Peers`, `Trackers`, `Pieces` bitmap, `Speed`).
  - `LinkGrabber` routes `.torrent` paths and `magnet:` URIs directly into `torrent_resolve` (staging file list & total size before starting).
  - Confirmation required for `delete_files = true` and `remove_files`.

## 5. Lifecycle, resources & licensing considerations

- **Lazy RAM/socket cost:** Zero while inactive; once active, `librqbit` adds peer sockets, DHT UDP sockets (when enabled), and a `Session` buffer pool. Re-profile `D-005` PSS with 1 active + 10 seeding torrents.
- **Shutdown:** Single `Host` exit handler shuts down `TorrentAdapter` (if initialized) and `Desktop` HTTP manager in order before releasing `owner.lock`.
- **Nofile limits:** `try_increase_nofile_limit()` already runs on Unix; keep conservative peer caps in defaults for 8 GB RAM laptops.
- **Already linked today:** `librqbit` is already compiled into `maglev-desktop` even when unused (which also explains part of the binary size).

## 6. Linux & Windows compatibility gaps

- `vendor/librqbit/src/storage/filesystem/fs.rs` has Windows branches, but positional writes lack zero-progress loop guards (noted in `ARCHITECTURE.md`).
- `StreamServer` binds localhost — verify Windows Firewall prompt behavior (or leave `StreamServer` off on desktop until video playback needs it).
- Verify UPnP/DHT/IPv6 fallback and NTFS sparse file behavior on Windows Server 2025 CI + physical Windows 10 (still pending).
- Hardware limits remain: exFAT/FAT32 checked HTTP downloads (`D-004`), physical multi-drive transfers, real power loss.

## 7. Testing strategy & milestones

1. **T1 (Adapter & lazy init):** Add `TorrentAdapter` with `OnceCell`, `new_torrents_only` (no duplicate HTTP `Downloads`, no `StreamServer`), test zero sockets/tasks before first torrent, and local loopback two-peer transfer test (no public swarm required).
2. **T2 (LinkGrabber & state):** Parse `.torrent` files and `magnet:` URIs in `LinkGrabber`, file selection before start, restart persistence of session + seeding ratio limits.
3. **T3 (GUI `Torrents` tab):** Dense table, inspector `Files`/`Peers`/`Trackers`/`Pieces`, global + per-torrent down/up limits, upload speed in overview bar.
4. **T4 (CI & cross-platform):** Run Linux + Windows hosted builds and local two-peer loopback tests; verify clean shutdown with active torrent + active HTTP download simultaneously.

## MD-038 implementation · T1

Use Desktop::initialize_torrents on the caller's Tokio runtime. The HTTP adapter attaches a weak writer callback at open. No session, tasks or torrent directory are needed until explicit initialization. The async shutdown lock covers construction and admission. OnceCell retains only success. No MaglevEngine construction means no second Downloads, Android runtime, stream listener, debrid or sign-in tasks. The GUI calls it on explicit restore, add or metadata resolution.

Session JSON is under state_dir/torrents. Restore applies the vendored hold to all records. Explicit start_torrent checks blocking tags and volume space including HTTP writers. HTTP admission also counts active torrents. This is admission accounting, not an atomic filesystem reservation. Shutdown awaits Session::stop (upstream pause, cancellation and one-second grace period), then completes HTTP shutdown. Drop cancellation is a fallback. No proof of forced-exit durability.

## MD-039 · T2 staging and resolution

Local file selection reads at most 16 MiB plus one sentinel byte. Offline parsing and file enumeration use the vendored parser, retain original indices across padding and reject empty or duplicate selections. No session is needed to display this preview. Magnet resolution accepts a v1 hash, requires explicit consent and a reachable tracker in the GUI, and allows cancellation or retry after a 90-second deadline. Only the directed test harness supplies initial peers. Concurrent confirmation checks normalized info hashes under the same lock as admission.

Preview owns immutable bytes. Explicit magnet resolution uses list-only tracker discovery with a cancellable timeout. No DHT, incoming port, router mapping, web seeds or LAN discovery. Private payload discovery follows librqbit restrictions. Activation contacts supplied trackers and peers, and can upload pieces. Restores remain held. Desktop storage requires a fresh child directory, at most 512 non-padding files and stable file identity including creation time. Linux walks /proc/self/fd with no-follow directory handles. Windows pins ancestors against rename and rejects reparse points. Replaced files fail closed. Hidden .maglev-parts holds skipped file boundaries. Staging failures may leave newly created data. Remove preserves all files.

## T3 and T4

The main host stores one immutable preview token and serializes sequenced torrent views separately from HTTP events. A notification wakes the bridge for changes. Live jobs sample every 300 ms, selected inspector details at one second. No tracker URL query or peer address is sent. Metadata source URLs may be sensitive and stay in engine state.

torrent-policy.json contains offline mode, global and per-hash KiB/s limits, preferred first file and seed target. Default completion disables peer uploads in the engine and the host pauses the job. Higher targets compare bytes uploaded this live run to selected length and can wait indefinitely without demand. Stop by pausing or closing. No deletion or automatic resumption.

Rates are KiB/s, 0 unlimited, 16–976562 otherwise. Removal forgets the per-hash rule to avoid carrying seeding consent into a new add. Ratio targets use the full selected length as denominator. The persisted selection fixes the layout of the pinned handles and cannot currently be edited after addition. Recheck invalidates the bitfield and retains the validated handles.

Only outbound tracker and peer networking is configured. librqbit restricts private payloads to the first tracker and disables peer exchange for private torrents. For magnets the private flag is unknown until metadata arrives. Never paste sensitive tracker URLs into reports. No DHT bootstrap, incoming port, port mapping, firewall changes or public swarm tests. The clipboard magnet contains just the info hash, so a tracker must be supplied for resolution here.

## MD-044 · discovery and storage
The desktop PEX preference suppresses new outgoing lists and ignores received lists. It does not disconnect known peers or erase in-flight messages. Private restrictions always win. Global and per-job rates and seeding policy remain independent. DHT bootstrap and listeners are session creation options. Enabling them in the current lazy session at restore would start network activity before explicit transfer consent. Leave them off until a separate opt-in lifecycle can stop them on offline transitions. No port mapping.

The vendored update_only_files changes the chunk tracker but does not atomically remap pinned .maglev-parts handles and ownership receipts. Enabling this would risk reporting completed files hidden under internal names or failing restoration. Selection stays pre-add only. A future transaction must pause, reserve space, retain deselected files, verify boundary data, publish new handles without replacement, recheck and recover from interrupted receipt updates.

Optional public check only with the user's network consent. Use an official Ubuntu desktop ISO torrent from Ubuntu's alternate downloads page in disposable state. Confirm an unused folder, set low KiB/s caps and stop on completion, and note that peers see your address. Verify paused add, start explicitly, observe tracker hosts and transfer, pause and restore. If bandwidth permits completion, compare the ISO with Ubuntu's signed digest. Remove history and keep data. Public networking has not been tested.

## MD-061 · Scalability & Advanced Controls (hosted verified at `74611ebb0`)

- **File-count limit:** raised from `512` to `16,384` non-padding files (`desktop/engine/torrents/storage.rs`) with explicit bounds (`MAX_PATH_LEN = 1,024`, `MAX_PATH_DEPTH = 32`, `MAX_AGGREGATE_PATH_BYTES = 4 MiB`, `MAX_TOTAL_PAYLOAD_BYTES = 16 TiB`, `MAX_OWNERSHIP_BYTES = 8 MiB`). `DirCache` caps pinned parent dir descriptors at `128`; `try_increase_nofile_limit()` runs lazily on `torrent_session()`. Because pinned handles remain open simultaneously, hitting an OS hard descriptor limit (e.g. `ulimit -Hn 1024`) returns an actionable `Open-file limit reached...` error. Ownership receipts use compact v2 JSON `{ version: 2, root, entries }` while still verifying legacy v1 arrays on restore. `history.rs` raises `MAX_JSON_BYTES` to `16 MiB`.
- **UI file tree:** `TreeView` in `TorrentDialog.tsx` is now collapsible and virtualized (`22px` rows), with search, extension filter, `All`, `None`, and `Invert` (tested at `10,000` files in `model.test.mjs`).
- **Opt-in discovery & inbound policy (`torrent-policy.json`, all `#[serde(default)]`):** `dht: bool` (default `false`), `listen: bool` (default `false`), `listen_port: u16` (default `0`, validated `0` or `1024..=65535`; `enable_upnp_port_forwarding: false`; no firewall edits). Because `librqbit` reads `dht`/`listen` at session creation, changes take effect on next torrent session start. Private torrents automatically ignore DHT/PEX and keep only their original tracker.
- **Seeding duration & tracker controls:** `Rule.seed_minutes` (`0..=43,200`, `0` = unlimited while ratio allows) stops seeding when elapsed run time hits the cap. `reannounce_torrent` is rate-limited once per 60 s per live torrent. `update_torrent_trackers` validates `http`/`https`/`udp` without credentials and refuses edits on private torrents.
- **Post-add file selection (still guarded):** `vendor/librqbit/src/storage/filesystem/fs.rs:163` opens desktop handles via `OpenedFile::new(PathBuf::new(), file)` without reopening payload paths. Selection therefore remains pre-add only until an atomic handle/receipt remap transaction is implemented.
