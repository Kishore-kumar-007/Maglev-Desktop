# Desktop Integrated Browser Architecture Audit (Core Priority)

## MD-045 · implemented Linux boundary (supersedes the options below)

Browser opens a separate non-modal GTK window on demand, with up to three live native WebKitGTK views sharing one ephemeral sandboxed context. See MD-049 and MD-050 below for current lifecycle and filtering behavior. The browser has no Tauri registration, injected Wry scripts, app scheme handler or IPC broker. The privileged window stays on the packaged origin. Application snapshots target main. Windows browsing remains disabled pending an independently sandboxed WebView2 profile, permissions, download interception and runtime tests.

Only web addresses without embedded credentials can navigate. Popups, automatic file writes, permission grants, file choosers, script dialogs, fullscreen and HTTP authentication prompts are denied. TLS defaults remain in force. WebKit handles ordinary page requests, including subresources. This is not a network firewall. Never expose a privileged localhost server. Do not rely on browser filtering or automatic cookie transfer.

GET attachments, unsupported top-level types and .torrent paths offer URL-only review. Browser downloads are cancelled. LinkGrabber stages text until explicit inspection and destination/package confirmation. Magnet links go to torrent review without resolution. Session-dependent URLs can fail. POST, blob and streaming extraction are unsupported. Signed links may contain secrets, inspect before saving. The External action uses the system handler for the current web URL only.

The Android classifier and adblock-rust rules are useful inputs, but navigation callbacks do not cover all subresources. Future filtering needs tested WebKit content rules or a web process extension and separate WebView2 resource hooks. No block-count claims.
Target milestones: `v0.4.0-alpha` (integrated browser, directly following `v0.3.0-alpha` native torrents) and `v0.4.1-alpha` (external browser extension / native messaging).

## 1. Reusable upstream Maglev browser assets

Inspected `utils/browser/*`, `native/maglev-core/src/filters/*`, and `modules/maglev-engine/android/src/main/java/com/maglev/engine/browser/*` at `ddbc928f1`:

- **Pure Rust ad/content blocker (`native/maglev-core/src/filters/`):**
  - Brave's `adblock-rust` `0.13.6` behind `ArcSwapOption`, zero JVM dependency (`filters/jni.rs` already gated under `#[cfg(feature = "jni-bridge")]`).
  - Supports network rules, cosmetic CSS/procedural selectors (`css-validation`), `$redirect` resources, and canary checks (`preprocess.rs`, `canary.rs`).
- **Pure TypeScript browser logic (`utils/browser/` — portable with minimal adaptation):**
  - `bookmarks.ts`, `bookmarkFile.ts`, `bookmarkTransfer.ts` (bookmarks + import/export).
  - `hardening.ts` (download-requires-user-tap `downloadTapped`, Back-button hijacking guard `backSteps`, HTTPS-first host checks, local/LAN literal detection).
  - `popups.ts`, `popupLog.ts`, `redirects.ts`, `blockedRedirects.ts`, `referrer.ts`, `siteRules.ts`, `privateHosts.ts`, `privateSession.ts`, `tabStore.ts`, `tabs.ts`.
  - `mediaHit.ts` (link/media candidate classification).
- **Reference Kotlin logic (`.../browser/*.kt`, port rules to Rust/TS rather than copying Android WebView calls):**
  - `FoundClassifier.kt` (URL normalization, extension/MIME classification, installer warnings, dedupe).
  - `PageFiles.kt`, `PageScan.kt`, `Blocklist.kt`, `CnameUncloak.kt`, `BrowserHardening.kt`, `HandOver.kt`.
  - Note: `MaglevBrowserView.kt` (`155 KB`) is tightly coupled to Android `WebView` and cannot be reused directly.

## 2. Architecture options evaluated

