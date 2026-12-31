# Third-party software and attribution

Maglev Desktop is an unofficial fork of [Kaos599/Maglev](https://github.com/Kaos599/Maglev). The project retains [GPL version 3](LICENSE) and upstream notices. The inherited [package manifest](package.json) declares GPL-3.0-only. Component licenses apply to their respective code. This source inventory is scoped to the 0.3 desktop baseline and does not certify a particular binary for distribution.

| Component | Declared license and source |
| --- | --- |
| librqbit and librqbit-core 9.1.0 | Apache-2.0. [Engine license](native/maglev-core/vendor/librqbit/LICENSE), [core license](native/maglev-core/vendor/librqbit-core/LICENSE), [Maglev modifications](native/maglev-core/vendor/librqbit/MAGLEV_PATCH.md). Retain notices and document downstream changes. |
| rustls-platform-verifier 0.6.99 | [Local manifest](native/maglev-core/vendor/rustls-platform-verifier/Cargo.toml) declares MIT OR Apache-2.0. Confirm provenance and accompanying license text before packaging. |
| adblock-rust 0.13.6 | [MPL-2.0](https://github.com/brave/adblock-rust). Core dependency. Verify covered source and modifications for redistribution. Its presence provides no desktop blocking guarantee. |
| mp3lame-sys 0.2.0 and LAME | [Wrapper license](assets/licenses/mp3lame-sys-LICENSE) LGPL-3.0. [LAME text](assets/licenses/lame-COPYING) GNU Library GPL version 2. The core manifest describes LAME as LGPL-2.0-or-later. Check exact vendored sources, linkage, notices and relinking requirements per artifact. |
| Tauri 2.13.1 and @tauri-apps/api 2.13.0 | MIT OR Apache-2.0. Review each plugin separately in the [host lockfile](desktop/gui/src-tauri/Cargo.lock). |
| Tauri plugins | Clipboard Manager 2.5.0, Dialog 2.9.0, Opener 2.7.3 and Single Instance 2.5.5 declare Apache-2.0 OR MIT. |
| Native window bindings | Tao 0.38.0 (Apache-2.0), Wry 0.58.2 (Apache-2.0 OR MIT), webkit2gtk 3.1.0 and webview2-com 0.39.1 (MIT). |
| React and React DOM 19.3.1, scheduler 0.28.0 | MIT. See [frontend license texts](docs/desktop/FRONTEND_LICENSES.txt). |
| lucide-react 0.577.0 | ISC with Feather portions under MIT. Both notices are preserved in the frontend texts. |
| WebKitGTK and WebView2 | System rendering dependencies. The Rust binding license does not cover the native runtime. Check platform terms before bundling any runtime, loader or installer. |

## Inherited assets

The Android [filter catalog](modules/maglev-engine/android/src/main/java/com/maglev/engine/browser/filters/FilterCatalog.kt) and [Maglev fixes](modules/maglev-engine/filters/maglev-fixes.txt) have different roles. Linux embeds the GPL-3.0 Maglev fixes for a limited WebKit filter converter. Review the embedded revision before distribution. Upstream credits EasyList, EasyPrivacy, uBlock Origin assets and HaGeZi under GPL-3.0, optional StevenBlack hosts under MIT and [Pixelarticons](assets/licenses/pixelarticons-LICENSE) under MIT. Verify the exact list revision and its upstream notices before copying or shipping any list. Android attribution does not establish inclusion in a desktop artifact.

## Before redistribution

Review [core Cargo.lock](native/maglev-core/Cargo.lock), the host lock and [frontend lock](desktop/gui/ui/package-lock.json) against the chosen target and actual packaged files. Resolve transitive license exceptions, include required notices and corresponding source, document modifications, and check how to reproduce or relink covered components. Check permissions for the Apex artwork independently of code licenses. Keep source and notices tied to the exact build revision. See [GPLv3](https://www.gnu.org/licenses/gpl-3.0.html) and the component texts.

Desktop archive reading additionally uses [tar 0.4.47](https://github.com/composefs/tar-rs) and [filetime 0.2.30](https://github.com/alexcrichton/filetime), each available under MIT or Apache-2.0.
