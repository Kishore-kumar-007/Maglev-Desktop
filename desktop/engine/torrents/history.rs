//! Read-only saved torrent history so restarts show persisted torrents without initializing networking.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const MAX_META_BYTES: u64 = 16 * 1024 * 1024;
const MAX_JSON_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct HistoryRecord {
    pub id: usize,
    pub hash: String,
    pub name: String,
    pub folder: PathBuf,
    pub total: u64,
    pub size: u64,
    pub done: u64,
    pub state: String,
    pub error: Option<String>,
    pub only_files: Option<Vec<usize>>,
    pub file_progress: Vec<u64>,
    pub seed: u32,
    pub was_active: bool,
    pub trackers: Vec<String>,
}

#[derive(Deserialize)]
struct SavedSessionDb {
    #[serde(default)]
    torrents: BTreeMap<usize, SavedSessionEntry>,
}

#[derive(Deserialize)]
struct SavedSessionEntry {
    info_hash: String,
    output_folder: PathBuf,
    #[serde(default)]
    only_files: Option<Vec<usize>>,
    #[serde(default)]
    trackers: Vec<String>,
}

fn torrents_dir(state: &Path) -> PathBuf {
    state.join("torrents")
}

fn history_file(state: &Path) -> PathBuf {
    torrents_dir(state).join("history.json")
}

fn read_bounded(path: &Path, limit: u64) -> Option<Vec<u8>> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    fs::read(path).ok()
}

pub(super) fn tracker_hosts(trackers: &[String]) -> Vec<String> {
    trackers
        .iter()
        .filter_map(|t| reqwest::Url::parse(t).ok()?.host_str().map(str::to_owned))
        .collect()
}

pub(super) fn load_map(state: &Path) -> BTreeMap<String, HistoryRecord> {
    read_bounded(&history_file(state), MAX_JSON_BYTES)
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub(super) fn save_map(state: &Path, map: &BTreeMap<String, HistoryRecord>) {
    let dir = torrents_dir(state);
    if !dir.is_dir() || dir.is_symlink() {
        return;
    }
    if let Ok(bytes) = serde_json::to_vec(map) {
        let _ = crate::meta::write_atomic(&history_file(state), &bytes);
    }
}

pub(super) fn remove_hash(state: &Path, hash: &str) {
    let mut map = load_map(state);
    if map.remove(hash).is_some() {
        save_map(state, &map);
    }
}

pub(super) fn sanitize_error(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control() || *c == ' ')
        .take(240)
        .collect::<String>()
        .trim()
        .to_string()
}

pub(super) fn save_session(state: &Path, session: &Session, policy: &Policy) {
    let existing = load_map(state);
    let handles = session.with_torrents(|all| all.map(|(_, h)| h.clone()).collect::<Vec<_>>());
    let mut out = BTreeMap::new();
    for h in handles {
        let hash = h.info_hash().as_string();
        let prev = existing.get(&hash);
        let st = h.stats();
        let live = st.live.as_ref();
        let only = h.only_files();
        let only_set = only.as_ref().map(|v| v.iter().copied().collect::<HashSet<_>>());
        let (total, size, done) = h
            .with_metadata(|m| {
                let (mut total, mut size, mut done) = (0u64, 0u64, 0u64);
                for (i, f) in m.file_infos.iter().enumerate() {
                    if f.attrs.padding {
                        continue;
                    }
                    total += f.len;
                    if only_set.as_ref().is_none_or(|v| v.contains(&i)) {
                        size += f.len;
                        done += st.file_progress.get(i).copied().unwrap_or_default().min(f.len);
                    }
                }
                (total, size, done)
            })
            .unwrap_or_else(|_| {
                (
                    prev.map_or(st.total_bytes, |p| p.total),
                    prev.map_or(st.total_bytes, |p| p.size),
                    prev.map_or(st.progress_bytes, |p| p.done),
                )
            });
        let target = policy.jobs.get(&hash).map_or(0, |rule| rule.seed_percent);
        let was_active = live.is_some() && !st.finished;
        let persisted_state = match st.state {
            librqbit::TorrentStatsState::Error => "Error",
            _ if st.finished || (size > 0 && done >= size && st.error.is_none()) => "Completed",
            _ => "Paused",
        };
        let error = st.error.as_deref().map(sanitize_error).filter(|e| !e.is_empty());
        out.insert(
            hash.clone(),
            HistoryRecord {
                id: h.id(),
                hash,
                name: h
                    .name()
                    .or_else(|| prev.map(|p| p.name.clone()))
                    .unwrap_or_default(),
                folder: h.output_folder().to_owned(),
                total,
                size,
                done,
                state: persisted_state.into(),
                error,
                only_files: only,
                file_progress: if st.file_progress.is_empty() {
                    prev.map(|p| p.file_progress.clone()).unwrap_or_default()
                } else {
                    st.file_progress
                },
                seed: target,
                was_active,
                trackers: tracker_hosts(&h.trackers()),
            },
        );
    }
    save_map(state, &out);
}

