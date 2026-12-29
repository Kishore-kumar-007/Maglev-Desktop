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
    pub first: Option<usize>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Policy {
    pub offline: bool,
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
        self.global.limits()?;
        for (hash, r) in &self.jobs {
            if crate::source::normalize_btih(hash).as_ref() != Some(hash) || r.seed_percent > 1000 {
                return Err("Invalid torrent rule".into());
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
        h.set_ratelimits(rule.rate.limits()?);
        h.set_maglev_no_seed(rule.seed_percent == 0);
        h.set_file_priority_order(rule.first.into_iter().collect());
        Ok(())
    }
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
        crate::meta::write_atomic(
            &self.state.join("torrent-policy.json"),
            &serde_json::to_vec(&policy).map_err(|_| "Invalid settings")?,
        )
        .map_err(|_| "Could not persist torrent settings")?;
        *self.torrents.2.lock() = policy.clone();
        if policy.offline {
            self.torrents.1.lock().clear()
        }
        if let Some(session) = self.torrents.0.get() {
            for h in handles {
                policy.apply(session, &h)?;
                if policy.offline && h.live().is_some() {
                    session
                        .pause(&h)
                        .await
                        .map_err(|_| "Could not pause every transfer")?;
                }
            }
        }
        Ok(())
    }
    pub async fn recheck_torrent(&self, id: usize) -> Result<()> {
        let _gate = self.shutdown_lock.lock().await;
        if self.shutting_down.load(Ordering::SeqCst) {
            return Err("Closing".into());
        }
        self.managed(id)?
            .recheck_paused()
            .map_err(|_| "Pause the torrent before rechecking".into())
    }
}
