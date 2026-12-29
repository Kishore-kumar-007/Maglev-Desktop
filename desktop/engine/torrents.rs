//! A peer session only. No Android engine, secondary runtime or HTTP state.
use super::*;
use librqbit::{Session, SessionOptions, SessionPersistenceConfig};

pub(super) struct TorrentAdapter(Arc<tokio::sync::OnceCell<Arc<Session>>>);

impl TorrentAdapter {
    pub(super) fn attach(jobs: &Downloads) -> Self {
        let adapter = Self(Arc::new(tokio::sync::OnceCell::new()));
        let weak = Arc::downgrade(&adapter.0);
        jobs.set_torrent_writers(Box::new(move || {
            let Some(cell) = weak.upgrade() else {
                return vec![];
            };
            let Some(session) = cell.get() else {
                return vec![];
            };
            session.with_torrents(|all| {
                all.filter(|(_, h)| !h.is_paused())
                    .map(|(_, h)| {
                        let s = h.stats();
                        (
                            h.output_folder().to_owned(),
                            s.total_bytes.saturating_sub(s.progress_bytes),
                        )
                    })
                    .collect()
            })
        }));
        adapter
    }

    pub(super) async fn stop(&self) {
        if let Some(s) = self.0.get() {
            s.stop().await
        }
    }
    pub(super) fn cancel(&self) {
        if let Some(s) = self.0.get() {
            s.cancellation_token().cancel()
        }
    }
}

impl Desktop {
    pub fn torrents_initialized(&self) -> bool {
        self.torrents.0.get().is_some()
    }

    /// Explicit opt-in. T1 allows directed peers only. Discovery and unsolicited
    /// inbound traffic stay off until network policy is available.
    pub async fn initialize_torrents(&self) -> Result<()> {
        self.torrent_session().await.map(|_| ())
    }
    pub(super) async fn torrent_session(&self) -> Result<&Arc<Session>> {
        let _gate = self.shutdown_lock.lock().await;
        if self.shutting_down.load(Ordering::SeqCst) || self.jobs.is_offline() {
            return Err("Torrent session unavailable while offline or closing".into());
        }
        self.torrents
            .0
            .get_or_try_init(|| async {
                let folder = self.state.join("torrents");
                tokio::fs::create_dir_all(&folder)
                    .await
                    .map_err(|e| e.to_string())?;
                if folder.is_symlink() {
                    return Err("Refusing linked torrent state".into());
                }
                Session::new_with_opts(
                    folder.join("staging"),
                    SessionOptions {
                        dht: None,
                        listen: None,
                        disable_local_service_discovery: true,
                        disable_trackers: true,
                        disable_web_seeds: true,
                        restore_paused: true,
                        persistence: Some(SessionPersistenceConfig::Json {
                            folder: Some(folder),
                        }),
                        ..Default::default()
                    },
                )
                .await
                .map_err(|e| format!("Torrent initialization failed: {e}"))
            })
            .await
    }
}

impl Desktop {
    /// Explicitly admit a previously staged transfer against both writer sets.
    pub async fn start_torrent(&self, id: usize) -> Result<()> {
        self.initialize_torrents().await?;
        let _gate = self.shutdown_lock.lock().await;
        if self.shutting_down.load(Ordering::SeqCst) || !self.jobs.blocked.lock().is_empty() {
            return Err("Torrent startup blocked by transfer policy".into());
        }
        let session = self.torrents.0.get().ok_or("No torrent session")?;
        let h = session
            .with_torrents(|all| all.filter_map(|(k, t)| (k == id).then(|| t.clone())).next())
            .ok_or("Unknown torrent")?;
        if !h.is_paused() {
            return Err("Torrent must be paused".into());
        }
        let stats = h.stats();
        let path = h.output_folder();
        let space = self
            .jobs
            .admission_space(path)
            .ok_or("Cannot determine storage space")?;
        if !resume_fits_space(
            Some(stats.total_bytes),
            stats.progress_bytes,
            self.jobs.others_need(path, None),
            Some(space),
            false,
        ) {
            return Err("Not enough storage for concurrent downloads".into());
        }
        session.unpause(&h).await.map_err(|e| e.to_string())
    }
}
