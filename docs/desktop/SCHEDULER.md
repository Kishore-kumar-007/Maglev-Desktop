# Desktop Persistent Scheduler Specification (MD-068)

Status: **Design / Planned** (no runtime scheduler thread, background daemon, or OS power actions implemented yet).

## 1. Scope and Hard Boundaries

- Runs strictly **while Maglev Desktop is open** inside the existing Tokio runtime pump — **no background daemon, no systemd/Task Scheduler registration, no wake-locks, and no suspend/shutdown/reboot power operations**.
- Reuses existing `Desktop` adapter actions (`control_queue`, `control_live_torrents`, `set_global_http_limit`, `configure_torrents`) rather than duplicating transfer queues.
- Manual pauses remain authoritative across schedule transitions.

## 2. Persisted Configuration (`desktop.json` -> `prefs.scheduler`, `#[serde(default)]`)

```json
{
  "enabled": false,
  "rules": [
    {
      "id": "rule-1",
      "enabled": true,
      "days": [1, 2, 3, 4, 5],
      "start_minute": 1380,
      "end_minute": 420,
      "action": "speed_cap",
      "http_down_bps": 500000,
      "torrent_down_kib": 250,
      "torrent_up_kib": 100
    }
  ]
}
```

- `days`: ISO weekday integers `1..=7` (Mon..Sun); non-empty.
- `start_minute` / `end_minute`: `0..=1439` local wall-clock minutes. When `start_minute > end_minute`, the window wraps across midnight (`start_minute..1440` on `days` + `0..end_minute` on the next day). Equal start/end rejected during validation.
- `action` enum: `pause_all` | `resume_queued` | `speed_cap` (applies HTTP aggregate cap and optional torrent caps; restores user baseline outside the window).
- Bounds: max `32` rules; HTTP bps validated via `Desktop::validate_http_bps`; torrent KiB/s via existing `Rate::limits`.

## 3. Deterministic Local-Time Evaluation

Pure function `evaluate(cfg: &SchedulerConfig, now_local: LocalClock) -> EffectiveSchedule` so unit tests inject synthetic timestamps without sleeping or reading host timezone:
- Edge-triggered state transitions (`last_window_key`) avoid thrashing user overrides inside an active window.
- DST transitions: ambiguous repeated local times pick the earliest transition once; skipped spring-forward minutes fire cleanly at the next valid tick.
- Outside all active windows: revert temporary speed cap to `prefs.bandwidth.effective_http_bps()` (preserving user's manual alt-speed toggle when enabled).

## 4. Compact UI Contract (`Settings → Schedule`)

- Disabled by default (`enabled: false`).
- Single compact fieldset showing master toggle, compact rule list (days checkboxes, `HH:MM` start/end, action select, optional cap), and a one-line next-transition readout.
- Zero decorative cards, zero marketing copy, zero fake background-running claims (explicit note: `"Active only while Maglev Desktop is open."`).

## 5. Planned Verification (Before Enabling)

1. Pure Rust unit tests: midnight wrap, multi-rule precedence (`pause_all` > lowest `speed_cap` > `resume_queued`), DST spring-forward/fall-back, manual override preservation inside an active window, JSON defaults compatibility with existing `desktop.json`.
2. Integration test: `Desktop` adapter applying/reverting `http_down_bps` and `pause_all` on injected ticks without interfering with active `owner.lock` shutdown.
3. GUI layout check at `1366×768` and `960×600`.

## MD-069–074 integration constraint

Do not use the CLI's explicit manual resume-all for scheduler transitions. The adapter now exposes scoped control_queue and control_live_torrents. A future clock rule needs its own ownership record, must revalidate the current gate and must never issue global Start to clear a user stop. Manual pause, disable, skip, stop and future stopmarks take precedence over time rules. No scheduler implementation is included in this slice.
