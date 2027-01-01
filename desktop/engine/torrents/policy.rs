use super::*;
use librqbit::limits::LimitsConfig;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Rate {
    pub down: u32,
    pub up: u32,
}
impl Rate {
    fn limits(&self) -> Result<LimitsConfig> {
        let bps = |n: u32| {
            // Governor must admit a 16 KiB piece request and represent
            // one byte per tick with nanosecond precision.
            if n != 0 && !(16..=976_562).contains(&n) {
                return Err("Choose 0 or 16 to 976562 KiB/s");
            }
            n.checked_mul(1024)
                .map(std::num::NonZeroU32::new)
                .ok_or("Rate is too large")
        };
        Ok(LimitsConfig {
            download_bps: bps(self.down)?,
            upload_bps: bps(self.up)?,
        })
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub rate: Rate,
    /// Zero means stop as soon as the download completes.
    pub seed_percent: u32,
    /// Optional seeding duration cap in minutes (0 = unlimited while ratio allows).
    pub seed_minutes: u32,
    pub first: Option<usize>,
    /// Extra tracker URLs persisted across restarts (refused on private torrents).
    pub trackers_add: Vec<String>,
    /// Tracker URLs or hosts removed by the user (refused on private torrents).
    pub trackers_remove: Vec<String>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Policy {
    pub offline: bool,
    pub block_pex: bool,
    /// Opt-in DHT peer discovery (default false; never used for private torrents). Takes effect on session start.
    pub dht: bool,
    /// Opt-in incoming TCP peer listener (default false; zero UPnP port forwarding). Takes effect on session start.
    pub listen: bool,
    /// Incoming port (0 = random ephemeral port when listen is true, or 1024..=65535).
    pub listen_port: u16,
    pub global: Rate,
    pub jobs: HashMap<String, Rule>,
}
impl Policy {
    pub(super) fn load(state: &Path) -> Self {
        match fs::read(state.join("torrent-policy.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .ok()
                .filter(|v: &Self| v.validate().is_ok())
                .unwrap_or(Self {
                    offline: true,
                    ..Default::default()
                }),
            Err(e) => Self {
                offline: e.kind() != std::io::ErrorKind::NotFound,
                ..Default::default()
            },
        }
    }
    fn validate(&self) -> Result<()> {
        if self.listen_port != 0 && self.listen_port < 1024 {
            return Err("Incoming port must be 0 (random) or 1024 to 65535".into());
        }
        self.global.limits()?;
        for (hash, r) in &self.jobs {
            if crate::source::normalize_btih(hash).as_ref() != Some(hash)
                || r.seed_percent > 1000
                || r.seed_minutes > 43_200
            {
                return Err("Invalid torrent rule".into());
            }
            if r.trackers_add.len() > 32 || r.trackers_remove.len() > 64 {
                return Err("Too many tracker overrides".into());
            }
            r.rate.limits()?;
        }
        Ok(())
    }
    pub(super) fn apply(&self, s: &Session, h: &librqbit::ManagedTorrent) -> Result<()> {
        let global = self.global.limits()?;
        s.ratelimits.set_download_bps(global.download_bps);
        s.ratelimits.set_upload_bps(global.upload_bps);
        let rule = self
            .jobs
            .get(&h.info_hash().as_string())
            .cloned()
            .unwrap_or_default();
        let is_private = h.with_metadata(|m| m.info.info().private).unwrap_or(false);
        h.block_peer_exchange(self.block_pex || is_private);
        h.set_ratelimits(rule.rate.limits()?);
        h.set_maglev_no_seed(rule.seed_percent == 0);
        h.set_file_priority_order(rule.first.into_iter().collect());
        if !is_private && (!rule.trackers_add.is_empty() || !rule.trackers_remove.is_empty()) {
            let mut list: Vec<String> = h
                .trackers()
                .into_iter()
                .filter(|t| !tracker_matches_remove(t, &rule.trackers_remove))
                .collect();
            for url in &rule.trackers_add {
                if !list.contains(url) {
                    list.push(url.clone());
                }
            }
            h.set_trackers(list);
        }
        Ok(())
    }
}

pub(super) fn validate_tracker_url(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 1024 {
        return Err("Invalid tracker URL".into());
    }
    let parsed = reqwest::Url::parse(trimmed).map_err(|_| "Invalid tracker URL")?;
    if !matches!(parsed.scheme(), "http" | "https" | "udp")
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err("Tracker URL must be http, https, or udp without credentials".into());
    }
    Ok(parsed.to_string())
}

pub(super) fn tracker_matches_remove(url: &str, removed: &[String]) -> bool {
    let host = reqwest::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase));
    removed.iter().any(|entry| {
        entry == url
            || host
                .as_deref()
                .is_some_and(|h| h.eq_ignore_ascii_case(entry))
    })
}
impl Desktop {
    pub fn torrent_policy(&self) -> Policy {
        self.torrents.2.lock().clone()
    }
    pub async fn configure_torrents(&self, mut policy: Policy) -> Result<()> {
        let _gate = self.shutdown_lock.lock().await;
        if self.shutting_down.load(Ordering::SeqCst) {
            return Err("Closing".into());
        }
        policy.validate()?;
        let handles = self
            .torrents
            .0
            .get()
            .map(|s| s.with_torrents(|all| all.map(|(_, h)| h.clone()).collect::<Vec<_>>()))
            .unwrap_or_default();
        for (hash, rule) in policy.jobs.iter_mut() {
            if let Some(i) = rule.first {
                if let Some(h) = handles.iter().find(|h| h.info_hash().as_string() == *hash) {
                    if !h
                        .with_metadata(|m| m.file_infos.get(i).is_some_and(|f| !f.attrs.padding))
                        .unwrap_or(false)
                        || h.only_files().is_some_and(|v| !v.contains(&i))
                    {
                        return Err("Choose an included file".into());
                    }
                }
            }
        }
        self.save_policy(&policy)?;
        if policy.offline {
            for tx in self.torrents.1.lock().values() {
                tx.send_replace(true);
            }
        }
        if let Some(session) = self.torrents.0.get() {
            let mut failed = false;
            for h in handles {
                policy.apply(session, &h)?;
                if policy.offline && h.live().is_some() {
                    failed |= session.pause(&h).await.is_err();
                }
            }
            if failed {
                return Err("Could not pause every transfer".into());
            }
        }
        Ok(())
    }
    pub(super) fn save_policy(&self, policy: &Policy) -> Result<()> {
        crate::meta::write_atomic(
            &self.state.join("torrent-policy.json"),
            &serde_json::to_vec(&policy).map_err(|_| "Invalid settings")?,
        )
        .map_err(|_| "Could not persist torrent settings")?;
        *self.torrents.2.lock() = policy.clone();
        Ok(())
    }
    pub async fn recheck_torrent(&self, id: usize) -> Result<()> {
        self.initialize_torrents().await?;
        let _gate = self.shutdown_lock.lock().await;
        if self.shutting_down.load(Ordering::SeqCst) {
            return Err("Closing".into());
        }
        let h = self.managed(id)?;
        self.torrent_holds.lock().remove(&id);
        let res = h
            .recheck_paused()
            .map_err(|_| "Pause the torrent before rechecking".to_string());
        self.save_torrent_history();
        res
    }
}

