# Current handoff

Antigravity active for Phase 2A (`MD-026`, `MD-027`, `MD-028`; target internal milestone `desktop-v0.1.1-alpha`, no pushes/tags/releases/GUI). Branch `desktop-dev`, `HEAD` `8deec6eab` (ahead 1 of `origin/desktop-dev` `4d5c843b8`, tag `desktop-v0.1.0-alpha`). Pre-refactor external backup `checkpoint-8deec6eab` verified (`fsck` `52,759` objects).

Intended changes:
- Core minimal hooks: `DlRecord.priority` (`#[serde(default)]`), `write_record_sidecar` syncing `rec.held` for split pauses, `Downloads` optional desktop connection budget + priority sort (`(-priority, added_at, id)`). Android defaults unchanged.
- `desktop/engine/`: multi-download `Desktop`, `DesktopConfig`, `JobSnapshot`, `AggregateStats`, `EngineEvent`, `EventSubscription`, `format` helpers, per-job `pause`/`cancel`/`resume`/`retry`, `pause_all`/`resume_all`, `remove_completed`, graceful `shutdown` drain.
- `desktop/cli/main.rs`: fix duplicate TTY completion, empty `reason -`, stale pause byte print, SI formatting, media-link explanation; add `batch`, `queue`, `pause`, `pause-all`, `resume-all`, `cancel`, `remove`, `--json`, concurrency/priority flags.
- Tests: unit + Rust integration + Python CLI acceptance covering all 18 required scenarios (incl. PTY TTY test and v0.1.0-alpha record compatibility).

## Next action

Implement core minimal hooks and `desktop/engine/` refactor, compile and test focused Rust fixtures before updating `desktop/cli/main.rs`. Keep `D-004` (`MD-025`) open.
