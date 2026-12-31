# desktop-dev · MD-059 R2 delivered & local Phases 1–8 verified · writer released

Published `origin/desktop-dev` remains `95c940aaa120e8d2568ef85f0f1fdfdf1ca5b16c` (no pushes/tags/releases). Verified MD-059 R2 ZIP `Maglev-Windows-Live-Test-R2-95c940aaa.zip` (`32,732,448` B, SHA-256 `24c84011cdd5099ae42f68613054d30c63eaabb3cc04c0785f1045bce898abb2`) is backed up inside `checkpoint-f4fd87b82` and staged for clean Windows 10 standard-account testing (`START-TEST.cmd` -> `1, 2, 3, 4-6, 7`). R1 preserved. Windows browsing stays disabled by default.

Local commits `a7749567b..eccf61219` (plus this docs receipt commit and its verified external checkpoint) completed and verified on Linux:
- `MD-061`: `16,384`-file torrent bounds, compact v2 receipts (v1 compat), virtualized searchable `TreeView`, opt-in DHT/listen/port (zero UPnP), `seed_minutes`, rate-limited reannounce, non-private tracker add/remove.
- `MD-062`: standalone aggregate global HTTP limiter (`Downloads::http_only`, zero torrent networking), decimal SI `Settings → Bandwidth`, footer alt-speed toggle.
- `MD-032` Slice 1: [ARCHIVES.md](ARCHIVES.md), pure-Rust ZIP extractor (locked `flate2`/`crc32fast`, `desktop-cli` only, Android untouched), multipart detector, `Settings → Extraction` (default OFF), `Inspector → Extraction`.
- Verified: `check.sh` (`1,275/1,275` core, `1,303/1,303` `desktop-cli`), Android `cargo check` (`5` baseline warnings), CLI `5/5` + `test-cli.py`, `model.test.mjs` `9/9`, `vite build`, `browser::` `17/17`, `smoke.sh` (`--blocking`, HTTP, `--torrent`), `Settings` `1366×768`/`960×600`, `test-backup.py`.

Open: `D-004`, `D-005`, `D-006`, `D-008`, `D-009` (physical Windows 10 R2 retest), plus Windows CI for local `a7749567b..eccf61219` once publication is authorized.

Next: run R2 on clean Windows 10 standard account (`START-TEST.cmd` -> `1, 2, 3, 4-6, 7`), review the R2 results ZIP + manual checklist, and authorize pushing `desktop-dev` when ready for hosted Windows/Linux CI on Phases 1–8.
