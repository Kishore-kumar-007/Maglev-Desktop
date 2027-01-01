//! Admission control for the existing HTTP queue. The driver persists per-job
//! holds itself. Only the policy for future admissions needs separate storage.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueMode {
    Running,
    Paused,
    Stopped,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum QueueAction {
    Start,
    Pause,
    Resume,
    Stop,
    Retry,
    Disable,
    Enable,
    Skip,
    Force,
}

impl QueueMode {
    pub(super) fn load(state: &Path) -> Result<Self> {
        let path = state.join("http-queue.json");
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::Running),
            Ok(m) if m.is_file() && m.len() <= 64 => {
                serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
                    .map_err(|_| "Invalid HTTP queue policy".into())
            }
            _ => Err("Cannot safely read HTTP queue policy".into()),
        }
    }

    pub(super) fn tags(self) -> Vec<String> {
        if self == Self::Running {
            vec![]
        } else {
            vec!["desktop_queue".into()]
        }
    }
}

impl Desktop {
    pub(super) fn ensure_enabled(&self, id: &str) -> Result<()> {
        if self
            .jobs
            .inner
            .lock()
            .records
            .get(id)
            .is_some_and(|r| r.paused_tag.as_deref() == Some("disabled"))
        {
            return Err("Enable this download first.".into());
        }
        Ok(())
    }

    pub fn queue_mode(&self) -> QueueMode {
        *self.queue_mode.lock()
    }

    // Hold the admission barrier before taking a snapshot of workers to drain.
    // No lock protecting driver records may span an await.
    pub async fn control_queue(
        &self,
        op: QueueAction,
        selection: Option<Vec<String>>,
    ) -> Result<(usize, usize)> {
        let _command = self.shutdown_lock.lock().await;
        self.ensure_open()?;
        use QueueAction::*;
        let current = self.queue_mode();
        let global = selection.is_none();
        if global {
            let mode = match op {
                Start => QueueMode::Running,
                Resume if current == QueueMode::Paused => QueueMode::Running,
                Pause if current != QueueMode::Stopped => QueueMode::Paused,
                Stop => QueueMode::Stopped,
                _ => return Err("Use Start All to release a stopped queue".into()),
            };
            crate::meta::write_atomic(
                &self.state.join("http-queue.json"),
                &serde_json::to_vec(&mode).unwrap(),
            )
            .map_err(|e| format!("Cannot save HTTP queue policy: {e}"))?;
            {
                let _start = self.jobs.start_lock.lock();
                *self.jobs.blocked.lock() = mode.tags();
                for r in self.jobs.inner.lock().records.values_mut() {
                    r.allowed_anyway = false;
                }
                *self.queue_mode.lock() = mode;
            }
        } else if current != QueueMode::Running
            && matches!(op, Retry | Resume | Start | Force)
            && !(op == Start && current == QueueMode::Stopped)
        {
            return Err("Release the HTTP queue first".into());
        }
        let filter = selection.map(|ids| ids.into_iter().collect::<std::collections::HashSet<_>>());
        let mut rows: Vec<_> = self
            .jobs
            .inner
            .lock()
            .records
            .values()
            .filter(|r| filter.as_ref().is_none_or(|s| s.contains(&r.id)))
            .map(|r| {
                (
                    std::cmp::Reverse(r.priority),
                    r.added_at,
                    r.id.clone(),
                    r.state,
                    r.paused_tag.clone(),
                )
            })
            .collect();
        rows.sort_by(|a, b| (&a.0, a.1, &a.2).cmp(&(&b.0, b.1, &b.2)));
        let total = filter.as_ref().map_or(rows.len(), |s| s.len());
        let mut changed = 0;
        let mut turns = Vec::new();
        if global {
            self.jobs.govern();
        }
        if op == Force {
            let promote: Vec<_> = rows
                .iter()
                .filter(|(_, _, _, state, tag)| {
                    (*state == State::Queued || *state == State::Paused(PauseReason::User))
                        && tag.as_deref() != Some("disabled")
                })
                .map(|r| r.2.clone())
                .collect();
            if !promote.is_empty() {
                self.move_queue(&promote, QueueMove::Top)?;
            }
        }
        for (_, _, id, state, tag) in rows {
            let reason = tag.as_deref();
            let held = reason == Some("desktop_queue");
            if reason == Some("disabled") && op != Enable {
                continue;
            }
            match op {
                Enable if reason == Some("disabled") => {
                    self.jobs
                        .update(&id, |r, _| r.paused_tag = Some("user".into()));
                }
                Skip if state == State::Queued => {
                    if self
                        .jobs
                        .dispatch_if(&id, None, None, |rec, _| {
                            if rec.state != State::Queued || rec.start_paused {
                                return None;
                            }
                            rec.allowed_anyway = false;
                            Some(Event::UserPause)
                        })
                        .is_none()
                    {
                        continue;
                    }
                    self.jobs
                        .update(&id, |r, _| r.paused_tag = Some("skipped".into()));
                }
                Force if state == State::Queued => {}
                Force if state == State::Paused(PauseReason::User) => {
                    self.jobs.resume(&id).map_err(failure)?;
                }
                Start if global && reason == Some("skipped") => {
                    self.jobs.resume(&id).map_err(failure)?;
                }
                Disable | Pause | Stop
                    if matches!(state, State::Resolving | State::Downloading | State::Queued)
                        || (!global
                            && (held
                                || reason == Some("skipped")
                                || (op == Disable
                                    && state == State::Paused(PauseReason::User)))) =>
                {
                    if !global {
                        self.jobs.pause(&id).map_err(failure)?;
                        let marked = self.jobs.update(&id, |r, _| {
                            if r.state != State::Paused(PauseReason::User) {
                                return false;
                            }
                            r.paused_tag = Some(
                                match op {
                                    Disable => "disabled",
                                    Stop => "stopped",
                                    _ => "user",
                                }
                                .into(),
                            );
                            true
                        });
                        if marked != Some(true) {
                            continue;
                        }
                    }
                    if let Some(turn) = self.jobs.update(&id, |_, l| l.turn.clone()) {
                        turns.push((id, turn));
                    }
                }
                Start | Resume if global && held => {}
                Start | Resume if !global && matches!(state, State::Paused(_)) => {
                    if current == QueueMode::Stopped {
                        self.jobs.resume_anyway(&id).map_err(failure)?;
                    } else {
                        self.jobs.resume(&id).map_err(failure)?;
                    }
                }
                Retry if !global && matches!(state, State::Error(_)) => {
                    self.jobs.retry(&id).map_err(failure)?;
                }
                _ => continue,
            }
            changed += 1;
        }
        for (id, turn) in turns {
            let _idle = turn.lock().await;
            self.sync_sidecar_held(&id);
        }
        self.jobs.govern();
        if !self.jobs.save() {
            return Err("Cannot save HTTP queue state".into());
        }
        self.publish(true);
        Ok((changed, total - changed))
    }

