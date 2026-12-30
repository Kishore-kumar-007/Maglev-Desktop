# ![Maglev Desktop](docs/desktop/images/header.svg)

Maglev Desktop is an unofficial open-source desktop port of [Maglev](https://github.com/Kaos599/Maglev) for Linux and Windows. Manage HTTP and HTTPS transfers, BitTorrent and LinkGrabber in one application. Linux builds also include experimental browsing.

[![Desktop Rust](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/workflows/desktop-ci.yml/badge.svg?branch=desktop-dev)](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/workflows/desktop-ci.yml?query=branch%3Adesktop-dev)
[![Desktop GUI](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/workflows/desktop-gui.yml/badge.svg?branch=desktop-dev)](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/workflows/desktop-gui.yml?query=branch%3Adesktop-dev)
[![GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-393D42)](LICENSE)
[![Linux and Windows](https://img.shields.io/badge/platforms-Linux%20%7C%20Windows-393D42)](docs/desktop/DEVELOPMENT_STATUS.md)
![Alpha](https://img.shields.io/badge/status-alpha-88672f)

**Source alpha · [Build from source](docs/desktop/GETTING_STARTED.md) · [Platform support](docs/desktop/DEVELOPMENT_STATUS.md) · [Known issues](docs/desktop/KNOWN_ISSUES.md) · [Contribute](CONTRIBUTING.md)**

![A torrent downloading two files in the Graphite desktop interface](docs/desktop/images/torrents.png)

## What works today

- **Downloads** — Use segmented downloads, pause a transfer, close Maglev and resume it later. Set connection budgets, reorder the queue, group downloads into packages and check a direct download against an expected SHA-256.
- **LinkGrabber** — Paste links, inspect availability and select which files to send to Downloads. Choose a destination and package before starting.
- **Torrents** — Inspect a local torrent or explicitly resolve a magnet. Select files, add paused, limit transfer rates and choose when to stop seeding. History returns on restart. Active transfers can upload data to peers.
- **Command line** — Run direct downloads and batches from a terminal using the same Rust engine as the GUI.
- **Linux browser (experimental)** — Search or enter a URL, manage tabs and send downloads to LinkGrabber for review. Native content filtering handles a limited set of rules. Windows browsing stays disabled pending WebView2 isolation tests.
- **Appearance** — Choose System, Graphite, Paper, Slate or Maglev.

| Downloads | Experimental Linux browser |
| --- | --- |
| [![Direct download](docs/desktop/images/downloads.png)](docs/desktop/images/downloads.png) | [![Tabs with local test pages](docs/desktop/images/browser.png)](docs/desktop/images/browser.png) |

Linux screenshots use generated files and local test servers. Click a thumbnail for the full window.

## Status and limitations

The latest qualified desktop source is [`3085f95e2`](https://github.com/Kishore-kumar-007/Maglev-Desktop/commit/3085f95e2c8a174fba2ced6951bcbaa8c85432ef) on **desktop-dev**, identified locally as `desktop-v0.3.0-alpha`. There is no published desktop release or installer for this milestone. Current development builds go beyond that milestone. Automatic archive and media extraction are planned.

| Platform | Evidence |
| --- | --- |
| Linux x86-64 | Engine and CLI tests, native GUI build and interactive Linux checks |
| Windows x86-64 MSVC | Engine and CLI tests on Windows Server 2025, native GUI build. Physical Windows GUI testing is pending. |

Torrent verification used isolated peers. Public swarm behavior is unverified. Checked HTTP downloads need hard-link support. D-004, D-005 and D-006 remain open. Read the [limitations and workarounds](docs/desktop/KNOWN_ISSUES.md) before using removable storage.

## Build and test

Start with the [prerequisites and platform-specific commands](docs/desktop/GETTING_STARTED.md). From the repository root on `desktop-dev`, build the UI before the native host.

```sh
npm --prefix desktop/gui/ui ci
npm --prefix desktop/gui/ui run build
cargo build --locked -j 2 --manifest-path desktop/gui/src-tauri/Cargo.toml
```

Run `desktop/gui/src-tauri/target/debug/maglev-desktop` on Linux or `desktop/gui/src-tauri/target/debug/maglev-desktop.exe` on Windows. The CLI in this milestone identifies itself as 0.1.1-alpha. The [CLI guide](docs/desktop/CLI.md) covers terminal use. Close one application before opening the other against the same state directory.

[Run the tests](docs/desktop/TESTING.md) or inspect the qualifying [Rust run](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52699473836) and [GUI run](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52699473838). CI artifacts are temporary and may require sign-in.

## How it fits together

The Tauri 2 host connects React and TypeScript to a Rust desktop adapter. The CLI uses that same adapter. It reuses Maglev’s HTTP engine and initializes the vendored librqbit torrent session only when needed.

[Architecture](docs/desktop/ARCHITECTURE.md) · [Roadmap](docs/desktop/ROADMAP.md) · [Engineering context](docs/desktop/PROJECT_CONTEXT.md)

## Contributing and security

Target this fork’s **desktop-dev** branch. Include a minimal reproduction and the platforms you actually tested. See [contributing](CONTRIBUTING.md) and the [code of conduct](CODE_OF_CONDUCT.md).

For possible vulnerabilities, follow [SECURITY.md](SECURITY.md). Keep credentials, signed links, tracker passkeys and personal files out of public reports.

## Upstream and license

Maglev Desktop builds on the Android application and Rust engine created by [Kaos599 and the Maglev contributors](https://github.com/Kaos599/Maglev). This fork is maintained independently. It is unofficial and does not imply upstream endorsement. See the [original Android documentation](https://github.com/Kaos599/Maglev#readme) for that project.

[GNU GPL version 3](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.md). Original copyrights and component licenses remain in effect.
