//! Only the session holding owner.lock creates this server.
use super::*;
pub struct Server(tokio::task::JoinHandle<()>);
impl Server {
    pub fn is_alive(&self) -> bool {
        !self.0.is_finished()
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[tauri::command]
pub async fn integration_status(host: State<'_, Host>) -> Result<String, String> {
    if !cfg!(any(target_os = "linux", windows)) {
        return Ok("Unsupported platform".into());
    }
    let slot = host.session.lock().await;
    Ok(match slot.as_ref() {
        Some(s) if !s.settings.prefs.integration => "Disabled",
        Some(s) if s.bridge.as_ref().is_some_and(Server::is_alive) => {
            "Listening · verify host registration in the extension popup"
        }
        _ => "Unavailable · check for another running instance",
    }
    .into())
}
#[cfg(not(any(target_os = "linux", windows)))]
pub fn start(_: &tauri::AppHandle) -> Result<Server, String> {
    Err("Unsupported platform".into())
}

#[cfg(any(target_os = "linux", windows, test))]
fn replay_lookup(
    recent: &std::collections::VecDeque<(maglev_native::Request, Value)>,
    req: &maglev_native::Request,
) -> Option<Value> {
    recent
        .iter()
        .find(|(r, _)| r.id == req.id)
        .map(|(orig, ans)| {
            if orig == req {
                ans.clone()
            } else {
                maglev_native::reply(&req.id, "conflict")
            }
        })
}

#[cfg(any(target_os = "linux", windows, test))]
fn cache_response(
    recent: &mut std::collections::VecDeque<(maglev_native::Request, Value)>,
    req: maglev_native::Request,
    result: &Value,
) {
    if matches!(req.op.as_str(), "stage" | "magnet")
        && matches!(result["status"].as_str(), Some("ok" | "review_requested"))
    {
        if recent.len() == 16 {
            recent.pop_front();
        }
        recent.push_back((req, result.clone()));
    }
}

#[cfg(any(target_os = "linux", windows))]
pub fn start(app: &tauri::AppHandle) -> Result<Server, String> {
    use maglev_native::{parse, Request, MAX};
    use std::{collections::VecDeque, time::Duration};
    #[cfg(target_os = "linux")]
    use std::{io::ErrorKind, os::unix::net::UnixListener};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    #[cfg(target_os = "linux")]
    let bind = || -> std::io::Result<_> {
        let l = UnixListener::bind_addr(&maglev_native::linux::address()?)?;
        l.set_nonblocking(true)?;
        tokio::net::UnixListener::from_std(l)
    };
    #[cfg(windows)]
    let mut next =
        maglev_native::pipe::listen(true).map_err(|_| "Cannot open private Maglev pipe")?;
    #[cfg(target_os = "linux")]
    let listener = bind()
        .map_err(|_| "Cannot start browser integration. Check for another Maglev session.")?;
    let app = app.clone();
    #[cfg(target_os = "linux")]
    let uid = maglev_native::linux::uid();
    Ok(Server(tokio::spawn(async move {
        // Serial service bounds concurrency. Retain at most 16 requests (2 MiB of input).
        let mut recent: VecDeque<(Request, Value)> = VecDeque::new();
        loop {
            #[cfg(windows)]
            let mut socket = {
                let connected = next.connect().await;
                let Ok(replacement) = maglev_native::pipe::listen(false) else {
                    break;
                };
                let current = std::mem::replace(&mut next, replacement);
                if connected.is_err() {
                    continue;
                }
                current
            };
            #[cfg(target_os = "linux")]
            let (mut socket, _) = match listener.accept().await {
                Ok(conn) => conn,
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::WouldBlock
                            | ErrorKind::Interrupted
                            | ErrorKind::ConnectionAborted
                            | ErrorKind::ConnectionReset
                    ) =>
                {
                    continue;
                }
                Err(e) => {
                    eprintln!("bridge accept failed: {e}");
                    break;
                }
            };
            #[cfg(target_os = "linux")]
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
                        if let Some(cached) = replay_lookup(&recent, &req) {
                            cached
                        } else {
                            let result = deliver(&app, &req).await;
                            cache_response(&mut recent, req, &result);
                            result
                        }
                    }
                };
                let out = response.to_string();
                if out.is_empty() || out.len() > MAX {
                    return Ok::<_, std::io::Error>(());
                }
                socket.write_all(&(out.len() as u32).to_ne_bytes()).await?;
                socket.write_all(out.as_bytes()).await
            };
            let _ = tokio::time::timeout(Duration::from_secs(3), exchange).await;
        }
    })))
}

#[cfg(any(target_os = "linux", windows))]
async fn deliver(app: &tauri::AppHandle, r: &maglev_native::Request) -> Value {
    use maglev_native::reply;
    let h = app.state::<Host>();
    let slot = h.session.lock().await;
    if h.closing.load(Ordering::Acquire) {
        return reply(&r.id, "disconnected");
    }
    let Some(s) = slot.as_ref() else {
        return reply(&r.id, "starting");
    };
    if !s.settings.prefs.integration {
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

#[cfg(test)]
mod tests {
    use super::*;
    use maglev_native::{reply, Request};
    use std::collections::VecDeque;

    fn req(id: &str, op: &str, link: &str) -> Request {
        Request {
            v: 1,
            id: id.into(),
            op: op.into(),
            links: vec![link.into()],
        }
    }

    #[test]
    fn magnet_replay_and_conflict() {
        let m1 = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567";
        let m2 = "magnet:?xt=urn:btih:fedcba9876543210fedcba9876543210fedcba98";
        let mut recent = VecDeque::new();
        let r1 = req("mag-1", "magnet", m1);
        assert!(replay_lookup(&recent, &r1).is_none());

        let ans1 = reply("mag-1", "review_requested");
        cache_response(&mut recent, r1.clone(), &ans1);
        assert_eq!(replay_lookup(&recent, &r1), Some(ans1));

        let r2 = req("mag-1", "magnet", m2);
        assert_eq!(
            replay_lookup(&recent, &r2),
            Some(reply("mag-1", "conflict"))
        );

        let bad = req("mag-2", "magnet", m1);
        cache_response(&mut recent, bad.clone(), &reply("mag-2", "invalid"));
        assert!(replay_lookup(&recent, &bad).is_none());
    }

    #[test]
    fn stage_replay_and_eviction() {
        let mut recent = VecDeque::new();
        let first = req("s-0", "stage", "https://example.test/0.zip");
        let ok = reply("s-0", "ok");
        cache_response(&mut recent, first.clone(), &ok);
        assert_eq!(replay_lookup(&recent, &first), Some(ok));
        assert_eq!(
            replay_lookup(&recent, &req("s-0", "stage", "https://example.test/1.zip")),
            Some(reply("s-0", "conflict"))
        );
        for i in 1..=16 {
            let r = req(
                &format!("s-{i}"),
                "stage",
                &format!("https://example.test/{i}.zip"),
            );
            cache_response(&mut recent, r, &reply(&format!("s-{i}"), "ok"));
        }
        assert_eq!(recent.len(), 16);
        assert!(replay_lookup(&recent, &first).is_none());
    }
}
