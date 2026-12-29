# Milestones

1. **Phase 0** — Reproducible checks, backup recovery, recorded portability gaps and a real agent handoff. Track incomplete platform checks explicitly.
2. **Phase 0.5** — Stabilize parallel tests and portable I/O. Validate the HTTP-only path, dependency gates and verification design. Track native Windows separately.
3. **Phase 1** — Native CLI on Linux and Windows. Demonstrate pause, process exit, restart, resume and matching SHA-256.
4. **Phase 2** — Desktop queue, progress, cancellation and destination selection using the verified adapter.
5. **Phase 3** — Evaluate browser integration, torrent and media support separately. Review permissions and redistribution terms before bundling.
6. **Phase 4** — Measure resource use, exercise upgrades and rollback, verify release archives and obtain publication approval.

## After Phase 2B · MD-032

Archive extraction is planned, not available. Global auto-extract on/off, per-package and per-file overrides and a manual command. Detect complete multipart RAR, ZIP and 7Z sets, select a destination, retain archives by default, prompt for passwords, report progress and support cancellation. Reject traversal and links escaping the destination, enforce decompressed byte, recursion and file count limits, never execute extracted content.
