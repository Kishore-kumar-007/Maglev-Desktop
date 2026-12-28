# Desktop architecture under evaluation

Trace native/maglev-core from src/lib.rs through http_dl, the driver, resume sidecar and storage checks. Inspect default features and dependencies even when jni-bridge is disabled. Confirm Android-only paths and Windows fallbacks on this checkout.

Proposed flow is a CLI calling a thin Rust adapter over the existing core. Later, a Tauri and React shell can call that adapter. Keep blocking work off the UI thread. Use existing persisted download state where feasible. Decide on any extra database only after checking restart semantics.

Check Windows free-space reporting, different volumes, reserved filenames, random writes, file locks and interrupted final renames. Treat remote filenames as untrusted. Confine writes to the chosen directory, prevent traversal, avoid silent overwrite and redact sensitive URL parameters.
