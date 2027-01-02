//! Opt-in native desktop notifications. Never replay history or expose raw URLs.
use maglev_core::http_dl::driver::desktop::{
    archives::{ExtractRecord, ExtractState},
    events::JobSnapshot,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::Mutex,
    time::{Duration, Instant},
};

const MAX_TEXT_CHARS: usize = 120;
const MAX_TRACKED: usize = 2_000;
const DEDUP_WINDOW: Duration = Duration::from_secs(2);

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Options {
    pub enabled: bool,
    pub quiet: bool,
    pub completed: bool,
    pub failed: bool,
    pub extraction: bool,
    pub queue: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            enabled: false,
            quiet: false,
            completed: true,
            failed: true,
            extraction: true,
            queue: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub key: String,
    pub summary: String,
    pub body: String,
    pub urgent: bool,
}

#[derive(Default)]
struct State {
    seeded: bool,
    jobs: BTreeMap<String, String>,
    extractions: BTreeMap<String, ExtractState>,
    queue_mode: String,
    last_sent: BTreeMap<String, Instant>,
}

#[derive(Default)]
pub struct Notifier {
    state: Mutex<State>,
}

fn clean_text(raw: &str, max_chars: usize) -> String {
    let mut s = raw
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    for prefix in ["https://", "http://", "ftp://", "magnet:"] {
        if s.get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
        {
            return "download".into();
        }
    }
    let filtered: String = s
        .drain(..)
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect();
    let trimmed = filtered.trim();
    if trimmed.is_empty() {
        "download".into()
    } else {
        trimmed.to_string()
    }
}

fn job_label(job: &JobSnapshot) -> String {
    let base = std::path::Path::new(&job.name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&job.name);
    clean_text(base, 80)
}

fn should_send(last_sent: &mut BTreeMap<String, Instant>, key: &str, now: Instant) -> bool {
    last_sent.retain(|_, ts| now.saturating_duration_since(*ts) < Duration::from_secs(60));
    if let Some(prev) = last_sent.get(key) {
        if now.saturating_duration_since(*prev) < DEDUP_WINDOW {
            return false;
        }
    }
    if last_sent.len() >= MAX_TRACKED {
        last_sent.clear();
    }
    last_sent.insert(key.to_string(), now);
    true
}

