# Decision log

| Decision | Status | Reason |
|---|---|---|
| Shared clone with one writer | Accepted | Preserve uncommitted progress when a provider stops |
| Local version backups on external storage | Accepted | Recover independently of the SSD and GitHub |
| Separate desktop docs and tags | Proposed convention | Avoid mixing Android history and desktop releases |
| Rust adapter and CLI first | Proposed | Validate engine portability before investing in UI |
| Tauri, React and extra persistence | Deferred | Measure actual platform and storage needs first |

For each change record date, evidence, tradeoff and affected tasks.

2026-12-28 · MD-001–006. Keep one local feature branch from the cloned main and reserve desktop-v* for future approved releases because Android consumes v*. Keep core and vendor versions unchanged to preserve a comparable baseline. Use UUID-bound Linux checkpoints with isolated bare restores. This requires the original volume configuration for creation. Verification can use an existing backup independently.

2026-12-28 · MD-012/013. jni-bridge owns the optional jni dependency. Use the existing Option<Arc<Session>> injection point via Downloads::http_only. The session supplies shared bandwidth limits. No lazy torrent initialization is needed for direct links. Keep Downloads::new and Android callers unchanged. A future thin CLI adapter owns the Tokio runtime, private session directory, governance, cancellation and trusted digest. Compiling librqbit still costs build time. Removing it from the graph would require a separate refactor.

2026-12-28 · MD-010/011/014. Use the existing Boost fixture lock through test-engine initialization. Keep production startup unchanged. Windows volume queries use the already locked windows-sys 0.61.2 only on Windows. Native execution remains a support gate. Favor one full sequential SHA-256 read before promotion over persisted incremental hash state, accepting an extra disk pass.

2026-12-28 · MD-019/021/022. Native checks run on isolated Linux and MSVC hosts after an approved desktop-dev push. Arch remains the only development workspace. Review SHA-bound reports and full logs via gh. Direct checked downloads use link-before-unlink in one private directory to avoid replacing another file and to support verification replay. Filesystems without hard links cannot finalize these jobs.

## Phase 2B · Foreground GUI

Use an isolated Tauri crate and Vite lockfile. One serialized host session owns Desktop. Publish whole coalesced views with a sequence for reload and missed-event recovery. Keep package membership outside transfer records so old CLI state opens without migration. Exit drains downloads. Tray, physical deletion and extraction are deferred.
MD-045 Native Linux browsing deliberately bypasses Tauri webview construction. Only URL candidates cross into main after confirmation. Windows stays gated. See BROWSER.md.
