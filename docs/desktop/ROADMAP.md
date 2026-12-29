# Roadmap

Maglev Desktop is an integrated download manager combining direct HTTP/HTTPS downloads, link collection and inspection, native torrent management, integrated browsing, external browser integration, package management, archive extraction, and media downloading. **Native torrent management and integrated browsing are confirmed core requirements** and take priority ahead of cosmetic polish, extraction, and media extraction.

## Planning targets

- **v0.2.0-alpha** — Initial GUI qualification (local tag `desktop-v0.2.0-alpha` at `ddbc928f1`; hosted Linux & Windows CLI + GUI debug builds verified; runtime Windows GUI remains pending hardware testing).
- **v0.2.1-alpha** — Desktop workspace improvements (horizontal tabs, density presets, compact toolbar with real persistent queue movement, full columns with reorder/resize, collapsible bottom overview, multi-field search/filtering).
- **v0.2.2-alpha** — LinkGrabber staging workspace (persistent `linkgrabber.json`, explicit paste, bounded cancellable inspection, share-link resolution, package/destination assignment, selective transfer to Downloads).
- **v0.3.0-alpha** — **Native torrent management (core priority)** — lazy `TorrentAdapter` over existing `MaglevEngine` + vendored `librqbit`, no daemon or torrent networking until used. See [TORRENTS.md](TORRENTS.md).
- **v0.4.0-alpha** — **Integrated browser (core priority)** — isolated zero-capability WebViews (`WebKitGTK` / `WebView2`), strict trust boundary, default-deny permissions, user-controlled capture into LinkGrabber. See [BROWSER.md](BROWSER.md).
- **v0.4.1-alpha** — External browser integration (WebExtension + native-messaging bridge sending user-selected links to LinkGrabber).
- **v0.5.0-alpha** — Archive extraction and multipart sets (`MD-032`: safe bounded RAR/ZIP/7Z extraction, passwords, progress, cancellation, no auto-execution).
- **v0.6.0-alpha** — Media extraction (separate opt-in integration; not included in current HTTP-only builds).

## Completed foundations

- **Phase 0** — Reproducible checks, backup recovery, portability gaps, agent handoff (`desktop-v0.0.1-alpha`).
- **Phase 0.5** — Parallel test fixes, portable I/O, HTTP-only adapter, dependency gates, SHA-256 verification (`desktop-v0.0.2-alpha`).
- **Phase 1** — Native Linux & Windows CLI with pause/resume/restart/SHA-256 (`desktop-v0.1.0-alpha`).
- **Phase 2A** — CLI refinements, multi-download queue & budgets, bounded event interface (`desktop-v0.1.1-alpha`).

## Cross-cutting open constraints

- **`D-004` (`MD-025`)** — Verified HTTP downloads on exFAT/FAT32 (no hard links); closed-fail guard retained.
- **`D-005`** — Release GUI memory profile (`233.5–256.5 MiB` PSS on KDE Wayland; `150 MiB` target remains aspirational pending WebView baseline).
- Physical Windows 10, multi-drive transfers, real power loss, and physical disk exhaustion remain pending hardware tests.
