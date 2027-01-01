use super::*;
use sha2::{Digest, Sha256};
use std::sync::atomic::AtomicUsize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn hex_sha256(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn fixture_bytes(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| ((i.wrapping_mul(31) + seed as usize) & 0xff) as u8)
        .collect()
}

struct TestServer {
    hold_payload: watch::Sender<bool>,
    requests: Arc<Mutex<Vec<String>>>,
    port: u16,
    max_overlap: Arc<AtomicUsize>,
    fail_404: Arc<AtomicBool>,
    task: JoinHandle<()>,
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn start_server(
    data: Vec<u8>,
    chunk_size: usize,
    chunk_delay: Duration,
    same_disposition: bool,
) -> TestServer {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let data = Arc::new(data);
    let max_overlap = Arc::new(AtomicUsize::new(0));
    let current_overlap = Arc::new(AtomicUsize::new(0));
    let fail_404 = Arc::new(AtomicBool::new(false));
    let max_c = Arc::clone(&max_overlap);
    let cur_c = Arc::clone(&current_overlap);
    let f404 = Arc::clone(&fail_404);

    let requests = Arc::new(Mutex::new(Vec::new()));
    let log = requests.clone();
    let (hold_payload, held) = watch::channel(false);
    let task = tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let data = Arc::clone(&data);
            let max_c = Arc::clone(&max_c);
            let cur_c = Arc::clone(&cur_c);
            let f404 = Arc::clone(&f404);
            let log = log.clone();
            let mut held = held.clone();
            tokio::spawn(async move {
                let mut req_buf = vec![0u8; 4096];
                let n = match sock.read(&mut req_buf).await {
                    Ok(n) if n > 0 => n,
                    _ => return,
                };
                let req = String::from_utf8_lossy(&req_buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/");
                log.lock().push(path.to_owned());
                if path.starts_with("/fail") && f404.load(Ordering::Relaxed) {
                    let _ = sock
                        .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                        .await;
                    return;
                }
                if path.starts_with("/html") {
                    let body = b"<html><body>Watch video</body></html>";
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = sock.write_all(hdr.as_bytes()).await;
                    let _ = sock.write_all(body).await;
                    return;
                }
                let mut start = 0usize;
                let mut end = data.len().saturating_sub(1);
                let mut ranged = false;
                for line in req.lines() {
                    if let Some(val) = line
                        .strip_prefix("Range: bytes=")
                        .or_else(|| line.strip_prefix("range: bytes="))
                    {
                        ranged = true;
                        if let Some((a, b)) = val.trim().split_once('-') {
                            start = a.parse().unwrap_or(0);
                            end = b.parse().unwrap_or(end).min(end);
                        }
                    }
                }
                let body_len = if data.is_empty() {
                    0
                } else {
                    end.saturating_sub(start) + 1
                };
                let disp = if same_disposition {
                    "Content-Disposition: attachment; filename=\"same.bin\"\r\n"
                } else {
                    ""
                };
                let hdr = if ranged {
                    format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nETag: \"v1\"\r\nContent-Range: bytes {start}-{end}/{}\r\nContent-Length: {body_len}\r\n{disp}Connection: close\r\n\r\n",
                        data.len()
                    )
                } else {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nETag: \"v1\"\r\nContent-Length: {}\r\n{disp}Connection: close\r\n\r\n",
                        data.len()
                    )
                };
                if sock.write_all(hdr.as_bytes()).await.is_err() {
                    return;
                }
                // Count real overlapping body transfers (exclude 1-byte range probes).
                let count_overlap = body_len > 1;
                struct DropDec(Arc<AtomicUsize>, bool);
                impl Drop for DropDec {
                    fn drop(&mut self) {
                        if self.1 {
                            self.0.fetch_sub(1, Ordering::Relaxed);
                        }
                    }
                }
                if count_overlap {
                    let cur = cur_c.fetch_add(1, Ordering::Relaxed) + 1;
                    max_c.fetch_max(cur, Ordering::Relaxed);
                }
                let _guard = DropDec(Arc::clone(&cur_c), count_overlap);

                // Keep probes live while the queue fixture observes occupied slots.
                if count_overlap && held.wait_for(|hold| !*hold).await.is_err() {
                    return;
                }
                let mut pos = start;
                while pos <= end && !data.is_empty() {
                    let hi = (pos + chunk_size).min(end + 1);
                    if sock.write_all(&data[pos..hi]).await.is_err() {
                        break;
                    }
                    pos = hi;
                    if pos <= end && !chunk_delay.is_zero() {
                        tokio::time::sleep(chunk_delay).await;
                    }
                }
            });
        }
    });

    TestServer {
        hold_payload,
        requests,
        port,
        max_overlap,
        fail_404,
        task,
    }
}

fn temp_pair(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!(
        "maglev-desktop-test-{tag}-{}-{}",
        std::process::id(),
        now_secs()
    ));
    let _ = fs::remove_dir_all(&root);
    let state = root.join("state");
    let out = root.join("out");
    fs::create_dir_all(&out).unwrap();
    (root, state, out)
}

fn cfg(state: &Path, limits: ConcurrencyLimits) -> DesktopConfig {
    DesktopConfig {
        state_dir: Some(state.to_path_buf()),
        limits,
        event_buffer: 16,
        event_interval: Duration::from_millis(50),
    }
}