    /// Never stitch sources based on name, length, or a validator from another origin.
    /// Use the same add pipeline and a fresh directory, preserving the old record.
    pub async fn restart_from_link(
        &self,
        id: &str,
        url: String,
        folder: PathBuf,
    ) -> Result<String> {
        let _command = self.shutdown_lock.lock().await;
        self.ensure_open()?;
        let original = self.info(id)?;
        if !matches!(original.state.as_str(), "error" | "needs_link")
            && original.paused_by.as_deref() != Some("user")
        {
            return Err("Manually pause the original download first.".into());
        }
        Self::validate_url(&url)?;
        if !folder.is_absolute() {
            return Err("Choose an absolute destination.".into());
        }
        let dest = folder
            .canonicalize()
            .map_err(|_| "Choose an existing empty folder.")?;
        if dest == Path::new(&original.folder)
            || fs::read_dir(&dest)
                .map_err(|_| "Cannot inspect destination.")?
                .next()
                .is_some()
        {
            return Err("Choose a different, empty folder to protect the original data.".into());
        }
        let sha256 = self.expected_digest(id);
        if original.checked && sha256.is_none() {
            return Err("Original checksum unavailable. Cannot safely restart.".into());
        }
        self.add_request(AddRequest {
            url,
            folder: dest,
            connections: Some(original.segments_requested.max(1)),
            sha256,
            priority: original.priority,
            start_paused: false,
        })
        .await
    }
}

impl Desktop {
    /// Session-local tickets refer to a particular handle, never just a reusable
    /// numeric ID. Seeding stops with the group but always needs explicit restart.
    pub async fn control_live_torrents(&self, op: QueueAction) -> Result<(usize, usize)> {
        use QueueAction::*;
        let _gate = self.shutdown_lock.lock().await;
        self.ensure_open()?;
        let Some(session) = self.loaded_session() else {
            return Ok((0, 0));
        };
        let handles = session.with_torrents(|all| all.map(|(_, h)| h.clone()).collect::<Vec<_>>());
        let total = handles.len();
        let mut changed = 0;
        let mut failed = 0;
        for h in handles {
            let id = h.id();
            let stats = h.stats();
            match op {
                Pause | Stop if stats.live.is_some() => {
                    if session.pause(&h).await.is_err() {
                        failed += 1;
                        continue;
                    }
                    if !h.stats().finished && !stats.finished {
                        self.torrent_holds
                            .lock()
                            .insert(id, (Arc::downgrade(&h), op == Stop));
                    }
                    changed += 1;
                }
                Stop => {
                    if let Some((_, stopped)) = self.torrent_holds.lock().get_mut(&id) {
                        *stopped = true;
                    }
                }
                Start | Resume if h.is_paused() && !stats.finished => {
                    let ours =
                        self.torrent_holds
                            .lock()
                            .get(&id)
                            .is_some_and(|(owner, stopped)| {
                                (!stopped || op == Start)
                                    && owner.upgrade().is_some_and(|x| Arc::ptr_eq(&x, &h))
                            });
                    if !ours {
                        continue;
                    }
                    if self.start_torrent_locked(id).await.is_err() {
                        failed += 1;
                        continue;
                    }
                    self.torrent_holds.lock().remove(&id);
                    changed += 1;
                }
                _ => {}
            }
        }
        if changed > 0 {
            self.save_torrent_history();
        }
        if failed > 0 {
            return Err(format!("Torrent action changed {changed}, failed on {failed}. Check networking, storage and torrent state."));
        }
        Ok((changed, total - changed))
    }
}
