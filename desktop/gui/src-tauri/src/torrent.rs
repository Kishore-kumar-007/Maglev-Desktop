use super::*;
use maglev_core::http_dl::driver::desktop::torrents::Preview;
use std::io::Read;

#[derive(Default)]
pub(super) struct Bridge {
    preview: Mutex<Option<(u64, Preview)>>,
    sequence: Mutex<u64>,
    running: AtomicBool,
    pub(super) wake: tokio::sync::Notify,
}
impl Bridge {
    async fn view(&self, d: &Desktop) -> Value {
        let mut seq = self.sequence.lock().await;
        *seq += 1;
        let loaded = d.torrents_initialized();
        // A removed final record leaves an empty JSON database. Keep the
        // explicit restore action for unreadable databases to surface errors.
        let saved = !loaded && {
            let path = d.state_dir().join("torrents/session.json");
            path.exists()
                && std::fs::read(&path)
                    .ok()
                    .and_then(|data| serde_json::from_slice::<Value>(&data).ok())
                    .is_none_or(|v| v["torrents"].as_object().is_none_or(|m| !m.is_empty()))
        };
        json!({"seq":*seq,"rows":d.torrent_rows(),"loaded":loaded,"saved":saved})
    }
    pub(super) fn notify(&self, app: tauri::AppHandle, d: &Arc<Desktop>) {
        self.wake.notify_one();
        if self.running.swap(true, Ordering::AcqRel) {
            return;
        }
        let engine = Arc::downgrade(d);
        tauri::async_runtime::spawn(async move {
            let host = app.state::<Host>();
            let bridge = &host.torrent;
            let mut last_saved = std::time::Instant::now() - std::time::Duration::from_secs(10);
            let mut last_sig = String::new();
            loop {
                let Some(d) = engine.upgrade() else { break };
                if host.closing.load(Ordering::Acquire) {
                    break;
                }
                let view = bridge.view(&d).await;
                let rows = view["rows"].as_array().unwrap();
                let active = rows
                    .iter()
                    .any(|r| r["live"] == true || r["state"] == "Checking");
                for row in rows {
                    if row["state"] == "Completed" && row["live"] == true {
                        let _ = d.pause_torrent(row["id"].as_u64().unwrap() as usize).await;
                    }
                }
                if view["loaded"] == true {
                    let sig = rows
                        .iter()
                        .map(|r| {
                            format!(
                                "{}:{}:{};",
                                r["hash"].as_str().unwrap_or(""),
                                r["state"].as_str().unwrap_or(""),
                                r["done"].as_u64().unwrap_or(0)
                            )
                        })
                        .collect::<String>();
                    if sig != last_sig && (!active || last_saved.elapsed() >= std::time::Duration::from_secs(2)) {
                        d.save_torrent_history();
                        last_saved = std::time::Instant::now();
                        last_sig = sig;
                    }
                }
                let _ = app.emit_to("main", "torrent-update", view);
                drop(d);
                if active {
                    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                } else {
                    bridge.wake.notified().await
                }
            }
        });
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum Request {
    View,
    Restore,
    Policy,
    Configure {
        policy: maglev_core::http_dl::driver::desktop::torrents::Policy,
    },
    Recheck {
        id: usize,
    },
    Reannounce {
        id: usize,
    },
    TrackerAdd {
        id: usize,
        url: String,
    },
    TrackerRemove {
        id: usize,
        host: String,
    },
    File,
    Magnet {
        uri: String,
    },
    Resolve {
        uri: String,
    },
    Cancel {
        hash: String,
    },
    Discard,
    Free {
        parent: PathBuf,
    },
    Stage {
        token: u64,
        parent: PathBuf,
        folder: String,
        indices: Vec<u32>,
    },
    Start {
        id: usize,
    },
    Pause {
        id: usize,
    },
    Remove {
        id: usize,
    },
    Folder {
        id: usize,
    },
    Details {
        id: usize,
    },
    Copy {
        id: usize,
    },
}

fn read_local(path: PathBuf) -> Result<Preview, String> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("torrent"))
        || !path.symlink_metadata().is_ok_and(|m| m.is_file())
    {
        return Err("Choose a regular .torrent file".into());
    }
    let mut bytes = vec![];
    std::fs::File::open(path)
        .and_then(|f| f.take(16 * 1024 * 1024 + 1).read_to_end(&mut bytes))
        .map_err(|_| "Cannot read torrent file")?;
    Preview::parse(bytes)
}

