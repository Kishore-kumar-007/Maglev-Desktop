# MD-058 Codex writing desktop-dev. Reconcile Windows evidence, verify fixes and backup.
# MD-057 · desktop-dev · writer released

Local harness 292c0ec7f follows 4aa3fc7fb. Published application 44c67511a unchanged. See QA.md. Windows-Live-Test and matching ZIP transferred with checksums. No remote changes.

Next run START-TEST.cmd from the extracted private test folder on physical Windows x64. Use a clean standard account without prior Maglev sites.json. Run all four launches and complete the manual checklist. Review only the four sanitized Results files. Do not enable default browsing based on fixture requests alone. The harness sets MAGLEV_STATE_DIR, seeds desktop.json and temporarily uses the actual Roaming AppData config path. Windows shell WebView cache is outside the disposable state. No physical pass claimed.

# desktop-dev · MD-053..MD-056 hosted verified at 44c67511a · writer released

Published `origin/desktop-dev` at `44c67511a86cfc0d3f79b0d8b283f1846610fa68` (docs-only receipt commit follows locally; unpushed). External checkpoints verified: `checkpoint-a22daa140`, `checkpoint-b0d8eba7a`, and the post-doc checkpoint recorded at commit time (plus prior `checkpoint-a6ab26fb9` and earlier backups intact). No tags or releases created.

Verified on `44c67511a`: `Desktop Rust` `52826033139` (`success`: Linux `1,275/1,275`, `1,298/1,298`, CLI `5/5`, `test-cli.py` batch `4`; Windows `1,260/1,260`, `1,283/1,283`, CLI `5/5`, `test-cli.py` batch `3`; D-007 & all 6 torrent checks ok) and `Desktop GUI` `52826033207` (`success`: Linux `7/7` UI, `15/15` `browser::`; Windows `7/7` UI, `15/15` `browser::` normal & `windows-browser-exp`, `SELF_TEST_OK`, `hosted_webview2_runtime=158.0.4370.61`, `pe_icon_present=True`). All artifacts downloaded & `SHA256SUMS`-verified under gitignored `desktop-package/hosted-44c67511a/`. Linux release `smoke.sh` (all 3 modes) & 10-cycle Xvfb soak passed (`close_6..10` `248.9–249.4 MiB`, `3` procs).

Default Windows browsing remains disabled (`windows-browser-exp` non-default). `D-004`, `D-005`, `D-006` stay open; `D-007` is hosted-verified.

Next: on physical Windows 10/11 (unelevated, no Rust/VS needed), extract `desktop-windows-webview2-test-44c67511a86cfc0d3f79b0d8b283f1846610fa68-1` and run `powershell -ExecutionPolicy Bypass -File .\run-webview2-tests.ps1`, completing `WINDOWS-CHECKLIST.md` before enabling Windows browsing or qualifying `desktop-v0.4.0-alpha`.
MD-058 local verification complete at 35d78fbd2. Preparing external recovery. Next MD-059.
