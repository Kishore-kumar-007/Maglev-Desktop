# Foreground desktop CLI

Run from the checkout root on Linux. The same Cargo commands build `maglev.exe` on Windows.

```sh
cargo build --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --bin maglev
bin=native/maglev-core/target/debug/maglev
"$bin" --help
"$bin" --version
python3 scripts/desktop/test-cli.py "$bin"
"$bin" download "$URL" --output "$HOME/Downloads" --connections 4 --sha256 "$EXPECTED_HEX"
"$bin" batch "$URL1" "$URL2" "$URL3" "$URL4" --output "$HOME/Downloads" --connections 4 --max-active 3 --max-global-conns 12 --max-per-host 12
"$bin" download "$URL" --output "$HOME/Downloads" --paused --priority 10 --json
"$bin" queue --max-active 3 --json
"$bin" list --json
"$bin" info "$ID" --json
"$bin" pause "$ID"
"$bin" pause-all
"$bin" resume "$ID"
"$bin" retry "$ID"
"$bin" resume-all
"$bin" cancel "$ID"
"$bin" cancel "$ID" --delete-files
"$bin" remove "$ID"
```

## Options and units

- Supply direct HTTP(S) URLs without embedded credentials. Malformed URLs, non-HTTP(S) schemes, embedded credentials, duplicate option flags, and `--sha256` with multiple URLs exit `2`. Uppercase HTTP(S) schemes are accepted.
- Webpage URLs and streaming playlists (such as `.m3u8`) return `NOT_A_FILE` with a direct-file-only explanation (no `yt-dlp` / media-page extraction in this phase) and without an empty `reason -` suffix.
- `--output DIR` defaults to the current directory. Keep `MAGLEV_STATE_DIR` separate from download destinations and avoid external writers. Never pass secrets on the command line.
- `--connections` accepts `1..32` (default `4`), `--priority` accepts signed `i32` (higher starts first; FIFO tie-break), `--max-active` accepts `0..64` (default `3`, `0` = unlimited), `--max-global-conns` accepts `0..256` (default `12`), and `--max-per-host` accepts `0..64` (default `12`).
- Human-readable output uses consistent decimal SI units (`B`, `KB`, `MB`, `GB`, `TB`, where `1 KB = 1,000 B`), speed (`.../s`), remaining time (`ETA`), elapsed time, and percentage. `--json` emits exact raw integer byte counts and durations for automation.
- Interactive terminals clear the stderr progress line (`\r\x1b[2K`) before printing each completion line once to stdout. Redirected output also emits one completion line per job.

## Lifecycle, ownership and deletion

- Press `Ctrl+C` or enter `p` + Enter in the owning terminal to pause and drain active workers, sync sidecars, save exact committed bytes, and exit `130`. Resume single jobs with `resume ID`, resume manually paused jobs with `resume-all`, or drain queued jobs with `queue`.
- Exit codes: `0` success, `1` operational error, `2` invalid syntax, `130` pause request. Progress goes to stderr; results and JSON go to stdout.
- Desktop uses one exclusive `owner.lock` per state directory (default `ProjectDirs` local data, overridden by `MAGLEV_STATE_DIR`). Even `list` and `info` acquire ownership because opening restores records. There is no background daemon and no fake cross-process control; a second process prints an understandable lock error and exits `1`.
- Manually paused jobs stay paused across restarts and queue runs until explicitly resumed (`resume ID` or `resume-all`). Abruptly terminated active jobs return to `queued` on restore and recover via `queue`.
- `remove ID` removes a completed history entry and keeps the downloaded file. `cancel ID` removes the job record and keeps partial files unless `--delete-files` is explicitly passed.
- Existing `v0.1.0-alpha` download records (without `priority`) and sidecars remain readable and resumable. `D-004` (`MD-025`) still applies to checked files on volumes without hard links.

## Library interface

The `desktop-cli` Cargo feature exposes `http_dl::driver::desktop::Desktop` from `desktop/engine/mod.rs` (plus `events.rs` and `format.rs`). It owns the single session-free HTTP `Downloads` manager, enforces configurable active/global/per-host budgets, separates per-job operations (`add_request`, `start`, `pause`, `resume`, `retry`, `cancel`, `remove_completed`, `set_priority`, `pause_all`, `resume_all`) from graceful global `shutdown()`, and exposes a framework-independent bounded event/snapshot stream (`EventSubscription`: bounded `mpsc::Receiver<EngineEvent>` with `missed` lag count + `watch::Receiver<DesktopSnapshot>`, throttled to ~5 progress updates/sec by default). Existing Rust download records remain the sole job database.
