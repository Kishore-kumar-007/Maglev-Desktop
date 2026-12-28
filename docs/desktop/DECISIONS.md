# Decision log

| Decision | Status | Reason |
|---|---|---|
| Shared clone with one writer | Accepted | Preserve uncommitted progress when a provider stops |
| Local version backups on external storage | Accepted | Recover independently of the SSD and GitHub |
| Separate desktop docs and tags | Proposed convention | Avoid mixing Android history and desktop releases |
| Rust adapter and CLI first | Proposed | Validate engine portability before investing in UI |
| Tauri, React and extra persistence | Deferred | Measure actual platform and storage needs first |

For each change record date, evidence, tradeoff and affected tasks.
