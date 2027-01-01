//! Pure in-process desktop schedule evaluator (MD-068).
//! Runs strictly while Maglev Desktop is open — no background daemon,
//! no OS task registration, no wake-locks, and no power actions.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MAX_SCHEDULE_RULES: usize = 32;
pub const MAX_TORRENT_KIB: u32 = 976_562;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleAction {
    PauseAll,
    ResumeQueued,
    SpeedCap,
}

impl ScheduleAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::PauseAll => "Pause HTTP",
            Self::ResumeQueued => "Resume scheduled pause",
            Self::SpeedCap => "Speed cap",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScheduleRule {
    pub id: String,
    pub enabled: bool,
    /// ISO weekdays: 1 (Mon) ..= 7 (Sun). Non-empty.
    pub days: Vec<u8>,
    /// Local wall-clock minute 0..=1439.
    pub start_minute: u16,
    /// Local wall-clock minute 0..=1439. If `start_minute > end_minute`, wraps across midnight.
    pub end_minute: u16,
    pub action: ScheduleAction,
    /// Aggregate HTTP cap in decimal B/s (0 = unchanged).
    pub http_down_bps: u64,
    /// Torrent download cap in KiB/s (0 = unchanged).
    pub torrent_down_kib: u32,
    /// Torrent upload cap in KiB/s (0 = unchanged).
    pub torrent_up_kib: u32,
}

impl Default for ScheduleRule {
    fn default() -> Self {
        Self {
            id: "rule-1".into(),
            enabled: true,
            days: vec![1, 2, 3, 4, 5],
            start_minute: 23 * 60,
            end_minute: 7 * 60,
            action: ScheduleAction::SpeedCap,
            http_down_bps: 500_000,
            torrent_down_kib: 0,
            torrent_up_kib: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SchedulerConfig {
    pub enabled: bool,
    pub rules: Vec<ScheduleRule>,
}

impl SchedulerConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.rules.len() > MAX_SCHEDULE_RULES {
            return Err(format!("Maximum {MAX_SCHEDULE_RULES} schedule rules allowed."));
        }
        let mut seen = HashSet::new();
        for rule in &self.rules {
            let id = rule.id.trim();
            if id.is_empty()
                || id.len() > 64
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err("Schedule rule IDs must be 1..=64 ASCII letters, digits, '-' or '_'.".into());
            }
            if !seen.insert(id.to_owned()) {
                return Err(format!("Duplicate schedule rule ID: {id}"));
            }
            if rule.days.is_empty() || rule.days.iter().any(|&d| !(1..=7).contains(&d)) {
                return Err(format!("Rule {id}: choose at least one weekday (Mon..Sun)."));
            }
            if rule.start_minute > 1439 || rule.end_minute > 1439 {
                return Err(format!("Rule {id}: start/end minute must be 00:00..23:59."));
            }
            if rule.start_minute == rule.end_minute {
                return Err(format!("Rule {id}: start and end times cannot be equal."));
            }
            if rule.http_down_bps != 0 && !(16_000..=1_000_000_000).contains(&rule.http_down_bps) {
                return Err(format!(
                    "Rule {id}: HTTP speed limit must be 0 or 16 kB/s to 1000 MB/s."
                ));
            }
            if rule.torrent_down_kib != 0 && !(16..=MAX_TORRENT_KIB).contains(&rule.torrent_down_kib)
            {
                return Err(format!(
                    "Rule {id}: torrent download limit must be 0 or 16 to {MAX_TORRENT_KIB} KiB/s."
                ));
            }
            if rule.torrent_up_kib != 0 && !(16..=MAX_TORRENT_KIB).contains(&rule.torrent_up_kib) {
                return Err(format!(
                    "Rule {id}: torrent upload limit must be 0 or 16 to {MAX_TORRENT_KIB} KiB/s."
                ));
            }
            if rule.action == ScheduleAction::SpeedCap
                && rule.http_down_bps == 0
                && rule.torrent_down_kib == 0
                && rule.torrent_up_kib == 0
            {
                return Err(format!(
                    "Rule {id}: speed cap rule needs at least one non-zero limit."
                ));
            }
        }
        Ok(())
    }
}

