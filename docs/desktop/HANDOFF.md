# desktop-dev · desktop-v0.4.0-alpha development

Qualified desktop-v0.3.0-alpha at 3085f95e2 on Linux and Windows. Local annotated tag and version backup verified. No further remote writes or tags. D-004/005/006 open.

Local checkpoints fbb6414a2 (PEX), 26e01abee (native Linux browser) and e49eaef19 (site library and HTTP handoff) independently verified. MD-047 adds notification and POST denial fixtures and Windows gates. Read QA.md and BROWSER.md. Browser uses a temporary WebKit context and a modal GTK child. Close the browser first. Windows browsing stays disabled. Post-add selection still needs transactional storage remapping.

MD-047 localhost notification denial, POST refusal and virtual KWin startup passed. MD-048 both scripts/desktop/browser/smoke.sh and its --torrent mode passed on Xvfb with byte comparisons. No public sites or swarms. Run git status -sb and git log -1 before continuing. Build with npm run build in desktop/gui/ui and cargo build --locked -j2 in desktop/gui/src-tauri.
Next verify actual KDE Wayland interaction with disposable state, including native focus, scaling, close and restart. Windows remains disabled until the BROWSER.md WebView2 gates pass. Do not push, tag or publish.
