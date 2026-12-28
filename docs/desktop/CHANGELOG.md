# Desktop changelog

## Unreleased · desktop-dev

- Added the foreground maglev CLI with persistent HTTP jobs, pause, resume, retry, progress and optional SHA-256. Linux executable passed local acceptance. Hosted packages pending.

- Added native Linux and Windows Rust jobs and read-only inspection from Arch. Hosted results pending.
- Direct HTTP-only downloads can verify an expected SHA-256 before publishing, including after resume.

## desktop-v0.0.2-alpha · Internal engine checkpoint

- Isolated Boost fixtures and made the foreign-file test release its startup hold.
- Added HTTP-only construction and excluded JNI from no-default builds.
- Added Windows storage code and guarded copy fallback against target collisions. Windows builds and native checks remain pending.
- Designed SHA-256 verification. No checksum implementation, CLI, GUI or distributable builds.

## desktop-v0.0.1-alpha · Internal foundation

No desktop application. Linux serial baseline passes, parallel D-001 open. Windows and three Node checks pending.

- Added shared desktop planning, recovery and agent handoff instructions.

- Added locked Rust host checks, a disposable recovery drill, external checkpoint tooling and four shared skills. Windows execution pending.
