//! Opt-in native tray. Never hide on unsupported desktops or failed creation.
use super::*;
use tauri::menu::{MenuBuilder, MenuItem};
use tauri::tray::TrayIconBuilder;

const ID: &str = "maglev-transfer";
#[derive(Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Options {
    enabled: bool,
    minimize: bool,
    close: bool,
    start_hidden: bool,
}

#[derive(Default)]
pub struct Tray {
    close: AtomicBool,
    minimize: AtomicBool,
    quit: AtomicBool,
    #[cfg(target_os = "linux")]
    watching: AtomicBool,
    stats: std::sync::Mutex<Option<MenuItem<tauri::Wry>>>,
}

#[cfg(target_os = "linux")]
fn available() -> bool {
    use glib::variant::ToVariant;
    use gtk::gio;
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) else {
        return false;
    };
    bus.call_sync(
        Some("org.kde.StatusNotifierWatcher"),
        "/StatusNotifierWatcher",
        "org.freedesktop.DBus.Properties",
        "Get",
        Some(
            &(
                "org.kde.StatusNotifierWatcher",
                "IsStatusNotifierHostRegistered",
            )
                .to_variant(),
        ),
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        500,
        None::<&gio::Cancellable>,
    )
    .ok()
    .and_then(|v| v.get::<(glib::Variant,)>())
    .and_then(|r| r.0.get::<bool>())
    .unwrap_or(false)
}

#[cfg(not(target_os = "linux"))]
fn available() -> bool {
    cfg!(windows)
}

pub fn show(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn create(app: &tauri::AppHandle) -> tauri::Result<MenuItem<tauri::Wry>> {
    let stats = MenuItem::with_id(app, "md.stats", "HTTP · idle", false, None::<&str>)?;
    let menu = MenuBuilder::new(app)
        .text("md.show", "Show Maglev Desktop")
        .item(&stats)
        .separator()
        .text("md.start", "Start all HTTP downloads")
        .text("md.pause", "Pause all HTTP downloads")
        .text("md.resume", "Resume all HTTP downloads")
        .text("md.stop", "Stop all HTTP downloads")
        .text("md.limit", "Toggle alternate HTTP limit")
        .separator()
        .text("md.add", "Add links…")
        .text("md.folder", "Open download directory")
        .text("md.settings", "Settings")
        .separator()
        .text("md.quit", "Quit Maglev Desktop")
        .build()?;
    let mut builder = TrayIconBuilder::with_id(ID)
        .menu(&menu)
        .tooltip("Maglev Desktop");
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(stats)
}

impl Tray {
    pub fn configure(
        &self,
        app: &tauri::AppHandle,
        opts: &Options,
        startup: bool,
    ) -> Result<(), String> {
        if opts.enabled && app.tray_by_id(ID).is_none() {
            if !available() || app.default_window_icon().is_none() {
                return Err("System tray unavailable. Check the desktop status notifier.".into());
            }
            let item = create(app).map_err(|_| "Could not create the system tray icon")?;
            *self.stats.lock().unwrap() = Some(item);
            #[cfg(target_os = "linux")]
            if !self.watching.swap(true, Ordering::AcqRel) {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    use gtk::gio;
                    // One watcher for the application lifetime, even when toggled.
                    let _watch = gio::bus_watch_name(
                        gio::BusType::Session,
                        "org.kde.StatusNotifierWatcher",
                        gio::BusNameWatcherFlags::NONE,
                        |_, _, _| {},
                        move |_, _| {
                            if handle.tray_by_id(ID).is_some()
                                && !handle.state::<Host>().closing.load(Ordering::Acquire)
                            {
                                show(&handle);
                            }
                        },
                    );
                });
            }
        }
        self.close
            .store(opts.enabled && opts.close, Ordering::Release);
        self.minimize
            .store(opts.enabled && opts.minimize, Ordering::Release);
        if !opts.enabled {
            self.stats.lock().unwrap().take();
            app.remove_tray_by_id(ID);
        } else if startup && opts.start_hidden && app.tray_by_id(ID).is_some() && available() {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.hide();
            }
        }
        Ok(())
    }

    pub fn update(&self, active: usize, bps: u64) {
        let item = self.stats.lock().unwrap().clone();
        if let Some(item) = item {
            let text = if active == 0 && bps == 0 {
                "HTTP · idle".to_string()
            } else if bps >= 1_000_000 {
                format!(
                    "HTTP · {active} active · {:.1} MB/s",
                    bps as f64 / 1_000_000.0
                )
            } else {
                format!("HTTP · {active} active · {:.1} kB/s", bps as f64 / 1_000.0)
            };
            let _ = item.set_text(text);
        }
    }

    pub fn intercept(&self, window: &tauri::Window, event: &tauri::WindowEvent) -> bool {
        if self.quit.load(Ordering::Acquire) {
            return false;
        }
        let hide = match event {
            tauri::WindowEvent::CloseRequested { .. } => self.close.load(Ordering::Acquire),
            tauri::WindowEvent::Resized(_) => {
                self.minimize.load(Ordering::Acquire) && window.is_minimized().unwrap_or(false)
            }
            _ => false,
        };
        if hide
            && window.app_handle().tray_by_id(ID).is_some()
            && available()
            && window.hide().is_ok()
        {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
            }
            browser::close_if_open(window.app_handle());
            return true;
        }
        false
    }
}