impl Notifier {
    pub fn collect(
        &self,
        opts: &Options,
        jobs: &[JobSnapshot],
        extractions: &[ExtractRecord],
        queue_mode: &str,
        now: Instant,
    ) -> Vec<Notification> {
        let mut st = self.state.lock().unwrap();
        let emit = opts.enabled && !opts.quiet && st.seeded;

        let mut finished: Vec<String> = Vec::new();
        let mut failed: Vec<String> = Vec::new();
        let mut next_jobs = BTreeMap::new();
        for job in jobs.iter().take(MAX_TRACKED) {
            if emit {
                let prev = st.jobs.get(&job.id).map(String::as_str);
                if prev != Some(job.state.as_str()) {
                    match job.state.as_str() {
                        "finished" if opts.completed => finished.push(job_label(job)),
                        "error" if opts.failed => failed.push(job_label(job)),
                        _ => {}
                    }
                }
            }
            next_jobs.insert(job.id.clone(), job.state.clone());
        }

        let mut out = Vec::new();
        if emit && !finished.is_empty() {
            let (key, summary, body) = if finished.len() == 1 {
                (
                    format!("job:done:{}", finished[0]),
                    "Download finished".to_string(),
                    finished.remove(0),
                )
            } else {
                (
                    "job:done:batch".to_string(),
                    format!("{} downloads finished", finished.len()),
                    clean_text(
                        &finished[..finished.len().min(3)].join(", "),
                        MAX_TEXT_CHARS,
                    ),
                )
            };
            if should_send(&mut st.last_sent, &key, now) {
                out.push(Notification {
                    key,
                    summary,
                    body,
                    urgent: false,
                });
            }
        }
        if emit && !failed.is_empty() {
            let (key, summary, body) = if failed.len() == 1 {
                (
                    format!("job:err:{}", failed[0]),
                    "Download failed".to_string(),
                    failed.remove(0),
                )
            } else {
                (
                    "job:err:batch".to_string(),
                    format!("{} downloads failed", failed.len()),
                    clean_text(&failed[..failed.len().min(3)].join(", "), MAX_TEXT_CHARS),
                )
            };
            if should_send(&mut st.last_sent, &key, now) {
                out.push(Notification {
                    key,
                    summary,
                    body,
                    urgent: true,
                });
            }
        }

        let mut next_ext = BTreeMap::new();
        for rec in extractions.iter().take(MAX_TRACKED) {
            if emit && opts.extraction {
                let prev = st.extractions.get(&rec.job_id).copied();
                if prev != Some(rec.state) {
                    let archive_name = std::path::Path::new(&rec.archive_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("archive");
                    let name = clean_text(archive_name, 80);
                    let spec = match rec.state {
                        ExtractState::Completed => Some(("Extraction finished", name, false)),
                        ExtractState::PasswordRequired => Some(("Password required", name, true)),
                        ExtractState::Failed => Some(("Extraction failed", name, true)),
                        _ => None,
                    };
                    if let Some((summary, body, urgent)) = spec {
                        let key = format!("ext:{}:{:?}", rec.job_id, rec.state);
                        if should_send(&mut st.last_sent, &key, now) {
                            out.push(Notification {
                                key,
                                summary: summary.to_string(),
                                body,
                                urgent,
                            });
                        }
                    }
                }
            }
            next_ext.insert(rec.job_id.clone(), rec.state);
        }

        if emit && opts.queue && !st.queue_mode.is_empty() && st.queue_mode != queue_mode {
            let body = match queue_mode {
                "paused" => "HTTP queue paused",
                "stopped" => "HTTP queue stopped",
                _ => "HTTP queue running",
            };
            let key = format!("queue:{queue_mode}");
            if should_send(&mut st.last_sent, &key, now) {
                out.push(Notification {
                    key,
                    summary: "Queue status".to_string(),
                    body: body.to_string(),
                    urgent: false,
                });
            }
        }

        st.jobs = next_jobs;
        st.extractions = next_ext;
        st.queue_mode = queue_mode.to_string();
        st.seeded = true;
        out
    }

    pub fn notify(
        &self,
        opts: &Options,
        jobs: &[JobSnapshot],
        extractions: &[ExtractRecord],
        queue_mode: &str,
    ) {
        let notes = self.collect(opts, jobs, extractions, queue_mode, Instant::now());
        if !notes.is_empty() {
            dispatch(notes);
        }
    }
}

#[cfg(target_os = "linux")]
pub fn dispatch(notes: Vec<Notification>) {
    let _ = std::thread::Builder::new()
        .name("maglev-notify".into())
        .spawn(move || {
            use glib::variant::ToVariant;
            use gtk::gio;
            let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>)
            else {
                return;
            };
            for note in notes {
                let mut hints: BTreeMap<&str, glib::Variant> = BTreeMap::new();
                let urgency: u8 = if note.urgent { 2 } else { 1 };
                hints.insert("urgency", urgency.to_variant());
                hints.insert("desktop-entry", "org.maglev.desktop".to_variant());
                let actions: Vec<&str> = Vec::new();
                let params = (
                    "Maglev Desktop",
                    0u32,
                    "org.maglev.desktop",
                    note.summary.as_str(),
                    note.body.as_str(),
                    actions,
                    hints,
                    -1i32,
                )
                    .to_variant();
                let _ = bus.call_sync(
                    Some("org.freedesktop.Notifications"),
                    "/org/freedesktop/Notifications",
                    "org.freedesktop.Notifications",
                    "Notify",
                    Some(&params),
                    None,
                    gio::DBusCallFlags::NO_AUTO_START,
                    500,
                    None::<&gio::Cancellable>,
                );
            }
        });
}

#[cfg(not(target_os = "linux"))]
pub fn dispatch(_notes: Vec<Notification>) {}

#[cfg(test)]
mod tests {
    #[test]
    fn unicode_prefix_is_not_a_byte_boundary() {
        assert_eq!(clean_text("1234567大学.zip", 80), "1234567大学.zip");
        assert_eq!(clean_text("HTTPS://private.example/a", 80), "download");
    }
    use super::*;

