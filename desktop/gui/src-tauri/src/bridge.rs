//! Only the session holding owner.lock creates this server.
use super::*;
pub struct Server(tokio::task::JoinHandle<()>);
impl Drop for Server {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[tauri::command]
pub async fn integration_status(host: State<'_, Host>) -> Result<String, String> {
    if !cfg!(target_os = "linux") {
        return Ok("Unsupported platform".into());
    }
    let slot = host.session.lock().await;
    Ok(match slot.as_ref() {
        Some(s) if !s.settings.prefs.integration => "Disabled",
        Some(s) if s.bridge.as_ref().is_some_and(|b| !b.0.is_finished()) => {
            "Listening · verify host registration in the extension popup"
        }
        _ => "Unavailable · check for another running instance",
    }
    .into())
}
#[cfg(not(target_os = "linux"))]
pub fn start(_: &tauri::AppHandle) -> Result<Server, String> {
    Err("Unsupported platform".into())
}

#[cfg(target_os = "linux")]
pub fn start(app: &tauri::AppHandle) -> Result<Server, String> {
    use maglev_native::{linux::address, parse, reply, Request, MAX};
    use std::{collections::VecDeque, os::unix::net::UnixListener, time::Duration};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let bind = || -> std::io::Result<_> {
        let l = UnixListener::bind_addr(&address()?)?;
        l.set_nonblocking(true)?;
        tokio::net::UnixListener::from_std(l)
    };
    let listener = bind()
        .map_err(|_| "Cannot start browser integration. Check for another Maglev session.")?;
    let app = app.clone();
    let uid = maglev_native::linux::uid();
    Ok(Server(tokio::spawn(async move {
        // Serial service bounds concurrency. Retain at most 16 requests (2 MiB of input).
        let mut recent: VecDeque<(Request, Value)> = VecDeque::new();
        while let Ok((mut socket, _)) = listener.accept().await {
            if !socket.peer_cred().is_ok_and(|peer| peer.uid() == uid) {
                continue;
            }
            let exchange = async {
                let mut header = [0; 4];
                socket.read_exact(&mut header).await?;
                let n = u32::from_ne_bytes(header) as usize;
                if n == 0 || n > MAX {
                    return Ok::<_, std::io::Error>(());
                }
                let mut buf = vec![0; n];
                socket.read_exact(&mut buf).await?;
                let response = match parse(&buf) {
                    Err(e) => e,
                    Ok(req) => {
                        if let Some((original, ans)) = recent.iter().find(|(r, _)| r.id == req.id) {
                            if original == &req {
                                ans.clone()
                            } else {
                                reply(&req.id, "conflict")
                            }
                        } else {
                            let result = deliver(&app, &req).await;
                            if matches!(req.op.as_str(), "stage" | "magnet")
                                && result["status"] == "ok"
                            {
                                if recent.len() == 16 {
                                    recent.pop_front();
                                }
                                recent.push_back((req, result.clone()));
                            }
                            result
                        }
                    }
                };
                let out = response.to_string();
                socket.write_all(&(out.len() as u32).to_ne_bytes()).await?;
                socket.write_all(out.as_bytes()).await
            };
            let _ = tokio::time::timeout(Duration::from_secs(3), exchange).await;
        }
    })))
}

#[cfg(target_os = "linux")]
async fn deliver(app: &tauri::AppHandle, r: &maglev_native::Request) -> Value {
    use maglev_native::reply;
    let h = app.state::<Host>();
    let slot = h.session.lock().await;
    let Some(s) = slot.as_ref() else {
        return reply(&r.id, "starting");
    };
    if h.closing.load(Ordering::Acquire) || !s.settings.prefs.integration {
        return reply(&r.id, "disabled");
    }
    let mut ans = reply(&r.id, "ok");
    match r.op.as_str() {
        "status" => {
            let stats = s.engine.snapshot().stats;
            ans["version"] = json!(env!("CARGO_PKG_VERSION"));
            ans["active"] = json!(stats.active_jobs);
            ans["queued"] = json!(stats.queued_jobs);
            ans["bps"] = json!(stats.total_down_bps);
            return ans;
        }
        "stage" => {
            let existing = s.engine.existing_urls();
            let Ok(result) = s.grabber.stage_unchecked(
                &r.links,
                s.settings.prefs.folder.clone().into(),
                &existing,
            ) else {
                return reply(&r.id, "stage_failed");
            };
            let duplicates = result.duplicate_history + result.duplicate_staging;
            ans["added"] = json!(result.added_ids.len());
            ans["duplicates"] = json!(duplicates);
            ans["rejected"] = json!(r.links.len() - result.added_ids.len() - duplicates);
        }
        "magnet" => {
            if Desktop::magnet_hash(&r.links[0]).is_err()
                || app
                    .emit_to("main", "browser-candidate", &r.links[0])
                    .is_err()
            {
                return reply(&r.id, "invalid");
            }
            ans["status"] = json!("review_requested");
        }
        "open" | "focus" => {}
        _ => return reply(&r.id, "invalid"),
    }
    drop(slot);
    tray::show(app);
    if matches!(r.op.as_str(), "stage" | "open") {
        let _ = app.emit_to("main", "tray-action", "md.grab");
    }
    ans
}
