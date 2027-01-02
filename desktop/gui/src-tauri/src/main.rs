#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod torrent;
mod tray;
mod notify;
mod browser;
mod bridge;
use maglev_core::http_dl::driver::desktop::{
    archives::{ArchiveManager, ExtractPolicy},
    catalog::{PackageOptions, Packages}, linkgrabber::LinkGrabber,
    scheduler::{self, LocalClock, ScheduleTransition, SchedulerConfig, SchedulerState},
    AddRequest, ConcurrencyLimits, Desktop, QueueAction, QueueMode, QueueMove,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
use tauri::{Emitter, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tokio::sync::Mutex;

#[derive(Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
struct Bandwidth {
    /// Aggregate global HTTP download limit in decimal B/s (0 = unlimited).
    http_down_bps: u64,
    /// Temporary alt-speed HTTP download limit in decimal B/s (0 = unlimited).
    alt_http_down_bps: u64,
    alt_enabled: bool,
}
impl Bandwidth {
    fn effective_http_bps(&self) -> u64 {
        if self.alt_enabled && self.alt_http_down_bps > 0 {
            self.alt_http_down_bps
        } else {
            self.http_down_bps
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
struct Preferences {
    folder: String,
    theme: String,
    automatic: bool,
    confirm: bool,
    integration: bool,
    tray: tray::Options,
    notifications: notify::Options,
    limits: ConcurrencyLimits,
    bandwidth: Bandwidth,
    extraction: ExtractPolicy,
    scheduler: SchedulerConfig,
}
impl Default for Preferences {
    fn default() -> Self {
        let dir = directories::UserDirs::new()
            .map(|d| {
                d.download_dir()
                    .map(Path::to_owned)
                    .unwrap_or_else(|| d.home_dir().join("Downloads"))
            })
            .unwrap_or_default();
        Self {
            folder: dir.display().to_string(),
            theme: "Graphite".into(),
            automatic: true,
            confirm: true,
            integration: false,
            tray: Default::default(),
            notifications: Default::default(),
            limits: Default::default(),
            bandwidth: Default::default(),
            extraction: Default::default(),
            scheduler: Default::default(),
        }
    }
}
impl Preferences {
    fn validate(&self) -> Result<(), String> {
        if !matches!(
            self.theme.as_str(),
            "Graphite" | "Paper" | "System" | "Slate" | "Maglev"
        ) || !Path::new(&self.folder).is_absolute()
        {
            return Err("Choose a theme and absolute folder".into());
        }
        if let Some(dir) = self.extraction.custom_dir.as_deref() {
            if !dir.trim().is_empty() && !Path::new(dir).is_absolute() {
                return Err("Extraction directory must be absolute".into());
            }
        }
        Desktop::validate_http_bps(self.bandwidth.http_down_bps)?;
        Desktop::validate_http_bps(self.bandwidth.alt_http_down_bps)?;
        self.scheduler.validate()?;
        Desktop::validate_limits(self.limits)
    }
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    #[serde(default)]
    maximized: bool,
    prefs: Preferences,
    packages: Packages,
    comments: BTreeMap<String, String>,
}
struct Session {
    bridge: Option<bridge::Server>,
    engine: Arc<Desktop>,
    grabber: Arc<LinkGrabber>,
    archives: Arc<ArchiveManager>,
    settings: Settings,
    scheduler_state: SchedulerState,
    baseline_torrent_rate: Option<maglev_core::http_dl::driver::desktop::torrents::Rate>,
    seq: u64,
}
#[derive(Default)]
struct Host {
    tray: tray::Tray,
    notifier: notify::Notifier,
    #[cfg(windows)]
    maximize_on_exit: AtomicBool,
    torrent: torrent::Bridge,
    session: Mutex<Option<Session>>,
    closing: AtomicBool,
}

impl Session {
    fn auto_extract(&self) {
        use maglev_core::http_dl::driver::desktop::archives::{is_supported_archive, classify_unsupported_archive};
        let packages = &self.settings.packages;
        let global = &self.settings.prefs.extraction;
        if !global.auto_extract && !packages.groups.values().any(|g| g.options.automatic == Some(true)) {
            return;
        }
        let snap = self.engine.snapshot();
        let ready = |j: &maglev_core::http_dl::driver::desktop::JobSnapshot| {
            j.state == "finished" && (!j.checked || j.verified)
        };
        let blocked: std::collections::HashSet<_> = snap.jobs.iter()
            .filter(|j| !ready(j))
            .filter_map(|j| packages.membership.get(&j.id)).collect();
        let existing = self.archives.records();
        for j in snap.jobs.into_iter().filter(ready) {
            if existing.contains_key(&j.id) { continue; }
            let complete = packages.membership.get(&j.id).is_none_or(|id| !blocked.contains(id));
            let policy = packages.extraction(&j.id, global, complete);
            if !policy.auto_extract { continue; }
            let path = j.destination_path.map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(&j.folder).join(&j.name));
            if is_supported_archive(&path) || classify_unsupported_archive(&path).is_some() {
                let _ = self.archives.start_extract(j.id, path, &policy, &tokio::runtime::Handle::current());
            }
        }
    }

    fn view(&mut self) -> Value {
        self.seq += 1;
        let mut snap = self.engine.snapshot();
        for j in &mut snap.jobs {
            j.url_display = tauri::Url::parse(&j.url_display)
                .ok()
                .and_then(|u| u.host_str().map(str::to_owned))
                .unwrap_or_default();
        }
        let next_schedule = scheduler::next_transition(
            &self.settings.prefs.scheduler,
            LocalClock::now_local(),
        );
        json!({
            "seq": self.seq,
            "jobs": snap.jobs,
            "queue": self.engine.queue_mode(),
            "stopmark": self.engine.stopmark(),
            "next_schedule": next_schedule,
            "stats": snap.stats,
            "settings": self.settings,
            "grab_count": self.grabber.count(),
            "extractions": self.archives.records(),
            "extraction_error": self.archives.history_issue(),
        })
    }
    fn load_scheduler_state(state_dir: &Path) -> (SchedulerState, Option<maglev_core::http_dl::driver::desktop::torrents::Rate>) {
        let path = state_dir.join("scheduler-state.json");
        match std::fs::symlink_metadata(&path) {
            Ok(m) if m.is_file() && m.len() <= 16_384 => std::fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .map(|v| {
                    let st = serde_json::from_value(v["state"].clone()).unwrap_or_default();
                    let rate = serde_json::from_value(v["baseline_torrent_rate"].clone()).ok();
                    (st, rate)
                })
                .unwrap_or_default(),
            _ => (SchedulerState::default(), None),
        }
    }
    fn save_scheduler_state(&self) {
        let payload = json!({
            "state": self.scheduler_state,
            "baseline_torrent_rate": self.baseline_torrent_rate,
        });
        if let Ok(bytes) = serde_json::to_vec(&payload) {
            let path = self.engine.state_dir().join("scheduler-state.json");
            let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
    }
    async fn apply_scheduler_tick(&mut self, now: LocalClock) -> bool {
        let tr = scheduler::step(
            &self.settings.prefs.scheduler,
            &mut self.scheduler_state,
            now,
        );
        let baseline_http = self.settings.prefs.bandwidth.effective_http_bps();
        let _ = self
            .engine
            .apply_schedule_http(&tr, baseline_http, &mut self.scheduler_state)
            .await;
        let ScheduleTransition::Apply {
            torrent_cap,
            revert_torrent_cap,
            ..
        } = tr
        else {
            return false;
        };
        // Only apply torrent caps if a torrent session is already initialized; never spin up peers.
        if let Some((down, up)) = torrent_cap {
            if self.engine.torrents_initialized() {
                let mut policy = self.engine.torrent_policy();
                if self.baseline_torrent_rate.is_none() {
                    self.baseline_torrent_rate = Some(policy.global.clone());
                }
                if let Some(d) = down {
                    policy.global.down = d;
                }
                if let Some(u) = up {
                    policy.global.up = u;
                }
                if self.engine.configure_torrents(policy).await.is_ok() {
                    self.scheduler_state.applied_torrent_cap = true;
                }
            }
        } else if revert_torrent_cap {
            if self.engine.torrents_initialized() {
                if let Some(base) = self.baseline_torrent_rate.take() {
                    let mut policy = self.engine.torrent_policy();
                    policy.global = base;
                    let _ = self.engine.configure_torrents(policy).await;
                }
            }
            self.scheduler_state.applied_torrent_cap = false;
        }
        self.save_scheduler_state();
        true
    }
    fn notify_current(
        &self,
        notifier: &notify::Notifier,
        jobs: &[maglev_core::http_dl::driver::desktop::events::JobSnapshot],
    ) {
        let mode = match self.engine.queue_mode() {
            QueueMode::Running => "running",
            QueueMode::Paused => "paused",
            QueueMode::Stopped => "stopped",
        };
        let exts: Vec<_> = self.archives.records().into_values().collect();
        notifier.notify(
            &self.settings.prefs.notifications,
            jobs,
            &exts,
            mode,
        );
    }
    fn save(&mut self, value: Settings) -> Result<(), String> {
        value.prefs.validate()?;
        self.engine.save_preferences(&value)?;
        if self.settings.prefs.limits != value.prefs.limits {
            self.engine.set_limits(value.prefs.limits)?
        }
        if self.settings.prefs.bandwidth != value.prefs.bandwidth {
            self.engine
                .set_global_http_limit(value.prefs.bandwidth.effective_http_bps())?;
            self.scheduler_state.applied_http_cap = false;
            self.save_scheduler_state();
        }
        if self.settings.prefs.scheduler != value.prefs.scheduler {
            // None means "already outside every window". Force an edge even
            // when disabling the scheduler so previously owned effects unwind.
            self.scheduler_state.last_window_key = Some(String::new());
        }
        self.settings = value;
        Ok(())
    }
}
#[tauri::command]
async fn snapshot(app: tauri::AppHandle, host: State<'_, Host>) -> Result<Value, String> {
    let mut slot = host.session.lock().await;
    if host.closing.load(Ordering::Acquire) {
        return Err("Closing".into());
    }
    if let Some(s) = slot.as_mut() {
        return Ok(s.view());
    }
    let engine = Arc::new(Desktop::open(tokio::runtime::Handle::current())?);
    let path = engine.state_dir().join("desktop.json");
    let settings = match std::fs::read(&path) {
        Ok(bytes) => match serde_json::from_slice::<Settings>(&bytes) {
            Ok(s) if s.prefs.validate().is_ok() => s,
            _ => {
                let backup = path.with_extension(format!("invalid-{}", std::process::id()));
                std::fs::hard_link(&path, backup).map_err(|e| e.to_string())?;
                std::fs::remove_file(path).map_err(|e| e.to_string())?;
                Settings::default()
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::default(),
        Err(e) => return Err(e.to_string()),
    };
    #[cfg(windows)]
    if let Some(window) = app.get_webview_window("main") {
        if settings.maximized {
            let _ = window.maximize();
        }
    }
    engine.set_limits(settings.prefs.limits)?;
    engine.set_global_http_limit(settings.prefs.bandwidth.effective_http_bps())?;
    let grabber = Arc::new(LinkGrabber::open(
        engine.state_dir(),
        tokio::runtime::Handle::current(),
    )?);
    let archives = Arc::new(ArchiveManager::open(engine.state_dir()));
    let mut sub = engine.subscribe();
    let mut grab_sub = grabber.subscribe();
    let mut archive_sub = archives.subscribe();
    let mut previous = sub.snapshot.borrow_and_update().clone();
    engine.start_pump()?;
    let (scheduler_state, baseline_torrent_rate) = Session::load_scheduler_state(engine.state_dir());
    // HTTP limits are volatile. Restore an owned cap without replaying
    // pause/resume or touching a lazily initialized torrent session.
    if let Some(cap) = restored_http_cap(
        &scheduler_state, &settings.prefs.scheduler, LocalClock::now_local(),
    ) {
        engine.set_global_http_limit(cap)?;
    }
    let bridge = settings.prefs.integration.then(|| bridge::start(&app).ok()).flatten();
    let s = slot.insert(Session {
        bridge,
        engine,
        grabber,
        archives,
        settings,
        scheduler_state,
        baseline_torrent_rate,
        seq: 0,
    });
    s.notify_current(&host.notifier, &previous.jobs);
    if host.tray.configure(&app, &s.settings.prefs.tray, true).is_err() {
        tray::show(&app);
    }
    let app_sched = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let h = app_sched.state::<Host>();
            if h.closing.load(Ordering::Acquire) {
                break;
            }
            {
                let mut guard = h.session.lock().await;
                let Some(s) = guard.as_mut() else { break };
                if s.apply_scheduler_tick(LocalClock::now_local()).await {
                    let jobs = s.engine.snapshot().jobs;
                    s.notify_current(&h.notifier, &jobs);
                    let _ = app_sched.emit_to("main", "desktop-update", s.view());
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(15)).await;
        }
    });
    #[cfg(all(target_os="windows", feature="windows-browser-exp"))]
    if browser::trace::probe().is_some() {
        if let Some(window) = app.get_webview_window("main") {
            tauri::async_runtime::spawn(async move {
                let _ = browser::browse(window).await;
            });
        }
    }
    let app_dl = app.clone();
    tauri::async_runtime::spawn(async move {
        // Watch coalesces updates. Always read fresh state, including after event overflow.
        while sub.snapshot.changed().await.is_ok() {
            let changed = {
                let current = sub.snapshot.borrow_and_update();
                if *current == previous {
                    false
                } else {
                    previous = current.clone();
                    true
                }
            };
            while sub.events.try_recv().is_ok() {}
            if changed {
                let h = app_dl.state::<Host>();
                let mut guard = h.session.lock().await;
                let Some(s) = guard.as_mut() else { break };
                h.tray.update(previous.stats.active_jobs as usize, previous.stats.total_down_bps);
                s.auto_extract();
                s.notify_current(&h.notifier, &previous.jobs);
                let _ = app_dl.emit_to("main", "desktop-update", s.view());
            }
        }
    });
    let app_gr = app.clone();
    tauri::async_runtime::spawn(async move {
        while grab_sub.changed().await.is_ok() {
            let h = app_gr.state::<Host>();
            let guard = h.session.lock().await;
            let Some(s) = guard.as_ref() else { break };
            let existing = s.engine.existing_urls();
            let _ = app_gr.emit_to("main", "grab-update", s.grabber.snapshot(&existing));
        }
    });
    tauri::async_runtime::spawn(async move {
        while archive_sub.changed().await.is_ok() {
            let h = app.state::<Host>();
            let mut guard = h.session.lock().await;
            let Some(s) = guard.as_mut() else { break };
            let jobs = s.engine.snapshot().jobs;
            s.notify_current(&h.notifier, &jobs);
            let _ = app.emit_to("main", "desktop-update", s.view());
        }
    });
    Ok(s.view())
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Action {
    Add {
        url: String,
        folder: PathBuf,
        connections: u32,
        priority: i32,
        sha256: Option<String>,
        paused: bool,
        package: Option<String>,
    },
    Job {
        id: String,
        op: Op,
    },
    Queue { op: QueueAction, ids: Option<Vec<String>>, scope: Option<TransferScope> },
    Stopmark { id: Option<String> },
    CleanHistory { ids: Vec<String> },
    RestartFromLink { id: String, url: String, folder: PathBuf },
    ToggleAltSpeed,
    Preferences {
        prefs: Preferences,
    },
    Package {
        id: Option<String>,
        name: String,
        folder: String,
        options: Option<PackageOptions>,
    },
    Dissolve {
        id: String,
    },
    Move {
        ids: Vec<String>,
        package: Option<String>,
    },
    QueueMove {
        ids: Vec<String>,
        op: QueueMove,
    },
    Comment {
        id: String,
        text: String,
    },
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum TransferScope { Http, Torrents, All }

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Op {
    Pause,
    Resume,
    Retry,
    Cancel,
    Reveal,
    Priority(i32),
    Limit(u64),
    Extract,
    CancelExtract,
}
#[tauri::command]
async fn apply(action: Action, app: tauri::AppHandle, host: State<'_, Host>) -> Result<Value, String> {
    let mut slot = host.session.lock().await;
    let s = slot.as_mut().ok_or("Not running")?;
    let d = s.engine.clone();
    let mut settings = s.settings.clone();
    let mut created = None;
    let mut outcome = None;
    match action {
        Action::Preferences { prefs } => {
            prefs.validate()?;
            let server = if prefs.integration && !s.bridge.as_ref().is_some_and(|b| b.is_alive()) {
                Some(bridge::start(&app)?)
            } else { None };
            let old = settings.prefs.tray.clone();
            if old != prefs.tray {
                host.tray.configure(&app, &prefs.tray, false)?;
            }
            settings.prefs = prefs;
            if let Err(e) = s.save(settings) {
                let _ = host.tray.configure(&app, &old, false);
                return Err(e);
            }
            if !s.settings.prefs.integration { s.bridge = None; }
            else if server.is_some() { s.bridge = server; }
            let _ = s.apply_scheduler_tick(LocalClock::now_local()).await;
        }
        Action::Package { id, name, folder, options } => {
            let key = settings.packages.put(id, name, folder)?;
            if let Some(options) = options {
                options.validate()?;
                settings.packages.groups.get_mut(&key).ok_or("Unknown package")?.options = options;
            }
            created = Some(key);
            s.save(settings)?
        }
        Action::Dissolve { id } => {
            settings.packages.dissolve(&id);
            s.save(settings)?
        }
        Action::Move { ids, package } => {
            for id in ids {
                d.info(&id)?;
                settings.packages.assign(id, package.clone())?
            }
            s.save(settings)?
        }
        Action::QueueMove { ids, op } => {
            d.move_queue(&ids, op)?;
        }
        Action::Comment { id, text } => {
            d.info(&id)?;
            let cleaned: String = text
                .chars()
                .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
                .take(1024)
                .collect::<String>()
                .trim()
                .to_string();
            if cleaned.is_empty() {
                settings.comments.remove(&id);
            } else {
                settings.comments.insert(id, cleaned);
            }
            s.save(settings)?
        }
        Action::Add {
            url,
            folder,
            connections,
            priority,
            sha256,
            paused,
            package,
        } => {
            if !folder.is_absolute() || url.len() > 16384 || !(-100..=100).contains(&priority) {
                return Err("Invalid folder, priority or link length".into());
            }
            if package
                .as_ref()
                .is_some_and(|k| !settings.packages.groups.contains_key(k))
            {
                return Err("Unknown package".into());
            }
            let id = d
                .add_request(AddRequest {
                    url,
                    folder,
                    connections: Some(connections),
                    priority,
                    sha256,
                    start_paused: paused,
                })
                .await?;
            if package.is_some() {
                settings.packages.assign(id, package)?;
                s.save(settings)?
            }
        }
        Action::Queue { op, ids, scope } => {
            let scope = scope.unwrap_or(TransferScope::Http);
            if !matches!(scope, TransferScope::Http) && (ids.is_some() || !matches!(op, QueueAction::Start | QueueAction::Pause | QueueAction::Resume | QueueAction::Stop)) {
                return Err("Use a global transfer command.".into());
            }
            let (mut eligible, mut skipped) = if matches!(scope, TransferScope::Torrents) {
                (0, 0)
            } else {
                let manual_gate = ids.is_none() && matches!(op, QueueAction::Start | QueueAction::Pause | QueueAction::Resume | QueueAction::Stop);
                let outcome = d.control_queue(op, ids).await?;
                if manual_gate && s.scheduler_state.applied_pause {
                    s.scheduler_state.applied_pause = false;
                    s.save_scheduler_state();
                }
                outcome
            };
            if !matches!(scope, TransferScope::Http) {
                let result = d.control_live_torrents(op).await;
                if d.torrents_initialized() {
                    host.torrent.notify(app, &d);
                }
                let (changed, untouched) = result.map_err(|e| {
                    if matches!(scope, TransferScope::All) {
                        format!("HTTP action applied. {e}")
                    } else { e }
                })?;
                eligible += changed;
                skipped += untouched;
            }
            outcome = Some((eligible, skipped));
        }
        Action::Stopmark { id } => {
            d.set_stopmark(id)?;
        }
        Action::RestartFromLink { id, url, folder } => {
            if url.len() > 16384 {
                return Err("Link is too long.".into());
            }
            created = Some(d.restart_from_link(&id, url, folder).await?);
        }
        Action::CleanHistory { ids } => {
            use maglev_core::http_dl::driver::desktop::archives::ExtractState;
            let ids: std::collections::HashSet<_> = ids.into_iter().collect();
            let records = s.archives.records();
            if s.archives.history_issue().is_some() || ids.iter().any(|id| {
                records.get(id).is_some_and(|r| r.state != ExtractState::Completed)
            }) {
                return Err("Check extraction history before removing these rows.".into());
            }
            let done: std::collections::HashSet<_> = d.snapshot().jobs.into_iter()
                .filter(|j| j.state == "finished").map(|j| j.id).collect();
            if !ids.is_subset(&done) {
                return Err("Selection changed. Refresh and confirm the completed rows again.".into());
            }
            for id in &ids {
                d.remove_completed(id)?;
                settings.packages.membership.remove(id);
                settings.comments.remove(id);
            }
            s.save(settings)?;
        }
        Action::ToggleAltSpeed => {
            if !settings.prefs.bandwidth.alt_enabled && settings.prefs.bandwidth.alt_http_down_bps == 0 {
                return Err("Set a temporary HTTP speed limit in Settings → Bandwidth first.".into());
            }
            settings.prefs.bandwidth.alt_enabled = !settings.prefs.bandwidth.alt_enabled;
            s.save(settings)?;
        }
        Action::Job { id, op } => match op {
            Op::Pause => {
                d.pause(&id).await?;
            }
            Op::Resume => d.start(&id)?,
            Op::Retry => d.retry(&id)?,
            Op::Priority(n) => {
                if !(-100..=100).contains(&n) {
                    return Err("Invalid priority".into());
                }
                d.set_priority(&id, n)?;
            }
            Op::Limit(bps) => {
                d.set_job_http_limit(&id, bps)?;
            }
            Op::Extract => {
                let j = d.info(&id)?;
                if j.state != "finished" || (j.checked && !j.verified) {
                    return Err("Wait until the download finishes and verifies before extracting.".into());
                }
                let path = j
                    .destination_path
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from(&j.folder).join(&j.name));
                let policy = settings.packages.extraction(&id, &settings.prefs.extraction, true);
                s.archives.start_extract(
                    id,
                    path,
                    &policy,
                    &tokio::runtime::Handle::current(),
                )?;
            }
            Op::CancelExtract => {
                let _ = s.archives.cancel(&id);
            }
            Op::Reveal => {
                let folder = PathBuf::from(d.info(&id)?.folder);
                if !folder.is_dir() {
                    return Err("Directory not found".into());
                }
                tauri_plugin_opener::open_path(folder, None::<&str>).map_err(|e| e.to_string())?;
            }
            Op::Cancel => {
                d.cancel(&id, false).await?;
                let removed_pkg = settings.packages.membership.remove(&id).is_some();
                let removed_note = settings.comments.remove(&id).is_some();
                if removed_pkg || removed_note {
                    s.save(settings)?
                }
            }
        },
    }
    let mut v = s.view();
    v["created"] = json!(created);
    v["outcome"] = json!(outcome);
    Ok(v)
}
#[tauri::command]
async fn digest(id: String, host: State<'_, Host>) -> Result<Option<String>, String> {
    Ok(host
        .session
        .lock()
        .await
        .as_ref()
        .ok_or("Not running")?
        .engine
        .expected_digest(&id))
}
#[tauri::command]
async fn pick(app: tauri::AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .blocking_pick_folder()?
        .into_path()
        .ok()
        .map(|p| p.display().to_string())
}
#[tauri::command]
async fn paste(app: tauri::AppHandle) -> Result<String, String> {
    // Windows clipboard access can be temporarily locked by another process.
    for attempt in 0..3 {
        match app.clipboard().read_text() {
            Ok(text) if !text.trim().is_empty() => return Ok(text),
            Err(_) if cfg!(windows) && attempt < 2 => {
                tokio::time::sleep(std::time::Duration::from_millis(40)).await;
            }
            _ => break,
        }
    }
    Err("Clipboard text unavailable. Copy the link again or use Ctrl+V in the text field.".into())
}

#[tauri::command]
async fn grab_list(host: State<'_, Host>) -> Result<Value, String> {
    let guard = host.session.lock().await;
    let s = guard.as_ref().ok_or("Not running")?;
    let existing = s.engine.existing_urls();
    serde_json::to_value(s.grabber.snapshot(&existing)).map_err(|e| e.to_string())
}

#[tauri::command]
async fn grab_add(
    text: String,
    package: Option<String>,
    folder: PathBuf,
    host: State<'_, Host>,
) -> Result<Value, String> {
    let guard = host.session.lock().await;
    let s = guard.as_ref().ok_or("Not running")?;
    if package
        .as_ref()
        .is_some_and(|k| !s.settings.packages.groups.contains_key(k))
    {
        return Err("Unknown package".into());
    }
    let existing = s.engine.existing_urls();
    let res = s.grabber.add_links(&text, package, folder, &existing)?;
    let snap = s.grabber.snapshot(&existing);
    Ok(json!({ "result": res, "snapshot": snap }))
}

#[tauri::command]
async fn grab_recheck(ids: Vec<String>, host: State<'_, Host>) -> Result<Value, String> {
    let guard = host.session.lock().await;
    let s = guard.as_ref().ok_or("Not running")?;
    let count = s.grabber.recheck(&ids)?;
    let existing = s.engine.existing_urls();
    Ok(json!({ "count": count, "snapshot": s.grabber.snapshot(&existing) }))
}

#[tauri::command]
async fn grab_cancel(ids: Vec<String>, host: State<'_, Host>) -> Result<Value, String> {
    let guard = host.session.lock().await;
    let s = guard.as_ref().ok_or("Not running")?;
    let count = s.grabber.cancel_checks(&ids)?;
    let existing = s.engine.existing_urls();
    Ok(json!({ "count": count, "snapshot": s.grabber.snapshot(&existing) }))
}

#[tauri::command]
async fn grab_update(
    ids: Vec<String>,
    package: Option<String>,
    folder: Option<PathBuf>,
    host: State<'_, Host>,
) -> Result<Value, String> {
    let guard = host.session.lock().await;
    let s = guard.as_ref().ok_or("Not running")?;
    let pkg_update = match package {
        None => None,
        Some(k) if k.is_empty() => Some(None),
        Some(k) => {
            if !s.settings.packages.groups.contains_key(&k) {
                return Err("Unknown package".into());
            }
            Some(Some(k))
        }
    };
    s.grabber.update(&ids, pkg_update, folder)?;
    let existing = s.engine.existing_urls();
    serde_json::to_value(s.grabber.snapshot(&existing)).map_err(|e| e.to_string())
}

#[tauri::command]
async fn grab_remove(ids: Vec<String>, host: State<'_, Host>) -> Result<Value, String> {
    let guard = host.session.lock().await;
    let s = guard.as_ref().ok_or("Not running")?;
    let removed = s.grabber.remove(&ids)?;
    let existing = s.engine.existing_urls();
    Ok(json!({ "removed": removed, "snapshot": s.grabber.snapshot(&existing) }))
}

#[tauri::command]
async fn grab_transfer(
    ids: Vec<String>,
    start_paused: bool,
    connections: Option<u32>,
    host: State<'_, Host>,
) -> Result<Value, String> {
    let mut guard = host.session.lock().await;
    let s = guard.as_mut().ok_or("Not running")?;
    let d = s.engine.clone();
    let grabber = s.grabber.clone();
    let (result, assigns) = grabber.transfer(&ids, &d, start_paused, connections).await?;
    if !assigns.is_empty() {
        let mut settings = s.settings.clone();
        let mut changed = false;
        for (dl_id, pkg) in assigns {
            if let Some(k) = pkg {
                if settings.packages.groups.contains_key(&k) {
                    settings.packages.assign(dl_id, Some(k))?;
                    changed = true;
                }
            }
        }
        if changed {
            s.save(settings)?;
        }
    }
    let existing = d.existing_urls();
    Ok(json!({
        "result": result,
        "snapshot": grabber.snapshot(&existing),
        "view": s.view(),
    }))
}

fn main() {
    #[cfg(target_os = "linux")]
    {
        glib::set_prgname(Some("org.maglev.desktop"));
        glib::set_application_name("Maglev Desktop");
    }
    tauri::Builder::default()
        .plugin(tauri::plugin::Builder::<tauri::Wry>::new("trusted-navigation")
            .on_navigation(|view, url| view.label() == "main" && browser::trusted(url))
            .build())
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::show(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .on_menu_event(tray::menu)
        .on_window_event(|window, event| {
            if window.label() == "main" && window.state::<Host>().tray.intercept(window, event) {
                return;
            }
            if window.label() == "main" && matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                #[cfg(windows)]
                if let Ok(maximized) = window.is_maximized() {
                    window.state::<Host>().maximize_on_exit.store(maximized, Ordering::Release);
                }
                browser::close_if_open(window.app_handle());
            }
        })
        .manage(Host::default())
        .invoke_handler(tauri::generate_handler![
            bridge::integration_status, browser::supported, browser::browse,
            snapshot,
            torrent::torrent,
            apply,
            digest,
            pick,
            paste,
            grab_list,
            grab_add,
            grab_recheck,
            grab_cancel,
            grab_update,
            grab_remove,
            grab_transfer,
        ])
        .build(tauri::generate_context!())
        .expect("Desktop initialization failed")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                let h = app.state::<Host>();
                if !h.closing.swap(true, Ordering::AcqRel) {
                    h.torrent.wake.notify_one();
                    browser::close_if_open(app);
                    api.prevent_exit();
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let h = app.state::<Host>();
                        let mut code = 0;
                        if let Some(s) = h.session.lock().await.take() {
                            #[cfg(windows)]
                            {
                                let maximized = h.maximize_on_exit.load(Ordering::Acquire);
                                if maximized != s.settings.maximized {
                                    let mut settings = s.settings.clone();
                                    settings.maximized = maximized;
                                    if s.engine.save_preferences(&settings).is_err() {
                                        code = 1;
                                    }
                                }
                            }
                            s.grabber.cancel_all();
                            s.archives.shutdown().await;
                            if let Err(e) = s.engine.shutdown().await {
                                eprintln!("Shutdown failed: {e}");
                                code = 1
                            }
                        }
                        #[cfg(all(target_os = "windows", feature = "windows-browser-exp"))]
                        browser::drain_profiles().await;
                        app.exit(code);
                    });
                }
            }
        });
}

fn restored_http_cap(
    state: &SchedulerState,
    config: &SchedulerConfig,
    now: LocalClock,
) -> Option<u64> {
    if !state.applied_http_cap {
        return None;
    }
    let current = scheduler::evaluate(config, now);
    if current.window_key != state.last_window_key {
        return None;
    }
    current.http_down_bps
}

#[test]
fn restart_restores_only_an_owned_same_window_cap() {
    let mut config = SchedulerConfig {
        enabled: true,
        rules: vec![scheduler::ScheduleRule::default()],
    };
    let now = LocalClock {
        date_key: 20270104,
        iso_weekday: 1,
        minute: 1410,
        utc_offset_secs: 0,
        is_dst: false,
    };
    let mut state = SchedulerState::default();
    scheduler::step(&config, &mut state, now);
    assert_eq!(restored_http_cap(&state, &config, now), None);
    state.applied_http_cap = true;
    assert_eq!(restored_http_cap(&state, &config, now), Some(500_000));
    let later = LocalClock { minute: 720, ..now };
    assert_eq!(restored_http_cap(&state, &config, later), None);
    config.enabled = false;
    state.last_window_key = Some(String::new());
    assert!(matches!(
        scheduler::step(&config, &mut state, now),
        ScheduleTransition::Apply { revert_http_cap: true, .. }
    ));
}
