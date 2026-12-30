# desktop-dev · desktop-v0.4.0-alpha development
MD-043 qualified 3085f95e2 on hosted Linux and Windows. Local annotated desktop-v0.3.0-alpha and version backup verified. No further pushes or tags. D-004/005/006 open.

MD-044 and MD-045 external checkpoints fbb6414a2 and 26e01abee verified. PEX block, Linux-only modal GTK browser, URL review and LinkGrabber. No automated swarm activity. Selection changes remain unsafe with pinned file handles.

MD-046 local site library and privacy controls in desktop/gui/src-tauri/src, loopback regression under scripts/desktop/browser. Linux Rust, CLI, UI and backup fixture results in QA.md. Use git log -1 and git status -sb to identify the exact checkout. Rebuild with npm run build in desktop/gui/ui then cargo build --locked -j2 in desktop/gui/src-tauri. From root run scripts/desktop/browser/smoke.sh on Linux. GTK requires closing the modal browser before its parent.
Next MD-047 rerun the smoke fixture then add explicit permission denial and unsupported POST tests. Verify KDE Wayland focus and window close with disposable state. Windows remains gated until an isolated WebView2 host is tested. No remote writes.
