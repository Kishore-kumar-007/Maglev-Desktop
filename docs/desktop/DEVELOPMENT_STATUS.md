# Desktop support by platform

Public baseline [3085f95e2](https://github.com/Kishore-kumar-007/Maglev-Desktop/tree/3085f95e2c8a174fba2ced6951bcbaa8c85432ef), qualified as `desktop-v0.3.0-alpha`. This name identifies a local milestone. The source commit is public.

**Runtime** means executable or library tests exercised the specified path. **GUI** means interactive Linux checks. **Built** means native compilation only for that surface. Experimental rows describe desktop-dev after qualification. **Planned** has no public desktop implementation. A test of an engine does not qualify the corresponding GUI.

| Capability | Linux x86-64 | Windows x86-64 MSVC |
| --- | --- | --- |
| HTTP / HTTPS | Runtime HTTP, HTTPS supported | Runtime HTTP, HTTPS supported |
| Segments and restart recovery | Runtime | Runtime |
| Queue and priority | Runtime + GUI | Runtime, GUI built |
| Download packages | GUI | GUI built |
| LinkGrabber | Runtime + GUI | Engine tests, GUI built |
| Expected SHA-256 for direct downloads | Runtime | Runtime |
| Torrent files and metadata | Runtime + GUI | Runtime, GUI built |
| Magnet resolution | Runtime + GUI, loopback | Runtime, loopback |
| Pre-start file selection | Runtime + GUI | Runtime |
| Seeding policy and upload limits | Policy tests + GUI | Policy tests, GUI built |
| Integrated browsing | Experimental WebKitGTK | Disabled pending WebView2 isolation |
| Browser download review | Experimental loopback handoff | Disabled |
| Browser extension | Planned | Planned |
| Content filtering | Experimental WebKit rule subset | Disabled |
| Archive extraction | Planned | Planned |
| Media extraction | Planned | Planned |

At 3085f95e2, hosted [Desktop Rust](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52699473836) and [Desktop GUI](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52699473838) tested the same source with Rust 1.100.0.

| Runner | Core | Desktop-enabled library | CLI units | UI models |
| --- | ---: | ---: | ---: | ---: |
| Ubuntu 24.04 | 1,272 | 1,293 | 5 | 7 |
| Windows Server 2025 | 1,257 | 1,278 | 5 | 7 |

The library runs overlap. Do not add their counts. Both platforms passed CLI process acceptance and produced release executables. Public HTTPS endpoints, public swarms and physical Windows GUI behavior are outside these claims.

Update this page with a reviewed public SHA and platform-specific evidence when support changes. [Testing](TESTING.md) · [Known issues](KNOWN_ISSUES.md)