| Option | Isolation | Memory | Complexity | Recommendation |
|---|---|---|---|---|
| **A. Tauri 2 multi-webview (`WebviewBuilder`) inside main window** | Separate webview label (`browser-*`) with **zero capabilities**, isolated data context | Lowest (shares main app's WebKitGTK/WebView2 runtime) | Low–Medium | **Recommended for `v0.4.0-alpha`** — keep strict zero-IPC boundary + Rust-side navigation/download hooks |
| **B. Separate OS browser child process (same binary `--browser-child` or dedicated helper)** | Strongest process & crash boundary; separate UID/sandbox possible | Higher (+80–120 MiB base process) | High (custom IPC framing, window embedding X11/Wayland/HWND bugs) | Evaluate later if WebKitGTK data-context isolation proves insufficient on Wayland |
| **C. External system browser + WebExtension + native messaging (`v0.4.1-alpha`)** | Complete (user's Firefox/Chrome/Edge owns browsing) | Zero added RAM inside Maglev | Medium (extension packaging + native messaging manifest per OS) | **Complementary (`v0.4.1-alpha`)** — never treated as equivalent to embedded browsing |

## 3. Platform capability matrix (authoritative docs: Tauri v2, WebKitGTK, WebView2)

| Capability | Linux (`WebKitGTK 4.1` via Wry/Tauri 2) | Windows (`WebView2` via Wry/Tauri 2) |
|---|---|---|
| Isolated webview label (`zero` Tauri capabilities) | Yes (`WebviewBuilder` + capability scoping) | Yes (`WebviewBuilder` + capability scoping) |
| Multi-tab switching | Hide/show child webviews or destroy inactive tabs to reclaim RAM | Same (`Show`/`Hide` + optional tab suspension) |
| Cookie / storage isolation from app UI | Separate `WebKitWebsiteDataManager` / ephemeral context (requires Wry/native GTK hook; verify Tauri 2 exposure) | Separate `CoreWebView2Environment` with distinct User Data Folder (UDF) |
| Download interception | `WebKitDownload` signal (`decide-destination` / cancel & hand URL to `LinkGrabber`) | `CoreWebView2.DownloadStarting` (`Cancel = true`, hand URI + metadata to `LinkGrabber`) |
| Request / ad blocking | Native compiled `WebKitUserContentFilterStore` (JSON) or URI-scheme hook; `adblock-rust` needs request hook | `WebResourceRequested` or Chromium `declarativeNetRequest` extension (`AddBrowserExtensionAsync`) |
| Separate renderer process | `WEBKIT_PROCESS_MODEL_MULTIPLE_SECONDARY_PROCESSES` (`WebKitWebProcess` per context) | Built-in Chromium multi-process + site isolation |
| External extensions | `WebKitWebExtensions` (native `.so`, not Chrome extensions) | Unpacked Edge/Chrome extensions via `CoreWebView2Profile.AddBrowserExtensionAsync` |
| Site permissions (camera/mic/geo/clipboard) | Explicit `permission-request` handler defaulting to **deny** | `PermissionRequested` defaulting to **deny** |

*Sources: Tauri v2 capabilities & multi-webview docs (`v2.tauri.app`), WebKitGTK `WebKitWebContext`/`WebKitWebsiteDataManager`/`WebKitUserContentFilterStore` docs (`webkitgtk.org`), Microsoft WebView2 `CoreWebView2Environment` / `AddBrowserExtensionAsync` docs (`learn.microsoft.com`). Note: WebKitGTK and WebView2 APIs differ substantially; abstract behind a Rust `BrowserBackend` trait.*

## 4. Non-negotiable security boundaries

1. **Zero privileged IPC for remote content:** Every remote browsing webview gets a distinct label (e.g. `browser-tab-<n>`) omitted from **all** Tauri capability files (`capabilities/default.json` lists `"webviews": ["main"]` explicitly!). Untrusted pages can never call `invoke`, filesystem, clipboard, shell, or download-state commands.
2. **Trust boundary split:** Only the trusted local `main` webview renders the chrome (tabs, address bar, Back/Forward/Reload, security indicator, "Send to LinkGrabber" button). All navigation, URL sanitization, download interception, and bookmark storage happen in Rust on the trusted side.
3. **No automatic unrequested downloads:** Port `hardening.ts`'s `downloadTapped` rule — intercepted downloads require user confirmation in `LinkGrabber` (never auto-start writing to disk).
4. **Separate profile & cookie isolation:** Remote browsing cookies/cache/localStorage live in `<state_dir>/browser-profile/` (or ephemeral private context), **never** sharing storage with the `main` app webview. Never log cookies, `Authorization` headers, or signed query parameters.
5. **Default-deny permissions & popups:** Deny camera, mic, geolocation, notifications, clipboard read, and popup windows unless explicitly allowed per origin by the user. Enforce HTTPS-first upgrade (matching `hardening.ts`).
6. **External `v0.4.1-alpha` extension boundary:** Use OS native messaging (`stdio` JSON with strict origin/manifest allowlist) communicating **only** candidate URLs into `LinkGrabber` (never direct shell/file operations or auto-executing downloads). Do not claim parity between WebKitGTK and Chromium extensions.

## 5. Memory considerations (`D-005`)

- A single `WebKitWebProcess` already uses `~125–134 MiB` PSS on KDE Wayland (`D-005`).
- Loading the `Browser` workspace **lazily** ensures zero extra WebView/process memory when only `Downloads`/`LinkGrabber`/`Torrents` are used.
- Suspend/destroy background browser webviews beyond an LRU cap (e.g., 3 live tabs, keeping URL/title/scroll in `tabStore`) so 20 open tabs do not exhaust 8 GB RAM laptops.

## 6. Recommended implementation milestones & dependencies

- **Dependencies:** No new system libraries on Arch/Ubuntu (`webkit2gtk-4.1`, `gtk3` already installed) or Windows (`WebView2`). Requires enabling Tauri's `unstable` multi-webview API or direct `webkit2gtk`/`webview2-com` platform hooks in `desktop/gui/src-tauri`.
- **B1 (`v0.4.0-alpha` core):** Lock `capabilities/default.json` to `webviews: ["main"]`; implement lazy single isolated tab (`WebviewBuilder`) with zero capabilities, Rust-owned chrome (address bar, Back/Forward/Reload, stop), default-deny permissions, and `DownloadStarting` / `decide-destination` capture into `LinkGrabber`.
- **B2 (`v0.4.0-alpha` parity):** Multi-tab LRU suspension, persistent bookmarks/history (reusing `utils/browser/bookmarks.ts`), private ephemeral context, optional `adblock-rust` blocking via native `BrowserBackend`.
- **B3 (`v0.4.1-alpha` external):** Standalone WebExtension (Manifest V3 for Chrome/Edge/Firefox) + native-messaging bridge binary forwarding user-selected links into `LinkGrabber` via single-owner handoff (reusing `owner.lock` constraints explicitly — never bypassing lock safety).

## 7. Known limitations & testing strategy

- Automated capability-isolation test: load a local HTML fixture trying `window.__TAURI__.core.invoke(...)` inside the browser webview and assert it fails / is undefined.
- Automated permission & download-capture tests: verify camera/popup/file-download requests default to deny / stage into `LinkGrabber` without starting a transfer or leaking cookies.
- Platform matrix must be tested separately on Arch KDE Wayland (`WebKitGTK`), Ubuntu LTS (`WebKitGTK`), and Windows 10/11 (`WebView2`); never assume identical behavior across engines.

## MD-046 · local site controls

Ctrl+, or Sites opens the native library. Up to 200 manually saved bookmarks keep the web origin and path. Review paths before saving because a path may itself contain a secret. Queries, credentials and fragments are excluded. History is off initially. Apply preference enables or disables keeping the 50 most recent distinct origins. Clear history deletes those records. It does not erase the live WebKit back stack. Close the browser to discard the ephemeral session. The library is stored separately in app config as sites.json with private file creation and atomic replacement. Invalid data disables the library without overwriting it.

Per-tab automatic image and JavaScript controls use WebKit settings. Reload after changing them. These switches provide no adblock-rust rule coverage. The installed webkit2gtk 3.1.0 binding omits UserContentFilterStore and add_filter. Until a tested resource-level implementation is available there are no ad-block counts or site exceptions.

For a disposable Linux test, build the UI with npm run build under desktop/gui/ui, run cargo build --locked -j2 under desktop/gui/src-tauri, then run scripts/desktop/browser/smoke.sh at repository root. Requires Xvfb, xauth, D-Bus, xdotool, ffmpeg, Python, cc and X11 headers. Check the printed temporary capture directory. The script depends on standard GTK scaling and the current compact layout.

## MD-047 · Windows enablement gate

Keep supported() false until a native WebView2 host can meet all of these conditions. The existing Desktop GUI workflow builds the Windows executable and runs the portable origin check. It cannot validate WebView2 runtime behavior.

- Create a dedicated environment with a separate user-data directory and an ephemeral browsing profile. Require the installed runtime to support that isolation. Never fall back to the Tauri profile. No Wry registration, host objects, script injection, web messaging, app schemes or trusted resource mapping.
- Own controller lifetime on the Windows UI thread. Use a modal owned window with native navigation controls. Recalculate bounds and scaling on resize and DPI changes, restore focus, revoke event registrations and close every controller before releasing its environment.
- Install deny handlers before navigation for permissions, file access, certificate exceptions, external protocols, auth prompts, popups, dialogs and browser downloads. Require an HTTP(S) GET with verified request provenance before offering review. A download callback containing only a URL is insufficient to distinguish POST. Fail closed when the method is unknown. Do not serialize cookies or headers.
- Use the existing trusted candidate event and main-only target. Review must stage text without starting HTTP checks or magnet resolution. Reuse the loopback fixture. Verify app IPC is absent, blocked protocols, cancelled browser saves, permission denial, POST refusal, link review, restart isolation, shutdown and repeated opens. Check both the hosted MSVC build and real Windows WebView2 runtime before enabling.

For browser and torrent coexistence run scripts/desktop/browser/smoke.sh --torrent. The test starts a loopback tracker, peer and site. It adds a generated magnet, opens a 960×600 browser while downloading, records process-tree measurements and checks both output files against fixture bytes. Review the together and after captures for actual progress while browsing. This run does not use public peers.

## MD-049 · v0.4.0-alpha Linux browser upgrades & WebView2 blueprint

### Implemented Linux changes (zero Tauri IPC, sandbox & ephemeral context preserved)

- **Unified address & search bar (`browser_input.rs`, pure cross-platform + unit tests):**
  - Bare words/phrases (`cachyos`, `arch linux iso download`) search via the configured provider (`DuckDuckGo` default, `Google`, `Bing`, `Brave Search`, or validated custom `https://` template containing `{query}`/`%s`).
  - Domains (`cachyos.org`) navigate to `https://`; explicit `localhost[:port]` / `127.0.0.1[:port]` / `[::1][:port]` navigate to `http://`; `magnet:` routes to the trusted review banner.
  - Local paths (`/etc/passwd`, `~/...`, `C:\...`), unsupported schemes (`file:`, `javascript:`, `data:`, `ftp:`, `tauri:`, `ipc:`), embedded credentials, and sensitive URL-like strings (`?token=`, `Bearer `, `ghp_`, `AKIA`, `AIza`, `sk-`, `-----BEGIN `) are refused and never sent to search. Search suggestions stay off; raw queries are not logged.
- **Tab management (`browser_linux.rs`):** Visible `×` close button and middle-click close on each tab header; `Ctrl+T`, `Ctrl+W`, `Ctrl+Tab`, `Ctrl+Shift+Tab` (`ISO_Left_Tab`), and `Ctrl+Shift+T` reopen (bounded 10-entry in-memory stack skipping sensitive queries, cleared on window close); `gtk::Spinner` loading indicator; sandboxed `view.favicon()` surface only; title tooltips; predictable neighbor selection on close; explicit `stop_loading()` + signal/weak-ref cleanup on destroy. Three-tab cap preserved.
- **Non-modal lifecycle (`browser_linux.rs`, `main.rs`):** Removed `set_modal(true)` and `set_transient_for` so users can raise Downloads and Browser independently; `Return to Maglev` and `Review in Maglev` keep browsing tabs alive while focusing `main`; closing `main` closes `Browser` cleanly via `on_window_event(CloseRequested)` + `ExitRequested`.
- **Native content blocking (`browser_filters.rs`, pure converter + Linux `WebKitUserContentFilterStore`):** Uses built-in `maglev-fixes.txt` (GPL-3.0, zero remote downloads) plus optional custom rules (≤500) and per-site host exceptions (≤200) persisted in `sites.json`. Rules are syntax-checked with `maglev-core`'s `adblock-rust` parser and compiled into WebKit Content Blocker JSON (`maglev-rules`). Unsupported procedural/subdocument/non-ASCII rules are skipped honestly and counted as `skipped`. **No fabricated block counts** (WebKitGTK does not expose per-request blocked counters). Differences vs full extensions: no JS scriptlets, no cosmetic procedural `:has-text()`/`:style()`, no live per-request counter, and no automatic filter-list downloading.
- **User-local desktop integration:** `scripts/desktop/install-linux-user.sh` and `uninstall-linux-user.sh` install/remove binary, `org.maglev.desktop.desktop` (with `Icon=org.maglev.desktop`, `StartupWMClass=org.maglev.desktop`), and all 13 Apex `hicolor` variants rootlessly under `$PREFIX/bin` and `$XDG_DATA_HOME`, preserving unrelated files and app data.

### Windows WebView2 implementation blueprint (disabled until verified on real WebView2)

Keep `browser::supported()` returning `cfg!(target_os = "linux")` until a real Windows 10/11 WebView2 runtime test passes all items below. Cross-platform modules `browser_input.rs` and `browser_filters.rs` require Windows CI verification.

1. **Environment & profile isolation:** Call `CreateCoreWebView2EnvironmentWithOptions` with a dedicated UDF outside `main`'s Tauri directory (`<state_dir>/webview2-browser-udf`, deleted on close) and `ICoreWebView2Environment::CreateCoreWebView2ControllerOptions` with `put_IsInPrivateModeEnabled(TRUE)`. Refuse startup if `IsInPrivateModeEnabled` fails.
2. **Disable all bridges:** On `ICoreWebView2Settings`: `put_AreHostObjectsAllowed(FALSE)`, `put_IsWebMessageEnabled(FALSE)`, `put_IsScriptEnabled` per tab toggle, `put_AreDevToolsEnabled(FALSE)`, `put_IsBuiltInErrorPageEnabled(TRUE)`, `put_IsStatusBarEnabled(FALSE)`. Never register Wry, custom schemes, virtual host mappings, or `AddScriptToExecuteOnDocumentCreated`.
3. **Window & thread ownership:** Own every `ICoreWebView2Controller` on the Win32 UI thread inside an independent non-modal owned `HWND`, updating `put_Bounds` and DPI scale on `WM_SIZE`/`WM_DPICHANGED`, and revoking every event token + closing every controller before releasing the environment.
4. **Pre-navigation deny handlers:** Register before first `Navigate`: `PermissionRequested` (`COREWEBVIEW2_PERMISSION_STATE_DENY`), `NewWindowRequested` (`put_Handled(TRUE)`), `ScriptDialogOpening` (`Cancel`), `BasicAuthenticationRequested` (`put_Cancel(TRUE)`), `NavigationStarting` (allow only `browser::web` HTTP(S) without credentials; offer `magnet:` via trusted banner), `DownloadStarting` (`put_Cancel(TRUE)`; require verified HTTP(S) `GET` main-frame provenance via `WebResourceRequest` tracking before offering review — fail closed on `POST` or unknown method!).
5. **Content blocking:** Hook `AddWebResourceRequestedFilter` with `COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL` and evaluate compiled `adblock-rust` rules (reusing `maglev_core::filters` directly, honoring `block_enabled` and `block_exceptions`), returning empty `403` responses for blocked subresources without exposing cookies or headers.
6. **Required runtime fixture verification (`scripts/desktop/browser/fixture.py`):** Verify on real Windows 10/11 WebView2 that `/probe/absent` fires (zero `window.chrome.webview` / Tauri IPC), `/probe/permission-denied` fires, `POST /post` is refused, `/blocked-ad.js` is blocked when enabled and allowed on exception, `/sample` triggers URL-only review without saving to disk, non-modal close cleans all controllers, and restart starts fresh ephemeral state.

## MD-054 / MD-055 / MD-056 · Shared modules & experimental WebView2 host (`44c67511a`)

- **Shared cross-platform modules (`b0d8eba7a`, `MD-054`):**
  - `native/maglev-core/src/filters/mod.rs`: `NetworkEngine` pure Rust `Send + Sync` network-rule matcher (zero JNI, zero new crates).
  - `desktop/gui/src-tauri/src/browser_sites.rs`: extracted `Library`, `clean_bookmark`, `visit`, `parse_exception_list`, `parse_custom_rules`, private atomic persistence (`0o600` on Unix), and unit tests (`sites.rs` delegates GTK3 UI only).
  - `desktop/gui/src-tauri/src/browser_provenance.rs`: strict `DownloadProvenance` state machine correlating `NavigationStarting`, `WebResourceRequested`, `WebResourceResponseReceived`, and `DownloadStarting` (redirect POST taint propagation, finished-navigation purge, ambiguous mixed-method refusal, iframe/TTL/cancel/scheme rejection).
  - `desktop/gui/src-tauri/src/browser_filters.rs`: `is_host_excepted`, `NetworkRuleSet`, and `compile_network_rules` (network-only rules via `NetworkEngine`; honestly skips cosmetic CSS/scriptlets/invalid rules).
  - `desktop/gui/src-tauri/src/browser.rs`: `UNSAFE_WEBVIEW2_ENV_VARS` / `check_webview2_env_vars` fail-closed guard.
- **Experimental Windows WebView2 host (`browser_windows.rs`, `2,186` lines, zero stubs, `MD-055`):**
  - Opt-in Cargo feature `windows-browser-exp` (**disabled by default**; `browser::supported()` stays `false` on default Windows builds). Uses only already-locked crates (`Cargo.lock` `+3` edges: `webview2-com = "0.39"`, `windows-core = "0.62"`, `windows = "0.62"`).
  - Dedicated non-modal Win32 top-level `HWND`, COM STA lifecycle, temp `%TEMP%\maglev-wv2-*` UDF with cleanup, `ensure_runtime_version >= 1.0.1210.39`, fail-closed `ICoreWebView2Environment10` InPrivate controller, zero Wry/IPC/host-objects/web-messaging/devtools/autofill/passwords/external-drop, pre-navigation deny handlers (`PermissionRequested`, `NewWindowRequested`, `ScriptDialogOpening`, `BasicAuthenticationRequested`, `ServerCertificateErrorDetected`, `LaunchingExternalUriScheme`, `ScreenCaptureStarting`, `NavigationStarting`, `WebResourceRequested` + `NetworkRuleSet`, `WebResourceResponseReceived`, `DownloadStarting` + `DownloadProvenance`), 3-tab live cap, reopen stack (`<=10`, skips sensitive queries), `×`/middle-click close, `WM_DPICHANGED`, `SetCurrentProcessExplicitAppUserModelID("org.maglev.desktop")` + `WM_SETICON`, native `Sites` dialog, `TabTokens` revocation, and clean `teardown()`.
  - **Known platform differences & gaps (documented, not hidden):** Windows filtering is network-only (no cosmetic CSS/scriptlets or per-request block counter); `<input type="file">` picker has no public WebView2 COM cancellation event.
- **Verification level:** Compiled cleanly on hosted `windows-2025` MSVC (`44c67511a`, `52826033207`, `15/15` `browser::` tests normal and experimental, `SELF_TEST_OK`, `hosted_webview2_runtime=158.0.4370.61`, `pe_icon_present=True`). **Interactive physical Windows 10/11 runtime verification (`Winsta0\Default`) has NOT been executed yet** — use `desktop-windows-webview2-test-44c67511a86cfc0d3f79b0d8b283f1846610fa68-1` and `scripts/desktop/browser/WINDOWS-CHECKLIST.md` (`MD-056`) before flipping `browser::supported()` on Windows.

### MD-059 Windows diagnostics
Experimental build only. Use a disposable standard account and fresh MAGLEV_STATE_DIR with MAGLEV_WV2_DIAGNOSTICS=1. The per-process wv2-PID.jsonl records fixed stages, monotonic elapsed milliseconds and numeric failures. No addresses or profile paths. startup.py supplies MAGLEV_WV2_SELFTEST_PORT (nonzero u16 on IPv4 loopback only) after starting its own fixture. It supervises the production snapshot and browse path, bounds hang time and checks profile removal. The two asynchronous COM waits each dispatch STA messages for up to 25 seconds. A stalled synchronous OS call still requires the outer watchdog. See Microsoft's [threading model](https://learn.microsoft.com/microsoft-edge/webview2/concepts/threading-model). This is not a substitute for manual isolation checks.

Controller.Close returning does not establish profile release. Capture the WebView2 browser process handle with synchronization rights only before closing. Wait on a worker for up to eight seconds, drain workers during exit and report timeout without killing WebView2. See [UDF lifecycle](https://learn.microsoft.com/microsoft-edge/webview2/concepts/user-data-folder).