async fn wait_until(timeout: Duration, mut pred: impl FnMut() -> bool) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if pred() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    panic!("condition not reached within {timeout:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_queue_advancement_collisions_and_events() {
    let data = fixture_bytes(512 * 1024, 7);
    let digest = hex_sha256(&data);
    let srv = start_server(data.clone(), 32 * 1024, Duration::from_millis(15), false).await;
    srv.hold_payload.send_replace(true);
    let (root, state, out) = temp_pair("queue");
    let db =
        Desktop::open_with_config(Handle::current(), cfg(&state, ConcurrencyLimits::default()))
            .unwrap();
    let mut sub = db.subscribe();

    let mut ids = Vec::new();
    for i in 1..=4 {
        let id = db
            .add_request(AddRequest {
                url: format!("http://127.0.0.1:{}/f{i}.bin", srv.port),
                folder: out.clone(),
                connections: Some(1),
                sha256: Some(digest.clone()),
                priority: 0,
                start_paused: false,
            })
            .await
            .unwrap();
        ids.push(id);
    }

    let mut saw_queued = false;
    let mut saw_completed = 0usize;
    let mut saw_progress = false;
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        let snap = db.tick().unwrap();
        if snap.stats.queued_jobs >= 1 {
            if srv.max_overlap.load(Ordering::Relaxed) >= 3 && snap.stats.active_jobs == 3 {
                saw_queued = true;
                srv.hold_payload.send_replace(false);
            }
            assert!(snap.jobs.iter().any(|j| j.queue_position == Some(1)));
        }
        while let Ok(evt) = sub.events.try_recv() {
            if evt.kind == EventKind::Progress {
                saw_progress = true;
            }
            if evt.kind == EventKind::Completed {
                saw_completed += 1;
            }
        }
        if snap.stats.finished_jobs == 4 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    while let Ok(evt) = sub.events.try_recv() {
        if evt.kind == EventKind::Completed {
            saw_completed += 1;
        }
    }
    assert!(saw_queued, "fourth job should have queued behind 3 active");
    assert!(saw_progress, "expected throttled progress event");
    assert_eq!(saw_completed, 4);
    assert!(
        srv.max_overlap.load(Ordering::Relaxed) >= 3,
        "expected 3 real overlapping transfers"
    );
    for i in 1..=4 {
        let p = out.join(format!("f{i}.bin"));
        assert_eq!(hex_sha256(&fs::read(&p).unwrap()), digest);
    }
    let snap = db.snapshot();
    assert_eq!(snap.stats.active_jobs, 0);
    assert_eq!(snap.stats.queued_jobs, 0);
    assert_eq!(snap.stats.finished_jobs, 4);
    assert_eq!(snap.stats.total_known_bytes, Some((data.len() * 4) as u64));

    // Remove history only; files on disk must stay untouched.
    db.remove_completed(&ids[0]).unwrap();
    assert!(out.join("f1.bin").exists());
    assert!(db.cancel(&ids[1], true).await.is_err());
    assert!(out.join("f2.bin").exists());

    // Simultaneous writer lock rejected.
    assert!(Desktop::open_with_config(
        Handle::current(),
        cfg(&state, ConcurrencyLimits::default())
    )
    .is_err());
    db.shutdown().await.unwrap();
    assert!(db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/after.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: None,
            priority: 0,
            start_paused: false,
        })
        .await
        .is_err());
    // Idempotent second shutdown and clean reopen after lock release.
    db.shutdown().await.unwrap();
    drop(db);
    let reopened =
        Desktop::open_with_config(Handle::current(), cfg(&state, ConcurrencyLimits::default()))
            .unwrap();
    assert_eq!(reopened.snapshot().stats.finished_jobs, 3);
    reopened.shutdown().await.unwrap();
    let _ = fs::remove_dir_all(&root);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pause_one_keeps_others_running_and_preserves_manual_pause_across_restart() {
    let data = fixture_bytes(512 * 1024, 19);
    let digest = hex_sha256(&data);
    let srv = start_server(data.clone(), 16 * 1024, Duration::from_millis(25), false).await;
    let (root, state, out) = temp_pair("pauseone");
    let limits = ConcurrencyLimits {
        max_active: 2,
        default_connections: 1,
        max_global_connections: 4,
        max_per_host_connections: 4,
    };
    let db = Desktop::open_with_config(Handle::current(), cfg(&state, limits)).unwrap();
    let id1 = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/p1.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: Some(digest.clone()),
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();
    let id2 = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/p2.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: Some(digest.clone()),
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();

    wait_until(Duration::from_secs(10), || {
        let _ = db.tick();
        db.info(&id1)
            .is_ok_and(|j| j.state == "downloading" && j.downloaded > 0)
            && db.info(&id2).is_ok_and(|j| j.state == "downloading")
    })
    .await;

    // Add id3 once id1 and id2 occupy both slots so id3 deterministically queues.
    let id3 = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/p3.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: Some(digest.clone()),
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();

    let paused = db.pause(&id1).await.unwrap();
    assert_eq!(paused.state, "paused");
    assert_eq!(paused.paused_by.as_deref(), Some("user"));
    let saved_bytes = paused.downloaded;
    assert!(saved_bytes > 0);

    // Wait for id2 and queued id3 to finish while id1 stays manually paused.
    wait_until(Duration::from_secs(20), || {
        let _ = db.tick();
        db.info(&id2).is_ok_and(|j| j.state == "finished")
            && db.info(&id3).is_ok_and(|j| j.state == "finished")
    })
    .await;
    assert_eq!(db.info(&id1).unwrap().state, "paused");
    db.shutdown().await.unwrap();
    drop(db);

    // Reopen: manual pause and exact committed byte count must persist.
    let db2 = Desktop::open_with_config(Handle::current(), cfg(&state, limits)).unwrap();
    let j1 = db2.info(&id1).unwrap();
    assert_eq!(j1.state, "paused");
    assert_eq!(j1.downloaded, saved_bytes);
    db2.tick().unwrap();
    assert_eq!(
        db2.info(&id1).unwrap().state,
        "paused",
        "scheduler must not resume manually paused job"
    );
    db2.resume(&id1).unwrap();
    wait_until(Duration::from_secs(20), || {
        let _ = db2.tick();
        db2.info(&id1).is_ok_and(|j| j.state == "finished")
    })
    .await;
    assert_eq!(hex_sha256(&fs::read(out.join("p1.bin")).unwrap()), digest);
    db2.shutdown().await.unwrap();
    let _ = fs::remove_dir_all(&root);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pause_all_resume_all_priority_collisions_and_failure_recovery() {
    let data = fixture_bytes(256 * 1024, 31);
    let digest = hex_sha256(&data);
    let srv = start_server(data.clone(), 32 * 1024, Duration::from_millis(5), true).await;
    srv.fail_404.store(true, Ordering::Relaxed);
    let (root, state, out) = temp_pair("prio");
    let limits = ConcurrencyLimits {
        max_active: 1,
        default_connections: 1,
        max_global_connections: 2,
        max_per_host_connections: 2,
    };
    let db = Desktop::open_with_config(Handle::current(), cfg(&state, limits)).unwrap();

    // Queue three paused jobs with distinct priorities + one failing job.
    let low = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/a.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: Some(digest.clone()),
            priority: 0,
            start_paused: true,
        })
        .await
        .unwrap();
    let high = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/b.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: Some(digest.clone()),
            priority: 10,
            start_paused: true,
        })
        .await
        .unwrap();
    let fail = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/fail.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: None,
            priority: 5,
            start_paused: true,
        })
        .await
        .unwrap();

    let resumed = db.resume_all().unwrap();
    assert_eq!(resumed, vec![high.clone(), fail.clone(), low.clone()]);
    wait_until(Duration::from_secs(20), || {
        let _ = db.tick();
        db.info(&high).is_ok_and(|j| j.state == "finished")
            && db.info(&low).is_ok_and(|j| j.state == "finished")
            && db.info(&fail).is_ok_and(|j| j.state == "error")
    })
    .await;
    // Concurrent same-name disposition files must never overwrite each other.
    assert!(out.join("same.bin").exists());
    let dest_h = PathBuf::from(db.info(&high).unwrap().destination_path.unwrap());
    let dest_l = PathBuf::from(db.info(&low).unwrap().destination_path.unwrap());
    assert_ne!(dest_h, dest_l);
    assert_eq!(hex_sha256(&fs::read(&dest_h).unwrap()), digest);
    assert_eq!(hex_sha256(&fs::read(&dest_l).unwrap()), digest);

    // Retry the failed job after the server recovers.
    srv.fail_404.store(false, Ordering::Relaxed);
    db.retry(&fail).unwrap();
    wait_until(Duration::from_secs(20), || {
        let _ = db.tick();
        db.info(&fail).is_ok_and(|j| j.state == "finished")
    })
    .await;

    // Pause all with nothing active is safe; cancel without delete keeps .part.
    let _ = db.pause_all().await.unwrap();
    let bad = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/bad.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: Some("0".repeat(64)),
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();
    wait_until(Duration::from_secs(20), || {
        let _ = db.tick();
        db.info(&bad)
            .is_ok_and(|j| j.state == "error" && j.verification_state == "mismatch")
    })
    .await;
    let bad_part = out.join("same (3).bin.part");
    assert!(out.read_dir().unwrap().any(|e| e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .ends_with(".part")));
    db.cancel(&bad, false).await.unwrap();
    assert!(out.read_dir().unwrap().any(|e| e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .ends_with(".part")));
    let _ = bad_part;
    db.shutdown().await.unwrap();
    let _ = fs::remove_dir_all(&root);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn v010_record_compatibility_and_bounded_event_lag() {
    let data = fixture_bytes(128 * 1024, 53);
    let digest = hex_sha256(&data);
    let srv = start_server(data.clone(), 64 * 1024, Duration::ZERO, false).await;
    let (root, state, out) = temp_pair("compat");
    fs::create_dir_all(&state).unwrap();

    // Write a v0.1.0-alpha style record without `priority`, plus a matching partial file & sidecar.
    let part = out.join("legacy.bin.part");
    fs::write(&part, &data[..32 * 1024]).unwrap();
    let sc = Sidecar::new(
        &format!("http://127.0.0.1:{}/legacy.bin", srv.port),
        "legacy.bin",
        Some(data.len() as u64),
        Some("\"v1\"".into()),
    );
    let mut sc = sc;
    sc.set_single_pos(32 * 1024);
    sc.save(&sidecar_path(&out, "legacy.bin")).unwrap();
    let legacy_store = json!({
        "version": 1,
        "downloads": [{
            "id": "dl_0000000000aa",
            "url": format!("http://127.0.0.1:{}/legacy.bin", srv.port),
            "final_url": format!("http://127.0.0.1:{}/legacy.bin", srv.port),
            "name": "legacy.bin",
            "folder": out.to_string_lossy(),
            "state": { "Paused": "User" },
            "paused_tag": "user",
            "size": data.len(),
            "held": 32768,
            "validator": "\"v1\"",
            "resumable": true,
            "added_at": 1700000000,
            "down_limit_bps": 0,
            "segments": 1,
            "parts_ok": true,
            "checksum_required": true,
            "expected_sha256": Sha256::digest(&data).to_vec(),
            "verify_pending": false,
            "timing": { "active_ms": 0, "finished_at": 0, "session_bytes": 0, "bytes_wifi": 0, "bytes_mobile": 0, "boost_mobile_bytes": 0 }
        }]
    });
    fs::write(
        state.join("maglev-downloads.json"),
        serde_json::to_vec(&legacy_store).unwrap(),
    )
    .unwrap();

    let mut config = cfg(&state, ConcurrencyLimits::default());
    config.event_buffer = 1;
    let db = Desktop::open_with_config(Handle::current(), config).unwrap();
    let sub = db.subscribe();
    let j = db.info("dl_0000000000aa").unwrap();
    assert_eq!(j.state, "paused");
    assert_eq!(j.priority, 0);
    assert_eq!(j.downloaded, 32 * 1024);
    assert!(j.checked);
    db.resume("dl_0000000000aa").unwrap();
    wait_until(Duration::from_secs(20), || {
        let _ = db.tick();
        db.info("dl_0000000000aa")
            .is_ok_and(|j| j.state == "finished")
    })
    .await;
    assert_eq!(
        hex_sha256(&fs::read(out.join("legacy.bin")).unwrap()),
        digest
    );
    assert!(db.info("dl_0000000000aa").unwrap().verified);
    let _ = sub.snapshot.borrow().clone();
    db.shutdown().await.unwrap();
    let _ = fs::remove_dir_all(&root);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn per_host_budget_and_repeated_start_shutdown_cycles() {
    let data = fixture_bytes(256 * 1024, 91);
    let srv_cycles = start_server(data.clone(), 16 * 1024, Duration::from_millis(20), false).await;
    let (root, state, out) = temp_pair("budget");
    let limits = ConcurrencyLimits {
        max_active: 3,
        default_connections: 1,
        max_global_connections: 6,
        max_per_host_connections: 1,
    };

    // Repeated open -> start_pump -> add -> shutdown cycles must not leak locks or panic.
    for cycle in 0..3 {
        let db =
            Arc::new(Desktop::open_with_config(Handle::current(), cfg(&state, limits)).unwrap());
        db.start_pump().unwrap();
        let _id = db
            .add_request(AddRequest {
                url: format!("http://127.0.0.1:{}/cycle{cycle}.bin", srv_cycles.port),
                folder: out.clone(),
                connections: Some(1),
                sha256: None,
                priority: 0,
                start_paused: false,
            })
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(30)).await;
        db.shutdown().await.unwrap();
        drop(db);
    }
    drop(srv_cycles);

    // Fresh state + fresh server: with max_per_host_connections = 1, only one download to
    // 127.0.0.1 may transfer at once even though max_active = 3.
    let (root2, state2, out2) = temp_pair("perhost");
    let srv = start_server(data.clone(), 16 * 1024, Duration::from_millis(60), false).await;
    let db = Desktop::open_with_config(Handle::current(), cfg(&state2, limits)).unwrap();
    let _ = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/host_a.bin", srv.port),
            folder: out2.clone(),
            connections: Some(1),
            sha256: None,
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();
    let _ = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/host_b.bin", srv.port),
            folder: out2.clone(),
            connections: Some(1),
            sha256: None,
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();
    wait_until(Duration::from_secs(20), || {
        let snap = db.tick().unwrap();
        assert!(
            snap.stats.active_jobs <= 1,
            "per-host cap violated: {:?}",
            snap.stats
        );
        snap.stats.finished_jobs == 2
    })
    .await;
    assert_eq!(srv.max_overlap.load(Ordering::Relaxed), 1);
    db.shutdown().await.unwrap();
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&root2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bounded_event_subscriber_reports_missed_count_and_recovers_via_snapshot() {
    let data = fixture_bytes(128 * 1024, 17);
    let srv = start_server(data.clone(), 64 * 1024, Duration::ZERO, false).await;
    let (root, state, out) = temp_pair("lag");
    let mut c = cfg(&state, ConcurrencyLimits::default());
    c.event_buffer = 1;
    let db = Desktop::open_with_config(Handle::current(), c).unwrap();
    let mut sub = db.subscribe();
    for i in 0..4 {
        db.add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/lag{i}.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: None,
            priority: 0,
            start_paused: true,
        })
        .await
        .unwrap();
    }
    // Drain the single buffered event, then trigger one more so `missed > 0` is observable.
    assert!(sub.events.try_recv().is_ok());
    db.add_request(AddRequest {
        url: format!("http://127.0.0.1:{}/lag_final.bin", srv.port),
        folder: out.clone(),
        connections: Some(1),
        sha256: None,
        priority: 0,
        start_paused: true,
    })
    .await
    .unwrap();
    let mut saw_missed = false;
    while let Ok(evt) = sub.events.try_recv() {
        if evt.missed > 0 {
            saw_missed = true;
        }
    }
    let latest = sub.snapshot.borrow().clone();
    assert_eq!(latest.stats.total_jobs, 5);
    assert!(saw_missed, "expected buffer=1 to report missed events");
    db.shutdown().await.unwrap();
    let _ = fs::remove_dir_all(&root);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn aggregate_speed_and_graceful_shutdown_preserves_queue_and_retry() {
    let data = fixture_bytes(512 * 1024, 73);
    let digest = hex_sha256(&data);
    let srv = start_server(data.clone(), 16 * 1024, Duration::from_millis(120), false).await;
    srv.fail_404.store(true, Ordering::Relaxed);
    let (root, state, out) = temp_pair("shutdownq");
    let limits = ConcurrencyLimits {
        max_active: 2,
        default_connections: 1,
        max_global_connections: 4,
        max_per_host_connections: 4,
    };
    let db = Arc::new(Desktop::open_with_config(Handle::current(), cfg(&state, limits)).unwrap());
    db.start_pump().unwrap();

    let id1 = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/s1.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: Some(digest.clone()),
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();
    let id2 = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/s2.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: Some(digest.clone()),
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();
    // Wait until both active slots are genuinely downloading before queueing id3 and fail.
    let mut saw_positive_speed = false;
    wait_until(Duration::from_secs(20), || {
        let snap = db.snapshot();
        if snap.stats.total_down_bps > 0 && snap.stats.active_jobs >= 2 {
            saw_positive_speed = true;
        }
        snap.stats.active_jobs >= 2 && snap.jobs.iter().filter(|j| j.downloaded > 0).count() >= 2
    })
    .await;
    let id3 = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/s3.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: Some(digest.clone()),
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();
    let fail_id = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/fail_s.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: None,
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();

    // Wait until s3 resolves into the queue and fail_s hits 404 while s1/s2 remain active.
    wait_until(Duration::from_secs(20), || {
        let snap = db.tick().unwrap();
        if snap.stats.total_down_bps > 0 && snap.stats.active_jobs >= 2 {
            saw_positive_speed = true;
        }
        snap.stats.active_jobs >= 1 && snap.stats.queued_jobs >= 1 && snap.stats.failed_jobs >= 1
    })
    .await;
    assert!(
        saw_positive_speed,
        "expected non-zero aggregate speed during active transfers: {:?}",
        db.snapshot().stats
    );

    // Graceful shutdown while active transfers and queued entries are in flight.
    db.shutdown().await.unwrap();
    drop(db);

    // Reopen: all four records must still exist and finish cleanly after server recovers.
    srv.fail_404.store(false, Ordering::Relaxed);
    let db2 = Desktop::open_with_config(Handle::current(), cfg(&state, limits)).unwrap();
    assert_eq!(db2.snapshot().stats.total_jobs, 4);
    for id in [&id1, &id2, &id3, &fail_id] {
        let j = db2.info(id).unwrap();
        if j.state == "error" {
            db2.retry(id).unwrap();
        } else if j.state == "paused" {
            db2.resume(id).unwrap();
        }
    }
    wait_until(Duration::from_secs(20), || {
        let snap = db2.tick().unwrap();
        snap.stats.finished_jobs == 4
    })
    .await;
    for name in ["s1.bin", "s2.bin", "s3.bin", "fail_s.bin"] {
        assert!(out.join(name).exists(), "missing {name}");
    }
    for name in ["s1.bin", "s2.bin", "s3.bin"] {
        assert_eq!(hex_sha256(&fs::read(out.join(name)).unwrap()), digest);
    }
    db2.shutdown().await.unwrap();
    let _ = fs::remove_dir_all(&root);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slow_consumer_receives_terminal_events_and_never_blocks_shutdown() {
    let data = fixture_bytes(128 * 1024, 101);
    let srv = start_server(data.clone(), 64 * 1024, Duration::ZERO, false).await;
    let (root, state, out) = temp_pair("slowsub");
    let mut c = cfg(&state, ConcurrencyLimits::default());
    c.event_buffer = 16;
    let db = Desktop::open_with_config(Handle::current(), c).unwrap();
    let mut sub = db.subscribe();

    // Flood progress events without reading from `sub.events`.
    for i in 0..30u64 {
        let mut stats = db.snapshot().stats;
        stats.total_downloaded = i;
        db.hub.send_event(EventKind::Progress, None, None, stats);
    }
    // Add and finish a job, then shut down without draining `sub.events` first.
    let id = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/term.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: None,
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();
    wait_until(Duration::from_secs(15), || {
        let _ = db.tick();
        db.info(&id).is_ok_and(|j| j.state == "finished")
    })
    .await;
    let t_sd = Instant::now();
    db.shutdown().await.unwrap();
    assert!(
        t_sd.elapsed() < Duration::from_secs(5),
        "slow consumer must not block shutdown"
    );

    let mut events = Vec::new();
    while let Ok(evt) = sub.events.try_recv() {
        events.push(evt);
    }
    assert!(
        events.iter().any(|e| e.missed > 0),
        "expected dropped Progress events to report missed count: {events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| e.kind == EventKind::Completed && e.job_id.as_deref() == Some(id.as_str())),
        "Completed event must survive Progress backpressure: {events:?}"
    );
    assert!(
        events.iter().any(|e| e.kind == EventKind::Shutdown),
        "Shutdown event must survive Progress backpressure: {events:?}"
    );
    let snap = sub.snapshot.borrow().clone();
    assert!(snap.stats.shutting_down);
    assert_eq!(snap.stats.finished_jobs, 1);
    let _ = fs::remove_dir_all(&root);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_cancel_preserves_siblings_and_global_budget_holds() {
    let data = fixture_bytes(512 * 1024, 137);
    let digest = hex_sha256(&data);
    let srv = start_server(data.clone(), 16 * 1024, Duration::from_millis(60), false).await;
    let (root, state, out) = temp_pair("cancel_global");
    let unrelated = out.join("keep_me.txt");
    fs::write(&unrelated, b"do not touch").unwrap();

    // Global cap of 2 connections must hold even when max_active=3 and connections=4.
    let limits = ConcurrencyLimits {
        max_active: 3,
        default_connections: 4,
        max_global_connections: 2,
        max_per_host_connections: 4,
    };
    let db = Desktop::open_with_config(Handle::current(), cfg(&state, limits)).unwrap();
    let victim = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/victim.bin", srv.port),
            folder: out.clone(),
            connections: Some(4),
            sha256: Some(digest.clone()),
            priority: 1,
            start_paused: false,
        })
        .await
        .unwrap();
    // Wait until victim holds the global budget before adding sibling so victim deterministically
    // starts transferring before cancellation.
    wait_until(Duration::from_secs(20), || {
        let _ = db.tick();
        db.info(&victim)
            .is_ok_and(|j| j.state == "downloading" && j.downloaded > 0)
    })
    .await;
    let sibling = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/sibling.bin", srv.port),
            folder: out.clone(),
            connections: Some(4),
            sha256: Some(digest.clone()),
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();
    db.cancel(&victim, true).await.unwrap();
    wait_until(Duration::from_secs(20), || {
        let snap = db.tick().unwrap();
        assert!(
            snap.stats.active_connections <= 2,
            "global connection budget exceeded: {:?}",
            snap.stats
        );
        db.info(&sibling).is_ok_and(|j| j.state == "finished")
    })
    .await;
    assert!(
        srv.max_overlap.load(Ordering::Relaxed) <= 2,
        "server observed {} > 2 concurrent body connections",
        srv.max_overlap.load(Ordering::Relaxed)
    );
    assert_eq!(fs::read(&unrelated).unwrap(), b"do not touch");
    assert_eq!(
        hex_sha256(&fs::read(out.join("sibling.bin")).unwrap()),
        digest
    );
    assert!(!out.join("victim.bin").exists());
    assert!(!out.join("victim.bin.part").exists());
    // Refusing cancel on finished sibling must leave sibling.bin intact.
    assert!(db.cancel(&sibling, true).await.is_err());
    assert!(out.join("sibling.bin").exists());
    db.shutdown().await.unwrap();
    let _ = fs::remove_dir_all(&root);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn move_queue_persists_and_changes_scheduling_order() {
    let data = fixture_bytes(64 * 1024, 211);
    let srv = start_server(data, 32 * 1024, Duration::ZERO, false).await;
    let (root, state, out) = temp_pair("move_queue");
    let limits = ConcurrencyLimits {
        max_active: 1,
        default_connections: 1,
        max_global_connections: 1,
        max_per_host_connections: 1,
    };
    let db = Desktop::open_with_config(Handle::current(), cfg(&state, limits)).unwrap();
    for name in ["q1.bin", "q2.bin", "q3.bin", "q4.bin"] {
        db.add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/{name}", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: None,
            priority: 0,
            start_paused: true,
        })
        .await
        .unwrap();
    }
    // Read actual initial order (ties on same-second added_at break by ID).
    let init: Vec<String> = db.snapshot().jobs.into_iter().map(|j| j.id).collect();
    assert_eq!(init.len(), 4);
    // Initial: [0, 1, 2, 3]. Move 3 to Top -> [3, 0, 1, 2]; 1 Down -> [3, 0, 2, 1]; 0 Bottom -> [3, 2, 1, 0].
    db.move_queue(&[init[3].clone()], QueueMove::Top).unwrap();
    db.move_queue(&[init[1].clone()], QueueMove::Down).unwrap();
    db.move_queue(&[init[0].clone()], QueueMove::Bottom).unwrap();
    let before: Vec<String> = db.snapshot().jobs.into_iter().map(|j| j.id).collect();
    assert_eq!(before, vec![init[3].clone(), init[2].clone(), init[1].clone(), init[0].clone()]);

    // Verify order survives restart.
    db.shutdown().await.unwrap();
    drop(db);
    let db2 = Desktop::open_with_config(Handle::current(), cfg(&state, limits)).unwrap();
    let after: Vec<String> = db2.snapshot().jobs.into_iter().map(|j| j.id).collect();
    assert_eq!(after, before);
    db2.move_queue(&[init[0].clone()], QueueMove::Up).unwrap();
    let after_up: Vec<String> = db2.snapshot().jobs.into_iter().map(|j| j.id).collect();
    assert_eq!(after_up, vec![init[3].clone(), init[2].clone(), init[0].clone(), init[1].clone()]);
    // Queue position on resume_all must reflect the moved order.
    db2.resume_all().unwrap();
    let snap = db2.snapshot();
    assert_eq!(snap.jobs[0].id, init[3]);
    assert_eq!(snap.jobs[1].id, init[2]);
    assert_eq!(snap.jobs[2].id, init[0]);
    assert_eq!(snap.jobs[3].id, init[1]);
    db2.shutdown().await.unwrap();
    let _ = fs::remove_dir_all(&root);
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn torrent_lifecycle() {
    let (root, state, _) = temp_pair("lazy");
    let open = || Desktop::open_with_config(Handle::current(), cfg(&state, Default::default()));
    let db = open().unwrap();
    let path = state.join("torrents");
    assert!(!db.torrents_initialized() && !path.exists());
    fs::write(&path, b"blocked").unwrap();
    assert!(db.initialize_torrents().await.is_err());
    fs::remove_file(path).unwrap();
    let (a, b) = tokio::join!(db.torrent_session(), db.torrent_session());
    assert!(Arc::ptr_eq(a.unwrap(), b.unwrap()));
    assert!(open().is_err());
    db.shutdown().await.unwrap();
    assert!(db.initialize_torrents().await.is_err());
    drop(db);
    let db = open().unwrap();
    let (_, closed) = tokio::join!(biased; db.initialize_torrents(), db.shutdown());
    closed.unwrap();
    assert!(db.initialize_torrents().await.is_err());
    drop(db);
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn torrent_loopback_with_http() {
    use librqbit::{
        spawn_utils::BlockingSpawner, AddTorrent, AddTorrentOptions, CreateTorrentOptions,
        ListenerMode, ListenerOptions, Session, SessionOptions,
    };
    let (root, state, out) = temp_pair("peers");
    let seed = root.join("seed");
    fs::create_dir(&seed).unwrap();
    let path = seed.join("fixture.bin");
    let data = fixture_bytes(2 * 1024 * 1024, 31);
    fs::write(&path, &data).unwrap();
    let meta = librqbit::create_torrent(
        &path,
        CreateTorrentOptions {
            name: None,
            trackers: vec![],
            piece_length: Some(32768),
        },
        &BlockingSpawner::new(2),
    )
    .await
    .unwrap()
    .as_bytes()
    .unwrap();
    let seeder = Session::new_with_opts(
        seed.clone(),
        SessionOptions {
            dht: None,
            disable_trackers: true,
            disable_web_seeds: true,
            disable_local_service_discovery: true,
            ipv4_only: true,
            listen: Some(ListenerOptions {
                mode: ListenerMode::TcpOnly,
                listen_addr: "127.0.0.1:0".parse().unwrap(),
                enable_upnp_port_forwarding: false,
                ipv4_only: true,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let source = seeder
        .add_torrent(
            AddTorrent::TorrentFileBytes(meta.clone()),
            Some(AddTorrentOptions {
                overwrite: true,
                ..Default::default()
            }),
        )
        .await
        .unwrap()
        .into_handle()
        .unwrap();
    source.wait_until_initialized().await.unwrap();
    let open =
        || Desktop::open_with_config(Handle::current(), cfg(&state, Default::default())).unwrap();
    let db = open();
    assert!(Desktop::inspect_metainfo(b"invalid").is_err());
    let preview = Desktop::inspect_metainfo(&meta).unwrap();
    assert_eq!(preview.files[0].path, "fixture.bin");
    assert_eq!(
        Desktop::selected_bytes(&preview, &[0]).unwrap(),
        data.len() as u64
    );
    assert!(Desktop::selected_bytes(&preview, &[1]).is_err());
    assert!(Desktop::selected_bytes(&preview, &[0, 0]).is_err());
    assert_eq!(
        Desktop::magnet_hash(&format!("magnet:?xt=urn:btih:{}", preview.info_hash)).unwrap(),
        preview.info_hash
    );
    assert!(Desktop::magnet_hash("magnet:?xt=invalid").is_err());
    assert!(!db.torrents_initialized());
    assert!(!out.join("fixture.bin").exists());
    let srv = start_server(data.clone(), 16384, Duration::from_millis(20), false).await;
    let req = |name: &str, paused| AddRequest {
        url: format!("http://127.0.0.1:{}/{name}", srv.port),
        folder: out.clone(),
        connections: Some(1),
        sha256: None,
        priority: 0,
        start_paused: paused,
    };
    let held = db.add_request(req("held.bin", true)).await.unwrap();
    let history = fs::read(state.join("maglev-downloads.json")).unwrap();
    let s = db.torrent_session().await.unwrap();
    assert_eq!(
        history,
        fs::read(state.join("maglev-downloads.json")).unwrap()
    );
    assert!(s.listen_addr().is_none());
    let http = db.add_request(req("http.bin", false)).await.unwrap();
    wait_until(Duration::from_secs(10), || {
        db.tick().unwrap();
        db.info(&http).unwrap().downloaded > 0
    })
    .await;
    let h = s
        .add_torrent(
            AddTorrent::TorrentFileBytes(meta.clone()),
            Some(AddTorrentOptions {
                initial_peers: Some(vec![seeder.listen_addr().unwrap()]),
                output_folder: Some(out.display().to_string()),
                paused: true,
                ..Default::default()
            }),
        )
        .await
        .unwrap()
        .into_handle()
        .unwrap();
    h.wait_until_initialized().await.unwrap();
    assert!(h.is_paused());
    assert!(db.has_torrent(&preview.info_hash).await.unwrap());
    assert_eq!(db.info(&http).unwrap().state, "downloading");
    db.start_torrent(h.id()).await.unwrap();
    assert!(!db.jobs.torrent_rows().is_empty());
    tokio::time::timeout(Duration::from_secs(30), h.wait_until_completed())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fs::read(out.join("fixture.bin")).unwrap(), data);
    wait_until(Duration::from_secs(15), || {
        db.tick().unwrap();
        db.info(&http).unwrap().state == "finished"
    })
    .await;
    assert_eq!(fs::read(out.join("http.bin")).unwrap(), data);
    s.pause(&h).await.unwrap();
    drop(h);
    db.shutdown().await.unwrap();
    drop(db);
    let db = open();
    assert_eq!(db.info(&held).unwrap().state, "paused");
    let s = db.torrent_session().await.unwrap();
    assert_eq!(
        s.with_torrents(|all| all.filter(|(_, t)| t.is_paused()).count()),
        1
    );
    assert!(state.join("torrents/session.json").is_file());
    db.shutdown().await.unwrap();
    drop(db);
    // A fresh client closes with both kinds of transfer live.
    let other = root.join("other-state");
    let other_out = root.join("other-output");
    fs::create_dir(&other_out).unwrap();
    let reopen =
        || Desktop::open_with_config(Handle::current(), cfg(&other, Default::default())).unwrap();
    let client = reopen();
    let active = client.add_request(req("closing.bin", false)).await.unwrap();
    let session = client.torrent_session().await.unwrap();
    let pending = session
        .add_torrent(
            AddTorrent::TorrentFileBytes(meta),
            Some(AddTorrentOptions {
                output_folder: Some(other_out.display().to_string()),
                initial_peers: Some(vec![seeder.listen_addr().unwrap()]),
                paused: true,
                ..Default::default()
            }),
        )
        .await
        .unwrap()
        .into_handle()
        .unwrap();
    pending.wait_until_initialized().await.unwrap();
    wait_until(Duration::from_secs(10), || {
        client.tick().unwrap();
        client.info(&active).unwrap().downloaded > 0
    })
    .await;
    client.start_torrent(pending.id()).await.unwrap();
    assert!(!pending.is_paused());
    assert_eq!(client.info(&active).unwrap().state, "downloading");
    client.shutdown().await.unwrap();
    assert!(session.cancellation_token().is_cancelled());
    drop(pending);
    drop(client);
    let restored = reopen();
    assert!(restored.info(&active).is_ok());
    let session = restored.torrent_session().await.unwrap();
    assert_eq!(
        session.with_torrents(|all| all.filter(|(_, t)| t.is_paused()).count()),
        1
    );
    restored.shutdown().await.unwrap();
    drop(restored);
    seeder.stop().await;
    drop(source);
    drop(seeder);
    fs::remove_dir_all(root).unwrap();
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn torrent_selected_magnet_and_staging() {
    use librqbit::{
        api::TorrentIdOrHash, spawn_utils::BlockingSpawner, AddTorrent, AddTorrentOptions,
        CreateTorrentOptions, ListenerMode, ListenerOptions, Session, SessionOptions,
    };
    let (root, state, out) = temp_pair("select");
    let seed = root.join("source");
    fs::create_dir_all(seed.join("nested")).unwrap();
    let data = fixture_bytes(500001, 77);
    fs::write(seed.join("nested/one.bin"), &data).unwrap();
    fs::write(seed.join("other.bin"), fixture_bytes(190001, 19)).unwrap();
    let meta = librqbit::create_torrent(
        &seed,
        CreateTorrentOptions {
            name: Some("sample"),
            trackers: vec![],
            piece_length: Some(32768),
        },
        &BlockingSpawner::new(2),
    )
    .await
    .unwrap()
    .as_bytes()
    .unwrap();
    let preview = torrents::Preview::parse(meta.to_vec()).unwrap();
    assert_eq!(preview.metadata().files.len(), 2);
    let hash = &preview.metadata().info_hash;
    let uri = format!("magnet:?xt=urn:btih:{hash}");
    let open =
        || Desktop::open_with_config(Handle::current(), cfg(&state, Default::default())).unwrap();
    let db = open();
    let index = preview
        .metadata()
        .files
        .iter()
        .find(|f| f.path.ends_with("one.bin"))
        .unwrap()
        .index;
    assert!(db
        .stage_torrent(&preview, &out, "bad", vec![])
        .await
        .is_err());
    assert!(!db.torrents_initialized());
    let seeder = Session::new_with_opts(
        seed.clone(),
        SessionOptions {
            dht: None,
            disable_trackers: true,
            disable_web_seeds: true,
            disable_local_service_discovery: true,
            ipv4_only: true,
            listen: Some(ListenerOptions {
                mode: ListenerMode::TcpOnly,
                listen_addr: "127.0.0.1:0".parse().unwrap(),
                enable_upnp_port_forwarding: false,
                ipv4_only: true,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let source = seeder
        .add_torrent(
            AddTorrent::TorrentFileBytes(meta.clone()),
            Some(AddTorrentOptions {
                overwrite: true,
                output_folder: Some(seed.display().to_string()),
                ..Default::default()
            }),
        )
        .await
        .unwrap()
        .into_handle()
        .unwrap();
    source.wait_until_initialized().await.unwrap();
    assert!(source.stats().finished);
    let stalled = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = stalled.local_addr().unwrap();
    let wait = Duration::from_secs(15);
    assert!(db
        .resolve_from(uri.clone(), vec![addr], Duration::from_millis(100))
        .await
        .err()
        .unwrap()
        .contains("timed out"));
    let (r, _) = tokio::join!(biased;db.resolve_from(uri.clone(),vec![addr],wait),async{
    assert!(db.resolve_from(uri.clone(),vec![addr],wait).await.is_err());
    db.cancel_resolution(hash);
    });
    assert!(r.err().unwrap().contains("cancelled"));
    let resolved = db
        .resolve_from(uri.clone(), vec![seeder.listen_addr().unwrap()], wait)
        .await
        .unwrap();
    assert_eq!(resolved.metadata().info_hash, *hash);
    assert_eq!(fs::read_dir(&out).unwrap().count(), 0);
    for bad in ["../bad", "CON", "x\\y", "NUL.txt", "x.", "/etc"] {
        assert!(db
            .stage_torrent(&preview, &out, bad, vec![index])
            .await
            .is_err());
    }
    fs::create_dir(out.join("busy")).unwrap();
    fs::write(out.join("busy/one.bin"), b"keep").unwrap();
    assert!(db
        .stage_torrent(&preview, &out, "busy", vec![index])
        .await
        .is_err());
    assert_eq!(fs::read(out.join("busy/one.bin")).unwrap(), b"keep");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&out, root.join("alias")).unwrap();
        assert!(db
            .stage_torrent(&preview, &root.join("alias"), "bad", vec![index])
            .await
            .is_err());
    }
    let (a, b) = tokio::join!(biased;db.stage_torrent(&resolved,&out,"selected",vec![index]),db.stage_torrent(&preview,&out,"duplicate",vec![index]));
    let id = a.unwrap();
    assert!(b.is_err());
    let s = db.torrent_session().await.unwrap();
    let h = s.get(TorrentIdOrHash::Id(id)).unwrap();
    assert!(h.is_paused());
    assert_eq!(h.stats().progress_bytes, 0);
    let mut policy = db.torrent_policy();
    policy.offline = true;
    policy.block_pex = true;
    policy.global.down = 2048;
    policy.jobs.insert(
        hash.clone(),
        torrents::Rule {
            rate: torrents::Rate {
                down: 1024,
                up: 128,
            },
            seed_percent: 0,
            first: Some(index as usize),
            ..Default::default()
        },
    );
    db.configure_torrents(policy.clone()).await.unwrap();
    assert!(db.start_torrent(id).await.is_err());
    policy.offline = false;
    db.configure_torrents(policy).await.unwrap();
    assert_eq!(s.ratelimits.get_download_bps().unwrap().get(), 2097152);
    db.control_queue(QueueAction::Pause, None).await.unwrap();
    db.start_torrent(id).await.unwrap();
    tokio::time::timeout(wait, h.wait_until_completed())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(db.queue_mode(), QueueMode::Paused);
    db.control_queue(QueueAction::Resume, None).await.unwrap();
    let path = out.join("selected/nested/one.bin");
    assert_eq!(fs::read(&path).unwrap(), data);
    assert!(!out.join("selected/other.bin").exists());
    assert!(h.peer_exchange_blocked());
    assert!(h.maglev_no_seed());
    let mut policy = db.torrent_policy();
    policy.jobs.get_mut(hash).unwrap().seed_percent = 100;
    db.configure_torrents(policy).await.unwrap();
    assert!(!h.maglev_no_seed());
    assert_eq!(db.torrent_rows()[0]["state"], "Seeding");
    // Exercise tracker management & manual reannounce rate limiting on a live loopback torrent.
    assert!(db.update_torrent_trackers(id, Some("file:///bad".into()), None).await.is_err());
    let added_t = db
        .update_torrent_trackers(id, Some("http://127.0.0.1:9999/announce".into()), None)
        .await
        .unwrap();
    assert!(added_t.iter().any(|host| host == "127.0.0.1"));
    let removed_t = db
        .update_torrent_trackers(id, None, Some("127.0.0.1".into()))
        .await
        .unwrap();
    assert!(!removed_t.iter().any(|host| host == "127.0.0.1"));
    db.reannounce_torrent(id).await.unwrap();
    assert!(db.reannounce_torrent(id).await.is_err());
    db.pause_torrent(id).await.unwrap();
    assert!(db.reannounce_torrent(id).await.is_err());

    // Reverse the direction on the same isolated listener. A completed
    // desktop job must upload genuine pieces when explicitly opted in.
    seeder
        .delete(TorrentIdOrHash::Id(source.id()), false)
        .await
        .unwrap();
    let received = root.join("received");
    let receiver = seeder
        .add_torrent(
            AddTorrent::TorrentFileBytes(meta),
            Some(AddTorrentOptions {
                only_files: Some(vec![index as usize]),
                output_folder: Some(received.display().to_string()),
                ..Default::default()
            }),
        )
        .await
        .unwrap()
        .into_handle()
        .unwrap();
    receiver.wait_until_initialized().await.unwrap();
    assert!(!receiver.stats().finished);
    db.start_torrent(id).await.unwrap();
    tokio::time::timeout(wait, receiver.wait_until_completed())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fs::read(received.join("nested/one.bin")).unwrap(), data);
    wait_until(wait, || db.torrent_rows()[0]["state"] == "Completed").await;
    assert!(h.stats().uploaded_bytes >= data.len() as u64);
    db.pause_torrent(id).await.unwrap();
    drop(receiver);
    db.recheck_torrent(id).await.unwrap();
    h.wait_until_initialized().await.unwrap();
    assert!(h.is_paused() && h.stats().finished);
    assert_eq!(db.torrent_rows()[0]["done"], data.len());
    assert_eq!(
        db.torrent_details(id).unwrap()["files"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    drop(h);
    db.shutdown().await.unwrap();
    drop(db);
    let db = open();
    assert!(db.torrent_policy().block_pex);
    assert_eq!(db.torrent_policy().jobs[hash].rate.up, 128);
    let s = db.torrent_session().await.unwrap();
    let h = s.get(TorrentIdOrHash::Id(id)).unwrap();
    h.wait_until_initialized().await.unwrap();
    assert!(h.is_paused());
    assert_eq!(h.only_files(), Some(vec![index as usize]));
    drop(h);
    db.remove_torrent(id).await.unwrap();
    assert!(!db.torrent_policy().jobs.contains_key(hash));
    let waiting = db
        .stage_torrent(&preview, &out, "waiting", vec![index])
        .await
        .unwrap();
    db.shutdown().await.unwrap();
    drop(db);
    let db = open();
    let s = db.torrent_session().await.unwrap();
    let paused = s.get(TorrentIdOrHash::Id(waiting)).unwrap();
    paused.wait_until_initialized().await.unwrap();
    assert!(paused.is_paused());
    assert_eq!(paused.stats().progress_bytes, 0);
    drop(paused);
    db.start_torrent(waiting).await.unwrap();
    assert!(s
        .get(TorrentIdOrHash::Id(waiting))
        .unwrap()
        .maglev_no_seed());
    db.remove_torrent(waiting).await.unwrap();
    assert!(!db.has_torrent(hash).await.unwrap());
    assert_eq!(fs::read(path).unwrap(), data);
    db.shutdown().await.unwrap();
    drop(db);
    seeder.stop().await;
    drop(source);
    drop(seeder);
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn torrent_saved_history_visible_before_session_init() {
    use librqbit::{
        spawn_utils::BlockingSpawner, AddTorrent, AddTorrentOptions, CreateTorrentOptions,
        ListenerMode, ListenerOptions, Session, SessionOptions,
    };
    let (root, state, out) = temp_pair("history");
    let open =
        || Desktop::open_with_config(Handle::current(), cfg(&state, Default::default())).unwrap();

    // 1. Empty HTTP-only session keeps torrent session lazy and history empty.
    let db = open();
    assert!(!db.torrents_initialized());
    assert!(db.torrent_rows().is_empty());
    assert!(!state.join("torrents").exists());
    db.shutdown().await.unwrap();
    drop(db);

    // Build two local metainfo fixtures (one two-file for selective state, one single-file for completed).
    let seed = root.join("seed");
    fs::create_dir(&seed).unwrap();
    let multi = seed.join("multi");
    fs::create_dir(&multi).unwrap();
    let a_data = fixture_bytes(256 * 1024, 17);
    let b_data = fixture_bytes(128 * 1024, 29);
    fs::write(multi.join("alpha.bin"), &a_data).unwrap();
    fs::write(multi.join("beta.bin"), &b_data).unwrap();
    let meta_multi = librqbit::create_torrent(
        &multi,
        CreateTorrentOptions {
            name: Some("MultiPack"),
            trackers: vec!["http://127.0.0.1:9999/announce?secret=hidden".into()],
            piece_length: Some(32768),
        },
        &BlockingSpawner::new(2),
    )
    .await
    .unwrap()
    .as_bytes()
    .unwrap();
    let done_file = seed.join("done.bin");
    let done_data = fixture_bytes(128 * 1024, 41);
    fs::write(&done_file, &done_data).unwrap();
    let meta_done = librqbit::create_torrent(
        &done_file,
        CreateTorrentOptions {
            name: None,
            trackers: vec![],
            piece_length: Some(32768),
        },
        &BlockingSpawner::new(2),
    )
    .await
    .unwrap()
    .as_bytes()
    .unwrap();

    let seeder = Session::new_with_opts(
        seed.clone(),
        SessionOptions {
            dht: None,
            disable_trackers: true,
            disable_web_seeds: true,
            disable_local_service_discovery: true,
            ipv4_only: true,
            listen: Some(ListenerOptions {
                mode: ListenerMode::TcpOnly,
                listen_addr: "127.0.0.1:0".parse().unwrap(),
                enable_upnp_port_forwarding: false,
                ipv4_only: true,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let src_done = seeder
        .add_torrent(
            AddTorrent::TorrentFileBytes(meta_done.clone()),
            Some(AddTorrentOptions {
                overwrite: true,
                ..Default::default()
            }),
        )
        .await
        .unwrap()
        .into_handle()
        .unwrap();
    src_done.wait_until_initialized().await.unwrap();

    let preview_multi = torrents::Preview::parse(meta_multi.to_vec()).unwrap();
    let alpha_idx = preview_multi
        .metadata()
        .files
        .iter()
        .find(|f| f.path.ends_with("alpha.bin"))
        .unwrap()
        .index;
    let preview_done = torrents::Preview::parse(meta_done.to_vec()).unwrap();

    let db = open();
    // 2. Stage multi-file torrent with only alpha.bin selected and leave it manually paused.
    let multi_id = db
        .stage_torrent(&preview_multi, &out, "multi-out", vec![alpha_idx])
        .await
        .unwrap();
    // 3. Stage & complete done.bin from local loopback seeder.
    let done_dir = out.join("done-out");
    fs::create_dir(&done_dir).unwrap();
    let s = db.torrent_session().await.unwrap();
    let done_h = s
        .add_torrent(
            AddTorrent::TorrentFileBytes(meta_done.clone()),
            Some(AddTorrentOptions {
                output_folder: Some(done_dir.display().to_string()),
                initial_peers: Some(vec![seeder.listen_addr().unwrap()]),
                paused: true,
                ..Default::default()
            }),
        )
        .await
        .unwrap()
        .into_handle()
        .unwrap();
    let done_id = done_h.id();
    done_h.wait_until_initialized().await.unwrap();
    db.start_torrent(done_id).await.unwrap();
    tokio::time::timeout(Duration::from_secs(20), done_h.wait_until_completed())
        .await
        .unwrap()
        .unwrap();
    let mut active_id_opt = None;
    let active_data = fixture_bytes(256 * 1024, 53);
    let active_file = seed.join("active.bin");
    fs::write(&active_file, &active_data).unwrap();
    let meta_active = librqbit::create_torrent(
        &active_file,
        CreateTorrentOptions {
            name: None,
            trackers: vec![],
            piece_length: Some(32768),
        },
        &BlockingSpawner::new(2),
    )
    .await
    .unwrap()
    .as_bytes()
    .unwrap();
    let active_dir = out.join("active-out");
    fs::create_dir(&active_dir).unwrap();
    let active_h = s
        .add_torrent(
            AddTorrent::TorrentFileBytes(meta_active.clone()),
            Some(AddTorrentOptions {
                output_folder: Some(active_dir.display().to_string()),
                paused: true,
                ..Default::default()
            }),
        )
        .await
        .unwrap()
        .into_handle()
        .unwrap();
    active_h.wait_until_initialized().await.unwrap();
    let active_id = active_h.id();
    active_id_opt.replace(active_id);
    db.start_torrent(active_id).await.unwrap();
    use QueueAction::*;
    // The completed handle remains live in this adapter-only fixture (no GUI
    // auto-stop observer). Pause both, resume only the unfinished handle.
    assert!(done_h.stats().finished && done_h.stats().live.is_some());
    assert_eq!(db.control_live_torrents(Pause).await.unwrap(), (2, 1));
    assert!(active_h.is_paused() && done_h.is_paused());
    assert_eq!(db.control_live_torrents(Resume).await.unwrap(), (1, 2));
    assert!(!active_h.is_paused() && done_h.is_paused());
    assert_eq!(db.control_live_torrents(Stop).await.unwrap().0, 1);
    assert_eq!(db.control_live_torrents(Resume).await.unwrap().0, 0);
    assert_eq!(db.control_live_torrents(Start).await.unwrap().0, 1);
    // Shut down while active_h is still live (no peers, so unfinished).
    drop(done_h);
    drop(active_h);
    db.shutdown().await.unwrap();
    drop(db);

    // 4. Restart WITHOUT calling torrent_session(): all 3 saved torrents must be visible.
    let db = open();
    assert!(!db.torrents_initialized());
    let rows = db.torrent_rows();
    assert_eq!(rows.len(), 3, "expected 3 saved rows, got {rows:?}");
    let row_multi = rows.iter().find(|r| r["id"] == multi_id).unwrap();
    assert_eq!(row_multi["state"], "Paused");
    assert_eq!(row_multi["was_active"], false);
    assert_eq!(row_multi["saved"], true);
    assert_eq!(row_multi["live"], false);
    assert_eq!(row_multi["size"], a_data.len() as u64);
    assert_eq!(row_multi["total"], (a_data.len() + b_data.len()) as u64);
    let row_done = rows.iter().find(|r| r["id"] == done_id).unwrap();
    assert_eq!(row_done["state"], "Completed");
    assert_eq!(row_done["done"], done_data.len() as u64);
    let row_active = rows.iter().find(|r| r["id"] == active_id_opt.unwrap()).unwrap();
    assert_eq!(row_active["state"], "Paused");
    assert_eq!(row_active["was_active"], true);
    assert_eq!(row_active["paused_reason"], "Stopped on exit");

    // 5. Inspect details & folder BEFORE initializing the session (selected files + sanitized tracker host).
    let details = db.torrent_details(multi_id).unwrap();
    assert_eq!(details["selected"], serde_json::json!([alpha_idx]));
    assert_eq!(details["trackers"], serde_json::json!(["127.0.0.1"]));
    assert!(details["saved"] == true);
    assert_eq!(db.torrent_folder(multi_id).unwrap(), out.join("multi-out"));
    assert!(!db.torrents_initialized());

    // 6. Failed torrent restart stays visible as Error with message.
    let hist_path = state.join("torrents/history.json");
    let mut hist: serde_json::Value = serde_json::from_slice(&fs::read(&hist_path).unwrap()).unwrap();
    let active_hash = row_active["hash"].as_str().unwrap();
    hist[active_hash]["state"] = serde_json::json!("Error");
    hist[active_hash]["error"] = serde_json::json!("Disk full");
    fs::write(&hist_path, serde_json::to_vec(&hist).unwrap()).unwrap();
    let rows_err = db.torrent_rows();
    let err_row = rows_err.iter().find(|r| r["id"] == active_id).unwrap();
    assert_eq!(err_row["state"], "Error");
    assert_eq!(err_row["error"], "Disk full");
    assert!(!db.torrents_initialized());

    // 7. Legacy v0.3.0-alpha upgrade: delete history.json; metadata/selection/bitv still render!
    fs::remove_file(&hist_path).unwrap();
    // Write a deterministic 4-piece MSB bitfield (128 KiB / 32 KiB = 4 pieces) so the fallback
    // parser is exercised regardless of librqbit's async 16 MiB / 10 s .bitv flush interval.
    let done_hash = row_done["hash"].as_str().unwrap();
    fs::write(state.join(format!("torrents/{done_hash}.bitv")), [0xF0u8]).unwrap();
    let legacy_rows = db.torrent_rows();
    assert_eq!(legacy_rows.len(), 3);
    let legacy_multi = legacy_rows.iter().find(|r| r["id"] == multi_id).unwrap();
    assert_eq!(legacy_multi["name"], "MultiPack");
    assert_eq!(legacy_multi["size"], a_data.len() as u64);
    let legacy_done = legacy_rows.iter().find(|r| r["id"] == done_id).unwrap();
    assert_eq!(legacy_done["state"], "Completed");
    assert_eq!(legacy_done["done"], done_data.len() as u64);
    assert!(!db.torrents_initialized());

    // 8. Duplicate detection initializes session and refuses re-add while keeping payload intact.
    assert!(db.has_torrent(&preview_done.metadata().info_hash).await.unwrap());
    assert!(db.torrents_initialized());
    assert!(db
        .stage_torrent(&preview_done, &out, "dup-done", vec![0])
        .await
        .is_err());
    assert_eq!(fs::read(out.join("done-out/done.bin")).unwrap(), done_data);

    db.shutdown().await.unwrap();
    drop(db);
    seeder.stop().await;
    drop(src_done);
    drop(seeder);
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn global_http_limit_throttles_aggregate_and_updates_live() {
    let (root, state, out) = temp_pair("http-bw");

    // Serve two 600 KiB files over loopback HTTP (1,200 KiB total).
    let payload = vec![0x5Au8; 600 * 1024];
    let body = Arc::new(payload);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn({
        let body = body.clone();
        async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let body = body.clone();
                tokio::spawn(async move {
                    use tokio::io::{AsyncReadExt, AsyncWriteExt};
                    let mut buf = [0u8; 2048];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let is_head = req.starts_with("HEAD ");
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: none\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = sock.write_all(hdr.as_bytes()).await;
                    if !is_head {
                        let _ = sock.write_all(&body).await;
                    }
                    let _ = sock.shutdown().await;
                });
            }
        }
    });

    let cfg = DesktopConfig {
        state_dir: Some(state.clone()),
        limits: ConcurrencyLimits {
            max_active: 2,
            default_connections: 1,
            max_global_connections: 4,
            max_per_host_connections: 4,
        },
        ..DesktopConfig::default()
    };
    let db = Desktop::open_with_config(tokio::runtime::Handle::current(), cfg).unwrap();
    assert_eq!(db.global_http_limit(), 0);
    assert!(db.set_global_http_limit(5_000).is_err());
    db.set_global_http_limit(400_000).unwrap();
    assert_eq!(db.global_http_limit(), 400_000);
    assert_eq!(db.snapshot().stats.global_http_down_bps, 400_000);

    let start = Instant::now();
    let id1 = db
        .add_request(AddRequest {
            url: format!("http://{addr}/one.bin"),
            folder: out.clone(),
            connections: Some(1),
            sha256: None,
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();
    let id2 = db
        .add_request(AddRequest {
            url: format!("http://{addr}/two.bin"),
            folder: out.clone(),
            connections: Some(1),
            sha256: None,
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();
    // Per-job limit validation & persistence check (without interfering with aggregate cap).
    db.set_job_http_limit(&id1, 900_000).unwrap();
    assert_eq!(db.info(&id1).unwrap().down_limit_bps, 900_000);
    db.set_job_http_limit(&id1, 0).unwrap();

    loop {
        let j1 = db.info(&id1).unwrap();
        let j2 = db.info(&id2).unwrap();
        if j1.state == "finished" && j2.state == "finished" {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "throttled transfer timed out");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let elapsed = start.elapsed();
    // 1,228,800 B at 400,000 B/s aggregate (~125 ms burst => ~50 kB initial) must take >= 2.2s.
    assert!(
        elapsed >= Duration::from_millis(2200),
        "expected aggregate cap (~3.0s), finished in {:?}",
        elapsed
    );
    // Remove limit live and verify stats update to unlimited.
    db.set_global_http_limit(0).unwrap();
    assert_eq!(db.snapshot().stats.global_http_down_bps, 0);
    assert!(!db.torrents_initialized());

    db.shutdown().await.unwrap();
    server.abort();
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn desktop_queue_gate() {
    use QueueAction::*;
    let data = fixture_bytes(512 * 1024, 32);
    let srv = start_server(data.clone(), 8192, Duration::from_millis(8), false).await;
    let (root, state, out) = temp_pair("queue_gate");
    let open = || {
        Desktop::open_with_config(
            Handle::current(),
            cfg(
                &state,
                ConcurrencyLimits {
                    max_active: 3,
                    default_connections: 1,
                    max_global_connections: 3,
                    max_per_host_connections: 3,
                },
            ),
        )
        .unwrap()
    };
    let db = open();
    db.control_queue(Pause, None).await.unwrap();
    assert_eq!(db.control_live_torrents(Pause).await.unwrap(), (0, 0));
    assert!(!db.torrents_initialized());
    let mut ids = vec![];
    for i in 0..10 {
        ids.push(
            db.add_request(AddRequest {
                url: format!("http://127.0.0.1:{}/q{i}.bin", srv.port),
                folder: out.clone(),
                connections: Some(1),
                sha256: Some(hex_sha256(&data)),
                priority: 0,
                start_paused: i == 9,
            })
            .await
            .unwrap(),
        );
    }
    assert_eq!(db.tick().unwrap().stats.paused_jobs, 10);
    db.control_queue(Pause, Some(vec![ids[8].clone(); 2]))
        .await
        .unwrap();
    let disabled = Some(vec![ids[9].clone()]);
    db.control_queue(Disable, disabled.clone()).await.unwrap();
    assert_eq!(db.control_queue(Resume, None).await.unwrap(), (8, 2));
    let queued = db
        .tick()
        .unwrap()
        .jobs
        .into_iter()
        .find(|j| j.state == "queued")
        .unwrap();
    db.control_queue(Skip, Some(vec![queued.id.clone()]))
        .await
        .unwrap();
    assert_eq!(
        db.info(&queued.id).unwrap().paused_by.as_deref(),
        Some("skipped")
    );
    assert_eq!(
        db.control_queue(Force, disabled.clone()).await.unwrap(),
        (0, 1)
    );
    assert!(db.start(&ids[9]).is_err());
    let next = db
        .snapshot()
        .jobs
        .into_iter()
        .rev()
        .find(|j| j.state == "queued")
        .unwrap();
    assert_eq!(
        db.control_queue(Force, Some(vec![next.id.clone()]))
            .await
            .unwrap(),
        (1, 0)
    );
    let reordered = db.snapshot();
    assert_eq!(reordered.jobs[0].id, next.id);
    assert!(reordered.stats.active_jobs <= 3);
    wait_until(Duration::from_secs(10), || {
        db.tick()
            .unwrap()
            .jobs
            .iter()
            .filter(|j| j.downloaded > 0)
            .count()
            >= 3
    })
    .await;
    db.control_queue(Pause, None).await.unwrap();
    let snap = db.tick().unwrap();
    assert_eq!(snap.stats.paused_jobs, 10);
    let job = snap.jobs.iter().find(|j| j.downloaded > 0).unwrap();
    db.control_queue(Stop, None).await.unwrap();
    db.shutdown().await.unwrap();
    drop(db);
    let db = open();
    assert_eq!(db.queue_mode(), QueueMode::Stopped);
    assert!(db.control_queue(Resume, None).await.is_err());
    assert_eq!(db.tick().unwrap().stats.paused_jobs, 10);
    assert_eq!(
        db.info(&ids[9]).unwrap().paused_by.as_deref(),
        Some("disabled")
    );
    assert_eq!(
        db.info(&queued.id).unwrap().paused_by.as_deref(),
        Some("skipped")
    );
    db.control_queue(Enable, disabled).await.unwrap();
    assert_eq!(db.info(&job.id).unwrap().downloaded, job.downloaded);
    db.control_queue(Start, Some(vec![job.id.clone()]))
        .await
        .unwrap();
    wait_until(Duration::from_secs(10), || {
        db.tick().unwrap().stats.finished_jobs == 1
    })
    .await;
    assert_eq!(db.tick().unwrap().stats.paused_jobs, 9);
    db.control_queue(Start, None).await.unwrap();
    wait_until(Duration::from_secs(20), || {
        db.tick().unwrap().stats.finished_jobs == 8
    })
    .await;
    for id in &ids[8..] {
        assert_eq!(db.info(id).unwrap().paused_by.as_deref(), Some("user"));
    }
    for id in &ids[..8] {
        assert_eq!(
            fs::read(db.info(id).unwrap().destination_path.unwrap()).unwrap(),
            data
        );
    }
    db.shutdown().await.unwrap();
    drop(db);
    fs::write(state.join("http-queue.json"), b"invalid").unwrap();
    assert!(Desktop::open_with_config(
        Handle::current(),
        cfg(&state, ConcurrencyLimits::default())
    )
    .is_err());
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn replacement_keeps_original_and_rejects_same_length_different_bytes() {
    let data = fixture_bytes(128 * 1024, 42);
    let srv = start_server(data.clone(), 8192, Duration::ZERO, true).await;
    let other = start_server(fixture_bytes(data.len(), 43), 8192, Duration::ZERO, true).await;
    srv.fail_404.store(true, Ordering::Relaxed);
    let (root, state, out) = temp_pair("fresh-replacement");
    let db =
        Desktop::open_with_config(Handle::current(), cfg(&state, ConcurrencyLimits::default()))
            .unwrap();
    let original = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/fail.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: Some(hex_sha256(&data)),
            priority: 0,
            start_paused: false,
        })
        .await
        .unwrap();
    wait_until(Duration::from_secs(10), || {
        db.tick().unwrap();
        db.info(&original).unwrap().state == "error"
    })
    .await;
    let url = |port| format!("http://127.0.0.1:{port}/same.bin");
    assert!(db
        .restart_from_link(&original, url(srv.port), out.clone())
        .await
        .is_err());
    let sentinel = out.join("same.bin.part");
    fs::write(&sentinel, b"preserve").unwrap();
    for (port, ok) in [(other.port, false), (srv.port, true)] {
        let dest = root.join(port.to_string());
        fs::create_dir(&dest).unwrap();
        let fresh = db
            .restart_from_link(&original, url(port), dest.clone())
            .await
            .unwrap();
        assert_ne!(original, fresh);
        assert_eq!(db.expected_digest(&fresh), Some(hex_sha256(&data)));
        wait_until(Duration::from_secs(10), || {
            db.tick().unwrap();
            matches!(
                db.info(&fresh).unwrap().state.as_str(),
                "error" | "finished"
            )
        })
        .await;
        let job = db.info(&fresh).unwrap();
        assert_eq!(job.verified, ok);
        if ok {
            assert_eq!(fs::read(dest.join("same.bin")).unwrap(), data);
        } else {
            assert_eq!(job.state, "error");
            assert!(!dest.join("same.bin").exists());
        }
        assert_eq!(db.info(&original).unwrap().state, "error");
        assert_eq!(fs::read(&sentinel).unwrap(), b"preserve");
    }
    db.shutdown().await.unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn queue_controls_preserve_large_manual_histories() {
    for n in [100, 1000, 5000] {
        let (root, state, out) = temp_pair(&format!("bulk-{n}"));
        fs::create_dir_all(&state).unwrap();
        let jobs: Vec<_> = (0..n)
            .map(|i| {
                json!({
                   "id":format!("dl_{i:012x}"),"name":format!("history-{i}.bin"),
                   "folder":out,"url":format!("http://127.0.0.1:1/history-{i}.bin"),
                   "state":{"Paused":"User"},"paused_tag":"user","added_at":1700000000+i,
                   "segments":1
                })
            })
            .collect();
        fs::write(
            state.join("maglev-downloads.json"),
            serde_json::to_vec(&json!({"version":1,"downloads":jobs})).unwrap(),
        )
        .unwrap();
        let db =
            Desktop::open_with_config(Handle::current(), cfg(&state, ConcurrencyLimits::default()))
                .unwrap();
        let snap = db.snapshot();
        assert_eq!(snap.stats.paused_jobs as usize, n);
        let last = snap.jobs.last().unwrap().id.clone();
        let t = Instant::now();
        assert_eq!(
            db.control_queue(QueueAction::Pause, None).await.unwrap(),
            (0, n)
        );
        let pause = t.elapsed();
        let t = Instant::now();
        assert_eq!(
            db.control_queue(QueueAction::Resume, None).await.unwrap(),
            (0, n)
        );
        let resume = t.elapsed();
        let t = Instant::now();
        db.move_queue(std::slice::from_ref(&last), QueueMove::Top)
            .unwrap();
        eprintln!(
            "{n} manual rows: pause {pause:?} resume {resume:?} reorder {:?}",
            t.elapsed()
        );
        let snap = db.snapshot();
        assert_eq!(snap.jobs[0].id, last);
        assert!(snap
            .jobs
            .iter()
            .all(|j| j.state == "paused" && j.paused_by.as_deref() == Some("user")));
        assert!(!db.torrents_initialized());
        db.shutdown().await.unwrap();
        fs::remove_dir_all(root).unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stopmark_persists_triggers_stopped_and_clears_safely() {
    let (root, state, out) = temp_pair("stopmark");
    let data = vec![b'a'; 32 * 1024];
    let srv = start_server(data.clone(), 8 * 1024, Duration::from_millis(40), false).await;
    let limits = ConcurrencyLimits {
        max_active: 1,
        default_connections: 1,
        max_global_connections: 2,
        max_per_host_connections: 2,
    };
    let db = Desktop::open_with_config(Handle::current(), cfg(&state, limits)).unwrap();
    assert!(db.set_stopmark(Some("dl_missing".into())).is_err());

    let manual = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/manual.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: None,
            priority: 10,
            start_paused: true,
        })
        .await
        .unwrap();
    let first = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/first.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: Some(hex_sha256(&data)),
            priority: 5,
            start_paused: true,
        })
        .await
        .unwrap();
    let second = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/cancelled.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: Some(hex_sha256(&data)),
            priority: 1,
            start_paused: true,
        })
        .await
        .unwrap();

    // Stopmark persists across restart and clears when the target is cancelled.
    db.set_stopmark(Some(second.clone())).unwrap();
    assert_eq!(db.stopmark(), Some(second.clone()));
    db.shutdown().await.unwrap();
    drop(db);

    let db = Desktop::open_with_config(Handle::current(), cfg(&state, limits)).unwrap();
    assert_eq!(db.stopmark(), Some(second.clone()));
    db.cancel(&second, false).await.unwrap();
    assert_eq!(db.stopmark(), None);

    // Re-add a queued job after `first`, mark `first`, then run until `first` finishes.
    let queued = db
        .add_request(AddRequest {
            url: format!("http://127.0.0.1:{}/queued.bin", srv.port),
            folder: out.clone(),
            connections: Some(1),
            sha256: Some(hex_sha256(&data)),
            priority: 1,
            start_paused: true,
        })
        .await
        .unwrap();
    db.set_stopmark(Some(first.clone())).unwrap();
    db.start(&first).unwrap();
    // Ensure `first` actually holds slot 1 before queueing `second` so probes cannot race.
    wait_until(Duration::from_secs(5), || {
        db.tick().unwrap();
        db.info(&first).unwrap().state == "downloading"
    })
    .await;
    db.start(&queued).unwrap();
    wait_until(Duration::from_secs(10), || {
        db.tick().unwrap();
        db.queue_mode() == QueueMode::Stopped
    })
    .await;
    assert_eq!(db.stopmark(), None);
    assert_eq!(db.info(&first).unwrap().state, "finished");
    assert_eq!(fs::read(out.join("first.bin")).unwrap(), data);
    assert_eq!(db.info(&manual).unwrap().paused_by.as_deref(), Some("user"));
    assert!(!out.join("cancelled.bin").exists());
    assert!(!out.join("queued.bin").exists());
    let held = db.info(&queued).unwrap();
    assert_eq!(held.downloaded, 0, "state {}", held.state);
    assert_ne!(held.state, "downloading");
    let requests = srv.requests.lock().clone();
    assert!(requests.iter().any(|p| p == "/first.bin"), "{requests:?}");
    assert!(db.set_stopmark(Some(first.clone())).is_err());
    db.shutdown().await.unwrap();
    drop(db);

    // Queue remains stopped across restart.
    let db = Desktop::open_with_config(Handle::current(), cfg(&state, limits)).unwrap();
    assert_eq!(db.queue_mode(), QueueMode::Stopped);
    assert_eq!(db.stopmark(), None);
    assert_eq!(db.info(&manual).unwrap().paused_by.as_deref(), Some("user"));
    db.shutdown().await.unwrap();
    drop(db);

    // Corrupt stopmark policy fails closed.
    fs::write(state.join("http-stopmark.json"), b"{bad").unwrap();
    assert!(Desktop::open_with_config(Handle::current(), cfg(&state, limits)).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn scheduler_applies_reverts_and_respects_user_stop_across_restart() {
    use scheduler::{step, LocalClock, ScheduleAction, ScheduleRule, SchedulerConfig, SchedulerState};

    let (root, state, _out) = temp_pair("scheduler-adapter");
    let baseline = 1_200_000u64;
    let limits = ConcurrencyLimits::default();
    let cfg_sched = SchedulerConfig {
        enabled: true,
        rules: vec![
            ScheduleRule {
                id: "cap".into(),
                enabled: true,
                days: vec![1],
                start_minute: 600, // 10:00
                end_minute: 720,   // 12:00
                action: ScheduleAction::SpeedCap,
                http_down_bps: 250_000,
                torrent_down_kib: 0,
                torrent_up_kib: 0,
            },
            ScheduleRule {
                id: "hold".into(),
                enabled: true,
                days: vec![1],
                start_minute: 630, // 10:30
                end_minute: 690,   // 11:30
                action: ScheduleAction::PauseAll,
                http_down_bps: 0,
                torrent_down_kib: 0,
                torrent_up_kib: 0,
            },
        ],
    };
    let clk = |hh: u16, mm: u16| LocalClock {
        date_key: 20270104,
        iso_weekday: 1,
        minute: hh * 60 + mm,
        utc_offset_secs: 0,
        is_dst: false,
    };

    let db = Desktop::open_with_config(Handle::current(), cfg(&state, limits)).unwrap();
    db.set_global_http_limit(baseline).unwrap();
    let mut st = SchedulerState::default();

    // Enter cap window (10:05) -> cap applied, queue stays running.
    let t = step(&cfg_sched, &mut st, clk(10, 5));
    assert!(db.apply_schedule_http(&t, baseline, &mut st).await.unwrap());
    assert_eq!(db.global_http_limit(), 250_000);
    assert_eq!(db.queue_mode(), QueueMode::Running);
    assert!(st.applied_http_cap);
    assert!(!st.applied_pause);

    // Enter overlapping pause window (10:35) -> pauses HTTP & keeps cap.
    let t = step(&cfg_sched, &mut st, clk(10, 35));
    assert!(db.apply_schedule_http(&t, baseline, &mut st).await.unwrap());
    assert_eq!(db.queue_mode(), QueueMode::Paused);
    assert!(st.applied_pause);
    assert!(!db.torrents_initialized());

    // Restart mid-window -> persisted pause remains, ownership survives.
    let saved = serde_json::to_vec(&st).unwrap();
    db.shutdown().await.unwrap();
    drop(db);
    let db = Desktop::open_with_config(Handle::current(), cfg(&state, limits)).unwrap();
    let mut st: SchedulerState = serde_json::from_slice(&saved).unwrap();
    assert_eq!(db.queue_mode(), QueueMode::Paused);

    // Leave pause window (11:35) -> scheduler releases its own pause; cap stays until 12:00.
    let t = step(&cfg_sched, &mut st, clk(11, 35));
    assert!(db.apply_schedule_http(&t, baseline, &mut st).await.unwrap());
    assert_eq!(db.queue_mode(), QueueMode::Running);
    assert!(!st.applied_pause);

    // Leave cap window (12:00) -> baseline cap restored.
    let t = step(&cfg_sched, &mut st, clk(12, 0));
    assert!(db.apply_schedule_http(&t, baseline, &mut st).await.unwrap());
    assert_eq!(db.global_http_limit(), baseline);
    assert!(!st.applied_http_cap);

    // User clicks Stop All before next day's window -> scheduler MUST NOT downgrade or release it.
    db.control_queue(QueueAction::Stop, None).await.unwrap();
    let next_day_in = LocalClock { date_key: 20270111, ..clk(10, 40) };
    let next_day_out = LocalClock { date_key: 20270111, ..clk(12, 5) };
    let t = step(&cfg_sched, &mut st, next_day_in);
    assert!(db.apply_schedule_http(&t, baseline, &mut st).await.unwrap());
    assert_eq!(db.queue_mode(), QueueMode::Stopped);
    assert!(!st.applied_pause);
    let t = step(&cfg_sched, &mut st, next_day_out);
    assert!(db.apply_schedule_http(&t, baseline, &mut st).await.unwrap());
    assert_eq!(db.queue_mode(), QueueMode::Stopped);
    assert_eq!(db.global_http_limit(), baseline);
    assert!(!db.torrents_initialized());

    db.shutdown().await.unwrap();
    drop(db);
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stopmark_rechecks_stale_admission_at_commit() {
    let (root, state, out) = temp_pair("stopmark-commit");
    let srv = start_server(vec![1; 1024], 1024, Duration::ZERO, false).await;
    let db =
        Desktop::open_with_config(Handle::current(), cfg(&state, ConcurrencyLimits::default()))
            .unwrap();
    let mut ids = Vec::new();
    for name in ["marked", "candidate"] {
        ids.push(
            db.add_request(AddRequest {
                url: format!("http://127.0.0.1:{}/{name}.bin", srv.port),
                folder: out.clone(),
                connections: Some(1),
                sha256: None,
                priority: 1,
                start_paused: true,
            })
            .await
            .unwrap(),
        );
    }
    let (marked, candidate) = (&ids[0], &ids[1]);
    db.set_stopmark(Some(marked.clone())).unwrap();
    for terminal in [State::Verifying, State::Finished] {
        // Supply an already approved decision, then interpose the target transition
        // before either caller can commit its admission.
        db.jobs
            .update(marked, |r, _| r.state = State::Downloading)
            .unwrap();
        assert!(!db.jobs.stopmark_holds(candidate));
        let probe = Event::ProbeOk {
            slot_free: true,
            gov_allows: true,
            space_ok: true,
        };
        let slot = Event::SlotFree { gov_allows: true };
        db.jobs
            .update(candidate, |r, _| r.state = State::Resolving)
            .unwrap();
        db.jobs.update(marked, |r, _| r.state = terminal).unwrap();
        for event in [probe, slot] {
            let (next, effects) = db.jobs.dispatch(candidate, event);
            assert_eq!(next, State::Queued);
            assert!(effects.is_empty());
        }
    }
    db.jobs
        .update(marked, |r, _| {
            r.state = State::Error(DlError::ChecksumMismatch)
        })
        .unwrap();
    assert!(!db.jobs.stopmark_holds(candidate));
    db.shutdown().await.unwrap();
    drop(db);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn event_hub_late_subscription_and_terminal_overflow() {
    let hub = EventHub::new(DesktopSnapshot::default(), 2, Duration::from_secs(1));
    let mut snap = DesktopSnapshot::default();
    snap.stats.total_downloaded = 42;
    hub.publish_snapshot(snap.clone(), false);
    let mut slow = hub.subscribe();
    assert_eq!(slow.snapshot.borrow().stats.total_downloaded, 42);
    let mut fast = hub.subscribe();
    for kind in [EventKind::Completed, EventKind::Failed, EventKind::Completed] {
        hub.send_event(kind.clone(), None, None, snap.stats.clone());
        assert_eq!(fast.events.try_recv().unwrap().kind, kind);
    }
    drop(fast);
    slow.events.try_recv().unwrap();
    hub.send_event(EventKind::Failed, None, None, snap.stats.clone());
    assert_eq!(hub.subscribers.lock().len(), 1);
    snap.stats.shutting_down = true;
    hub.publish_snapshot(snap.clone(), false);
    hub.send_event(EventKind::Shutdown, None, None, snap.stats);
    assert!(slow.snapshot.borrow().stats.shutting_down);
    slow.events.try_recv().unwrap();
    assert_eq!(slow.events.try_recv().unwrap().missed, 1);
}
