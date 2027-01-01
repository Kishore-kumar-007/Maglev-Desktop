//! A peer session only. No Android engine, secondary runtime or HTTP state.
mod history;
mod policy;
pub(super) mod storage;
use super::*;
use librqbit::{Session, SessionOptions, SessionPersistenceConfig};
pub use policy::{Policy, Rate, Rule};

type Cancellations = Mutex<HashMap<String, watch::Sender<bool>>>;
pub(super) struct TorrentAdapter(
    Arc<tokio::sync::OnceCell<Arc<Session>>>,
    Cancellations,
    Mutex<Policy>,
    PathBuf,
    Mutex<HashMap<usize, Instant>>,
    Mutex<HashMap<String, Instant>>,
);

impl TorrentAdapter {
    pub(super) fn attach(jobs: &Downloads, state: &Path) -> Self {
        let adapter = Self(
            Arc::new(tokio::sync::OnceCell::new()),
            Default::default(),
            Mutex::new(Policy::load(state)),
            state.to_owned(),
            Default::default(),
            Default::default(),
        );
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
        self.1.lock().clear();
        if let Some(s) = self.0.get() {
            history::save_session(&self.3, s, &self.2.lock());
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
    fn torrent_policy_blocked(&self) -> bool {
        self.jobs.blocked.lock().iter().any(|tag| tag != "desktop_queue")
    }
    pub(super) fn loaded_session(&self) -> Option<&Arc<Session>> {
        self.torrents.0.get()
    }
    pub fn torrents_initialized(&self) -> bool {
        self.torrents.0.get().is_some()
    }

    /// Explicit opt-in. DHT and inbound TCP listener off by default; no port mapping or LAN discovery.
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
                let _ = librqbit::try_increase_nofile_limit();
                let policy = self.torrents.2.lock().clone();
                let dht = policy.dht.then(librqbit::DhtSessionConfig::default);
                let listen = policy.listen.then(|| librqbit::ListenerOptions {
                    mode: librqbit::ListenerMode::TcpOnly,
                    listen_addr: (std::net::Ipv6Addr::UNSPECIFIED, policy.listen_port).into(),
                    enable_upnp_port_forwarding: false,
                    ..Default::default()
                });
                Session::new_with_opts(
                    folder.join("staging"),
                    SessionOptions {
                        file_gate: Some(Arc::new({
                            let state = folder.clone();
                            move |hash, root, paths, restore| {
                                storage::open(&state, hash, root, paths, restore)
                            }
                        })),
                        dht,
                        listen,
                        disable_local_service_discovery: true,
                        disable_trackers: false,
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
        self.torrent_holds.lock().remove(&id);
        self.start_torrent_locked(id).await
    }

    pub(super) async fn start_torrent_locked(&self, id: usize) -> Result<()> {
        if self.shutting_down.load(Ordering::SeqCst)
            || self.torrents.2.lock().offline
            || self.torrent_policy_blocked()
        {
            return Err("Torrent startup blocked by transfer policy".into());
        }
        let session = self.torrents.0.get().ok_or("No torrent session")?;
        let h = session
            .with_torrents(|all| all.filter_map(|(k, t)| (k == id).then(|| t.clone())).next())
            .ok_or("Unknown torrent")?;
        if !h.is_paused() || !matches!(h.stats().state, librqbit::TorrentStatsState::Paused) {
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
        self.torrents.2.lock().apply(session, &h)?;
        session
            .unpause(&h)
            .await
            .map_err(|_| "Unable to start torrent".to_string())?;
        self.save_torrent_history();
        Ok(())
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
        for d in info.iter_file_details().filter(|d| !d.attrs().padding) {
            if !d.filename.iter_components().all(|n| storage::component(&n)) {
                return Err("Unsafe path component".into());
            }
        }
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
        let mut total_bytes = 0u64;
        for f in &files {
            total_bytes = total_bytes
                .checked_add(f.length)
                .filter(|&n| n <= storage::MAX_TOTAL_PAYLOAD_BYTES)
                .ok_or("Aggregate torrent size exceeds safe limit (16 TiB)")?;
        }
        storage::validate(files.iter().map(|f| Path::new(&f.path))).map_err(|e| e.to_string())?;
        Ok(Metadata {
            info_hash: meta.info_hash.as_string(),
            name: info
                .name()
                .map(|n| n.into_owned())
                .unwrap_or_else(|| "Unnamed torrent".into()),
            total_bytes,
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

use librqbit::{api::TorrentIdOrHash, AddTorrent, AddTorrentOptions, AddTorrentResponse};
use std::net::SocketAddr;

#[derive(Clone)]
pub struct Preview {
    bytes: bytes::Bytes,
    peers: Vec<SocketAddr>,
    metadata: Metadata,
}
impl Preview {
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        let metadata = Desktop::inspect_metainfo(&data)?;
        Ok(Self {
            bytes: data.into(),
            peers: vec![],
            metadata,
        })
    }
    pub fn metadata(&self) -> &Metadata {
        &self.metadata
    }
}

struct Resolution<'a>(&'a Cancellations, String);
impl Drop for Resolution<'_> {
    fn drop(&mut self) {
        self.0.lock().remove(&self.1);
    }
}

impl Desktop {
    pub fn cancel_resolution(&self, hash: &str) {
        if let Some(tx) = self.torrents.1.lock().get(hash) {
            tx.send_replace(true);
        }
    }
    pub async fn resolve_magnet(&self, uri: String) -> Result<Preview> {
        self.resolve_from(uri, vec![], Duration::from_secs(90))
            .await
    }
    pub(super) async fn resolve_from(
        &self,
        uri: String,
        peers: Vec<SocketAddr>,
        limit: Duration,
    ) -> Result<Preview> {
        let hash = Self::magnet_hash(&uri)?;
        let (tx, mut rx) = watch::channel(false);
        {
            let mut active = self.torrents.1.lock();
            if active.contains_key(&hash) || active.len() >= 4 {
                return Err("Already resolving or too many requests".into());
            }
            active.insert(hash.clone(), tx);
        }
        let _registration = Resolution(&self.torrents.1, hash.clone());
        let work = async {
            if self.has_torrent(&hash).await? {
                return Err("Torrent already added".into());
            }
            if self.torrents.2.lock().offline || self.torrent_policy_blocked() {
                return Err("Network disabled".into());
            }
            let session = self.torrent_session().await?;
            let result = session
                .add_torrent(
                    AddTorrent::from_url(uri.trim().replacen(&uri.trim()[..7], "magnet:", 1)),
                    Some(AddTorrentOptions {
                        list_only: true,
                        initial_peers: Some(peers),
                        ..Default::default()
                    }),
                )
                .await
                .map_err(|_| "Could not resolve metadata. A reachable tracker is required.")?;
            let AddTorrentResponse::ListOnly(list) = result else {
                return Err("Unexpected metadata response".into());
            };
            let mut preview = Preview::parse(list.torrent_bytes.to_vec())?;
            if preview.metadata.info_hash != hash {
                return Err("Metadata hash mismatch".into());
            }
            preview.peers = list.seen_peers;
            Ok(preview)
        };
        tokio::select! {
            biased;
            _=rx.changed()=>Err("Resolution cancelled".into()),
            r=tokio::time::timeout(limit,work)=>r.map_err(|_|"Metadata timed out")?
        }
    }

    pub fn torrent_free(&self, parent: &Path) -> Option<u64> {
        self.jobs
            .admission_space(parent)
            .map(|s| s.free.saturating_sub(self.jobs.others_need(parent, None)))
    }
    pub async fn stage_torrent(
        &self,
        preview: &Preview,
        parent: &Path,
        folder: &str,
        indices: Vec<u32>,
    ) -> Result<usize> {
        let metadata = Self::inspect_metainfo(&preview.bytes)?;
        let bytes = Self::selected_bytes(&metadata, &indices)?;
        let base = parent.canonicalize().map_err(|e| {
            format!(
                "Cannot access torrent folder. {}",
                failures::storage_hint(e.kind())
            )
        })?;
        if base.starts_with(&self.state) || !parent.is_absolute() {
            return Err("Invalid destination".into());
        }
        let session = self.torrent_session().await?;
        let _gate = self.shutdown_lock.lock().await;
        if self.shutting_down.load(Ordering::SeqCst) {
            return Err("Closing".into());
        }
        if session.with_torrents(|all| {
            all.filter(|(_, t)| t.info_hash().as_string() == metadata.info_hash)
                .count()
                > 0
        }) {
            return Err("Torrent already added".into());
        }
        if !resume_fits_space(
            Some(bytes),
            0,
            self.jobs.others_need(parent, None),
            Some(self.jobs.admission_space(parent).ok_or(
                "Cannot check free space. Confirm the drive is connected and accessible.",
            )?),
            false,
        ) {
            return Err("Insufficient free space. Free space or select fewer files.".into());
        }
        let path = storage::reserve(parent, folder).map_err(|e| {
            format!(
                "Cannot create a new torrent folder: {e}. {}",
                failures::storage_hint(e.kind())
            )
        })?;
        let response = session
            .add_torrent(
                AddTorrent::from_bytes(preview.bytes.clone()),
                Some(AddTorrentOptions {
                    paused: true,
                    only_files: Some(indices.into_iter().map(|i| i as usize).collect()),
                    initial_peers: Some(preview.peers.clone()),
                    output_folder: Some(
                        path.to_str().ok_or("Invalid destination encoding")?.into(),
                    ),
                    ..Default::default()
                }),
            )
            .await
            .map_err(|_| "Failed to stage torrent. Check destination permissions.")?;
        let AddTorrentResponse::Added(_, h) = response else {
            return Err("Torrent already added".into());
        };
        self.torrents.2.lock().apply(session, &h)?;
        if h.wait_until_initialized().await.is_err() {
            session
                .delete(TorrentIdOrHash::Id(h.id()), false)
                .await
                .map_err(|_| "Staging failed. Remove the stopped record.")?;
            return Err(
                "Unsafe or unavailable destination. Check permissions and existing files.".into(),
            );
        }
        self.save_torrent_history();
        Ok(h.id())
    }
    pub async fn pause_torrent(&self, id: usize) -> Result<()> {
        let s = self.torrent_session().await?;
        let _gate = self.shutdown_lock.lock().await;
        if self.shutting_down.load(Ordering::SeqCst) {
            return Err("Closing".into());
        }
        let h = s.get(TorrentIdOrHash::Id(id)).ok_or("Unknown torrent")?;
        if self.torrent_holds.lock().remove(&id).is_some() && h.is_paused() {
            return Ok(());
        }
        s.pause(&h)
            .await
            .map_err(|_| "Could not pause torrent".to_string())?;
        self.torrents.5.lock().remove(&h.info_hash().as_string());
        self.save_torrent_history();
        Ok(())
    }
    pub async fn reannounce_torrent(&self, id: usize) -> Result<()> {
        let s = self.torrent_session().await?;
        let _gate = self.shutdown_lock.lock().await;
        if self.shutting_down.load(Ordering::SeqCst) || self.torrents.2.lock().offline {
            return Err("Torrent reannounce unavailable while offline or closing".into());
        }
        let h = s.get(TorrentIdOrHash::Id(id)).ok_or("Unknown torrent")?;
        if h.is_paused() || h.live().is_none() {
            return Err("Start the torrent before reannouncing".into());
        }
        {
            let mut last = self.torrents.4.lock();
            if let Some(prev) = last.get(&id) {
                let wait = Duration::from_secs(60).saturating_sub(prev.elapsed());
                if !wait.is_zero() {
                    return Err(format!("Wait {}s before reannouncing again", wait.as_secs().max(1)));
                }
            }
            last.insert(id, Instant::now());
        }
        let pause_res = s.pause(&h).await;
        if pause_res.is_err() {
            self.torrents.4.lock().remove(&id);
            return Err("Could not reannounce torrent".into());
        }
        let res = s.unpause(&h).await.map_err(|_| "Could not resume after reannounce".to_string());
        if res.is_err() {
            self.torrents.4.lock().remove(&id);
        }
        self.save_torrent_history();
        res
    }
    pub async fn update_torrent_trackers(
        &self,
        id: usize,
        add: Option<String>,
        remove: Option<String>,
    ) -> Result<Vec<String>> {
        let s = self.torrent_session().await?;
        let _gate = self.shutdown_lock.lock().await;
        if self.shutting_down.load(Ordering::SeqCst) {
            return Err("Closing".into());
        }
        let h = s.get(TorrentIdOrHash::Id(id)).ok_or("Unknown torrent")?;
        if h.with_metadata(|m| m.info.info().private).unwrap_or(false) {
            return Err("Private torrents cannot modify trackers".into());
        }
        let hash = h.info_hash().as_string();
        let mut policy = self.torrent_policy();
        let rule = policy.jobs.entry(hash).or_default();
        if let Some(url) = add {
            let valid = policy::validate_tracker_url(&url)?;
            rule.trackers_remove.retain(|x| !policy::tracker_matches_remove(&valid, &[x.clone()]));
            if !rule.trackers_add.contains(&valid) {
                if rule.trackers_add.len() >= 32 {
                    return Err("Maximum 32 added trackers per torrent".into());
                }
                rule.trackers_add.push(valid);
            }
        }
        if let Some(target) = remove {
            let trimmed = target.trim().to_string();
            if trimmed.is_empty() {
                return Err("Empty tracker identifier".into());
            }
            rule.trackers_add.retain(|u| !policy::tracker_matches_remove(u, &[trimmed.clone()]));
            if !rule.trackers_remove.contains(&trimmed) {
                if rule.trackers_remove.len() >= 64 {
                    return Err("Maximum 64 removed tracker entries".into());
                }
                rule.trackers_remove.push(trimmed);
            }
        }
        self.save_policy(&policy)?;
        policy.apply(s, &h)?;
        self.save_torrent_history();
        Ok(history::tracker_hosts(&h.trackers()))
    }
    pub async fn remove_torrent(&self, id: usize) -> Result<()> {
        let s = self.torrent_session().await?;
        let _gate = self.shutdown_lock.lock().await;
        if self.shutting_down.load(Ordering::SeqCst) {
            return Err("Closing".into());
        }
        // A new add of the same hash must not silently inherit seeding consent.
        let hash = self.managed(id)?.info_hash().as_string();
        self.torrent_holds.lock().remove(&id);
        self.torrents.4.lock().remove(&id);
        self.torrents.5.lock().remove(&hash);
        let mut policy = self.torrent_policy();
        if policy.jobs.remove(&hash).is_some() {
            self.save_policy(&policy)?;
        }
        s.delete(TorrentIdOrHash::Id(id), false)
            .await
            .map_err(|_| "Could not remove torrent".to_string())?;
        history::remove_hash(&self.state, &hash);
        Ok(())
    }
    pub fn save_torrent_history(&self) {
        if let Some(s) = self.torrents.0.get() {
            history::save_session(&self.state, s, &self.torrents.2.lock());
        }
    }
}

use serde_json::{json, Value};
impl Desktop {
    pub fn torrent_rows(&self) -> Vec<Value> {
        let Some(s) = self.torrents.0.get() else {
            return history::read_saved_rows(&self.state, &self.torrents.2.lock());
        };
        let handles = s.with_torrents(|all| all.map(|(_, h)| h.clone()).collect::<Vec<_>>());
        handles.into_iter().map(|h|{
            let st=h.stats();
            let live=st.live.as_ref();
            let peers=live.map(|l|&l.snapshot.peer_stats);
            let only=h.only_files().map(|v|v.into_iter().collect::<std::collections::HashSet<_>>());
            let (total,size,done)=h.with_metadata(|m|{
                let(mut total,mut size,mut done)=(0u64,0u64,0u64);
                for (i,f) in m.file_infos.iter().enumerate(){
                    if f.attrs.padding{continue}
                    total+=f.len;
                    if only.as_ref().is_none_or(|v|v.contains(&i)){
                        size+=f.len;
                        done+=st.file_progress.get(i).copied().unwrap_or_default().min(f.len);
                    }
                }
                (total,size,done)
            }).unwrap_or_default();
            let hash = h.info_hash().as_string();
            let is_private = h.with_metadata(|m| m.info.info().private).unwrap_or(false);
            let (target, seed_minutes) = {
                let p = self.torrents.2.lock();
                let r = p.jobs.get(&hash);
                (r.map_or(0, |x| x.seed_percent), r.map_or(0, |x| x.seed_minutes))
            };
            let ratio_open = target > 0 && (st.uploaded_bytes as u128) * 100 < (size as u128) * (target as u128);
            let seed_elapsed = if st.finished && live.is_some() && ratio_open {
                let mut started = self.torrents.5.lock();
                started.entry(hash.clone()).or_insert_with(Instant::now).elapsed()
            } else {
                self.torrents.5.lock().remove(&hash);
                Duration::ZERO
            };
            let time_open = seed_minutes == 0 || seed_elapsed < Duration::from_secs(u64::from(seed_minutes) * 60);
            let seed = ratio_open && time_open;
            let status = match st.state {
                librqbit::TorrentStatsState::Initializing { .. } => "Checking",
                librqbit::TorrentStatsState::Error => "Error",
                _ if st.finished && live.is_some() && seed => "Seeding",
                _ if st.finished => "Completed",
                _ if h.is_paused() => "Paused",
                _ => "Downloading",
            };
            let error = st.error.as_deref().map(history::sanitize_error).filter(|e| !e.is_empty());
            json!({"id":h.id(),"hash":hash,"name":h.name(),"folder":h.output_folder(),
                "total":total,"size":size,"done":done,"state":status,"uploaded":live.map(|_|st.uploaded_bytes),"seed":target,"seed_minutes":seed_minutes,"private":is_private,
                "down":live.map(|l|l.download_speed.as_bytes()),"up":live.map(|l|l.upload_speed.as_bytes()),
                "eta":live.and_then(|l|l.time_remaining.as_ref().map(|t|t.to_string())),
                "seeds":peers.map(|p|p.live_seeders),"peers":peers.map(|p|p.live),"known":peers.map(|p|p.seen),
                "live":live.is_some(),"saved":false,"was_active":false,"paused_reason":Value::Null,"error":error})
        }).collect()
    }
    fn managed(&self, id: usize) -> Result<Arc<librqbit::ManagedTorrent>> {
        self.torrents
            .0
            .get()
            .and_then(|s| s.get(TorrentIdOrHash::Id(id)))
            .ok_or("Unknown torrent".into())
    }
    pub fn torrent_folder(&self, id: usize) -> Result<PathBuf> {
        if let Some(h) = self
            .torrents
            .0
            .get()
            .and_then(|s| s.get(TorrentIdOrHash::Id(id)))
        {
            return Ok(h.output_folder().to_owned());
        }
        history::read_saved_rows(&self.state, &self.torrents.2.lock())
            .into_iter()
            .find(|r| r["id"] == id)
            .and_then(|r| r["folder"].as_str().map(PathBuf::from))
            .ok_or("Unknown torrent".into())
    }
    pub fn torrent_details(&self, id: usize) -> Result<Value> {
        let Some(session) = self.torrents.0.get() else {
            return history::read_saved_details(&self.state, id);
        };
        let h = session
            .get(TorrentIdOrHash::Id(id))
            .ok_or("Unknown torrent")?;
        let meta = h
            .with_metadata(|m| Self::inspect_metainfo(&m.torrent_bytes))
            .map_err(|_| "Metadata unavailable")??;
        let trackers = history::tracker_hosts(&h.trackers());
        let peers = h
            .live()
            .map(|l| {
                l.per_peer_stats_snapshot(Default::default())
                    .peers
                    .into_values()
                    .take(100)
                    .map(
                        |p| json!({"down":p.counters.fetched_bytes,"up":p.counters.uploaded_bytes}),
                    )
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let pieces = librqbit::Api::new(session.clone(), None)
            .api_dump_haves(TorrentIdOrHash::Id(id))
            .ok()
            .map(|(bits, count)| {
                let bins = bits[..count as usize]
                    .chunks((count as usize).div_ceil(256).max(1))
                    .map(|b| b.count_ones() as f64 / b.len() as f64)
                    .collect::<Vec<_>>();
                json!({"count":count,"bins":bins})
            });
        Ok(
            json!({"files":meta.files,"selected":h.only_files(),"progress":h.stats().file_progress,"trackers":trackers,"peers":peers,"pieces":pieces}),
        )
    }
}
