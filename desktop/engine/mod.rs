//! Single-owner multi-download desktop adapter over the existing session-free HTTP manager.
//! Caller supplies a multithreaded Tokio runtime handle.

use super::*;
use directories::ProjectDirs;
use std::collections::HashMap;
use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch, Mutex as AsyncMutex};

pub mod archives;
pub mod events;
mod queue;
pub use queue::{QueueAction, QueueMode};
pub(crate) mod failures;
pub mod format;
pub mod linkgrabber;
pub mod scheduler;
pub mod torrents;

pub use events::{
    AddRequest, AggregateStats, ConcurrencyLimits, DesktopConfig, DesktopSnapshot, EngineEvent,
    EventKind, EventSubscription, JobSnapshot, DEFAULT_CONNECTIONS_PER_DOWNLOAD,
    DEFAULT_EVENT_BUFFER, DEFAULT_EVENT_INTERVAL, DEFAULT_MAX_ACTIVE,
    DEFAULT_MAX_GLOBAL_CONNECTIONS, DEFAULT_MAX_PER_HOST_CONNECTIONS,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueMove {
    Top,
    Up,
    Down,
    Bottom,
}

pub type Result<T> = std::result::Result<T, String>;

fn failure(e: EngineError) -> String {
    format!("{:?}: {}", e.code, e.message)
}

fn verification_state(r: &DlRecord) -> &'static str {
    if !r.checksum_required {
        return "none";
    }
    match r.state {
        State::Finished => "verified",
        State::Verifying => "verifying",
        State::Error(DlError::ChecksumMismatch) => "mismatch",
        State::Error(DlError::Permission) if r.verify_pending => "io_error",
        _ => "pending",
    }
}

struct Subscriber {
    tx: mpsc::Sender<EngineEvent>,
    missed: u64,
}

struct EventHub {
    seq: AtomicU64,
    snapshot_tx: watch::Sender<DesktopSnapshot>,
    subscribers: Mutex<Vec<Subscriber>>,
    last_states: Mutex<HashMap<String, String>>,
    last_progress: Mutex<Instant>,
    last_progress_sig: Mutex<u64>,
    buffer: usize,
    interval: Duration,
}

impl EventHub {
    fn new(initial: DesktopSnapshot, buffer: usize, interval: Duration) -> Self {
        let (snapshot_tx, _) = watch::channel(initial.clone());
        let mut last_states = HashMap::new();
        for job in &initial.jobs {
            last_states.insert(job.id.clone(), job.state.clone());
        }
        Self {
            seq: AtomicU64::new(0),
            snapshot_tx,
            subscribers: Mutex::new(Vec::new()),
            last_states: Mutex::new(last_states),
            last_progress: Mutex::new(
                Instant::now()
                    .checked_sub(interval)
                    .unwrap_or_else(Instant::now),
            ),
            last_progress_sig: Mutex::new(0),
            buffer: buffer.max(1),
            interval,
        }
    }

    fn subscribe(&self) -> EventSubscription {
        let (tx, rx) = mpsc::channel(self.buffer);
        self.subscribers.lock().push(Subscriber { tx, missed: 0 });
        EventSubscription {
            events: rx,
            snapshot: self.snapshot_tx.subscribe(),
        }
    }

    fn send_event(
        &self,
        kind: EventKind,
        job_id: Option<String>,
        job: Option<JobSnapshot>,
        stats: AggregateStats,
    ) {
        // Reserve tail capacity so slow consumers drop throttled Progress events before
        // losing terminal/state transitions, while never blocking the engine or shutdown.
        let reserve = if self.buffer > 1 {
            (self.buffer / 4).clamp(1, 8)
        } else {
            0
        };
        let is_progress = kind == EventKind::Progress;
        let is_terminal = matches!(
            kind,
            EventKind::Completed | EventKind::Failed | EventKind::Shutdown
        );
        let mut subs = self.subscribers.lock();
        let seq = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        subs.retain_mut(|sub| {
            if is_progress && reserve > 0 && sub.tx.capacity() <= reserve {
                sub.missed = sub.missed.saturating_add(1);
                return !sub.tx.is_closed();
            }
            if !is_progress && !is_terminal && self.buffer >= 8 && sub.tx.capacity() <= 2 {
                sub.missed = sub.missed.saturating_add(1);
                return !sub.tx.is_closed();
            }
            let evt = EngineEvent {
                seq,
                missed: sub.missed,
                kind: kind.clone(),
                job_id: job_id.clone(),
                job: job.clone(),
                stats: stats.clone(),
            };
            match sub.tx.try_send(evt) {
                Ok(()) => {
                    sub.missed = 0;
                    true
                }
                Err(mpsc::error::TrySendError::Closed(_)) => false,
                Err(mpsc::error::TrySendError::Full(_)) => {
                    sub.missed = sub.missed.saturating_add(1);
                    true
                }
            }
        });
    }

