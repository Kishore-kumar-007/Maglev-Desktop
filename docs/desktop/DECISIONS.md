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
