# Roadmap

[Public support matrix](DEVELOPMENT_STATUS.md) · [Open limitations](KNOWN_ISSUES.md)

Milestones are engineering targets. Only the qualified source and recorded test results establish current support. The next desktop target is isolated browsing. Extraction, external extensions and media support are future work.

## Qualified desktop work

- **v0.2.0-alpha** — Initial GUI qualification (local tag `desktop-v0.2.0-alpha` at `ddbc928f1`; hosted Linux & Windows CLI + GUI debug builds verified; runtime Windows GUI remains pending hardware testing).
- **v0.2.1-alpha** — Desktop workspace improvements (horizontal tabs, density presets, compact toolbar with real persistent queue movement, full columns with reorder/resize, collapsible bottom overview, multi-field search/filtering).
- **v0.2.2-alpha** — LinkGrabber staging workspace (persistent `linkgrabber.json`, explicit paste, bounded cancellable inspection, share-link resolution, package/destination assignment, selective transfer to Downloads).
- **v0.3.0-alpha** — **Native torrents** — qualified at [3085f95e2](https://github.com/Kishore-kumar-007/Maglev-Desktop/commit/3085f95e2c8a174fba2ced6951bcbaa8c85432ef) using a lazy adapter over vendored librqbit, no daemon or torrent networking until used. See [TORRENTS.md](TORRENTS.md).

## Planned milestones

- **v0.4.0-alpha** — **Integrated browser (core priority)** — isolated zero-capability WebViews (`WebKitGTK` / `WebView2`), strict trust boundary, default-deny permissions, user-controlled capture into LinkGrabber. See [BROWSER.md](BROWSER.md).
- **v0.4.1-alpha** — External browser integration (WebExtension + native-messaging bridge sending user-selected links to LinkGrabber).
- **v0.5.0-alpha** — Archive extraction and multipart sets (`MD-032`: safe bounded RAR/ZIP/7Z extraction, passwords, progress, cancellation, no auto-execution).
- **v0.6.0-alpha** — Media extraction (separate opt-in integration; outside the current desktop milestone).

## Completed foundations

- **Phase 0** — Reproducible checks, backup recovery, portability gaps, agent handoff (`desktop-v0.0.1-alpha`).
- **Phase 0.5** — Parallel test fixes, portable I/O, HTTP-only adapter, dependency gates, SHA-256 verification (`desktop-v0.0.2-alpha`).
- **Phase 1** — Native Linux & Windows CLI with pause/resume/restart/SHA-256 (`desktop-v0.1.0-alpha`).
- **Phase 2A** — CLI refinements, multi-download queue & budgets, bounded event interface (`desktop-v0.1.1-alpha`).

## Cross-cutting open constraints

- **`D-004` (`MD-025`)** — Verified HTTP downloads on exFAT/FAT32 (no hard links); closed-fail guard retained.
- **`D-005`** — Release GUI memory profile (`233.5–256.5 MiB` PSS on KDE Wayland; `150 MiB` target remains aspirational pending WebView baseline).
- Physical Windows 10, multi-drive transfers, real power loss, and physical disk exhaustion remain pending hardware tests.

- **D-006** — Investigate intermittent pending-state cleanup after the foreign-file check.
