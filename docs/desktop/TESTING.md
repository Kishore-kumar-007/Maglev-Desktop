# Desktop verification

Start at the repository root after [building](GETTING_STARTED.md). Use the Rust toolchain pinned in the core manifest directory. Keep build parallelism at two on memory-constrained hosts. Run the narrowest relevant check first.

## Protect personal data

Close any running instance before testing. Single-instance activation could focus an existing window. Use a separate OS profile or VM for GUI work, with no personal clipboard contents, browser sessions or download history. In a fresh shell set a unique engine directory and create a separate empty destination.

```sh
demo=$(mktemp -d)
export MAGLEV_STATE_DIR="$demo/state"
mkdir "$demo/downloads"
```

```powershell
$demo = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$env:MAGLEV_STATE_DIR = Join-Path $demo 'state'
New-Item -ItemType Directory -Path (Join-Path $demo 'downloads') -Force
```

Choose that downloads folder in the UI or pass it to the CLI. The override isolates engine state only. GUI preferences, WebView data and the default download folder may still belong to the OS profile. Keep fixtures until shutdown and recovery checks finish. Never paste a real signed URL or tracker into a report.

## Focused checks

```sh
cargo +1.100.0 test --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --lib desktop::
cargo +1.100.0 test --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --bin maglev
node --test desktop/gui/ui/model.test.mjs
npm --prefix desktop/gui/ui run build
```

Use `desktop::tests::torrent_loopback_with_http` instead of `desktop::` for the coexistence fixture. Ensure the named test actually ran. Fixtures need permission to open loopback sockets. Never substitute a public swarm.

## Broader regression

After building the CLI and selecting Rust 1.100.0 in the shell, run the platform script and executable acceptance test.

```sh
RUSTUP_TOOLCHAIN=1.100.0 bash scripts/desktop/check.sh
python3 scripts/desktop/test-cli.py native/maglev-core/target/debug/maglev
```

```powershell
$env:RUSTUP_TOOLCHAIN = '1.100.0'
.\scripts\desktop\check.ps1
python scripts/desktop/test-cli.py native/maglev-core/target/debug/maglev.exe
```

The scripts check the core without JNI and test the desktop-enabled library. CLI acceptance uses a local HTTP server and separate processes. For persistence changes prove manual pause survives restart, confirm range reuse and compare output bytes. Check collisions and incorrect hashes without touching existing files. For GUI changes test minimum size, keyboard focus, light and dark themes, ownership conflicts and shutdown during activity.

Report commit, host triple, commands, test counts and failures. Distinguish builds from runtime checks. Compare with [qualification evidence](DEVELOPMENT_STATUS.md). A rerun alone cannot close an intermittent defect.

On Linux, run `scripts/desktop/browser/smoke.sh` after building the debug GUI. Repeat with `--blocking` for filtering. The fixture uses local pages. Windows browsing remains disabled.