/// Local wall-clock instant injectable in deterministic unit tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalClock {
    /// Local calendar date encoded as `YYYYMMDD`.
    pub date_key: u32,
    /// ISO weekday: 1 (Mon) ..= 7 (Sun).
    pub iso_weekday: u8,
    /// Minutes since local midnight: 0..=1439.
    pub minute: u16,
    /// Local offset east of UTC in seconds.
    pub utc_offset_secs: i32,
    /// Whether daylight saving time is active.
    pub is_dst: bool,
}

impl LocalClock {
    #[cfg(unix)]
    pub fn now_local() -> Self {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as libc::time_t)
            .unwrap_or(0);
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        unsafe {
            libc::localtime_r(&secs, &mut tm);
        }
        let year = (tm.tm_year + 1900).max(1970) as u32;
        let month = (tm.tm_mon + 1).clamp(1, 12) as u32;
        let day = tm.tm_mday.clamp(1, 31) as u32;
        let iso_weekday = match tm.tm_wday {
            0 => 7,
            w => w.clamp(1, 6) as u8,
        };
        let minute = (tm.tm_hour.clamp(0, 23) as u16) * 60 + (tm.tm_min.clamp(0, 59) as u16);
        Self {
            date_key: year * 10_000 + month * 100 + day,
            iso_weekday,
            minute,
            utc_offset_secs: tm.tm_gmtoff as i32,
            is_dst: tm.tm_isdst > 0,
        }
    }

    #[cfg(windows)]
    pub fn now_local() -> Self {
        #[repr(C)]
        #[derive(Default, Copy, Clone)]
        struct SystemTimeWin {
            year: u16,
            month: u16,
            day_of_week: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            milliseconds: u16,
        }
        extern "system" {
            fn GetLocalTime(lp: *mut SystemTimeWin);
            fn GetSystemTime(lp: *mut SystemTimeWin);
        }
        let mut local = SystemTimeWin::default();
        let mut utc = SystemTimeWin::default();
        unsafe {
            GetLocalTime(&mut local);
            GetSystemTime(&mut utc);
        }
        let to_mins = |t: &SystemTimeWin| -> i64 {
            let days = civil_days(t.year as i32, t.month as u32, t.day as u32);
            days * 1440 + (t.hour as i64) * 60 + (t.minute as i64)
        };
        let offset_secs = ((to_mins(&local) - to_mins(&utc)) * 60) as i32;
        let iso_weekday = match local.day_of_week {
            0 => 7,
            w => (w as u8).clamp(1, 6),
        };
        Self {
            date_key: (local.year as u32) * 10_000
                + (local.month as u32) * 100
                + (local.day as u32),
            iso_weekday,
            minute: local.hour.min(23) * 60 + local.minute.min(59),
            utc_offset_secs: offset_secs,
            is_dst: false,
        }
    }

    #[cfg(not(any(unix, windows)))]
    pub fn now_local() -> Self {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let days = secs.div_euclid(86_400);
        let sod = secs.rem_euclid(86_400);
        let (y, m, d) = days_to_civil(days);
        let iso_weekday = (((days + 3).rem_euclid(7)) + 1) as u8;
        Self {
            date_key: (y as u32) * 10_000 + m * 100 + d,
            iso_weekday,
            minute: (sod / 60) as u16,
            utc_offset_secs: 0,
            is_dst: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectiveSchedule {
    pub pause_all: bool,
    pub resume_queued: bool,
    pub http_down_bps: Option<u64>,
    pub torrent_down_kib: Option<u32>,
    pub torrent_up_kib: Option<u32>,
    pub window_key: Option<String>,
}

/// Persisted ownership record so scheduler transitions NEVER override manual pauses,
/// disabled/skipped jobs, user Stop All, or stopmarks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SchedulerState {
    pub last_window_key: Option<String>,
    pub applied_pause: bool,
    pub applied_http_cap: bool,
    pub applied_torrent_cap: bool,
    /// Prevents re-firing the same local minute during a DST fall-back overlap.
    pub last_transition_date: u32,
    pub last_transition_minute: u16,
    pub last_transition_offset: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScheduleTransition {
    NoChange,
    Apply {
        pause_http: bool,
        resume_scheduled_pause: bool,
        http_cap: Option<u64>,
        revert_http_cap: bool,
        torrent_cap: Option<(Option<u32>, Option<u32>)>,
        revert_torrent_cap: bool,
        window_key: Option<String>,
    },
}

fn prev_weekday(d: u8) -> u8 {
    if d == 1 {
        7
    } else {
        d - 1
    }
}

fn next_weekday(d: u8) -> u8 {
    if d == 7 {
        1
    } else {
        d + 1
    }
}

fn civil_days(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn days_to_civil(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    ((y + if m <= 2 { 1 } else { 0 }) as i32, m as u32, d as u32)
}

fn prev_date_key(date_key: u32) -> u32 {
    let y = (date_key / 10_000) as i32;
    let m = (date_key / 100) % 100;
    let d = date_key % 100;
    let (py, pm, pd) = days_to_civil(civil_days(y, m, d) - 1);
    (py.max(0) as u32) * 10_000 + pm * 100 + pd
}

fn rule_match_date(rule: &ScheduleRule, now: LocalClock) -> Option<u32> {
    if !rule.enabled || rule.start_minute == rule.end_minute {
        return None;
    }
    if rule.start_minute < rule.end_minute {
        if rule.days.contains(&now.iso_weekday)
            && now.minute >= rule.start_minute
            && now.minute < rule.end_minute
        {
            Some(now.date_key)
        } else {
            None
        }
    } else if rule.days.contains(&now.iso_weekday) && now.minute >= rule.start_minute {
        Some(now.date_key)
    } else if rule.days.contains(&prev_weekday(now.iso_weekday)) && now.minute < rule.end_minute {
        Some(prev_date_key(now.date_key))
    } else {
        None
    }
}

/// Pure evaluation with precedence: `pause_all` > lowest positive `speed_cap` > `resume_queued`.
pub fn evaluate(cfg: &SchedulerConfig, now: LocalClock) -> EffectiveSchedule {
    if !cfg.enabled {
        return EffectiveSchedule::default();
    }
    let mut out = EffectiveSchedule::default();
    let mut keys = Vec::new();
    for rule in &cfg.rules {
        let Some(match_date) = rule_match_date(rule, now) else {
            continue;
        };
        keys.push(format!(
            "{}@{match_date}:{}-{}",
            rule.id.trim(),
            rule.start_minute,
            rule.end_minute
        ));
        match rule.action {
            ScheduleAction::PauseAll => out.pause_all = true,
            ScheduleAction::ResumeQueued => out.resume_queued = true,
            ScheduleAction::SpeedCap => {
                if rule.http_down_bps > 0 {
                    out.http_down_bps = Some(
                        out.http_down_bps
                            .map_or(rule.http_down_bps, |cur| cur.min(rule.http_down_bps)),
                    );
                }
                if rule.torrent_down_kib > 0 {
                    out.torrent_down_kib = Some(
                        out.torrent_down_kib
                            .map_or(rule.torrent_down_kib, |cur| cur.min(rule.torrent_down_kib)),
                    );
                }
                if rule.torrent_up_kib > 0 {
                    out.torrent_up_kib = Some(
                        out.torrent_up_kib
                            .map_or(rule.torrent_up_kib, |cur| cur.min(rule.torrent_up_kib)),
                    );
                }
            }
        }
    }
    if out.pause_all {
        out.resume_queued = false;
    }
    if !keys.is_empty() {
        keys.sort();
        out.window_key = Some(keys.join(","));
    }
    out
}

/// Computes an edge-triggered transition against persisted scheduler ownership.
/// Never re-applies inside the same active window, so manual overrides stick.
pub fn step(
    cfg: &SchedulerConfig,
    state: &mut SchedulerState,
    now: LocalClock,
) -> ScheduleTransition {
    let eff = evaluate(cfg, now);
    if eff.window_key == state.last_window_key {
        return ScheduleTransition::NoChange;
    }
    // DST fall-back guard: if the clock repeated the exact local minute with a different
    // UTC offset after we already transitioned at that minute, skip double-firing.
    if state.last_transition_date == now.date_key
        && state.last_transition_minute == now.minute
        && state.last_transition_offset != now.utc_offset_secs
    {
        return ScheduleTransition::NoChange;
    }
    let pause_http = eff.pause_all;
    let resume_scheduled_pause = !eff.pause_all && state.applied_pause;
    let http_cap = eff.http_down_bps;
    let revert_http_cap = http_cap.is_none() && state.applied_http_cap;
    let torrent_cap = (eff.torrent_down_kib.is_some() || eff.torrent_up_kib.is_some())
        .then_some((eff.torrent_down_kib, eff.torrent_up_kib));
    let revert_torrent_cap = torrent_cap.is_none() && state.applied_torrent_cap;

    state.last_window_key = eff.window_key.clone();
    state.last_transition_date = now.date_key;
    state.last_transition_minute = now.minute;
    state.last_transition_offset = now.utc_offset_secs;

    ScheduleTransition::Apply {
        pause_http,
        resume_scheduled_pause,
        http_cap,
        revert_http_cap,
        torrent_cap,
        revert_torrent_cap,
        window_key: eff.window_key,
    }
}

pub fn weekday_name(iso: u8) -> &'static str {
    match iso {
        1 => "Mon",
        2 => "Tue",
        3 => "Wed",
        4 => "Thu",
        5 => "Fri",
        6 => "Sat",
        _ => "Sun",
    }
}

/// Concise readout for the next upcoming schedule start or end transition.
pub fn next_transition(cfg: &SchedulerConfig, now: LocalClock) -> Option<String> {
    if !cfg.enabled || cfg.rules.iter().all(|r| !r.enabled) {
        return None;
    }
    let mut best: Option<(u32, String)> = None;
    let cur_total = now.minute as u32;
    for day_offset in 0..=7u32 {
        let mut weekday = now.iso_weekday;
        for _ in 0..day_offset {
            weekday = next_weekday(weekday);
        }
        for rule in &cfg.rules {
            if !rule.enabled {
                continue;
            }
            let candidates = [
                (rule.days.contains(&weekday), rule.start_minute, rule.action.label()),
                (
                    if rule.start_minute < rule.end_minute {
                        rule.days.contains(&weekday)
                    } else {
                        rule.days.contains(&prev_weekday(weekday))
                    },
                    rule.end_minute,
                    "End",
                ),
            ];
            for (ok, min, label) in candidates {
                if !ok {
                    continue;
                }
                let abs_min = day_offset * 1440 + min as u32;
                if abs_min <= cur_total {
                    continue;
                }
                let delta = abs_min - cur_total;
                if best.as_ref().is_none_or(|(b, _)| delta < *b) {
                    let when = if day_offset == 0 {
                        "Today"
                    } else {
                        weekday_name(weekday)
                    };
                    let txt = format!("{when} {:02}:{:02} ({label})", min / 60, min % 60);
                    best = Some((delta, txt));
                }
            }
        }
    }
    best.map(|(_, s)| s)
}

impl super::Desktop {
    /// Applies HTTP queue and bandwidth effects of an edge-triggered schedule transition
    /// using persisted ownership so manual pauses, disabled/skipped jobs, user Stop All,
    /// and stopmarks always take precedence. Never initializes torrent networking.
    pub async fn apply_schedule_http(
        &self,
        tr: &ScheduleTransition,
        baseline_http_bps: u64,
        st: &mut SchedulerState,
    ) -> Result<bool, String> {
        use super::{QueueAction, QueueMode};
        let ScheduleTransition::Apply {
            pause_http,
            resume_scheduled_pause,
            http_cap,
            revert_http_cap,
            ..
        } = tr
        else {
            return Ok(false);
        };
        if *pause_http {
            // Never downgrade a user Stopped gate or claim ownership of a manual pause.
            if self.queue_mode() == QueueMode::Running
                && self.control_queue(QueueAction::Pause, None).await.is_ok()
            {
                st.applied_pause = true;
            }
        } else if *resume_scheduled_pause {
            if self.queue_mode() == QueueMode::Paused && st.applied_pause {
                let _ = self.control_queue(QueueAction::Resume, None).await;
            }
            st.applied_pause = false;
        }
        if let Some(bps) = *http_cap {
            if self.set_global_http_limit(bps).is_ok() {
                st.applied_http_cap = true;
            }
        } else if *revert_http_cap {
            let _ = self.set_global_http_limit(baseline_http_bps);
            st.applied_http_cap = false;
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock(date_key: u32, iso_weekday: u8, hh: u16, mm: u16) -> LocalClock {
        LocalClock {
            date_key,
            iso_weekday,
            minute: hh * 60 + mm,
            utc_offset_secs: 0,
            is_dst: false,
        }
    }

    #[test]
    fn defaults_and_validation() {
        let cfg: SchedulerConfig = serde_json::from_str("{}").unwrap();
        assert!(!cfg.enabled);
        assert!(cfg.rules.is_empty());
        assert!(cfg.validate().is_ok());

        let mut bad = SchedulerConfig {
            enabled: true,
            rules: vec![ScheduleRule {
                start_minute: 600,
                end_minute: 600,
                ..Default::default()
            }],
        };
        assert!(bad.validate().is_err());

        bad.rules[0].end_minute = 720;
        bad.rules[0].http_down_bps = 0;
        bad.rules[0].torrent_down_kib = 0;
        bad.rules[0].torrent_up_kib = 0;
        assert!(bad.validate().is_err());

        bad.rules[0].http_down_bps = 100_000;
        assert!(bad.validate().is_ok());

        let mut dup = bad.clone();
        dup.rules.push(bad.rules[0].clone());
        assert!(dup.validate().is_err());

        let mut many = SchedulerConfig {
            enabled: true,
            rules: (0..=MAX_SCHEDULE_RULES)
                .map(|i| ScheduleRule {
                    id: format!("r{i}"),
                    ..Default::default()
                })
                .collect(),
        };
        assert!(many.validate().is_err());
        many.rules.pop();
        assert!(many.validate().is_ok());
    }

    #[test]
    fn midnight_wrap_and_weekday_boundary() {
        let cfg = SchedulerConfig {
            enabled: true,
            rules: vec![ScheduleRule {
                id: "night".into(),
                enabled: true,
                days: vec![7], // Sunday 23:00 -> Monday 07:00
                start_minute: 23 * 60,
                end_minute: 7 * 60,
                action: ScheduleAction::SpeedCap,
                http_down_bps: 250_000,
                torrent_down_kib: 0,
                torrent_up_kib: 0,
            }],
        };
        assert_eq!(evaluate(&cfg, clock(20270103, 7, 22, 59)).http_down_bps, None);
        let sun = evaluate(&cfg, clock(20270103, 7, 23, 0));
        assert_eq!(sun.http_down_bps, Some(250_000));
        let mon = evaluate(&cfg, clock(20270104, 1, 6, 59));
        assert_eq!(mon.http_down_bps, Some(250_000));
        assert_eq!(sun.window_key, mon.window_key); // Same window across midnight!
        assert_eq!(evaluate(&cfg, clock(20270104, 1, 7, 0)).http_down_bps, None);
    }

    #[test]
    fn multi_rule_precedence() {
        let cfg = SchedulerConfig {
            enabled: true,
            rules: vec![
                ScheduleRule {
                    id: "cap-hi".into(),
                    enabled: true,
                    days: vec![1],
                    start_minute: 600,
                    end_minute: 720,
                    action: ScheduleAction::SpeedCap,
                    http_down_bps: 800_000,
                    torrent_down_kib: 300,
                    torrent_up_kib: 100,
                },
                ScheduleRule {
                    id: "cap-lo".into(),
                    enabled: true,
                    days: vec![1],
                    start_minute: 630,
                    end_minute: 690,
                    action: ScheduleAction::SpeedCap,
                    http_down_bps: 200_000,
                    torrent_down_kib: 120,
                    torrent_up_kib: 0,
                },
                ScheduleRule {
                    id: "resume".into(),
                    enabled: true,
                    days: vec![1],
                    start_minute: 600,
                    end_minute: 720,
                    action: ScheduleAction::ResumeQueued,
                    http_down_bps: 0,
                    torrent_down_kib: 0,
                    torrent_up_kib: 0,
                },
                ScheduleRule {
                    id: "pause".into(),
                    enabled: true,
                    days: vec![1],
                    start_minute: 640,
                    end_minute: 650,
                    action: ScheduleAction::PauseAll,
                    http_down_bps: 0,
                    torrent_down_kib: 0,
                    torrent_up_kib: 0,
                },
            ],
        };
        let eff = evaluate(&cfg, clock(20270104, 1, 10, 45));
        assert!(eff.pause_all);
        assert!(!eff.resume_queued); // pause_all wins
        assert_eq!(eff.http_down_bps, Some(200_000)); // lowest cap wins
        assert_eq!(eff.torrent_down_kib, Some(120));
        assert_eq!(eff.torrent_up_kib, Some(100));
    }

    #[test]
    fn edge_triggers_preserve_manual_override_and_handle_dst() {
        let cfg = SchedulerConfig {
            enabled: true,
            rules: vec![ScheduleRule {
                id: "pause".into(),
                enabled: true,
                days: vec![1],
                start_minute: 120, // 02:00
                end_minute: 240,   // 04:00
                action: ScheduleAction::PauseAll,
                http_down_bps: 0,
                torrent_down_kib: 0,
                torrent_up_kib: 0,
            }],
        };
        let mut st = SchedulerState::default();
        // Spring-forward skips 02:00..02:59 -> first valid tick is 03:00 (still inside window).
        let t1 = step(&cfg, &mut st, LocalClock { date_key: 20270308, iso_weekday: 1, minute: 180, utc_offset_secs: 3600, is_dst: true });
        assert!(matches!(t1, ScheduleTransition::Apply { pause_http: true, .. }));
        st.applied_pause = true;

        // Inside the same window, even if user manually resumes, no re-pause fires.
        assert_eq!(
            step(&cfg, &mut st, LocalClock { date_key: 20270308, iso_weekday: 1, minute: 185, utc_offset_secs: 3600, is_dst: true }),
            ScheduleTransition::NoChange
        );

        // Fall-back at 04:00 with different UTC offset at the same minute does not double-fire.
        let t2 = step(&cfg, &mut st, LocalClock { date_key: 20270308, iso_weekday: 1, minute: 240, utc_offset_secs: 3600, is_dst: true });
        assert!(matches!(t2, ScheduleTransition::Apply { pause_http: false, resume_scheduled_pause: true, .. }));
        st.applied_pause = false;
        assert_eq!(
            step(&cfg, &mut st, LocalClock { date_key: 20270308, iso_weekday: 1, minute: 240, utc_offset_secs: 0, is_dst: false }),
            ScheduleTransition::NoChange
        );
    }

    #[test]
    fn next_transition_reads_cleanly() {
        let cfg = SchedulerConfig {
            enabled: true,
            rules: vec![ScheduleRule {
                id: "night".into(),
                enabled: true,
                days: vec![5],
                start_minute: 23 * 60,
                end_minute: 7 * 60,
                action: ScheduleAction::SpeedCap,
                http_down_bps: 200_000,
                torrent_down_kib: 0,
                torrent_up_kib: 0,
            }],
        };
        assert_eq!(
            next_transition(&cfg, clock(20270101, 5, 11, 0)).as_deref(),
            Some("Today 23:00 (Speed cap)")
        );
        assert_eq!(
            next_transition(&cfg, clock(20270101, 5, 23, 30)).as_deref(),
            Some("Sat 07:00 (End)")
        );
    }
}
