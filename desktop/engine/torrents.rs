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

use crate::types::{FileEntry, Metadata};
impl Desktop {
    /// Avoid exposing tracker and exact-source URLs in previews.
    pub fn magnet_hash(uri: &str) -> Result<String> {
        if uri.len() > 16384
            || !uri
                .trim()
                .get(..7)
                .is_some_and(|s| s.eq_ignore_ascii_case("magnet:"))
        {
            return Err("Expected magnet URI".into());
        }
        match crate::source::parse_source(uri) {
            Ok(crate::source::Source::Magnet(m)) => Ok(m.info_hash),
            _ => Err("Invalid magnet".into()),
        }
    }
    /// Parse local file bytes only. No session, network or payload writes.
    pub fn inspect_metainfo(bytes: &[u8]) -> Result<Metadata> {
        if bytes.len() > 16 * 1024 * 1024 {
            return Err("Metainfo exceeds 16 MiB".into());
        }
        let meta = librqbit::torrent_from_bytes(bytes).map_err(|_| "Invalid torrent")?;
        let info = meta.info.data.validate().map_err(|_| "Invalid metadata")?;
        let files: Vec<_> = info
            .iter_file_details()
            .enumerate()
            .filter(|(_, f)| !f.attrs().padding)
            .map(|(i, f)| FileEntry {
                index: i as u32,
                path: f.filename.to_string(),
                length: f.len,
            })
            .collect();
        if files.is_empty() {
            return Err("No selectable files".into());
        }
        Ok(Metadata {
            info_hash: meta.info_hash.as_string(),
            name: info
                .name()
                .map(|n| n.into_owned())
                .unwrap_or_else(|| "Unnamed torrent".into()),
            total_bytes: info.lengths().total_length(),
            files,
        })
    }
    pub fn selected_bytes(meta: &Metadata, indices: &[u32]) -> Result<u64> {
        let mut wanted: std::collections::HashSet<_> = indices.iter().copied().collect();
        if wanted.is_empty() || wanted.len() != indices.len() {
            return Err("Select distinct files".into());
        }
        let mut size = 0u64;
        for f in &meta.files {
            if wanted.remove(&f.index) {
                size = size.checked_add(f.length).ok_or("Selection too large")?
            }
        }
        if !wanted.is_empty() {
            return Err("Unknown file index".into());
        }
        Ok(size)
    }
    /// Includes restored entries. Unlike preview, explicitly opens the session.
    pub async fn has_torrent(&self, hash: &str) -> Result<bool> {
        let hash = crate::source::normalize_btih(hash).ok_or("Invalid info hash")?;
        Ok(self.torrent_session().await?.with_torrents(|all| {
            all.filter(|(_, h)| h.info_hash().as_string() == hash)
                .next()
                .is_some()
        }))
    }
}