fn load_session_db(state: &Path) -> Option<SavedSessionDb> {
    let bytes = read_bounded(&torrents_dir(state).join("session.json"), MAX_JSON_BYTES)?;
    serde_json::from_slice(&bytes).ok()
}

fn bitv_progress(
    torrent_bytes: &[u8],
    bitv_path: &Path,
    only_files: Option<&[usize]>,
) -> (u64, Vec<u64>) {
    let Some(bitv) = read_bounded(bitv_path, MAX_JSON_BYTES) else {
        return (0, vec![]);
    };
    let Ok(meta) = librqbit::torrent_from_bytes(torrent_bytes) else {
        return (0, vec![]);
    };
    let Ok(info) = meta.info.data.validate() else {
        return (0, vec![]);
    };
    let piece_len = info.lengths().default_piece_length() as u64;
    if piece_len == 0 {
        return (0, vec![]);
    }
    let only_set: Option<HashSet<usize>> = only_files.map(|v| v.iter().copied().collect());
    let mut file_progress = Vec::new();
    let mut offset = 0u64;
    let mut done_selected = 0u64;
    for (idx, f) in info.iter_file_details().enumerate() {
        let len = f.len;
        if f.attrs().padding || len == 0 {
            file_progress.push(0);
            offset = offset.saturating_add(len);
            continue;
        }
        let start = offset;
        let end = offset.saturating_add(len);
        let first_piece = start / piece_len;
        let last_piece = (end - 1) / piece_len;
        let mut have = 0u64;
        for p in first_piece..=last_piece {
            let byte_idx = (p / 8) as usize;
            let bit_idx = 7 - (p % 8) as u8;
            if bitv.get(byte_idx).is_some_and(|b| (b >> bit_idx) & 1 == 1) {
                let ps = p.saturating_mul(piece_len);
                let pe = ps.saturating_add(piece_len);
                have = have.saturating_add(pe.min(end).saturating_sub(ps.max(start)));
            }
        }
        let capped = have.min(len);
        file_progress.push(capped);
        if only_set.as_ref().is_none_or(|s| s.contains(&idx)) {
            done_selected = done_selected.saturating_add(capped);
        }
        offset = end;
    }
    (done_selected, file_progress)
}

fn meta_fallback(
    state: &Path,
    hash: &str,
    only_files: Option<&[usize]>,
) -> Option<(Metadata, u64, u64, Vec<u64>)> {
    let dir = torrents_dir(state);
    let tbytes = read_bounded(&dir.join(format!("{hash}.torrent")), MAX_META_BYTES)?;
    let meta = Desktop::inspect_metainfo(&tbytes).ok()?;
    let only_set: Option<HashSet<usize>> = only_files.map(|v| v.iter().copied().collect());
    let size: u64 = meta
        .files
        .iter()
        .filter(|f| only_set.as_ref().is_none_or(|s| s.contains(&(f.index as usize))))
        .map(|f| f.length)
        .sum();
    let (done, file_progress) = bitv_progress(&tbytes, &dir.join(format!("{hash}.bitv")), only_files);
    Some((meta, size, done, file_progress))
}