    fn job(id: &str, name: &str, state: &str) -> JobSnapshot {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "name": name,
            "state": state,
            "downloaded": 0,
            "size": null,
            "down_bps": 0,
            "eta": null,
            "segments_active": 0,
            "segments_requested": 1,
            "queue_position": null,
            "priority": 0,
            "checked": false,
            "verified": false,
            "verification_state": "none",
            "error": null,
            "paused_by": null,
            "notice": null,
            "added_at": 0,
            "finished_at": null,
            "active_secs": 0,
            "url_display": "https://example.test/file?token=secret",
            "folder": "/tmp",
            "destination": "/tmp/out",
            "destination_dir": "/tmp"
        }))
        .unwrap()
    }

    fn ext(id: &str, path: &str, state: ExtractState) -> ExtractRecord {
        ExtractRecord {
            job_id: id.into(),
            archive_path: path.into(),
            dest_dir: "/tmp/out".into(),
            state,
            extracted_bytes: 0,
            total_bytes: 0,
            files_done: 0,
            files_total: 0,
            message: None,
            updated_at: 0,
            staging_dir: None,
        }
    }

    fn enabled() -> Options {
        Options {
            enabled: true,
            quiet: false,
            completed: true,
            failed: true,
            extraction: true,
            queue: true,
        }
    }

    #[test]
    fn seeds_without_replaying_history() {
        let n = Notifier::default();
        let t0 = Instant::now();
        let jobs = vec![
            job("1", "old.bin", "finished"),
            job("2", "bad.bin", "error"),
        ];
        let exts = vec![ext("1", "/tmp/old.zip", ExtractState::Completed)];
        assert!(n
            .collect(&enabled(), &jobs, &exts, "running", t0)
            .is_empty());
        assert!(n
            .collect(
                &enabled(),
                &jobs,
                &exts,
                "running",
                t0 + Duration::from_secs(5)
            )
            .is_empty());
    }

    #[test]
    fn groups_completions_and_sanitizes_single_events() {
        let n = Notifier::default();
        let t0 = Instant::now();
        let initial = vec![
            job("1", "a.bin", "downloading"),
            job("2", "b.bin", "downloading"),
            job(
                "3",
                "https://user:pass@secret.test/file?token=abc",
                "downloading",
            ),
        ];
        assert!(n
            .collect(&enabled(), &initial, &[], "running", t0)
            .is_empty());

        let batch = vec![
            job("1", "a.bin", "finished"),
            job("2", "b.bin", "finished"),
            job("3", "https://user:pass@secret.test/file?token=abc", "error"),
        ];
        let notes = n.collect(
            &enabled(),
            &batch,
            &[],
            "running",
            t0 + Duration::from_secs(3),
        );
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].summary, "2 downloads finished");
        assert_eq!(notes[0].body, "a.bin, b.bin");
        assert!(!notes[0].urgent);
        assert_eq!(notes[1].summary, "Download failed");
        assert!(!notes[1].body.contains("secret"));
        assert!(!notes[1].body.contains("token"));
        assert!(notes[1].urgent);
    }

    #[test]
    fn quiet_mode_and_dedup_prevent_spam_and_replay() {
        let n = Notifier::default();
        let t0 = Instant::now();
        let mut opts = enabled();
        let j1 = vec![job("1", "file.zip", "downloading")];
        assert!(n.collect(&opts, &j1, &[], "running", t0).is_empty());

        opts.quiet = true;
        let done = vec![job("1", "file.zip", "finished")];
        assert!(n
            .collect(&opts, &done, &[], "paused", t0 + Duration::from_secs(1))
            .is_empty());

        opts.quiet = false;
        assert!(n
            .collect(&opts, &done, &[], "paused", t0 + Duration::from_secs(2))
            .is_empty());

        // Queue flapping inside cooldown deduplicates.
        assert_eq!(
            n.collect(&opts, &done, &[], "stopped", t0 + Duration::from_secs(3))
                .len(),
            1
        );
        assert!(
            n.collect(&opts, &done, &[], "running", t0 + Duration::from_secs(3))
                .len()
                == 1
        );
        assert!(n
            .collect(&opts, &done, &[], "stopped", t0 + Duration::from_secs(3))
            .is_empty());
    }

    #[test]
    fn extraction_states_notify_once_per_transition() {
        let n = Notifier::default();
        let t0 = Instant::now();
        let start = vec![ext("e1", "/tmp/pkg.zip?sig=1", ExtractState::Extracting)];
        assert!(n.collect(&enabled(), &[], &start, "running", t0).is_empty());

        let pwd = vec![ext(
            "e1",
            "/tmp/pkg.zip?sig=1",
            ExtractState::PasswordRequired,
        )];
        let notes = n.collect(
            &enabled(),
            &[],
            &pwd,
            "running",
            t0 + Duration::from_secs(3),
        );
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].summary, "Password required");
        assert_eq!(notes[0].body, "pkg.zip");
        assert!(notes[0].urgent);

        assert!(n
            .collect(
                &enabled(),
                &[],
                &pwd,
                "running",
                t0 + Duration::from_secs(10)
            )
            .is_empty());
    }
}
