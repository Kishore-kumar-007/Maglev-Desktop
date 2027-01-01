//! Framework-independent snapshot and bounded event types for desktop CLI and future GUI callers.

use super::DlErrInfo;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::{mpsc, watch};

pub const DEFAULT_MAX_ACTIVE: u32 = 3;
pub const DEFAULT_CONNECTIONS_PER_DOWNLOAD: u32 = 4;
pub const DEFAULT_MAX_GLOBAL_CONNECTIONS: u32 = 12;
/// Matches `3 active × 4 connections` so three parallel downloads from one host proceed by default.
/// Lower explicitly for rate-limited hosts.
pub const DEFAULT_MAX_PER_HOST_CONNECTIONS: u32 = 12;
pub const DEFAULT_EVENT_BUFFER: usize = 64;
/// 200 ms = 5 progress updates per second maximum.
pub const DEFAULT_EVENT_INTERVAL: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConcurrencyLimits {
    pub max_active: u32,
    pub default_connections: u32,
    pub max_global_connections: u32,
    pub max_per_host_connections: u32,
}

impl Default for ConcurrencyLimits {
    fn default() -> Self {
        Self {
            max_active: DEFAULT_MAX_ACTIVE,
            default_connections: DEFAULT_CONNECTIONS_PER_DOWNLOAD,
            max_global_connections: DEFAULT_MAX_GLOBAL_CONNECTIONS,
            max_per_host_connections: DEFAULT_MAX_PER_HOST_CONNECTIONS,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DesktopConfig {
    pub state_dir: Option<PathBuf>,
    pub limits: ConcurrencyLimits,
    pub event_buffer: usize,
    pub event_interval: Duration,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            state_dir: None,
            limits: ConcurrencyLimits::default(),
            event_buffer: DEFAULT_EVENT_BUFFER,
            event_interval: DEFAULT_EVENT_INTERVAL,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AddRequest {
    pub url: String,
    pub folder: PathBuf,
    pub connections: Option<u32>,
    pub sha256: Option<String>,
    pub priority: i32,
    pub start_paused: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JobSnapshot {
    pub id: String,
    pub name: String,
    pub state: String,
    pub downloaded: u64,
    pub size: Option<u64>,
    pub down_bps: u64,
    pub eta: Option<u64>,
    pub segments_active: u32,
    pub segments_requested: u32,
    pub queue_position: Option<usize>,
    pub priority: i32,
    pub checked: bool,
    pub verified: bool,
    pub verification_state: String,
    pub error: Option<DlErrInfo>,
    pub paused_by: Option<String>,
    pub notice: Option<String>,
    pub added_at: i64,
    pub finished_at: Option<i64>,
    pub active_secs: u64,
    pub folder: String,
    pub destination_path: Option<String>,
    pub url_display: String,
    #[serde(default)]
    pub down_limit_bps: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AggregateStats {
    pub total_jobs: usize,
    pub active_jobs: usize,
    pub resolving_jobs: usize,
    pub verifying_jobs: usize,
    pub queued_jobs: usize,
    pub paused_jobs: usize,
    pub needs_link_jobs: usize,
    pub failed_jobs: usize,
    pub finished_jobs: usize,
    pub active_connections: u32,
    pub total_down_bps: u64,
    pub total_downloaded: u64,
    pub total_known_bytes: Option<u64>,
    pub active_eta_secs: Option<u64>,
    #[serde(default)]
    pub global_http_down_bps: u64,
    pub shutting_down: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DesktopSnapshot {
    pub jobs: Vec<JobSnapshot>,
    pub stats: AggregateStats,
    pub limits: ConcurrencyLimits,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Added,
    StateChanged,
    Progress,
    Completed,
    Failed,
    Removed,
    Shutdown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineEvent {
    pub seq: u64,
    /// Number of prior events dropped for this subscriber because its bounded buffer was full.
    /// Non-zero means callers should re-sync from `snapshot`.
    pub missed: u64,
    pub kind: EventKind,
    pub job_id: Option<String>,
    pub job: Option<JobSnapshot>,
    pub stats: AggregateStats,
}

/// Paired receiver: `events` carries discrete bounded notifications (throttled progress,
/// best-effort state transitions). Even terminal events may overflow. Watch `snapshot`
/// independently for current state and shutdown, including when no later event reports loss.
pub struct EventSubscription {
    pub events: mpsc::Receiver<EngineEvent>,
    pub snapshot: watch::Receiver<DesktopSnapshot>,
}
