//! Single-owner desktop adapter. Caller supplies a multithreaded runtime.
use super::*;
use directories::ProjectDirs;
use std::fs;

pub struct Desktop {
    jobs: Arc<Downloads>,
    state: PathBuf,
    _owner: File,
}

pub type Result<T> = std::result::Result<T, String>;
fn failure(e: EngineError) -> String {
    format!("{:?}: {}", e.code, e.message)
}

impl Desktop {
    pub fn open(handle: Handle) -> Result<Self> {
        let state = std::env::var_os("MAGLEV_STATE_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                ProjectDirs::from("org", "Maglev", "Maglev").map(|p| p.data_local_dir().to_owned())
            })
            .ok_or("Cannot locate application data")?;
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder
            .recursive(true)
            .create(&state)
            .map_err(|e| e.to_string())?;
        let state = state.canonicalize().map_err(|e| e.to_string())?;
        let owner = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(state.join("owner.lock"))
            .map_err(|e| e.to_string())?;
        owner.try_lock().map_err(|e| {
            format!("Cannot lock state directory (another maglev process may own it): {e}")
        })?;
        let jobs = Downloads::http_only(handle, &state, &state, None, vec![]);
        if !jobs.save() {
            return Err("Cannot persist download state".into());
        }
        Ok(Self {
            jobs,
            state,
            _owner: owner,
        })
    }

    pub fn list(&self) -> Vec<Value> {
        self.jobs
            .snapshots()
            .into_iter()
            .map(|mut v| {
                let checked = self
                    .jobs
                    .update(v["id"].as_str().unwrap(), |r, _| r.checksum_required)
                    .unwrap_or(false);
                v.as_object_mut().unwrap().retain(|k, _| {
                    matches!(
                        k.as_str(),
                        "id" | "state"
                            | "folder"
                            | "name"
                            | "size"
                            | "downloaded"
                            | "down_bps"
                            | "eta"
                            | "segments_active"
                            | "error"
                            | "paused_by"
                            | "existing"
                    )
                });
                v["checked"] = json!(checked);
                v
            })
            .collect()
    }

    pub fn info(&self, id: &str) -> Result<Value> {
        self.list()
            .into_iter()
            .find(|v| v["id"] == id)
            .ok_or("Unknown download ID".into())
    }

    fn isolate(&self, id: &str) -> Result<()> {
        for v in self.list() {
            if v["id"] != id
                && matches!(
                    v["state"].as_str(),
                    Some("queued" | "verifying" | "downloading" | "resolving" | "paused")
                )
            {
                self.jobs
                    .pause(v["id"].as_str().unwrap())
                    .map_err(failure)?;
            }
        }
        Ok(())
    }

    pub fn validate_url(url: &str) -> Result<()> {
        let parsed = reqwest::Url::parse(url).map_err(|_| "Invalid HTTP(S) URL")?;
        if !matches!(parsed.scheme(), "http" | "https")
            || parsed.host_str().is_none()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err("Use HTTP(S) without embedded credentials".into());
        }
        let scheme_len = parsed.scheme().len();
        let has_valid_prefix = url
            .as_bytes()
            .get(..scheme_len)
            .is_some_and(|s| s.eq_ignore_ascii_case(parsed.scheme().as_bytes()))
            && url
                .get(scheme_len..)
                .is_some_and(|rest| rest.starts_with("://") && !rest.starts_with(":///"));
        if !has_valid_prefix {
            return Err("Invalid HTTP(S) URL".into());
        }
        Ok(())
    }

    pub fn add(
        &self,
        url: &str,
        folder: &Path,
        connections: u32,
        hash: Option<String>,
    ) -> Result<String> {
        Self::validate_url(url)?;
        fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        let folder = folder.canonicalize().map_err(|e| e.to_string())?;
        if folder.starts_with(&self.state) {
            return Err("Choose a destination outside application state".into());
        }
        self.isolate("")?;
        let opts = json!({"folder":folder,"segments":connections,"sort":false,"expected_hash":hash.map(|hex|json!({"alg":"sha256","hex":hex}))});
        let added = self.jobs.add(url, &opts.to_string()).map_err(failure)?;
        if added.refresh_link {
            return Err("Saved link requires fresh authorization".into());
        }
        Ok(added.id)
    }

    pub fn restart(&self, id: &str, retry: bool) -> Result<()> {
        let v = self.info(id)?;
        self.isolate(id)?;
        match (retry, v["state"].as_str()) {
            (true, Some("error")) => {
                self.jobs.retry(id).map_err(failure)?;
            }
            (false, Some("paused")) => {
                self.jobs.resume(id).map_err(failure)?;
            }
            (false, Some("queued" | "verifying")) => {}
            _ => return Err("Resume a paused or interrupted job, retry a failed job".into()),
        }
        self.jobs.pump();
        Ok(())
    }

    pub fn poll(&self, id: &str) -> Result<Value> {
        self.jobs.govern();
        let v = self.info(id)?;
        if let Some(kind) = v["existing"]["kind"].as_str() {
            self.jobs
                .resolve_existing(
                    id,
                    if kind == "finished" {
                        "again"
                    } else {
                        "again_beside"
                    },
                )
                .map_err(failure)?;
            return self.info(id);
        }
        Ok(v)
    }
    pub async fn stop(&self, id: &str) -> Result<()> {
        let turn = self
            .jobs
            .update(id, |_, live| live.turn.clone())
            .ok_or("Unknown download ID")?;
        self.jobs.pause(id).map_err(failure)?;
        self.jobs.shutdown();
        // Aborting a Tokio task cannot interrupt an in-flight blocking write.
        // Keep the process lock until that job has left its transfer section.
        let _idle = turn.lock().await;
        if !self.jobs.save() {
            return Err("Could not save download state".into());
        }
        Ok(())
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        self.jobs.shutdown()
    }
}
