# Maglev Desktop — Windows Live Test R2B Manual Checklist

Record **Pass / Fail / Blocked / Skipped** plus exact Windows version (e.g., Windows 10 22H2 build), DPI scale (100% / 125% / 150%), and resolution. Never mix automated CI passes with physical Windows observations.

## 1. Environment & Integrity (Mode 1)
- [ ] Standard (non-admin) Windows x64 account confirmed.
- [ ] `SHA256SUMS` and `LOCAL-SCRIPTS.sha256` passed.
- [ ] WebView2 Evergreen Runtime version recorded in `environment.txt`.
- [ ] No `WEBVIEW2_*` overrides present.

## 2. Experimental WebView2 Startup Probe (Mode 2)
- [ ] `startup.jsonl` created; note exact `status`, `exit`, and `profile_remaining`.
- [ ] No residual temporary browser profile folder left after exit.

## 3. Experimental Interactive WebView2 (Mode 3)
- [ ] Dedicated browser window opened cleanly with Apex icon.
- [ ] Focus, typing, Back/Forward/Reload, Ctrl+L/T/W/Tab all usable.
- [ ] Tab isolation / no Tauri IPC verified (fixture A/B).
- [ ] Closing browser returned focus to main Maglev window cleanly.
- [ ] Reopening browser worked; no orphaned `msedgewebview2.exe` after exit.

## 4. Normal Desktop GUI Regression (Mode 4)
- [ ] Normal executable reports Windows browsing disabled by default.
- [ ] Window geometry, maximize/restore across restart, and DPI rendering look clean.
- [ ] Compact / Standard / Comfortable densities and all 5 themes switch cleanly.
- [ ] Settings pane, Toolbar tooltips, and `960x600` / `1366x768` layouts have no clipped controls.
- [ ] Clipboard Paste button works without intermittent failures (D-009).

## 5. HTTP Download, Pause, Resume & Restart (Mode 5)
- [ ] Loopback download started and completed; SHA-256 matches manifest.
- [ ] Pause mid-transfer, close Maglev, reopen Maglev, resume completes with matching SHA-256.
- [ ] Duplicate/existing destination file is NOT silently overwritten.

## 6. Torrent Restoration & Scalability (Mode 6)
- [ ] Multi-file loopback torrent staged and started; files match expected bytes.
- [ ] Close and reopen Maglev -> **Torrents** tab shows saved torrent immediately without re-adding magnet.
- [ ] `fixtures/large-513.torrent` metadata preview opens cleanly in virtualized TreeView; search, extension filter, All/None/Invert, and folder collapse stay responsive.
- [ ] Confirm DHT and incoming TCP port default to **OFF** in Torrents -> Preferences.
- [ ] Reannounce rate limit and tracker validation behave as expected (no public swarms).

## 7. Bandwidth Management (Mode 7)
- [ ] Unlimited loopback baseline recorded in `bandwidth-report.json`.
- [ ] Global HTTP limit set to 100 kB/s, 500 kB/s, and 1 MB/s (decimal SI); observed throughput tracks cap without false stalls.
- [ ] Footer alt-speed button toggles cleanly when temporary cap > 0 (and warns clearly when unset).
- [ ] Limit persists across restart; torrent caps remain separate in Torrents -> Preferences.

## 8. Archive Extraction & Recovery (Mode 8)
- [ ] Auto-extract defaults to **OFF** in Settings -> Extraction.
- [ ] Manual extract on `valid-stored-deflate.zip` matches manifest byte-for-byte; source `.zip` preserved.
- [ ] `empty.zip` succeeds cleanly.
- [ ] `corrupt-crc.zip` reports **Extraction failed**; download itself stays **Completed**.
- [ ] `encrypted.zip` reports **Password required**; download stays **Completed**.
- [ ] `traversal.zip` is **rejected**; no file created outside destination folder.
- [ ] Existing destination file collision refuses overwrite.
- [ ] Auto-extract ON extracts a newly finished valid `.zip` automatically without duplicate extraction.
- [ ] Extraction progress and terminal state update live even when HTTP downloads are idle.

## 9. Extended Notes & Export (Modes 9 & 10)
- [ ] Add sanitized notes to `manual-notes.txt` (no personal paths/URLs/credentials).
- [ ] Run Mode 10 to produce `R2B-<timestamp>.zip` and verify contents before sharing.
