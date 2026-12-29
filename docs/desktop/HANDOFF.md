# Phase 2B · desktop-dev

Local only from d1842b300. Published baseline ec439dbc7. No push, tag, release or remote CI authorization. Preserve ancestry guards. MD-029/030 implemented in desktop/engine/catalog.rs and desktop/gui at 0a26d8c7b, 76b43446c and 5a99b0ad8. MD-031 workflow 021b47705 in .github/workflows/desktop-gui.yml.

Read GUI.md for exact build commands and QA.md for evidence. Linux debug build, 1284 library, 5 CLI, CLI process suite and 2 frontend tests passed. Tested native Xvfb GUI through checked restart. D-004 and D-005 remain open.

Next MD-031 action is to build with GUI.md, launch with disposable MAGLEV_STATE_DIR and separate temporary output on KDE Wayland and test package move, rename, dissolve, sorting, cancellation and theme changes. Record results. Check workflow with actionlint and request approval before any push. Windows GUI remains unverified. MD-032 extraction deferred.

Verified external checkpoint-2825c579e. Compact smoke showed previously saved widths scroll horizontally and Preferences actions required scrolling at 960×600. Fixed the footer and checked the rebuilt GUI with clean WebView defaults.

External checkpoint-257354fad verified twice including independent verify. This receipt follows that implementation checkpoint. Working branch desktop-dev, MD-031 remains active.