    fn publish_snapshot(&self, snap: DesktopSnapshot, force_progress: bool) {
        let mut state_changes: Vec<(EventKind, JobSnapshot)> = Vec::new();
        {
            let mut last = self.last_states.lock();
            let current_ids: std::collections::HashSet<&str> =
                snap.jobs.iter().map(|j| j.id.as_str()).collect();
            last.retain(|id, _| current_ids.contains(id.as_str()));
            for job in &snap.jobs {
                match last.insert(job.id.clone(), job.state.clone()) {
                    None => state_changes.push((EventKind::Added, job.clone())),
                    Some(prev) if prev != job.state => {
                        let kind = match job.state.as_str() {
                            "finished" => EventKind::Completed,
                            "error" => EventKind::Failed,
                            _ => EventKind::StateChanged,
                        };
                        state_changes.push((kind, job.clone()));
                    }
                    Some(_) => {}
                }
            }
        }
        self.snapshot_tx.send_replace(snap.clone());
        for (kind, job) in state_changes {
            self.send_event(kind, Some(job.id.clone()), Some(job), snap.stats.clone());
        }
        // Throttled aggregate progress notification (~4-5 Hz max, only when changed).
        let mut sig = 0u64;
        for j in &snap.jobs {
            if matches!(j.state.as_str(), "downloading" | "verifying" | "resolving") {
                sig = sig.wrapping_mul(31).wrapping_add(j.downloaded);
                sig = sig.wrapping_mul(31).wrapping_add(j.down_bps);
                sig = sig
                    .wrapping_mul(31)
                    .wrapping_add(u64::from(j.segments_active));
            }
        }
        sig = sig
            .wrapping_mul(31)
            .wrapping_add(snap.stats.active_jobs as u64);
        let due = {
            let mut last_t = self.last_progress.lock();
            let mut last_s = self.last_progress_sig.lock();
            let changed = *last_s != sig;
            if (force_progress || changed) && last_t.elapsed() >= self.interval {
                *last_t = Instant::now();
                *last_s = sig;
                true
            } else {
                false
            }
        };
        if due {
            self.send_event(EventKind::Progress, None, None, snap.stats);
        }
    }
}

pub struct Desktop {
    torrents: torrents::TorrentAdapter,
    jobs: Arc<Downloads>,
    state: PathBuf,
    handle: Handle,
    limits: Mutex<ConcurrencyLimits>,
    hub: Arc<EventHub>,
    shutting_down: AtomicBool,
    closed: AtomicBool,
    shutdown_lock: AsyncMutex<()>,
    queue_mode: Mutex<QueueMode>,
    stopmark: Mutex<Option<String>>,
    torrent_holds: Mutex<HashMap<usize,(std::sync::Weak<librqbit::ManagedTorrent>,bool)>>,
    last_tick: Mutex<Instant>,
    pump_task: Mutex<Option<JoinHandle<()>>>,
    _owner: File,
}

impl Desktop {
    pub fn open(handle: Handle) -> Result<Self> {
        Self::open_with_config(handle, DesktopConfig::default())
    }