pub fn menu(app: &tauri::AppHandle, event: tauri::menu::MenuEvent) {
    let id = event.id().as_ref();
    if !id.starts_with("md.") || app.state::<Host>().closing.load(Ordering::Acquire) {
        return;
    }
    let op = match id {
        "md.quit" => {
            if let Some(w) = app.get_webview_window("main") {
                app.state::<Host>().tray.quit.store(true, Ordering::Release);
                if w.close().is_err() {
                    app.state::<Host>()
                        .tray
                        .quit
                        .store(false, Ordering::Release);
                    show(app);
                }
            }
            return;
        }
        "md.show" | "md.settings" | "md.add" => {
            show(app);
            let _ = app.emit_to("main", "tray-action", id);
            return;
        }
        "md.start" => Some(QueueAction::Start),
        "md.pause" => Some(QueueAction::Pause),
        "md.resume" => Some(QueueAction::Resume),
        "md.stop" => Some(QueueAction::Stop),
        "md.folder" | "md.limit" => None,
        _ => return,
    };
    let folder = id == "md.folder";
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let h = app.state::<Host>();
        if let Some(op) = op {
            let action = Action::Queue {
                op,
                ids: None,
                scope: Some(TransferScope::Http),
            };
            match apply(action, app.clone(), h).await {
                Ok(v) => {
                    let _ = app.emit_to("main", "desktop-update", v);
                }
                Err(e) => {
                    show(&app);
                    let _ = app.emit_to("main", "tray-error", e);
                }
            }
            return;
        }
        let mut slot = h.session.lock().await;
        let Some(s) = slot.as_mut() else { return };
        let mut settings = s.settings.clone();
        let bw = &mut settings.prefs.bandwidth;
        if folder {
            let dir = &settings.prefs.folder;
            if !Path::new(dir).is_dir()
                || tauri_plugin_opener::open_path(dir, None::<&str>).is_err()
            {
                show(&app);
                let _ = app.emit_to("main", "tray-error", "Download directory unavailable");
            }
        } else if bw.alt_http_down_bps == 0 {
            show(&app);
            let _ = app.emit_to("main", "tray-action", "md.settings");
            let _ = app.emit_to(
                "main",
                "tray-error",
                "Choose an alternate speed limit first",
            );
        } else {
            bw.alt_enabled = !bw.alt_enabled;
            if let Err(e) = s.save(settings) {
                show(&app);
                let _ = app.emit_to("main", "tray-error", e);
            }
            let _ = app.emit_to("main", "desktop-update", s.view());
        }
    });
}
