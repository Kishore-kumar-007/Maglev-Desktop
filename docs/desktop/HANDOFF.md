# desktop-dev · MD-052 · Codex writing

Starting at 129f9304d. Audit MD-025, inject checked publication failures, investigate D-006 and improve failure guidance. Verify targeted, parallel, CLI, JNI and backup checks.

Public default desktop-dev is 209c976ca97a8abc5cbf4cdf8807caba1aeae745. This local receipt follows the verified external checkpoint-209c976ca. See QA.md for both hosted runs. No further remote authorization. Latest qualified milestone remains desktop-v0.3.0-alpha. D-004, D-005 and D-006 remain open.

Next MD-047. Keep Windows browsing disabled. Build a Windows-only native WebView2 isolation harness outside the trusted Tauri WebView. First prove a separate temporary user-data folder and InPrivate controller with host objects and web messaging disabled. Register default-deny handlers before navigation. On physical Windows run scripts/desktop/browser/verify-windows-webview2.py with disposable downloads and the loopback fixture. Record failures before enabling any browser entry point. Follow BROWSER.md for the full gate.

Manual follow-up covers social preview upload and visual launcher grouping for Downloads and Browser after reopening on Plasma. Contributor issue drafts remain private. No GitHub release or new tag.

## Prior implementation notes, superseded publication status

Qualified desktop-v0.3.0-alpha at 3085f95e2 on Linux and Windows. Local annotated tag and version backup verified. No further remote writes or tags. D-004/005/006 open.

Local checkpoints fbb6414a2 (PEX), 26e01abee (native Linux browser) and e49eaef19 (site library and HTTP handoff) independently verified. MD-047 adds notification and POST denial fixtures and Windows gates. Read QA.md and BROWSER.md. Browser uses a temporary WebKit context and a modal GTK child. Close the browser first. Windows browsing stays disabled. Post-add selection still needs transactional storage remapping.

MD-050 (local, unpushed, untagged): Fixed `browser::web` Windows `cfg` compile bug (`E0425`), extracted shared cross-platform `classify_response`/`sanitize_title`/`review_banner_text` into `browser.rs`, added `"Blocking off for this site"` status, `desktop-ci.yml` explicit `torrent_saved_history_visible_before_session_init` check, `MAGLEV_GUI_BIN` in `smoke.sh`, and `scripts/desktop/browser/verify-windows-webview2.py`. Full `scripts/desktop/check.sh` passed (`1272/1272` standalone, `1294/1294` `desktop-cli`, `D-006` did not reproduce) + default Android/JNI `cargo check` exit `0`. Release GUI (`42,252,112` B) passed `10/10` release `browser::` tests, all 3 `smoke.sh` modes (`--blocking`, HTTP, `--torrent`), and 5-cycle Wayland soak (`348.7–361.9 MiB` open, `306.9 MiB` / `3` procs closed, `rc=0`). Workflows parsed & privacy audit clean (see `WINDOWS-CI-REVIEW.md`; benign dummy test literal in `browser_input.rs`).
MD-025 guard retained. Nine checksum tests passed with loopback. Next instrument D-006 task completion under the original deadline.
D-006 focused fixture passed ten times. Next verify desktop-only guidance and parallel regressions.