    pub fn open_with_config(handle: Handle, config: DesktopConfig) -> Result<Self> {
        let state = config
            .state_dir
            .or_else(|| std::env::var_os("MAGLEV_STATE_DIR").map(PathBuf::from))
            .or_else(|| {
                ProjectDirs::from("org", "Maglev", "Maglev").map(|p| p.data_local_dir().to_owned())
            })
            .ok_or("Cannot locate application data")?;
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder
            .recursive(true)
            .create(&state)
            .map_err(|e| e.to_string())?;
        let state = state.canonicalize().map_err(|e| e.to_string())?;
        let owner = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(state.join("owner.lock"))
            .map_err(|e| e.to_string())?;
        owner.try_lock().map_err(|e| {
            format!("Cannot lock state directory (another maglev process owns it): {e}")
        })?;
        let limits = Self::sanitize_limits(config.limits)?;
        let mode = QueueMode::load(&state)?;
        let stopmark = queue::load_stopmark(&state)?;
        let jobs = Downloads::http_only(handle.clone(), &state, &state, None, mode.tags());
        *jobs.stopmark_id.lock() = stopmark.clone();
        for rec in jobs.inner.lock().records.values_mut() {
            rec.allowed_anyway = false; // Individual starts during Stop last one session only.
        }
        jobs.max_active.store(limits.max_active, Ordering::Relaxed);
        *jobs.conn_budget.lock() = Some(ConnBudget {
            max_global: limits.max_global_connections,
            max_per_host: limits.max_per_host_connections,
        });
        if !jobs.save() {
            return Err("Cannot persist download state".into());
        }
        let torrents = torrents::TorrentAdapter::attach(&jobs,&state);
        let initial = Self::build_snapshot(&jobs, limits, false);
        let hub = Arc::new(EventHub::new(
            initial,
            config.event_buffer,
            config.event_interval.max(Duration::from_millis(50)),
        ));
        Ok(Self {
            torrents,
            jobs,
            state,
            handle,
            limits: Mutex::new(limits),
            hub,
            shutting_down: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            shutdown_lock: AsyncMutex::new(()),
            queue_mode: Mutex::new(mode),
            stopmark: Mutex::new(stopmark),
            torrent_holds: Mutex::default(),
            last_tick: Mutex::new(Instant::now()),
            pump_task: Mutex::new(None),
            _owner: owner,
        })
    }

    fn sanitize_limits(mut limits: ConcurrencyLimits) -> Result<ConcurrencyLimits> {
        if !(1..=segments::MAX_PARTS).contains(&limits.default_connections) {
            return Err(format!(
                "default_connections must be 1..={}",
                segments::MAX_PARTS
            ));
        }
        if limits.max_active > 64 {
            return Err("max_active must be 0 (unlimited) or 1..=64".into());
        }
        if limits.max_global_connections > 256 {
            return Err("max_global_connections must be 0 (unlimited) or 1..=256".into());
        }
        if limits.max_per_host_connections > 64 {
            return Err("max_per_host_connections must be 0 (unlimited) or 1..=64".into());
        }
        limits.default_connections = limits.default_connections.clamp(1, segments::MAX_PARTS);
        Ok(limits)
    }

    fn ensure_open(&self) -> Result<()> {
        if self.shutting_down.load(Ordering::SeqCst) || self.closed.load(Ordering::SeqCst) {
            return Err("Engine is shutting down".into());
        }
        Ok(())
    }