pub(super) fn read_saved_rows(state: &Path, policy: &Policy) -> Vec<Value> {
    let Some(db) = load_session_db(state) else {
        return vec![];
    };
    if db.torrents.is_empty() {
        return vec![];
    }
    let history = load_map(state);
    let mut rows = Vec::with_capacity(db.torrents.len());
    for (id, entry) in db.torrents {
        let Some(hash) = crate::source::normalize_btih(&entry.info_hash) else {
            continue;
        };
        let hist = history.get(&hash);
        let fallback = if hist.is_none_or(|h| h.name.is_empty() || h.total == 0) {
            meta_fallback(state, &hash, entry.only_files.as_deref())
        } else {
            None
        };
        let name = hist
            .map(|h| h.name.clone())
            .filter(|n| !n.is_empty())
            .or_else(|| fallback.as_ref().map(|(m, ..)| m.name.clone()))
            .unwrap_or_else(|| hash.clone());
        let total = hist
            .map(|h| h.total)
            .filter(|&v| v > 0)
            .or_else(|| fallback.as_ref().map(|(m, ..)| m.total_bytes))
            .unwrap_or(0);
        let size = hist
            .map(|h| h.size)
            .filter(|&v| v > 0)
            .or_else(|| fallback.as_ref().map(|(_, s, ..)| *s))
            .unwrap_or(total);
        let done = hist
            .map(|h| h.done)
            .or_else(|| fallback.as_ref().map(|(_, _, d, _)| *d))
            .unwrap_or(0)
            .min(size.max(total));
        let was_active = hist.is_some_and(|h| h.was_active);
        let error = hist.and_then(|h| h.error.clone());
        let status = match hist.map(|h| h.state.as_str()) {
            Some("Error") => "Error",
            Some("Completed") => "Completed",
            _ if size > 0 && done >= size && error.is_none() => "Completed",
            _ => "Paused",
        };
        let target = policy.jobs.get(&hash).map_or(0, |rule| rule.seed_percent);
        let paused_reason = if status == "Paused" && was_active {
            Some("Stopped on exit")
        } else {
            None
        };
        rows.push(json!({
            "id": id,
            "hash": hash,
            "name": name,
            "folder": entry.output_folder,
            "total": total,
            "size": size,
            "done": done,
            "state": status,
            "uploaded": Value::Null,
            "seed": target,
            "down": Value::Null,
            "up": Value::Null,
            "eta": Value::Null,
            "seeds": Value::Null,
            "peers": Value::Null,
            "known": Value::Null,
            "live": false,
            "saved": true,
            "was_active": was_active,
            "paused_reason": paused_reason,
            "error": error,
        }));
    }
    rows
}

pub(super) fn read_saved_details(state: &Path, id: usize) -> Result<Value> {
    let db = load_session_db(state).ok_or("No saved torrent session")?;
    let entry = db.torrents.get(&id).ok_or("Unknown torrent")?;
    let hash = crate::source::normalize_btih(&entry.info_hash).ok_or("Invalid saved hash")?;
    let history = load_map(state);
    let hist = history.get(&hash);
    let (files, fallback_progress) = meta_fallback(state, &hash, entry.only_files.as_deref())
        .map(|(m, _, _, p)| (m.files, p))
        .ok_or("Metadata unavailable")?;
    let progress = hist
        .filter(|h| !h.file_progress.is_empty())
        .map(|h| h.file_progress.clone())
        .unwrap_or(fallback_progress);
    let trackers = if entry.trackers.is_empty() {
        hist.map(|h| h.trackers.clone()).unwrap_or_default()
    } else {
        tracker_hosts(&entry.trackers)
    };
    Ok(json!({
        "files": files,
        "selected": entry.only_files,
        "progress": progress,
        "trackers": trackers,
        "peers": [],
        "pieces": Value::Null,
        "saved": true,
        "error": hist.and_then(|h| h.error.clone()),
        "paused_reason": hist.and_then(|h| (h.was_active && h.state != "Completed" && h.state != "Error").then_some("Stopped on exit")),
    }))
}
