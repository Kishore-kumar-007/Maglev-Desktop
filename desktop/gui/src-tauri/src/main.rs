#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use maglev_core::http_dl::driver::desktop::{
    catalog::Packages, AddRequest, ConcurrencyLimits, Desktop,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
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

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
struct Preferences {
    folder: String,
    theme: String,
    automatic: bool,
    confirm: bool,
    limits: ConcurrencyLimits,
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
            limits: Default::default(),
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
        Desktop::validate_limits(self.limits)
    }
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    prefs: Preferences,
    packages: Packages,
}
struct Session {
    engine: Arc<Desktop>,
    settings: Settings,
    seq: u64,
}
#[derive(Default)]
struct Host {
    session: Mutex<Option<Session>>,
    closing: AtomicBool,
}

impl Session {
    fn view(&mut self) -> Value {
        self.seq += 1;
        let mut snap = self.engine.snapshot();
        for j in &mut snap.jobs {
            j.url_display = tauri::Url::parse(&j.url_display)
                .ok()
                .and_then(|u| u.host_str().map(str::to_owned))
                .unwrap_or_default();
        }
        json!({"seq":self.seq,"jobs":snap.jobs,"stats":snap.stats,"settings":self.settings})
    }
    fn save(&mut self, value: Settings) -> Result<(), String> {
        value.prefs.validate()?;
        self.engine.save_preferences(&value)?;
        if self.settings.prefs.limits != value.prefs.limits {
            self.engine.set_limits(value.prefs.limits)?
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
    engine.set_limits(settings.prefs.limits)?;
    let mut sub = engine.subscribe();
    engine.start_pump()?;
    let s = slot.insert(Session {
        engine,
        settings,
        seq: 0,
    });
    tauri::async_runtime::spawn(async move {
        // Watch coalesces updates. Always read fresh state, including after event overflow.
        let mut previous = sub.snapshot.borrow_and_update().clone();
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
                let h = app.state::<Host>();
                let mut guard = h.session.lock().await;
                let Some(s) = guard.as_mut() else { break };
                let _ = app.emit("desktop-update", s.view());
            }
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
    PauseAll,
    Preferences {
        prefs: Preferences,
    },
    Package {
        id: Option<String>,
        name: String,
        folder: String,
    },
    Dissolve {
        id: String,
    },
    Move {
        ids: Vec<String>,
        package: Option<String>,
    },
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Op {
    Pause,
    Resume,
    Retry,
    Cancel,
    Remove,
    Reveal,
    Priority(i32),
}
#[tauri::command]
async fn apply(action: Action, host: State<'_, Host>) -> Result<Value, String> {
    let mut slot = host.session.lock().await;
    let s = slot.as_mut().ok_or("Not running")?;
    let d = s.engine.clone();
    let mut settings = s.settings.clone();
    let mut created = None;
    match action {
        Action::Preferences { prefs } => {
            settings.prefs = prefs;
            s.save(settings)?
        }
        Action::Package { id, name, folder } => {
            created = Some(settings.packages.put(id, name, folder)?);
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
        Action::PauseAll => {
            d.pause_all().await?;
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
            Op::Reveal => {
                let folder = PathBuf::from(d.info(&id)?.folder);
                if !folder.is_dir() {
                    return Err("Directory not found".into());
                }
                tauri_plugin_opener::open_path(folder, None::<&str>).map_err(|e| e.to_string())?;
            }
            Op::Cancel | Op::Remove => {
                if matches!(op, Op::Remove) {
                    d.remove_completed(&id)?
                } else {
                    d.cancel(&id, false).await?
                }
                if settings.packages.membership.remove(&id).is_some() {
                    s.save(settings)?
                }
            }
        },
    }
    let mut v = s.view();
    v["created"] = json!(created);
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
fn paste(app: tauri::AppHandle) -> Result<String, String> {
    app.clipboard()
        .read_text()
        .map_err(|_| "Clipboard has no text".into())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(Host::default())
        .invoke_handler(tauri::generate_handler![
            snapshot, apply, digest, pick, paste
        ])
        .build(tauri::generate_context!())
        .expect("Desktop initialization failed")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                let h = app.state::<Host>();
                if !h.closing.swap(true, Ordering::AcqRel) {
                    api.prevent_exit();
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let h = app.state::<Host>();
                        let mut code = 0;
                        if let Some(s) = h.session.lock().await.take() {
                            if let Err(e) = s.engine.shutdown().await {
                                eprintln!("Shutdown failed: {e}");
                                code = 1
                            }
                        }
                        app.exit(code);
                    });
                }
            }
        });
}
