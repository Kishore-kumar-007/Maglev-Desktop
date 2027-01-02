# Windows development

Use the [desktop-dev branch](https://github.com/Kishore-kumar-007/Maglev-Desktop/tree/desktop-dev) of the unofficial fork. Start from a clean checkout in an ordinary x64 Windows account. Use Visual Studio Build Tools with Desktop development with C++, MSVC and Windows SDK, Rustup, Node 22 with npm, Python 3.10+ and WebView2 Evergreen Runtime. The trusted Tauri application needs WebView2 even when remote browsing is disabled. No Android SDK is required.

From the repository root in PowerShell, check the pinned channel in native/maglev-core/rust-toolchain.toml against the following commands.

```powershell
$env:CARGO_BUILD_JOBS = '2'
$tc = '1.100.0-x86_64-pc-windows-msvc'
rustup toolchain install $tc --profile minimal
$env:RUSTUP_TOOLCHAIN = $tc
rustc -Vv
Push-Location desktop/gui/ui
npm ci
node --test model.test.mjs
npm run build
Pop-Location
$core = 'native/maglev-core/Cargo.toml'
$gui = 'desktop/gui/src-tauri/Cargo.toml'
cargo test --locked --manifest-path $core --no-default-features
cargo test --locked --manifest-path $core --no-default-features --features desktop-cli --lib
cargo build --locked --manifest-path $core --no-default-features --features desktop-cli --bin maglev
cargo test --locked --manifest-path $gui
cargo build --locked --manifest-path $gui
```

Stop on any failure. Before launching, exit any other instance normally. Use a disposable Windows account and choose an empty test destination. Set an isolated state directory for each independent run.

```powershell
$env:MAGLEV_STATE_DIR = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
cargo run --locked --manifest-path $gui
```

The shared Rust adapter in desktop/engine owns transfer state. desktop/gui/ui contains the trusted React interface. Under desktop/gui/src-tauri/src, main.rs coordinates commands and browser.rs selects native hosts. browser_linux.rs uses GTK and WebKit. browser_windows.rs implements the experimental WebView2 host. Keep remote pages outside privileged IPC. Never attach cookies or authentication headers to handoffs.

Run the optional policy suite with `cargo test --locked --manifest-path $gui --features windows-browser-exp browser::`. Keep this feature off by default. Compilation and a server probe cannot establish interactive Windows 10 isolation. For live QA use a matching Desktop GUI workflow test artifact. Extract to a fresh folder, compare SHA256SUMS and build.txt against the tested commit, and run `.\run-webview2-tests.ps1 -SelfCheckOnly` there before the full launcher. Follow WINDOWS-CHECKLIST.md. Use MAGLEV_WV2_DIAGNOSTICS=1 only in disposable test sessions. Share sanitized stage names, elapsed times and error codes. Remove account paths, links, cookies and profile data.

Useful independent tasks include checking native maximize restoration at 125% DPI, auditing keyboard focus after tab close, and testing queue admission on loopback. Target desktop-dev with focused changes, source SHA, OS and runtime versions, exact checks, platform impact and sanitized screenshots. Follow [contributing guidance](../../CONTRIBUTING.md).

### External browser host

MD-084 uses Linux-only peer credentials. Do not register the host on Windows. Before enabling, implement per-user restricted IPC with peer validation, explicit per-browser registration and disposable account tests. Keep this separate from the disabled-by-default integrated WebView2 path.
