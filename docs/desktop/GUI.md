# Phase 2 GUI Technical Assessment

Status: design evaluation only (no GUI implemented, no frontend dependencies installed).

## Recommended architecture

Embed `maglev_core::http_dl::driver::desktop::Desktop` directly inside a **Tauri 2** Rust backend (`desktop/gui/src-tauri`) with a minimal **Vite + React + TypeScript** frontend (`desktop/gui/ui`). Keep the existing `desktop/cli` executable intact as a sibling consumer of the same adapter.

In-process embedding avoids sidecar IPC serialization, orphan child processes, duplicate packaging, and Chromium bundling overhead. Restrict Tauri capabilities to explicit least-privilege permissions (`core:default`, `event:default`, `dialog:allow-open`); do not enable unrestricted shell execution.

## Evaluation by area

- **Reuse of `desktop/engine`:** Reuse `Desktop::open`, `validate_url`, `list`, `info`, `add`, `restart`, and `poll`. Before multi-download GUI work, separate per-job `pause(id)` (draining that job's `turn.lock().await`) from process-wide `shutdown()`, because current `Desktop::stop()` calls `jobs.shutdown()` globally. Replace `Desktop::isolate()` with a configurable max-concurrent-jobs policy driven by `Downloads::govern()`. Consider renaming or aliasing the feature flag (`desktop-engine`) so the GUI does not depend on `tokio/signal`.
- **Tauri 2 compatibility:** Supported on both `x86_64-unknown-linux-gnu` and `x86_64-pc-windows-msvc`. Requires WebKitGTK (`webkit2gtk-4.1`) on Linux and WebView2 on Windows. Check Wayland/X11 behavior on Arch and Ubuntu LTS early.
- **React and TypeScript integration:** Keep `desktop/gui/ui` independent from the React Native / Expo root (`package.json`) so mobile dependencies and lockfiles stay untouched. Define narrow typed `@tauri-apps/api/core` (`invoke`) and `@tauri-apps/api/event` (`listen`) wrappers matching `Desktop`'s JSON snapshot schema (`id`, `state`, `folder`, `name`, `size`, `downloaded`, `down_bps`, `eta`, `segments_active`, `checked`, `error`, `paused_by`).
- **Event delivery:** Run one Rust background pump loop on the Tokio runtime (250–500 ms interval while jobs are active, idle backoff when quiescent) that calls `govern()` and emits throttled `downloads://snapshot` events plus immediate transition notifications. Do not poll across IPC from React timers.
- **Persistent state ownership:** Keep `owner.lock` (`File::try_lock()`) in the Tauri Rust process for its full lifetime and retain `maglev-downloads.json`, `.part`, and `.maglev-dl.json` as the single source of truth (no extra SQLite DB until history scale proves a need). Add `tauri-plugin-single-instance` so a second GUI launch focuses the existing window; surface a clear recovery message if the CLI already holds `owner.lock`.
- **Background lifecycle & tray:** Window close hides to tray while active downloads continue. Use Tauri 2 `TrayIconBuilder` + `Menu` (`Show`, `Pause all`, `Resume all`, `Quit`). On Linux, AppIndicator/StatusNotifierItem (`libayatana-appindicator3`) is required; provide a clean fallback where no tray host exists. On explicit Quit or exit signal, pause active jobs, await every active `turn.lock().await`, persist state, and only then release `owner.lock`.
- **Multiple simultaneous downloads:** Blocked only by `Desktop::isolate()` and global `stop()` shutdown; the underlying `Downloads` manager already tracks multiple records and per-job `turn` locks. Add queue concurrency tests covering parallel start, pause-one, retry-one, collision handling, and quit-drain before building UI controls.
- **Memory consumption:** The stripped LTO CLI binaries are 4.63 MiB (Linux) and 4.78 MiB (Windows), running on a 2-thread Tokio runtime with a 128 KiB SHA-256 streaming buffer. Tauri 2 avoids Chromium, though the OS WebView typically uses ~80–200 MiB RSS while open; destroying the hidden window when idle in tray can optionally reduce resident memory while keeping downloads running.
- **Packaging & licensing:**
  - Linux: AppImage plus `.deb`/`.rpm` (and Arch PKGBUILD later); verify baseline glibc compatibility and runtime libraries (`webkit2gtk-4.1`, `gtk3`, `libayatana-appindicator3`).
  - Windows: NSIS/MSI with WebView2 Evergreen bootstrapper; code signing remains a separate release-approval step.
  - Core size/licensing: `--no-default-features` still links `librqbit`, `adblock`, and `mp3lame-sys` (LGPL C build). Evaluate feature-gating unused torrent/adblock/LAME modules for HTTP-only desktop builds before broader redistribution.

## Key risks

1. **State lock contention with CLI:** Running CLI and GUI simultaneously on the default `ProjectDirs` root fails closed on `owner.lock` (expected safety behavior; document clearly and support custom `MAGLEV_STATE_DIR`).
2. **Abrupt OS shutdown / power loss:** Unflushed writes recover only to the last committed sidecar; real power-loss testing remains pending.
3. **exFAT/FAT32 checked downloads (`D-004` / `MD-025`):** Still fail closed without hard links; resolve before promoting removable-drive verified downloads in GUI.
4. **Unsigned Windows builds & hardware gaps:** Physical Windows 10, multi-drive, and SmartScreen behavior remain unverified.
5. **Linux desktop fragmentation:** Wayland/X11, WebKitGTK versions, and tray availability vary across distros.

## Recommended first Phase 2 slice

1. Refactor `desktop/engine/mod.rs` to add per-job `pause(id)`, separate `shutdown()`, and configurable concurrency limit with integration tests (no UI yet).
2. Scaffold minimal `desktop/gui` (Tauri 2 + Vite/React/TS) consuming that adapter with add/list/pause/resume/retry and single-instance protection.
3. Verify hosted Linux and Windows builds and packaging before adding tray polish or Phase 3 features.
