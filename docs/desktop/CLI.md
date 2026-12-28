# Foreground desktop CLI

Run from the checkout root on Linux. The same Cargo commands build maglev.exe on Windows.

```sh
cargo build --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --bin maglev
bin=native/maglev-core/target/debug/maglev
"$bin" --help
python3 scripts/desktop/test-cli.py "$bin"
"$bin" download "$URL" --output "$HOME/Downloads" --connections 4 --sha256 "$EXPECTED_HEX"
"$bin" list
"$bin" info "$ID"
"$bin" resume "$ID"
"$bin" retry "$ID"
```

Supply a direct HTTP(S) URL without embedded credentials. Malformed URLs, non-HTTP(S) schemes, embedded credentials, and duplicate `--output`, `--connections`, or `--sha256` flags exit 2. Omit --sha256 if no trusted 64-digit hex digest is available. Only checked jobs report SHA-256 verified. The destination is a directory, defaulting to the current one. Use a directory you control, avoid external writers and keep state separate. Do not pass secrets on the command line. Signed URLs can appear in process listings or shell history and may require a fresh link after restart.

Press Ctrl+C or enter p followed by Enter in the owning terminal to save and exit. Resume the printed ID from a fresh process. Retry is for failed jobs and can discard a mismatched part to start again. Exit 0 indicates success, 1 an operational error, 2 invalid syntax and 130 a pause request. Progress goes to stderr. No daemon or cross-process commands.

Desktop uses one exclusive file lock per state directory. Even list and info need ownership because opening the core restores records. Default state uses ProjectDirs local data (XDG data home on Linux and local app data on Windows). MAGLEV_STATE_DIR overrides it. Do not use different state roots to write to the same destination. Keep .part and .maglev-dl.json files with the job. Unsupported server resume may restart from zero. D-004 applies to checked files on volumes without hard links.

The desktop-cli Cargo feature exposes http_dl::driver::desktop::Desktop from desktop/engine/mod.rs. It owns the session-free HTTP manager and accepts a multithreaded Tokio runtime handle. Use one foreground operation at a time, poll snapshots and await stop before releasing the owner. desktop/cli/main.rs owns terminal interaction. Existing Rust download records are the only job database.