#[test]
fn rate_bounds_fit_peer_chunks() {
    for n in [0, 16, 976_562] {
        assert!(Rate { down: n, up: n }.limits().is_ok());
    }
    for n in [1, 15, 976_563, u32::MAX] {
        assert!(Rate { down: n, up: 0 }.limits().is_err());
        assert!(Rate { down: 0, up: n }.limits().is_err());
    }
}

#[test]
fn policy_defaults_and_tracker_validation() {
    let legacy: Policy = serde_json::from_str(r#"{"offline":false,"block_pex":true}"#).unwrap();
    assert!(!legacy.dht);
    assert!(!legacy.listen);
    assert_eq!(legacy.listen_port, 0);
    assert!(legacy.validate().is_ok());

    let mut bad = Policy::default();
    bad.listen_port = 80;
    assert!(bad.validate().is_err());
    bad.listen_port = 6881;
    assert!(bad.validate().is_ok());

    let hash = "0123456789abcdef0123456789abcdef01234567".to_string();
    bad.jobs.insert(
        hash.clone(),
        Rule {
            seed_minutes: 43_201,
            ..Default::default()
        },
    );
    assert!(bad.validate().is_err());
    bad.jobs.get_mut(&hash).unwrap().seed_minutes = 60;
    assert!(bad.validate().is_ok());

    assert!(validate_tracker_url("http://127.0.0.1:8080/announce").is_ok());
    assert!(validate_tracker_url("udp://tracker.example:6969/announce").is_ok());
    assert!(validate_tracker_url("http://user:pass@tracker.example/announce").is_err());
    assert!(validate_tracker_url("file:///etc/passwd").is_err());
    assert!(tracker_matches_remove(
        "http://tracker.example:8080/announce?passkey=secret",
        &["tracker.example".into()]
    ));
}
