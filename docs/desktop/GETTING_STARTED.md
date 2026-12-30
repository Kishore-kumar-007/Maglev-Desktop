# Build Maglev Desktop

Use an existing `desktop-dev` checkout or clone it once on a new machine. Do not switch a checkout someone else is using.

```sh
git clone --branch desktop-dev --single-branch https://github.com/Kishore-kumar-007/Maglev-Desktop.git
cd Maglev-Desktop
git rev-parse HEAD
```

All commands below start at the repository root. For the qualified build compare the SHA to [development status](DEVELOPMENT_STATUS.md). For a reproducible 0.3 build in a fresh clone, check out the linked full commit before building. The Android build system, Expo dependencies and a global Tauri CLI are unnecessary.

## Toolchain

The [core pin](../../native/maglev-core/rust-toolchain.toml) is Rust 1.100.0. Use rustup and the native x86-64 host. The GUI workflow uses Node.js 22.18.0 with npm. Install Python 3.11 or newer for process tests. Provide a native C/C++ toolchain and CMake for native dependencies. On Windows use the MSVC Rust host, Visual Studio Build Tools with Desktop development with C++, the Windows SDK and WebView2 Runtime. Use a developer PowerShell.

Ubuntu 24.04 GUI build dependencies follow [Desktop GUI](../../.github/workflows/desktop-gui.yml). Install missing packages using your normal system administration process.

```sh
sudo apt-get update
sudo apt-get install -y build-essential cmake pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libssl-dev librsvg2-dev libxdo-dev libayatana-appindicator3-dev
```

On other distributions match the GTK 3 and WebKitGTK 4.1 development interfaces. Check [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for platform setup.

```sh
rustup toolchain install 1.100.0 --profile minimal
rustc +1.100.0 -Vv
```

## CLI

```sh
cargo +1.100.0 build --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --bin maglev
```

Linux

```sh
./native/maglev-core/target/debug/maglev --help
```

Windows PowerShell

```powershell
.\native\maglev-core\target\debug\maglev.exe --help
```

[CLI examples](CLI.md) cover downloads, pause, resume and queue operations. Use the loopback [acceptance test](TESTING.md) for a first transfer without public downloads.

## GUI

```sh
npm --prefix desktop/gui/ui ci
npm --prefix desktop/gui/ui run build
cargo +1.100.0 build --locked -j 2 --manifest-path desktop/gui/src-tauri/Cargo.toml
```

Linux

```sh
./desktop/gui/src-tauri/target/debug/maglev-desktop
```

Windows PowerShell

```powershell
.\desktop\gui\src-tauri\target\debug\maglev-desktop.exe
```

Rebuild the UI after frontend changes, then rebuild the host. Vite alone has no native engine. These paths assume Cargo’s default target directories. For release builds add `--release` and use `target/release`. The qualified workflows compile executables without creating installers.

If the state directory is busy, close the other client normally. Never delete its lock. For safe experiments follow [disposable state setup](TESTING.md) before launching.
