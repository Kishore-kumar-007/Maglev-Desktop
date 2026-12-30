# Windows WebView2 Manual Verification Checklist

> Run **unelevated** (normal PowerShell, never Administrator) using `run-webview2-tests.ps1`.
> Do **not** test with your personal downloads or real browsing accounts.
> Automated loopback assertions are saved to `webview2-report.json`. Record manual observations below.

## Prerequisites
- Windows 10 (1809+) or Windows 11 x64
- Microsoft Edge WebView2 Runtime (Evergreen) `>= 1.0.1210.39`
- Python 3 (`py -3` or `python`) — required **only** for the local loopback fixture (`fixture.py`), not normal app use
- No Visual Studio, Rust, Cargo, or Node.js required

## Launch
```powershell
powershell -ExecutionPolicy Bypass -File .\run-webview2-tests.ps1
```
*(Verify `maglev-desktop-windows-x86_64.exe` first if desired: it keeps isolated browsing **disabled** by default.)*

## Manual Observations (Separate From Automated JSON Report)
- [ ] **Default build check:** `maglev-desktop-windows-x86_64.exe` shows isolated browsing disabled/unavailable.
- [ ] **Window focus & non-modal behavior:** Clicking `Maglev Desktop` raises it in front of `Maglev Desktop · Browser` and vice versa; `Return to Maglev` preserves open tabs.
- [ ] **Taskbar & Alt+Tab identity:** Both windows display the Apex icon (not a generic icon) and group cleanly under `org.maglev.desktop`.
- [ ] **DPI scaling:** Switching display scaling (`100%` ↔ `125%` / `150%`) resizes native toolbar and WebView bounds cleanly without clipping.
- [ ] **Multiple tabs & shortcuts:** `Ctrl+T` (up to 3 tabs), `Ctrl+W`, `Ctrl+Shift+T`, `Ctrl+Tab`, `Ctrl+Shift+Tab`, `Ctrl+L`, `Ctrl+R`, `Alt+Left`, `Alt+Right`, `Escape`, visible `×`, and middle-click close all work even when focus is inside the page.
- [ ] **Search & navigation routing:** `cachyos` searches (DuckDuckGo default), `cachyos.org` opens `https://cachyos.org`, `arch linux iso download` encodes spaces, `localhost:3000` stays local, `magnet:` triggers trusted review banner, `/etc/passwd` & `file:///etc/hosts` & `user:pass@example.org` are refused.
- [ ] **Download review:** `GET /sample` cancels Edge's save dialog, writes zero files to disk, shows the origin-only review banner, and `Review in Maglev` stages text into `LinkGrabber` while keeping the browser open. `POST /post` is refused.
- [ ] **Torrent handoff:** Clicking the `Magnet` link opens trusted torrent inspection only after confirmation; HTTP/torrent transfers keep progressing while browsing.
- [ ] **Permission denial & isolation:** `Test permission` denies notifications; `Native bridge: absent` confirms zero Tauri IPC and zero `window.chrome.webview`; popup never opens; invalid TLS cert is rejected (never bypassed).
- [ ] **Content blocking & Sites dialog (`Ctrl+,`):** Phase A blocks `/blocked-ad.js` (`Blocking: N network rules`); Phase B (`127.0.0.1` exception) displays `Blocking off for this site` and loads `/blocked-ad.js`. Remember-origins defaults off.
- [ ] **Clean close & shutdown:** Closing Browser removes `%TEMP%\maglev-wv2-*`; reopening starts a blank session (Back/Forward disabled). Closing `Maglev Desktop` closes Browser and leaves zero stray `msedgewebview2.exe` processes using `maglev-wv2-*`.

## Troubleshooting
- **Missing WebView2 Runtime:** Install Microsoft Edge WebView2 Evergreen Runtime from Microsoft's official installer.
- **Refusing isolated browser while `WEBVIEW2_*` is set:** Unset `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER`, `WEBVIEW2_USER_DATA_FOLDER`, and `WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER`.
- **SHA-256 mismatch:** Redownload the artifact ZIP from GitHub Actions before executing.
- **Python not found:** Install Python 3 from python.org or Microsoft Store (only needed to run `fixture.py` / `verify-windows-webview2.py`).
- **Known gap:** `<input type="file">` picker has no public WebView2 COM cancellation event; cosmetic CSS/scriptlets are intentionally skipped on Windows (network blocking only).