    pub fn validate_url(url: &str) -> Result<()> {
        let parsed = reqwest::Url::parse(url).map_err(|_| "Invalid HTTP(S) URL")?;
        if !matches!(parsed.scheme(), "http" | "https")
            || parsed.host_str().is_none()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err("Use HTTP(S) without embedded credentials".into());
        }
        let scheme_len = parsed.scheme().len();
        let has_valid_prefix = url
            .as_bytes()
            .get(..scheme_len)
            .is_some_and(|s| s.eq_ignore_ascii_case(parsed.scheme().as_bytes()))
            && url
                .get(scheme_len..)
                .is_some_and(|rest| rest.starts_with("://") && !rest.starts_with(":///"));
        if !has_valid_prefix {
            return Err("Invalid HTTP(S) URL".into());
        }
        Ok(())
    }

    pub fn state_dir(&self) -> &Path {
        &self.state
    }

    pub fn limits(&self) -> ConcurrencyLimits {
        *self.limits.lock()
    }

    pub fn set_limits(&self, limits: ConcurrencyLimits) -> Result<()> {
        self.ensure_open()?;
        let limits = Self::sanitize_limits(limits)?;
        *self.limits.lock() = limits;
        self.jobs
            .max_active
            .store(limits.max_active, Ordering::Relaxed);
        self.jobs.set_conn_budget(Some(ConnBudget {
            max_global: limits.max_global_connections,
            max_per_host: limits.max_per_host_connections,
        }));
        self.publish(false);
        Ok(())
    }

    pub fn validate_http_bps(bps: u64) -> Result<()> {
        if bps != 0 && !(16_000..=1_000_000_000).contains(&bps) {
            return Err("HTTP speed limit must be 0 (unlimited) or 16 kB/s to 1000 MB/s".into());
        }
        Ok(())
    }

    /// Aggregate global HTTP download limit shared across all active HTTP jobs and segments.
    /// Independent of torrent global limits.
    pub fn set_global_http_limit(&self, bps: u64) -> Result<()> {
        self.ensure_open()?;
        Self::validate_http_bps(bps)?;
        self.jobs.set_http_global_down_bps(bps);
        self.publish(false);
        Ok(())
    }

    pub fn global_http_limit(&self) -> u64 {
        self.jobs.global_http_bps()
    }

    pub fn set_job_http_limit(&self, id: &str, bps: u64) -> Result<()> {
        self.ensure_open()?;
        Self::validate_http_bps(bps)?;
        let updated = self.jobs.update(id, |rec, _| rec.down_limit_bps = bps);
        if updated.is_none() {
            return Err("Unknown download ID".into());
        }
        self.jobs.save();
        self.publish(false);
        Ok(())
    }

    pub fn subscribe(&self) -> EventSubscription {
        self.hub.subscribe()
    }

    fn build_snapshot(
        jobs: &Downloads,
        limits: ConcurrencyLimits,
        shutting_down: bool,
    ) -> DesktopSnapshot {
        let inner = jobs.inner.lock();
        let mut recs: Vec<&DlRecord> = inner.records.values().collect();
        recs.sort_by(|a, b| {
            std::cmp::Reverse(a.priority)
                .cmp(&std::cmp::Reverse(b.priority))
                .then_with(|| a.added_at.cmp(&b.added_at))
                .then_with(|| a.id.cmp(&b.id))
        });
        let mut queue_pos = 0usize;
        let mut stats = AggregateStats {
            total_jobs: recs.len(),
            global_http_down_bps: jobs.global_http_bps(),
            shutting_down,
            ..AggregateStats::default()
        };
        let mut total_known: u64 = 0;
        let mut all_known = !recs.is_empty();
        let mut active_remaining: u64 = 0;
        let mut active_has_known = false;
        let mut out = Vec::with_capacity(recs.len());
        for r in recs {
            let live = inner.live.get(&r.id);
            let bps = if r.state == State::Downloading {
                live.map(|l| l.bps).unwrap_or(0)
            } else {
                0
            };
            let segments_active = if r.state == State::Downloading {
                live.and_then(|l| l.parts.as_ref())
                    .map(|p| p.active())
                    .unwrap_or(1)
            } else {
                0
            };
            let state_str = state_name(r.state).to_string();
            let qpos = if r.state == State::Queued {
                queue_pos += 1;
                Some(queue_pos)
            } else {
                None
            };
            match r.state {
                State::Downloading => {
                    stats.active_jobs += 1;
                    stats.active_connections =
                        stats.active_connections.saturating_add(segments_active);
                    stats.total_down_bps = stats.total_down_bps.saturating_add(bps);
                    if let Some(sz) = r.size {
                        active_remaining =
                            active_remaining.saturating_add(sz.saturating_sub(r.held));
                        active_has_known = true;
                    }
                }
                State::Resolving => stats.resolving_jobs += 1,
                State::Verifying => stats.verifying_jobs += 1,
                State::Queued => stats.queued_jobs += 1,
                State::Paused(_) => stats.paused_jobs += 1,
                State::NeedsLink => stats.needs_link_jobs += 1,
                State::Error(_) => stats.failed_jobs += 1,
                State::Finished => stats.finished_jobs += 1,
                State::None | State::Gone => {}
            }
            stats.total_downloaded = stats.total_downloaded.saturating_add(r.held);
            match r.size {
                Some(sz) => total_known = total_known.saturating_add(sz),
                None => all_known = false,
            }
            let eta = match (r.size, r.state) {
                (Some(total), State::Downloading) if bps > 0 => {
                    Some(total.saturating_sub(r.held) / bps)
                }
                _ => None,
            };
            let name = if !r.name.is_empty() {
                r.name.clone()
            } else {
                r.requested_name
                    .clone()
                    .or_else(|| {
                        super::content_disposition::filename_from_url(&r.url)
                            .map(|n| sanitize_filename(&n))
                    })
                    .unwrap_or_else(|| "Download".to_string())
            };
            let destination_path = (!r.name.is_empty()).then(|| {
                PathBuf::from(&r.folder)
                    .join(&r.name)
                    .to_string_lossy()
                    .into_owned()
            });
            let vstate = verification_state(r).to_string();
            let finished_at = (r.timing.finished_at > 0).then_some(r.timing.finished_at);
            out.push(JobSnapshot {
                id: r.id.clone(),
                name,
                state: state_str,
                downloaded: r.held,
                size: r.size,
                down_bps: bps,
                eta,
                segments_active,
                segments_requested: r.segments,
                queue_position: qpos,
                priority: r.priority,
                checked: r.checksum_required,
                verified: r.state == State::Finished && r.checksum_required,
                verification_state: vstate,
                error: failures::error(r),
                paused_by: if matches!(r.state, State::Paused(_)) {
                    r.paused_tag.clone()
                } else {
                    None
                },
                notice: failures::notice(r),
                added_at: r.added_at,
                finished_at,
                active_secs: r.timing.active_secs().max(0) as u64,
                folder: r.folder.clone(),
                destination_path,
                url_display: display_url(&r.url),
                down_limit_bps: r.down_limit_bps,
            });
        }
        stats.total_known_bytes = all_known.then_some(total_known);
        stats.active_eta_secs = if active_has_known && stats.total_down_bps > 0 {
            Some(active_remaining / stats.total_down_bps)
        } else {
            None
        };
        DesktopSnapshot {
            jobs: out,
            stats,
            limits,
        }
    }

    pub fn snapshot(&self) -> DesktopSnapshot {
        Self::build_snapshot(
            &self.jobs,
            self.limits(),
            self.shutting_down.load(Ordering::SeqCst),
        )
    }

    fn publish(&self, force_progress: bool) -> DesktopSnapshot {
        let snap = self.snapshot();
        self.hub.publish_snapshot(snap.clone(), force_progress);
        snap
    }

    pub fn list(&self) -> Vec<Value> {
        self.snapshot()
            .jobs
            .into_iter()
            .map(|j| serde_json::to_value(j).unwrap_or(Value::Null))
            .collect()
    }

    pub fn info(&self, id: &str) -> Result<JobSnapshot> {
        self.snapshot()
            .jobs
            .into_iter()
            .find(|j| j.id == id)
            .ok_or_else(|| "Unknown download ID".into())
    }

    pub async fn add_request(&self, req: AddRequest) -> Result<String> {
        self.ensure_open()?;
        Self::validate_url(&req.url)?;
        let conns = req
            .connections
            .unwrap_or_else(|| self.limits().default_connections);
        if !(1..=segments::MAX_PARTS).contains(&conns) {
            return Err(format!("Expected 1..={} connections", segments::MAX_PARTS));
        }
        fs::create_dir_all(&req.folder).map_err(|e| e.to_string())?;
        let folder = req.folder.canonicalize().map_err(|e| e.to_string())?;
        if folder.starts_with(&self.state) {
            return Err("Choose a destination outside application state".into());
        }
        let opts = json!({
            "folder": folder,
            "segments": conns,
            "priority": req.priority,
            "paused": req.start_paused,
            "sort": false,
            "expected_hash": req.sha256.map(|hex| json!({"alg": "sha256", "hex": hex})),
        });
        let added = self
            .jobs
            .add(&req.url, &opts.to_string())
            .map_err(failure)?;
        if added.refresh_link {
            return Err("Saved link requires fresh authorization".into());
        }
        if req.start_paused {
            // Pause immediately so callers queuing paused jobs do not hit the network.
            self.pause(&added.id).await?;
        } else {
            self.publish(false);
        }
        Ok(added.id)
    }

    /// Starts or wakes a single job without affecting unrelated active or manually paused jobs.
    pub fn start(&self, id: &str) -> Result<()> {
        self.ensure_enabled(id)?;
        self.ensure_open()?;
        let state = self
            .jobs
            .state_of(id)
            .ok_or_else(|| "Unknown download ID".to_string())?;
        match state {
            State::Paused(_) => {
                self.jobs.resume(id).map_err(failure)?;
            }
            State::Queued | State::Resolving | State::Verifying => {
                self.jobs.pump();
            }
            State::Downloading => {}
            State::Error(_) => {
                return Err("Use retry for a failed download".into());
            }
            State::Finished => {
                return Err("Download already finished".into());
            }
            State::NeedsLink => {
                return Err("Download requires a refreshed link".into());
            }
            State::None | State::Gone => {
                return Err("Unknown download ID".into());
            }
        }
        self.publish(false);
        Ok(())
    }

    /// Reloads the committed sidecar offset after workers have exited so reported progress
    /// matches subsequent restarts byte-for-byte without discarding downloaded data.
    fn sync_sidecar_held(&self, id: &str) {
        self.jobs.update(id, |rec, live| {
            if rec.state == State::Finished || rec.name.is_empty() || live.task.is_some() {
                return;
            }
            let sc_path = sidecar_path(Path::new(&rec.folder), &rec.name);
            if let Some(sc) = Sidecar::load(&sc_path) {
                let matches =
                    sc.stream.is_some() || (sc.validator == rec.validator && sc.total == rec.size);
                if matches {
                    let committed = if sc.stream.is_some() {
                        sc.stream_held()
                    } else {
                        sc.held()
                    };
                    rec.held = committed;
                    live.acct = Some(committed);
                }
            }
        });
    }

    /// Pauses a single job, drains only that job's workers, syncs its committed sidecar,
    /// and lets waiting queued jobs advance into the freed slot. Unrelated downloads continue.
    pub async fn pause(&self, id: &str) -> Result<JobSnapshot> {
        let turn = self
            .jobs
            .update(id, |_, live| live.turn.clone())
            .ok_or_else(|| "Unknown download ID".to_string())?;
        self.jobs.pause(id).map_err(failure)?;
        let _idle = turn.lock().await;
        self.sync_sidecar_held(id);
        if !self.jobs.save() {
            return Err("Could not save download state".into());
        }
        if !self.shutting_down.load(Ordering::SeqCst) {
            self.jobs.govern();
        }
        self.publish(true);
        self.info(id)
    }

    /// Resumes an individual paused or queued job, respecting concurrency limits.
    pub fn resume(&self, id: &str) -> Result<()> {
        self.ensure_enabled(id)?;
        self.ensure_open()?;
        let state = self
            .jobs
            .state_of(id)
            .ok_or_else(|| "Unknown download ID".to_string())?;
        match state {
            State::Paused(_) => {
                self.jobs.resume(id).map_err(failure)?;
            }
            State::Queued | State::Verifying => {
                self.jobs.pump();
            }
            _ => return Err("Resume a paused or queued job, or use retry for a failed job".into()),
        }
        self.publish(false);
        Ok(())
    }

    pub fn retry(&self, id: &str) -> Result<()> {
        self.ensure_open()?;
        let state = self
            .jobs
            .state_of(id)
            .ok_or_else(|| "Unknown download ID".to_string())?;
        if !matches!(state, State::Error(_)) {
            return Err("Only a failed download can be retried".into());
        }
        self.jobs.retry(id).map_err(failure)?;
        self.jobs.govern();
        self.publish(false);
        Ok(())
    }

    /// Cancels an unfinished job and drains its workers before removing history/partial files.
    /// Finished downloads are refused so completed user files are never deleted by cancel.
    pub async fn cancel(&self, id: &str, delete_files: bool) -> Result<()> {
        let (state, turn) = self
            .jobs
            .update(id, |r, live| (r.state, live.turn.clone()))
            .ok_or_else(|| "Unknown download ID".to_string())?;
        if state == State::Finished {
            return Err("Cannot cancel a finished download; use remove for history only".into());
        }
        self.jobs.pause(id).map_err(failure)?;
        let _idle = turn.lock().await;
        if delete_files {
            self.jobs.cancel_unfinished(id).map_err(failure)?;
        } else {
            // Re-check under the list lock so a race with completion cannot drop a finished record here.
            let mut finished = false;
            let done = self.jobs.dispatch_if(id, None, None, |r, _| {
                finished = r.state == State::Finished;
                (!finished).then_some(Event::Remove {
                    delete_files: false,
                })
            });
            if finished {
                return Err(
                    "Cannot cancel a finished download; use remove for history only".into(),
                );
            }
            done.ok_or_else(|| "Unknown download ID".to_string())?;
        }
        if !self.shutting_down.load(Ordering::SeqCst) {
            self.jobs.govern();
        }
        self.clear_stopmark_if(id);
        let snap = self.publish(true);
        self.hub
            .send_event(EventKind::Removed, Some(id.to_string()), None, snap.stats);
        Ok(())
    }

    /// Removes a completed download's history entry without ever deleting its file on disk.
    pub fn remove_completed(&self, id: &str) -> Result<()> {
        let mut not_finished = false;
        let done = self.jobs.dispatch_if(id, None, None, |r, _| {
            if r.state == State::Finished {
                Some(Event::Remove {
                    delete_files: false,
                })
            } else {
                not_finished = true;
                None
            }
        });
        if not_finished {
            return Err("Only completed downloads can be removed from history; use cancel for active or queued jobs".into());
        }
        done.ok_or_else(|| "Unknown download ID".to_string())?;
        self.clear_stopmark_if(id);
        let snap = self.publish(true);
        self.hub
            .send_event(EventKind::Removed, Some(id.to_string()), None, snap.stats);
        Ok(())
    }

    /// Pauses every active, resolving, verifying (checksum), or queued job and drains all workers.
    pub async fn pause_all(&self) -> Result<DesktopSnapshot> {
        let targets: Vec<(String, Arc<AsyncMutex<()>>)> = {
            let inner = self.jobs.inner.lock();
            inner
                .records
                .values()
                .filter(|r| {
                    matches!(
                        r.state,
                        State::Resolving | State::Queued | State::Downloading | State::Verifying
                    )
                })
                .map(|r| {
                    let turn = inner
                        .live
                        .get(&r.id)
                        .map(|l| l.turn.clone())
                        .unwrap_or_else(|| Arc::new(AsyncMutex::new(())));
                    (r.id.clone(), turn)
                })
                .collect()
        };
        for (id, _) in &targets {
            let _ = self.jobs.pause(id);
        }
        for (id, turn) in targets {
            let _idle = turn.lock().await;
            self.sync_sidecar_held(&id);
        }
        if !self.jobs.save() {
            return Err("Could not save download state".into());
        }
        Ok(self.publish(true))
    }

    /// Explicitly resumes all manually paused jobs (subject to concurrency limits).
    /// Background `tick()` / `govern()` never resumes user-paused jobs.
    pub fn resume_all(&self) -> Result<Vec<String>> {
        self.ensure_open()?;
        let ids: Vec<String> = {
            let inner = self.jobs.inner.lock();
            let mut paused: Vec<&DlRecord> = inner
                .records
                .values()
                .filter(|r| r.state == State::Paused(PauseReason::User) && r.paused_tag.as_deref() != Some("disabled"))
                .collect();
            paused.sort_by_key(|r| (std::cmp::Reverse(r.priority), r.added_at, &r.id));
            paused.into_iter().map(|r| r.id.clone()).collect()
        };
        for id in &ids {
            self.jobs.resume(id).map_err(failure)?;
        }
        self.jobs.govern();
        self.publish(true);
        Ok(ids)
    }

    pub fn set_priority(&self, id: &str, priority: i32) -> Result<JobSnapshot> {
        self.ensure_open()?;
        self.jobs
            .update(id, |r, _| r.priority = priority)
            .ok_or_else(|| "Unknown download ID".to_string())?;
        if !self.jobs.save() {
            return Err("Could not save download state".into());
        }
        self.jobs.govern();
        self.publish(false);
        self.info(id)
    }

    /// Persistently reorders unfinished jobs by reassigning descending priority ranks
    /// (`govern.rs` orders queued jobs by `(Reverse(priority), added_at, id)`).
    pub fn move_queue(&self, ids: &[String], op: QueueMove) -> Result<Vec<(String, i32)>> {
        self.ensure_open()?;
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let wanted: std::collections::HashSet<&str> = ids.iter().map(String::as_str).collect();
        let updated = {
            let mut inner = self.jobs.inner.lock();
            let mut order: Vec<(String, std::cmp::Reverse<i32>, i64)> = inner
                .records
                .values()
                .filter(|r| !matches!(r.state, State::Finished | State::Gone | State::None))
                .map(|r| (r.id.clone(), std::cmp::Reverse(r.priority), r.added_at))
                .collect();
            order.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.cmp(&b.2)).then_with(|| a.0.cmp(&b.0)));
            let mut list: Vec<String> = order.into_iter().map(|(id, _, _)| id).collect();
            if list.len() > 1 {
                match op {
                    QueueMove::Top => {
                        let (sel, rest): (Vec<String>, Vec<String>) =
                            list.into_iter().partition(|id| wanted.contains(id.as_str()));
                        list = sel;
                        list.extend(rest);
                    }
                    QueueMove::Bottom => {
                        let (sel, rest): (Vec<String>, Vec<String>) =
                            list.into_iter().partition(|id| wanted.contains(id.as_str()));
                        list = rest;
                        list.extend(sel);
                    }
                    QueueMove::Up => {
                        for i in 1..list.len() {
                            if wanted.contains(list[i].as_str())
                                && !wanted.contains(list[i - 1].as_str())
                            {
                                list.swap(i - 1, i);
                            }
                        }
                    }
                    QueueMove::Down => {
                        for i in (0..list.len() - 1).rev() {
                            if wanted.contains(list[i].as_str())
                                && !wanted.contains(list[i + 1].as_str())
                            {
                                list.swap(i, i + 1);
                            }
                        }
                    }
                }
            }
            let total = list.len() as i32;
            let mut ranks = Vec::with_capacity(list.len());
            for (idx, id) in list.into_iter().enumerate() {
                let rank = total - 1 - idx as i32;
                if let Some(rec) = inner.records.get_mut(&id) {
                    rec.priority = rank;
                    ranks.push((id, rank));
                }
            }
            ranks
        };
        if !self.jobs.save() {
            return Err("Could not save download state".into());
        }
        self.jobs.govern();
        self.publish(false);
        Ok(updated)
    }

    /// In-memory URL set strictly for duplicate checking against staged links.
    pub fn existing_urls(&self) -> std::collections::HashSet<String> {
        self.jobs
            .inner
            .lock()
            .records
            .values()
            .map(|r| r.url.clone())
            .collect()
    }

    /// Advances accounting, resolves filename-collision prompts, runs queue scheduling,
    /// and emits throttled progress / immediate state transition events.
    pub fn tick(&self) -> Result<DesktopSnapshot> {
        self.ensure_open()?;
        let elapsed = {
            let mut last = self.last_tick.lock();
            let now = Instant::now();
            let d = now.saturating_duration_since(*last);
            *last = now;
            d
        };
        self.jobs.account(elapsed, false);
        let existing_ids: Vec<(String, crate::http_dl::existing::Kind)> = {
            let inner = self.jobs.inner.lock();
            inner
                .records
                .values()
                .filter_map(|r| r.existing.as_ref().map(|ex| (r.id.clone(), ex.kind)))
                .collect()
        };
        for (id, kind) in existing_ids {
            let choice = match kind {
                crate::http_dl::existing::Kind::Finished => "again",
                crate::http_dl::existing::Kind::Part => "again_beside",
            };
            let _ = self.jobs.resolve_existing(&id, choice);
        }
        self.jobs.govern();
        self.check_stopmark();
        Ok(self.publish(false))
    }

    /// Starts one background pump task on the runtime (idempotent) for GUI/daemonless callers.
    /// Uses a 200 ms interval (5 updates/sec) while work exists and backs off to 1 s when idle.
    pub fn start_pump(self: &Arc<Self>) -> Result<()> {
        self.ensure_open()?;
        let mut slot = self.pump_task.lock();
        if slot.as_ref().is_some_and(|t| !t.is_finished()) {
            return Ok(());
        }
        let me = Arc::clone(self);
        let jh = self.handle.spawn(async move {
            while !me.shutting_down.load(Ordering::SeqCst) {
                let Ok(snap) = me.tick() else { break };
                let busy = snap.stats.active_jobs > 0
                    || snap.stats.resolving_jobs > 0
                    || snap.stats.verifying_jobs > 0
                    || snap.stats.queued_jobs > 0;
                let wait = if busy {
                    me.hub.interval
                } else {
                    Duration::from_secs(1)
                };
                tokio::time::sleep(wait).await;
            }
        });
        *slot = Some(jh);
        Ok(())
    }

    /// Graceful global shutdown: stops accepting new work, halts pump, aborts and drains all
    /// active workers, syncs committed sidecars, persists state, and notifies subscribers.
    /// Safe to call more than once.
    pub async fn shutdown(&self) -> Result<()> {
        let _guard = self.shutdown_lock.lock().await;
        if self.closed.load(Ordering::SeqCst) {
            return Ok(());
        }
        self.shutting_down.store(true, Ordering::SeqCst);
        self.torrents.stop().await;
        let pump = self.pump_task.lock().take();
        if let Some(jh) = pump {
            jh.abort();
            let _ = jh.await;
        }
        let turns: Vec<(String, Arc<AsyncMutex<()>>)> = {
            let inner = self.jobs.inner.lock();
            inner
                .records
                .keys()
                .map(|id| {
                    let turn = inner
                        .live
                        .get(id)
                        .map(|l| l.turn.clone())
                        .unwrap_or_else(|| Arc::new(AsyncMutex::new(())));
                    (id.clone(), turn)
                })
                .collect()
        };
        self.jobs.shutdown();
        for (id, turn) in turns {
            let _idle = turn.lock().await;
            self.sync_sidecar_held(&id);
        }
        if !self.jobs.save() {
            return Err("Could not save download state during shutdown".into());
        }
        let snap = self.publish(true);
        self.hub
            .send_event(EventKind::Shutdown, None, None, snap.stats);
        self.closed.store(true, Ordering::SeqCst);
        Ok(())
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        self.torrents.cancel();
        if let Some(jh) = self.pump_task.lock().take() {
            jh.abort();
        }
        if !self.closed.load(Ordering::SeqCst) {
            self.jobs.shutdown();
        }
    }
}

#[cfg(test)]
mod tests;

pub mod catalog;
