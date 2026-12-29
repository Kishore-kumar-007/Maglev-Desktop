# Phase 2C · desktop-dev (local only, unpushed past desktop-v0.2.0-alpha)

No active writer (Antigravity released after completing Phase 2B hosted qualification, core-priority audits, Phase 2C workspace `MD-033`, `LinkGrabber` `MD-034`, and `D-005` scaling investigation `MD-037`).

- **Branch:** `desktop-dev`
- **Published baseline / local tag:** `desktop-v0.2.0-alpha` → `ddbc928f11e48964a16b1b8f3b1b7092e3fe2984` (`origin/desktop-dev`, tag unpushed)
- **Prior tags (all unpushed):** `desktop-v0.0.1-alpha`, `desktop-v0.0.2-alpha`, `desktop-v0.1.0-alpha` (`4d5c843b8`), `desktop-v0.1.1-alpha` (`ec439dbc7`), `desktop-v0.2.0-alpha` (`ddbc928f1`).
- **Hosted artifacts (gitignored):** `desktop-package/hosted-4d5c843b8`, `desktop-package/hosted-ec439dbc7`, `desktop-package/hosted-ddbc928f1/{cli,gui}`.
- **Product priorities:** Native torrent management (`v0.3.0-alpha`, `docs/desktop/TORRENTS.md`) and integrated browser (`v0.4.0-alpha`, `docs/desktop/BROWSER.md`) are confirmed core requirements; do not defer behind cosmetic polishing.

## Completed locally after `desktop-v0.2.0-alpha`

- `9845d5b58`: `desktop-v0.2.0-alpha` receipts, updated `ROADMAP.md`, and source-backed audits `TORRENTS.md` (`MD-035`) + `BROWSER.md` (`MD-036`).
- `65fe7964f` (`feat(desktop): add persistent queue movement and LinkGrabber staging engine`): `Desktop::move_queue` (`QueueMove::{Top,Up,Down,Bottom}`), `desktop/engine/linkgrabber.rs` (separate `linkgrabber.json`, lazy `OnceLock<Client>`, bounded cancellable `HEAD` → 1-byte `Range` probes, `share_link` reuse, host-only views), `comments` in `Settings`, and `grab_*` Tauri commands. **`desktop::` tests: `15/15` passed.**
- `bdbd60db3` (`feat(gui): add Phase 2C workspace, LinkGrabber UI, overview, columns, and table windowing`): horizontal tabs (`Downloads`, `LinkGrabber`, `Settings`), 3 persisted densities (`29` visible rows at `1366×768` Compact), queue movement controls, 15 choose/reorder/resize columns, collapsible bottom Download Overview, multi-field search/clear, `LinkGrabber.tsx`, `SettingsPane.tsx`, `<select>` clipping fix, confirm-dialog primary focus, viewport windowing, and shallow `jobEquals` memo check. **`model.test.mjs`: `5/5` passed; `npm run build` + release `maglev-desktop` (`29M`, `-j 2`) clean with zero new warnings.**
- **`D-005` (`MD-037`) scaling:** Empty WebKitGTK 4.1 floor = `224.9 MiB` PSS. Virtualized + lazy client reduced `1000`-job PSS from `405.5 MiB` → **`314.6 MiB`** (`-90.9 MiB`; `WebKitWebProcess` flat `164.4–166.6 MiB`). See `QA.md` and `BUGS.md`.
- **Do not push** until user reviews Phase 2C commits. Preserve privacy guards and all prior external backups.

## Open defects & limitations

- `D-004` (`MD-025`): exFAT/FAT32 checked download publication.
- `D-005`: GUI memory budget (`150 MiB` aspirational on WebKitGTK 4.1; Windows WebView2 profiling pending).
- `MD-032`: archive extraction / multipart (`v0.5.0-alpha`).
- Pending hardware/tooling: Windows GUI runtime, physical Windows 10, multi-drive transfers, real power loss, physical disk exhaustion, and local `actionlint` (not installed).
- Minor polish: top toolbar status filter slightly truncates closing `)` on `All downloads (100` at `max-width: 145px`.

## Exact next tasks for Codex

1. Review local Phase 2C + `LinkGrabber` commits on `desktop-dev`, widen `.status-filter` slightly (`~160px`) if desired, and await user approval before pushing to run hosted Linux + Windows CI (note Windows `desktop-gui.yml` covers compile + UI unit tests only).
2. Begin **`v0.3.0-alpha` native torrent management** (`docs/desktop/TORRENTS.md` milestone T1): implement lazy `OnceCell<Arc<MaglevEngine>>` `TorrentAdapter` so HTTP-only sessions never start torrent networking.
3. Follow directly with **`v0.4.0-alpha` integrated browser** (`docs/desktop/BROWSER.md` milestones B1–B3, strict zero-IPC capability boundary on remote WebViews).
