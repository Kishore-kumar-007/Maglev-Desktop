# Desktop architecture under evaluation

Trace native/maglev-core from src/lib.rs through http_dl, the driver, resume sidecar and storage checks. Inspect default features and dependencies even when jni-bridge is disabled. Confirm Android-only paths and Windows fallbacks on this checkout.

Proposed flow is a CLI calling a thin Rust adapter over the existing core. Later, a Tauri and React shell can call that adapter. Keep blocking work off the UI thread. Use existing persisted download state where feasible. Decide on any extra database only after checking restart semantics.

Check Windows free-space reporting, different volumes, reserved filenames, random writes, file locks and interrupted final renames. Treat remote filenames as untrusted. Confine writes to the chosen directory, prevent traversal, avoid silent overwrite and redact sensitive URL parameters.

## Source audit at 7148be44b

- src/lib.rs exports MaglevEngine and http_dl/mod.rs exports Downloads including the driver. Disabling default jni-bridge removes src/jni.rs exports but jni 0.21 remains unconditional. Android log and mobile Boost have host alternatives. Kotlin owns SAF, service lifetime and retry scheduling. A desktop caller must supply configuration, writable private state, governance and startup release (including target-free initialization).
- Reuse machine.rs and rules.rs via the driver. Tokio and reqwest 0.13 handle HTTP/1.1 with HTTP/2 fallback. driver/segments.rs checks 206 ranges and validators, including loopback tests. Inspect driver.rs slice checks for absent validators before promising safe reuse. Keep maglev-downloads.json private. sidecar.rs stores sanitized URL, size, validator and segment offsets in .maglev-dl.json beside .part. Preserve staged writes and test process death separately from in-process pause. Follow specs/link-downloads and specs/sidecar-flush.
- Disabling JNI still builds torrent, adblock and native LAME dependencies. vendor/librqbit/MAGLEV_PATCH.md includes priority, rate limits, web seeds, tracker, encryption, mobile peers and bitfield persistence changes. Patched librqbit-core parses web seeds and UTF-8 metadata. The local rustls-platform-verifier uses bundled Mozilla roots, so review enterprise trust and LGPL LAME distribution before shipping.
- Windows source blockers include unconditional Unix FileExt and MetadataExt in takeover.rs and FileExt in http_dl/driver/existing_run.rs. Audit engine/tests.rs permissions and symlinks separately. driver.rs has seek_write on Windows (guard zero progress), but non-Unix space_at returns None and same_volume always true. Unknown space may allow writes. Verify volume-aware admission, locked files and no-replace finalization on NTFS. Vendored filesystem support includes Windows branches but the full dependency graph needs native testing.
- Prefer a thin Rust adapter and existing state subject to restart evidence. Defer Tauri 2, React, TypeScript and additional persistence. No engine changes in this audit.
