# Phase 2B · desktop-dev

Local only from d1842b300. Published baseline ec439dbc7. No push, tag, release or remote CI authorization. Preserve ancestry guards. MD-029/030 implemented in desktop/engine/catalog.rs and desktop/gui at 0a26d8c7b, 76b43446c and 5a99b0ad8. MD-031 workflow 021b47705 in .github/workflows/desktop-gui.yml.

Read GUI.md for exact build commands and QA.md for evidence. Linux debug build, 1284 library, 5 CLI, CLI process suite and 2 frontend tests passed. Tested native Xvfb GUI through checked restart. D-004 and D-005 remain open.

Next MD-031 action is to build with GUI.md, launch with disposable MAGLEV_STATE_DIR and separate temporary output on KDE Wayland and test package move, rename, dissolve, sorting, cancellation and theme changes. Record results. Check workflow with actionlint and request approval before any push. Windows GUI remains unverified. MD-032 extraction deferred.

Verified external checkpoint-2825c579e. Compact smoke showed previously saved widths scroll horizontally and Preferences actions required scrolling at 960×600. Fixed the footer and checked the rebuilt GUI with clean WebView defaults.

No active writer (Antigravity released after `MD-031` local KDE Wayland/Xvfb QA, sorting fix, `D-005` release PSS profile, and `desktop-gui.yml` readiness updates). Local only from `d1842b300` (published baseline `ec439dbc7`); no push, tag, release, remote CI run, or extraction (`MD-032`). All 14 backups (incl. `checkpoint-257354fad`) preserved.

Recent verification (`cf7ff342e` + local commits below):
- `desktop/gui/ui`: fixed `compareJobs` table sorting (nulls last, numeric compare, natural case-insensitive names; `model.test.mjs` `3/3`, `npm run build` pass). Rebuilt debug (`63,136,080` B) & release (`29,546,272` B) with `-j 2` (zero new warnings).
- Native KDE Wayland (`wayland-1`): `System` theme switched live dark↔light via KDE portal (`plasma-apply-colorscheme`), `owner.lock` refused CLI, 3 concurrent transfers completed while `hold.bin` stayed paused. Release `D-005` PSS: `256.5 → 248.5 MiB` idle (`0.0%` CPU), `239.0 → 233.5 MiB` active (`1.88%` CPU); `D-005` stays open.
- Isolated Xvfb (`1200×690`, `xdotool`): verified sorting (`Size ▴`), package rename, move, cancel (kept `.part`), dissolve, and Preferences persistence (`desktop.json`). Confirm dialogs initially focus header `Close (X)`.
- `.github/workflows/desktop-gui.yml`: PyYAML + pin audit passed (`actionlint` not installed locally); added host check, `cargo fetch --locked`, `CARGO_NET_OFFLINE=true`, UI test summary, and `desktop-report.txt` upload.

## Next action

Review local `desktop-dev` commits and approve a fast-forward push to run hosted Ubuntu 24.04 + Windows Server 2025 builds in `.github/workflows/desktop-gui.yml` (and install `actionlint` if desired locally). Keep `D-004` (`MD-025`) and `D-005` open; `MD-032` extraction deferred.