#[tauri::command]
pub(super) async fn torrent(
    request: Request,
    app: tauri::AppHandle,
    host: State<'_, Host>,
) -> Result<Value, String> {
    let d = host
        .session
        .lock()
        .await
        .as_ref()
        .ok_or("Not running")?
        .engine
        .clone();
    let b = &host.torrent;
    use Request::*;
    match request {
        View => return Ok(b.view(&d).await),
        Restore => d.initialize_torrents().await?,
        Policy => return Ok(json!(d.torrent_policy())),
        Configure { policy } => d.configure_torrents(policy).await?,
        Recheck { id } => d.recheck_torrent(id).await?,
        Reannounce { id } => d.reannounce_torrent(id).await?,
        TrackerAdd { id, url } => {
            let hosts = d.update_torrent_trackers(id, Some(url), None).await?;
            b.notify(app, &d);
            return Ok(json!(hosts));
        }
        TrackerRemove { id, host } => {
            let hosts = d.update_torrent_trackers(id, None, Some(host)).await?;
            b.notify(app, &d);
            return Ok(json!(hosts));
        }
        Magnet { uri } => return Ok(json!(Desktop::magnet_hash(&uri)?)),
        Cancel { hash } => d.cancel_resolution(&hash),
        Discard => {
            b.preview.lock().await.take();
        }
        File | Resolve { .. } => {
            let preview = if let Resolve { uri } = request {
                let result = d.resolve_magnet(uri).await;
                // Resolution can restore paused jobs even if the magnet
                // turns out to be a duplicate or resolution is cancelled.
                b.notify(app.clone(), &d);
                result?
            } else {
                let Some(path) = app
                    .dialog()
                    .file()
                    .add_filter("BitTorrent", &["torrent"])
                    .blocking_pick_file()
                else {
                    return Ok(Value::Null);
                };
                let path = path.into_path().map_err(|_| "Select a local torrent")?;
                tokio::task::spawn_blocking(move || read_local(path))
                    .await
                    .map_err(|_| "Metadata inspection interrupted")??
            };
            let mut seq = b.sequence.lock().await;
            *seq += 1;
            let value = json!({"token":*seq,"meta":preview.metadata()});
            *b.preview.lock().await = Some((*seq, preview));
            return Ok(value);
        }
        Free { parent } => return Ok(json!(d.torrent_free(&parent))),
        Stage {
            token,
            parent,
            folder,
            indices,
        } => {
            let preview = b
                .preview
                .lock()
                .await
                .as_ref()
                .filter(|(k, _)| *k == token)
                .ok_or("Preview expired. Inspect again.")?
                .1
                .clone();
            let result = d.stage_torrent(&preview, &parent, &folder, indices).await;
            b.notify(app, &d);
            let id = result?;
            let mut current = b.preview.lock().await;
            if current.as_ref().is_some_and(|(key, _)| *key == token) {
                current.take();
            }
            return Ok(json!(id));
        }
        Details { id } => return d.torrent_details(id),
        Folder { id } => tauri_plugin_opener::open_path(d.torrent_folder(id)?, None::<&str>)
            .map_err(|_| "Cannot open destination")?,
        Copy { id } => {
            let hash = d
                .torrent_rows()
                .into_iter()
                .find(|r| r["id"] == id)
                .ok_or("Unknown torrent")?;
            app.clipboard()
                .write_text(format!(
                    "magnet:?xt=urn:btih:{}",
                    hash["hash"].as_str().unwrap()
                ))
                .map_err(|_| "Cannot write clipboard")?
        }
        Start { id } => d.start_torrent(id).await?,
        Pause { id } => d.pause_torrent(id).await?,
        Remove { id } => d.remove_torrent(id).await?,
    }
    b.notify(app, &d);
    Ok(Value::Null)
}
