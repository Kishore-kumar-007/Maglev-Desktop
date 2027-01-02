//! Separate persisted staging store (`linkgrabber.json`) for inspecting candidate HTTP(S)
//! links before adding them to the active download queue.

use super::{AddRequest, Desktop, Result};
use crate::http_dl::content_disposition;
use crate::http_dl::driver::display_url;
use crate::http_dl::rules;
use crate::http_dl::share_link::{self, ResolveFail, ShareLink, ShareProblem};
use parking_lot::Mutex;
use reqwest::header::{ACCEPT_ENCODING, ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, COOKIE, LOCATION, RANGE};
use reqwest::{redirect::Policy, Client, Url};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::runtime::Handle;
use tokio::sync::{watch, Semaphore};
use tokio::task::AbortHandle;

const MAX_CONCURRENT_CHECKS: usize = 4;
const MAX_REDIRECTS: usize = 10;
const MAX_STAGED_LINKS: usize = 2000;
const MAX_URL_LEN: usize = 16384;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const PROBE_TIMEOUT: Duration = Duration::from_secs(15);
const USER_AGENT: &str = concat!("MaglevDesktop/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GrabStatus {
    Checking,
    Available,
    Unavailable,
    Unknown,
    AuthRequired,
    UnsupportedWebpage,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct StoredItem {
    id: String,
    url: String,
    filename: String,
    size: Option<u64>,
    content_type: Option<String>,
    resumable: Option<bool>,
    status: GrabStatus,
    detail: Option<String>,
    is_share_link: bool,
    expiring_hint: bool,
    source_kind: String,
    package_id: Option<String>,
    folder: String,
    added_at: i64,
    checked_at: Option<i64>,
}

impl Default for StoredItem {
    fn default() -> Self {
        Self {
            id: String::new(),
            url: String::new(),
            filename: "download".into(),
            size: None,
            content_type: None,
            resumable: None,
            status: GrabStatus::Unknown,
            detail: None,
            is_share_link: false,
            expiring_hint: false,
            source_kind: "http".into(),
            package_id: None,
            folder: String::new(),
            added_at: 0,
            checked_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct StoreData {
    next: u64,
    items: Vec<StoredItem>,
}

/// Public view returned to GUI/CLI callers. Never carries raw query parameters, cookies, or tokens.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StagedLinkView {
    pub id: String,
    pub url_display: String,
    pub host: String,
    pub filename: String,
    pub size: Option<u64>,
    pub content_type: Option<String>,
    pub resumable: Option<bool>,
    pub status: GrabStatus,
    pub detail: Option<String>,
    pub is_share_link: bool,
    pub expiring_hint: bool,
    pub duplicate_in_history: bool,
    pub source_kind: String,
    pub package_id: Option<String>,
    pub folder: String,
    pub added_at: i64,
    pub checked_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GrabAddResult {
    pub added_ids: Vec<String>,
    pub duplicate_staging: usize,
    pub duplicate_history: usize,
    pub rejected: Vec<GrabRejected>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrabRejected {
    pub line: usize,
    pub host: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GrabTransferResult {
    pub transferred_ids: Vec<String>,
    pub duplicates: usize,
    pub review: usize,
    pub download_ids: Vec<String>,
    pub errors: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GrabSnapshot {
    pub items: Vec<StagedLinkView>,
    pub checking: usize,
    pub seq: u64,
}

#[derive(Debug)]
struct ProbeOutcome {
    filename: Option<String>,
    size: Option<u64>,
    content_type: Option<String>,
    resumable: Option<bool>,
    status: GrabStatus,
    detail: Option<String>,
    expiring_hint: bool,
}

struct Inner {
    data: StoreData,
    seq: u64,
}

pub struct LinkGrabber {
    path: PathBuf,
    handle: Handle,
    client: OnceLock<Client>,
    local_client: OnceLock<Client>,
    sem: Arc<Semaphore>,
    inner: Mutex<Inner>,
    tasks: Mutex<HashMap<String, AbortHandle>>,
    tx: watch::Sender<u64>,
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn host_of(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_default()
}

fn has_expiring_hint(url: &str, is_share_link: bool) -> bool {
    if is_share_link || rules::has_secret_query(url) {
        return true;
    }
    let Ok(u) = Url::parse(url) else {
        return false;
    };
    u.query_pairs().any(|(k, _)| {
        let lk = k.to_ascii_lowercase();
        matches!(
            lk.as_str(),
            "exp" | "expire" | "expires" | "expiration" | "deadline" | "validto" | "e" | "x-amz-expires" | "x-goog-expires" | "st" | "se"
        )
    })
}

fn is_playlist_url(url: &str) -> bool {
    let Ok(u) = Url::parse(url) else {
        return false;
    };
    let p = u.path().to_ascii_lowercase();
    p.ends_with(".m3u8") || p.ends_with(".mpd")
}

fn is_unsupported_type(ctype: Option<&str>, cdisp: Option<&str>) -> bool {
    if cdisp.is_some_and(|d| {
        let ld = d.to_ascii_lowercase();
        ld.contains("attachment") || ld.contains("filename")
    }) {
        return false;
    }
    let Some(c) = ctype.map(|s| s.trim().to_ascii_lowercase()) else {
        return false;
    };
    let base = c.split(';').next().unwrap_or("").trim();
    matches!(
        base,
        "text/html"
            | "application/xhtml+xml"
            | "application/vnd.apple.mpegurl"
            | "application/x-mpegurl"
            | "audio/mpegurl"
            | "audio/x-mpegurl"
            | "application/dash+xml"
    ) || rules::is_page(Some(base))
}

fn build_client(scope: rules::LanScope) -> Result<Client> {
    Client::builder()
        .no_proxy()
        .dns_resolver(Arc::new(super::super::GuardedResolver { scope }))
        .redirect(Policy::none())
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(PROBE_TIMEOUT)
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| format!("Cannot build inspection HTTP client: {e}"))
}

fn header_str<'a>(resp: &'a reqwest::Response, name: reqwest::header::HeaderName) -> Option<&'a str> {
    resp.headers().get(name).and_then(|v| v.to_str().ok())
}

fn clean_detail(msg: &str) -> String {
    msg.chars()
        .filter(|c| !c.is_control())
        .take(240)
        .collect::<String>()
        .trim()
        .to_string()
}

fn filename_hint(url: &str) -> String {
    content_disposition::filename_from_url(url)
        .map(|n| content_disposition::sanitize_filename(&n))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| content_disposition::FALLBACK_NAME.to_string())
}

fn problem_outcome(problem: ShareProblem, msg: &str, expiring_hint: bool) -> ProbeOutcome {
    let status = match problem {
        ShareProblem::Private => GrabStatus::AuthRequired,
        ShareProblem::Gone => GrabStatus::Unavailable,
        ShareProblem::NotAFile | ShareProblem::Folder => GrabStatus::UnsupportedWebpage,
        ShareProblem::Quota | ShareProblem::Changed => GrabStatus::Failed,
    };
    ProbeOutcome {
        filename: None,
        size: None,
        content_type: None,
        resumable: None,
        status,
        detail: Some(clean_detail(msg)),
        expiring_hint,
    }
}

async fn send_following(
    client: &Client,
    start: &str,
    method: reqwest::Method,
    range_zero: bool,
    initial_cookie: Option<&str>,
) -> std::result::Result<(reqwest::Response, Url), ProbeOutcome> {
    let mut current = Url::parse(start).map_err(|_| ProbeOutcome {
        filename: None,
        size: None,
        content_type: None,
        resumable: None,
        status: GrabStatus::Failed,
        detail: Some("Invalid URL".into()),
        expiring_hint: false,
    })?;
    let mut hops = 0usize;
    loop {
        let mut req = client
            .request(method.clone(), current.clone())
            .header(ACCEPT_ENCODING, "identity");
        if range_zero {
            req = req.header(RANGE, "bytes=0-0");
        }
        // Only send resolved share-link cookies on the first hop, matching share_link::resolve semantics.
        if hops == 0 {
            if let Some(c) = initial_cookie {
                req = req.header(COOKIE, c);
            }
        }
        let resp = req.send().await.map_err(|e| {
            let detail = if e.is_timeout() {
                "Connection timed out"
            } else if e.is_connect() {
                "Could not connect to host"
            } else {
                "Network error while inspecting link"
            };
            ProbeOutcome {
                filename: None,
                size: None,
                content_type: None,
                resumable: None,
                status: GrabStatus::Failed,
                detail: Some(detail.into()),
                expiring_hint: false,
            }
        })?;
        let status = resp.status().as_u16();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            if hops >= MAX_REDIRECTS {
                return Err(ProbeOutcome {
                    filename: None,
                    size: None,
                    content_type: None,
                    resumable: None,
                    status: GrabStatus::Failed,
                    detail: Some("Too many redirects".into()),
                    expiring_hint: false,
                });
            }
            let Some(loc) = header_str(&resp, LOCATION) else {
                return Err(ProbeOutcome {
                    filename: None,
                    size: None,
                    content_type: None,
                    resumable: None,
                    status: GrabStatus::Failed,
                    detail: Some(format!("HTTP {status} redirect without Location")),
                    expiring_hint: false,
                });
            };
            let next = current.join(loc.trim()).ok();
            let Some(next) = next else {
                return Err(ProbeOutcome {
                    filename: None,
                    size: None,
                    content_type: None,
                    resumable: None,
                    status: GrabStatus::Failed,
                    detail: Some("Invalid redirect URL".into()),
                    expiring_hint: false,
                });
            };
            if Desktop::validate_url(next.as_str()).is_err()
                || (current.scheme() == "https" && next.scheme() == "http")
                || !rules::redirect_host_allowed(
                    current.host_str().unwrap_or(""),
                    next.host_str().unwrap_or(""),
                )
            {
                return Err(ProbeOutcome {
                    filename: None,
                    size: None,
                    content_type: None,
                    resumable: None,
                    status: GrabStatus::Failed,
                    detail: Some("Blocked unsafe redirect target".into()),
                    expiring_hint: false,
                });
            }
            drop(resp);
            current = next;
            hops += 1;
            continue;
        }
        return Ok((resp, current));
    }
}

fn classify_headers(
    status: u16,
    resp: &reqwest::Response,
    final_url: &Url,
    from_range: bool,
    expiring_hint: bool,
) -> ProbeOutcome {
    let ctype = header_str(resp, CONTENT_TYPE).map(|s| s.split(';').next().unwrap_or(s).trim().to_string());
    let cdisp = header_str(resp, CONTENT_DISPOSITION);
    let chosen = content_disposition::choose_name(cdisp, final_url.as_str());
    let filename = (chosen != content_disposition::FALLBACK_NAME).then_some(chosen);
    let crange = header_str(resp, CONTENT_RANGE);
    let clen = header_str(resp, CONTENT_LENGTH).and_then(|v| v.trim().parse::<u64>().ok());
    let aranges = header_str(resp, ACCEPT_RANGES).map(|v| v.to_ascii_lowercase());
    let expiring = expiring_hint || has_expiring_hint(final_url.as_str(), false);

    match status {
        401 | 403 => ProbeOutcome {
            filename,
            size: None,
            content_type: ctype,
            resumable: None,
            status: GrabStatus::AuthRequired,
            detail: Some(format!("HTTP {status} authentication or access required")),
            expiring_hint: expiring,
        },
        404 | 410 => ProbeOutcome {
            filename,
            size: None,
            content_type: ctype,
            resumable: None,
            status: GrabStatus::Unavailable,
            detail: Some(format!("HTTP {status} not found")),
            expiring_hint: expiring,
        },
        429 => ProbeOutcome {
            filename,
            size: None,
            content_type: ctype,
            resumable: None,
            status: GrabStatus::Unknown,
            detail: Some("HTTP 429 rate limited; try again later".into()),
            expiring_hint: expiring,
        },
        200 | 206 => {
            if is_unsupported_type(ctype.as_deref(), cdisp) || is_playlist_url(final_url.as_str()) {
                return ProbeOutcome {
                    filename,
                    size: None,
                    content_type: ctype,
                    resumable: None,
                    status: GrabStatus::UnsupportedWebpage,
                    detail: Some("Webpage or streaming playlist; direct files only".into()),
                    expiring_hint: expiring,
                };
            }
            let (size, resumable, detail) = if status == 206 {
                let total = crange.and_then(rules::parse_content_range).and_then(|(_, _, t)| t);
                let note = if from_range {
                    Some("Available (verified via 1-byte Range probe)".into())
                } else {
                    None
                };
                (total.or(clen), Some(true), note)
            } else {
                let resumable = if from_range {
                    Some(false)
                } else {
                    aranges.as_deref().and_then(|v| {
                        if v.contains("bytes") {
                            Some(true)
                        } else if v.contains("none") {
                            Some(false)
                        } else {
                            None
                        }
                    })
                };
                let note = from_range.then(|| "Server ignored Range probe; stopped after headers".into());
                (clen, resumable, note)
            };
            let is_file = share_link::is_file_answer(ctype.as_deref(), cdisp)
                || status == 206
                || size.is_some();
            ProbeOutcome {
                filename,
                size,
                content_type: ctype,
                resumable,
                status: if is_file {
                    GrabStatus::Available
                } else {
                    GrabStatus::Unknown
                },
                detail: if is_file {
                    detail
                } else {
                    Some("Server did not report file type or size".into())
                },
                expiring_hint: expiring,
            }
        }
        _ => ProbeOutcome {
            filename,
            size: None,
            content_type: ctype,
            resumable: None,
            status: GrabStatus::Failed,
            detail: Some(format!("HTTP {status}")),
            expiring_hint: expiring,
        },
    }
}

async fn probe_target(
    client: &Client,
    url: &str,
    cookie: Option<&str>,
    expiring_hint: bool,
) -> ProbeOutcome {
    if is_playlist_url(url) {
        return ProbeOutcome {
            filename: None,
            size: None,
            content_type: None,
            resumable: None,
            status: GrabStatus::UnsupportedWebpage,
            detail: Some("Streaming playlist requires media extraction (unsupported)".into()),
            expiring_hint,
        };
    }

    // Step 1: bounded HEAD probe.
    match send_following(client, url, reqwest::Method::HEAD, false, cookie).await {
        Ok((resp, final_url)) => {
            let status = resp.status().as_u16();
            // Retry with a 1-byte Range GET when HEAD is rejected or gives no size/type clue.
            let need_range = matches!(status, 400 | 403 | 405 | 501)
                || (status == 200
                    && header_str(&resp, CONTENT_LENGTH).is_none()
                    && !is_unsupported_type(
                        header_str(&resp, CONTENT_TYPE),
                        header_str(&resp, CONTENT_DISPOSITION),
                    ));
            if !need_range {
                let out = classify_headers(status, &resp, &final_url, false, expiring_hint);
                drop(resp);
                return out;
            }
            drop(resp);
        }
        Err(err) => {
            // If HEAD failed only on network/redirect safety, do not spam a second request.
            if err.detail.as_deref() == Some("Blocked unsafe redirect target")
                || err.detail.as_deref() == Some("Too many redirects")
            {
                return err;
            }
        }
    }

    // Step 2: 1-byte Range GET. Always drop the response immediately after inspecting headers
    // so servers that ignore Range and answer 200 OK never stream unbounded bodies.
    match send_following(client, url, reqwest::Method::GET, true, cookie).await {
        Ok((resp, final_url)) => {
            let status = resp.status().as_u16();
            let out = classify_headers(status, &resp, &final_url, true, expiring_hint);
            drop(resp);
            out
        }
        Err(mut err) => {
            err.expiring_hint = err.expiring_hint || expiring_hint;
            err
        }
    }
}

async fn inspect_url(client: &Client, url: &str, is_share_link: bool) -> ProbeOutcome {
    let base_expiring = has_expiring_hint(url, is_share_link);
    if let Some(share) = share_link::recognise(url) {
        if let ShareLink::NoFile(problem, msg) = share {
            return problem_outcome(problem, msg, base_expiring);
        }
        let dl_client = crate::http_dl::client::Client::plain(client.clone());
        return match share_link::resolve(&dl_client, &share, Some(USER_AGENT), None).await {
            Ok(resolved) => {
                probe_target(client, &resolved.url, resolved.cookie.as_deref(), true).await
            }
            Err(ResolveFail::Problem(problem, msg)) => problem_outcome(problem, msg, true),
            Err(ResolveFail::Status(401 | 403, _)) => ProbeOutcome {
                filename: None,
                size: None,
                content_type: None,
                resumable: None,
                status: GrabStatus::AuthRequired,
                detail: Some("Share host requires authentication".into()),
                expiring_hint: true,
            },
            Err(ResolveFail::Status(404 | 410, _)) => ProbeOutcome {
                filename: None,
                size: None,
                content_type: None,
                resumable: None,
                status: GrabStatus::Unavailable,
                detail: Some("Share link file not found".into()),
                expiring_hint: true,
            },
            Err(ResolveFail::Status(s, _)) => ProbeOutcome {
                filename: None,
                size: None,
                content_type: None,
                resumable: None,
                status: GrabStatus::Failed,
                detail: Some(format!("Share host returned HTTP {s}")),
                expiring_hint: true,
            },
            Err(ResolveFail::TimedOut) => ProbeOutcome {
                filename: None,
                size: None,
                content_type: None,
                resumable: None,
                status: GrabStatus::Failed,
                detail: Some("Share link inspection timed out".into()),
                expiring_hint: true,
            },
            Err(ResolveFail::Send(_)) => ProbeOutcome {
                filename: None,
                size: None,
                content_type: None,
                resumable: None,
                status: GrabStatus::Failed,
                detail: Some("Network error while inspecting share link".into()),
                expiring_hint: true,
            },
        };
    }
    probe_target(client, url, None, base_expiring).await
}

impl LinkGrabber {
    pub fn open(state_dir: &Path, handle: Handle) -> Result<Self> {
        let path = state_dir.join("linkgrabber.json");
        let mut data: StoreData = match fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(parsed) => parsed,
                Err(_) => {
                    let backup = path.with_extension(format!("invalid-{}", std::process::id()));
                    fs::hard_link(&path, backup)
                        .map_err(|_| "Cannot preserve unreadable LinkGrabber history. Original retained.")?;
                    fs::remove_file(&path)
                        .map_err(|_| "Cannot reset unreadable LinkGrabber history. Backup retained.")?;
                    StoreData::default()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => StoreData::default(),
            Err(e) => return Err(format!("Cannot read linkgrabber state: {e}")),
        };
        // Never leave items stuck in Checking after an app restart.
        let mut normalized = false;
        for item in &mut data.items {
            if item.status == GrabStatus::Checking {
                item.status = GrabStatus::Unknown;
                item.detail = Some("Inspection interrupted; click Recheck".into());
                normalized = true;
            }
            if item.source_kind.is_empty() {
                item.source_kind = "http".into();
            }
        }
        let (tx, _) = watch::channel(0u64);
        let grabber = Self {
            path,
            handle,
            client: OnceLock::new(),
            local_client: OnceLock::new(),
            sem: Arc::new(Semaphore::new(MAX_CONCURRENT_CHECKS)),
            inner: Mutex::new(Inner { data, seq: 0 }),
            tasks: Mutex::new(HashMap::new()),
            tx,
        };
        if normalized {
            grabber.persist()?;
        }
        Ok(grabber)
    }

    fn http_client(&self, url: &str) -> Result<Client> {
        let scope = rules::LanScope::for_host(&super::super::host_of(url), false, &[]);
        let pool = match scope {
            rules::LanScope::LanOrigin => &self.local_client,
            _ => &self.client,
        };
        if let Some(c) = pool.get() {
            return Ok(c.clone());
        }
        let built = build_client(scope)?;
        let _ = pool.set(built.clone());
        Ok(pool.get().cloned().unwrap_or(built))
    }

    /// Explicit transient inspection. No staging, share resolver or browser credentials.
    pub async fn inspect_resource(&self, url: &str) -> Result<String> {
        Desktop::validate_url(url)?;
        let _permit = self.sem.acquire().await.map_err(|_| "Inspection closed")?;
        let client = self.http_client(url)?;
        let info = tokio::time::timeout(
            PROBE_TIMEOUT + Duration::from_secs(2),
            probe_target(&client, url, None, has_expiring_hint(url, false)),
        )
        .await
        .map_err(|_| "Inspection timed out")?;
        let status = match info.status {
            GrabStatus::Available => "Available",
            GrabStatus::Unavailable => "Unavailable",
            GrabStatus::AuthRequired => "Authentication required",
            GrabStatus::UnsupportedWebpage => "Unsupported page or stream",
            _ => "Unable to verify",
        };
        let mime = info.content_type.as_deref().filter(|m| {
            m.len() <= 96 && m.chars().all(|c| c.is_ascii_alphanumeric() || "/-+.".contains(c))
        }).unwrap_or("Type unknown");
        let resume = match info.resumable {
            Some(true) => "Resume supported",
            Some(false) => "No range support",
            None => "Resume unknown",
        };
        let size = info.size.map(|n| format!("{n} B")).unwrap_or_else(|| "Size unknown".into());
        let expiry = if info.expiring_hint { " · May expire" } else { "" };
        Ok(format!("{status} · {mime} · {size} · {resume}{expiry}"))
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.tx.subscribe()
    }

    fn persist_locked(path: &Path, data: &StoreData) -> Result<()> {
        let bytes = serde_json::to_vec(data).map_err(|e| e.to_string())?;
        crate::meta::write_atomic(path, &bytes).map_err(|e| e.to_string())
    }

    fn persist(&self) -> Result<()> {
        let data = self.inner.lock().data.clone();
        Self::persist_locked(&self.path, &data)
    }

    fn bump(&self) {
        let seq = {
            let mut g = self.inner.lock();
            g.seq += 1;
            g.seq
        };
        let _ = self.tx.send(seq);
    }

    pub fn count(&self) -> usize {
        self.inner.lock().data.items.len()
    }

    pub fn snapshot(&self, existing_urls: &HashSet<String>) -> GrabSnapshot {
        let g = self.inner.lock();
        let mut checking = 0usize;
        let items = g
            .data
            .items
            .iter()
            .map(|it| {
                if it.status == GrabStatus::Checking {
                    checking += 1;
                }
                StagedLinkView {
                    id: it.id.clone(),
                    url_display: display_url(&it.url),
                    host: host_of(&it.url),
                    filename: it.filename.clone(),
                    size: it.size,
                    content_type: it.content_type.clone(),
                    resumable: it.resumable,
                    status: it.status,
                    detail: it.detail.clone(),
                    is_share_link: it.is_share_link,
                    expiring_hint: it.expiring_hint,
                    duplicate_in_history: existing_urls.contains(&it.url),
                    source_kind: it.source_kind.clone(),
                    package_id: it.package_id.clone(),
                    folder: it.folder.clone(),
                    added_at: it.added_at,
                    checked_at: it.checked_at,
                }
            })
            .collect();
        GrabSnapshot {
            items,
            checking,
            seq: g.seq,
        }
    }

    pub fn add_links(
        self: &Arc<Self>,
        raw_text: &str,
        package_id: Option<String>,
        folder: PathBuf,
        existing_urls: &HashSet<String>,
    ) -> Result<GrabAddResult> {
        self.stage(raw_text, package_id, folder, existing_urls, true)
    }

    /// External input must not trigger probes or mark a file available.
    pub fn stage_unchecked(
        self: &Arc<Self>,
        links: &[String],
        folder: PathBuf,
        existing_urls: &HashSet<String>,
    ) -> Result<GrabAddResult> {
        for url in links { Desktop::validate_url(url)?; }
        self.stage(&links.join("\n"), None, folder, existing_urls, false)
    }

    fn stage(
        self: &Arc<Self>,
        raw_text: &str,
        package_id: Option<String>,
        folder: PathBuf,
        existing_urls: &HashSet<String>,
        inspect: bool,
    ) -> Result<GrabAddResult> {
        if !folder.is_absolute() {
            return Err("Choose an absolute destination folder".into());
        }
        let folder_str = folder.to_string_lossy().into_owned();
        let mut result = GrabAddResult::default();
        let mut to_inspect: Vec<(String, String, bool)> = Vec::new();
        {
            let mut g = self.inner.lock();
            let original = (g.data.next, g.data.items.len());
            let mut seen: HashSet<String> = g.data.items.iter().map(|i| i.url.clone()).collect();
            let added_at = now_unix();
            for (idx, raw) in raw_text.lines().enumerate() {
                let url = raw.trim();
                if url.is_empty() {
                    continue;
                }
                if url.len() > MAX_URL_LEN {
                    result.rejected.push(GrabRejected {
                        line: idx + 1,
                        host: String::new(),
                        reason: "Link exceeds maximum length".into(),
                    });
                    continue;
                }
                if let Err(reason) = Desktop::validate_url(url) {
                    result.rejected.push(GrabRejected {
                        line: idx + 1,
                        host: host_of(url),
                        reason,
                    });
                    continue;
                }
                if !seen.insert(url.to_string()) {
                    result.duplicate_staging += 1;
                    continue;
                }
                if existing_urls.contains(url) {
                    result.duplicate_history += 1;
                    if !inspect { continue; }
                }
                if g.data.items.len() >= MAX_STAGED_LINKS {
                    result.rejected.push(GrabRejected {
                        line: idx + 1,
                        host: host_of(url),
                        reason: format!("LinkGrabber limit reached ({MAX_STAGED_LINKS})"),
                    });
                    break;
                }
                g.data.next = g.data.next.checked_add(1).ok_or("LinkGrabber ID limit")?;
                let id = format!("lg-{}", g.data.next);
                let is_share = share_link::is_share_link(url);
                let expiring = has_expiring_hint(url, is_share);
                g.data.items.push(StoredItem {
                    id: id.clone(),
                    url: url.to_string(),
                    filename: filename_hint(url),
                    size: None,
                    content_type: None,
                    resumable: None,
                    status: if inspect { GrabStatus::Checking } else { GrabStatus::Unknown },
                    detail: (!inspect).then(|| "Review source before checking".into()),
                    is_share_link: is_share,
                    expiring_hint: expiring,
                    source_kind: "http".into(),
                    package_id: package_id.clone(),
                    folder: folder_str.clone(),
                    added_at,
                    checked_at: None,
                });
                result.added_ids.push(id.clone());
                to_inspect.push((id, url.to_string(), is_share));
            }
            if let Err(err) = Self::persist_locked(&self.path, &g.data) {
                g.data.next = original.0;
                g.data.items.truncate(original.1);
                return Err(err);
            }
        }
        if !to_inspect.is_empty() {
            self.bump();
            if inspect { self.spawn_checks(to_inspect); }
        }
        Ok(result)
    }

    pub fn recheck(self: &Arc<Self>, ids: &[String]) -> Result<usize> {
        let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
        let all = wanted.is_empty();
        let mut to_inspect = Vec::new();
        {
            let mut g = self.inner.lock();
            for item in &mut g.data.items {
                if all || wanted.contains(item.id.as_str()) {
                    item.status = GrabStatus::Checking;
                    item.detail = None;
                    to_inspect.push((item.id.clone(), item.url.clone(), item.is_share_link));
                }
            }
            Self::persist_locked(&self.path, &g.data)?;
        }
        let n = to_inspect.len();
        if n > 0 {
            self.cancel_ids(&to_inspect.iter().map(|(id, _, _)| id.clone()).collect::<Vec<_>>());
            self.bump();
            self.spawn_checks(to_inspect);
        }
        Ok(n)
    }

    fn spawn_checks(self: &Arc<Self>, jobs: Vec<(String, String, bool)>) {
        for (id, url, is_share) in jobs {
            let client = match self.http_client(&url) {
                Ok(c) => c,
                Err(detail) => {
                    self.finish_check(&id, ProbeOutcome {
                        filename: None, size: None, content_type: None, resumable: None,
                        status: GrabStatus::Failed, detail: Some(detail),
                        expiring_hint: has_expiring_hint(&url, is_share),
                    });
                    continue;
                }
            };
            let me = Arc::clone(self);
            let sem = Arc::clone(&self.sem);
            let id_key = id.clone();
            let jh = self.handle.spawn(async move {
                let Ok(_permit) = sem.acquire_owned().await else {
                    return;
                };
                let outcome = tokio::time::timeout(
                    PROBE_TIMEOUT + Duration::from_secs(2),
                    inspect_url(&client, &url, is_share),
                )
                .await
                .unwrap_or_else(|_| ProbeOutcome {
                    filename: None,
                    size: None,
                    content_type: None,
                    resumable: None,
                    status: GrabStatus::Failed,
                    detail: Some("Inspection timed out".into()),
                    expiring_hint: has_expiring_hint(&url, is_share),
                });
                me.finish_check(&id, outcome);
            });
            self.tasks.lock().insert(id_key, jh.abort_handle());
        }
    }

    fn finish_check(&self, id: &str, outcome: ProbeOutcome) {
        self.tasks.lock().remove(id);
        let changed = {
            let mut g = self.inner.lock();
            let Some(item) = g.data.items.iter_mut().find(|i| i.id == id) else {
                return;
            };
            if let Some(name) = outcome.filename {
                item.filename = name;
            }
            item.size = outcome.size;
            item.content_type = outcome.content_type;
            item.resumable = outcome.resumable;
            item.status = outcome.status;
            item.detail = outcome.detail;
            item.expiring_hint = item.expiring_hint || outcome.expiring_hint;
            item.checked_at = Some(now_unix());
            let _ = Self::persist_locked(&self.path, &g.data);
            true
        };
        if changed {
            self.bump();
        }
    }

    fn cancel_ids(&self, ids: &[String]) {
        let mut tasks = self.tasks.lock();
        for id in ids {
            if let Some(h) = tasks.remove(id) {
                h.abort();
            }
        }
    }

    pub fn cancel_checks(&self, ids: &[String]) -> Result<usize> {
        let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
        let all = wanted.is_empty();
        let mut cancelled_ids = Vec::new();
        {
            let mut g = self.inner.lock();
            for item in &mut g.data.items {
                if item.status == GrabStatus::Checking && (all || wanted.contains(item.id.as_str()))
                {
                    item.status = GrabStatus::Unknown;
                    item.detail = Some("Inspection cancelled".into());
                    cancelled_ids.push(item.id.clone());
                }
            }
            if !cancelled_ids.is_empty() {
                Self::persist_locked(&self.path, &g.data)?;
            }
        }
        self.cancel_ids(&cancelled_ids);
        if !cancelled_ids.is_empty() {
            self.bump();
        }
        Ok(cancelled_ids.len())
    }

    pub fn cancel_all(&self) {
        let handles: Vec<AbortHandle> = self.tasks.lock().drain().map(|(_, h)| h).collect();
        for h in handles {
            h.abort();
        }
    }

    pub fn update(&self, ids: &[String], package_id: Option<Option<String>>, folder: Option<PathBuf>) -> Result<()> {
        if let Some(ref f) = folder {
            if !f.is_absolute() {
                return Err("Choose an absolute destination folder".into());
            }
        }
        let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
        if wanted.is_empty() {
            return Ok(());
        }
        let folder_str = folder.map(|f| f.to_string_lossy().into_owned());
        {
            let mut g = self.inner.lock();
            for item in &mut g.data.items {
                if wanted.contains(item.id.as_str()) {
                    if let Some(ref pkg) = package_id {
                        item.package_id = pkg.clone();
                    }
                    if let Some(ref f) = folder_str {
                        item.folder = f.clone();
                    }
                }
            }
            Self::persist_locked(&self.path, &g.data)?;
        }
        self.bump();
        Ok(())
    }

    pub fn remove(&self, ids: &[String]) -> Result<usize> {
        let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
        if wanted.is_empty() {
            return Ok(0);
        }
        self.cancel_ids(ids);
        let removed = {
            let mut g = self.inner.lock();
            let before = g.data.items.len();
            g.data.items.retain(|i| !wanted.contains(i.id.as_str()));
            let diff = before - g.data.items.len();
            if diff > 0 {
                Self::persist_locked(&self.path, &g.data)?;
            }
            diff
        };
        if removed > 0 {
            self.bump();
        }
        Ok(removed)
    }

    /// Transfers selected staged links into the active Desktop queue, removing only those
    /// that `Desktop::add_request` accepted.
    pub async fn transfer(
        &self,
        ids: &[String],
        desktop: &Desktop,
        start_paused: bool,
        connections: Option<u32>,
    ) -> Result<(GrabTransferResult, Vec<(String, Option<String>)>)> {
        let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
        let selected: Vec<StoredItem> = {
            let g = self.inner.lock();
            g.data
                .items
                .iter()
                .filter(|i| wanted.contains(i.id.as_str()))
                .cloned()
                .collect()
        };
        let mut res = GrabTransferResult::default();
        let mut pkg_assignments = Vec::new();
        let mut seen = desktop.existing_urls();
        for item in selected {
            if item.status != GrabStatus::Available || item.source_kind != "http"
                || item.filename.to_ascii_lowercase().ends_with(".torrent")
                || item.content_type.as_deref().is_some_and(|v| v.to_ascii_lowercase().contains("bittorrent"))
                || Url::parse(&item.url).is_ok_and(|u| u.path().to_ascii_lowercase().ends_with(".torrent"))
            {
                res.review += 1;
                continue;
            }
            if !seen.insert(item.url.clone()) {
                res.duplicates += 1;
                continue;
            }
            match desktop
                .add_request(AddRequest {
                    url: item.url.clone(),
                    folder: PathBuf::from(&item.folder),
                    connections,
                    sha256: None,
                    priority: 0,
                    start_paused,
                })
                .await
            {
                Ok(dl_id) => {
                    res.transferred_ids.push(item.id.clone());
                    res.download_ids.push(dl_id.clone());
                    pkg_assignments.push((dl_id, item.package_id.clone()));
                }
                Err(e) => {
                    res.errors.push((item.id.clone(), e));
                }
            }
        }
        if !res.transferred_ids.is_empty() {
            self.remove(&res.transferred_ids)?;
        }
        Ok((res, pkg_assignments))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    fn temp_dir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "maglev-lg-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[tokio::test]
    async fn preserve_unreadable_history_when_backup_is_blocked() {
        let root = temp_dir("recovery");
        let path = root.join("linkgrabber.json");
        let backup = path.with_extension(format!("invalid-{}", std::process::id()));
        fs::write(&path, b"broken").unwrap();
        fs::write(&backup, b"existing").unwrap();
        assert!(LinkGrabber::open(&root, Handle::current()).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"broken");
        assert_eq!(fs::read(&backup).unwrap(), b"existing");
        fs::remove_file(&backup).unwrap();
        let grabber = LinkGrabber::open(&root, Handle::current()).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), b"broken");
        grabber.http_client("https://example.org").unwrap();
        assert!(grabber.client.get().is_some() && grabber.local_client.get().is_none());
        grabber.http_client("http://127.0.0.1").unwrap();
        assert!(grabber.local_client.get().is_some());
        fs::remove_dir_all(root).unwrap();
    }

    fn spawn_probe_server() -> (u16, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let body_bytes_sent = Arc::new(AtomicUsize::new(0));
        let sent_ref = Arc::clone(&body_bytes_sent);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let sent = Arc::clone(&sent_ref);
                thread::spawn(move || {
                    let mut s = stream;
                    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                    let mut buf = [0u8; 4096];
                    let n = s.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let first = req.lines().next().unwrap_or("");
                    let mut parts = first.split_whitespace();
                    let method = parts.next().unwrap_or("");
                    let raw_path = parts.next().unwrap_or("/");
                    let path = raw_path.split('?').next().unwrap_or(raw_path);
                    let has_range = req.lines().any(|l| l.to_ascii_lowercase().starts_with("range:"));
                    let resp = match (method, path) {
                        ("HEAD", "/ok.bin") => {
                            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 4096\r\nAccept-Ranges: bytes\r\nContent-Disposition: attachment; filename=\"renamed.bin\"\r\nConnection: close\r\n\r\n".to_string()
                        }
                        ("HEAD", "/nohead.bin") => {
                            "HTTP/1.1 405 Method Not Allowed\r\nConnection: close\r\n\r\n".to_string()
                        }
                        ("GET", "/nohead.bin") if has_range => {
                            sent.fetch_add(1, Ordering::Relaxed);
                            "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nContent-Range: bytes 0-0/8192\r\nContent-Length: 1\r\nConnection: close\r\n\r\nX".to_string()
                        }
                        ("HEAD", "/ignores_range.bin") => {
                            "HTTP/1.1 405 Method Not Allowed\r\nConnection: close\r\n\r\n".to_string()
                        }
                        ("GET", "/ignores_range.bin") => {
                            let head = "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 52428800\r\nConnection: close\r\n\r\n";
                            let _ = s.write_all(head.as_bytes());
                            let _ = s.flush();
                            let chunk = vec![0x42u8; 65536];
                            for _ in 0..8 {
                                if s.write_all(&chunk).is_err() {
                                    break;
                                }
                                sent.fetch_add(chunk.len(), Ordering::Relaxed);
                            }
                            return;
                        }
                        ("HEAD", "/missing.bin") => {
                            "HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n".to_string()
                        }
                        ("HEAD", "/secret.bin") | ("GET", "/secret.bin") => {
                            "HTTP/1.1 401 Unauthorized\r\nConnection: close\r\n\r\n".to_string()
                        }
                        ("HEAD", "/page.html") => {
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: 120\r\nConnection: close\r\n\r\n".to_string()
                        }
                        ("HEAD", "/unknown_len.bin") | ("GET", "/unknown_len.bin") => {
                            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n".to_string()
                        }
                        ("HEAD", "/redir.bin") => {
                            "HTTP/1.1 302 Found\r\nLocation: /ok.bin\r\nConnection: close\r\n\r\n".to_string()
                        }
                        ("HEAD", "/bad_redir.bin") => {
                            "HTTP/1.1 302 Found\r\nLocation: file:///etc/passwd\r\nConnection: close\r\n\r\n".to_string()
                        }
                        ("HEAD", "/slow.bin") | ("GET", "/slow.bin") => {
                            thread::sleep(Duration::from_secs(5));
                            return;
                        }
                        _ => "HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n".to_string(),
                    };
                    let _ = s.write_all(resp.as_bytes());
                    let _ = s.flush();
                });
            }
        });
        (port, body_bytes_sent)
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn inspect_statuses_dedupe_persistence_and_transfer() {
        let (port, _sent) = spawn_probe_server();
        let root = temp_dir("main");
        let state = root.join("state");
        let out = root.join("out");
        fs::create_dir_all(&state).unwrap();
        fs::create_dir_all(&out).unwrap();
        let lg = Arc::new(LinkGrabber::open(&state, Handle::current()).unwrap());
        let text = format!(
            "http://127.0.0.1:{port}/ok.bin?token=supersecret&expires=999999\n\
             http://127.0.0.1:{port}/ok.bin?token=supersecret&expires=999999\n\
             http://127.0.0.1:{port}/nohead.bin\n\
             http://127.0.0.1:{port}/ignores_range.bin\n\
             http://127.0.0.1:{port}/missing.bin\n\
             http://127.0.0.1:{port}/secret.bin\n\
             http://127.0.0.1:{port}/page.html\n\
             http://127.0.0.1:{port}/stream.m3u8\n\
             http://user:pass@127.0.0.1:{port}/bad.bin\n\
             https://docs.google.com/document/d/1234567890abcdef/edit\n"
        );
        let added = lg.add_links(&text, None, out.clone(), &HashSet::new()).unwrap();
        assert_eq!(added.added_ids.len(), 8);
        assert_eq!(added.duplicate_staging, 1);
        assert_eq!(added.rejected.len(), 1);

        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let snap = loop {
            let s = lg.snapshot(&HashSet::new());
            if s.checking == 0 {
                break s;
            }
            assert!(std::time::Instant::now() < deadline, "inspection hung: {s:?}");
            tokio::time::sleep(Duration::from_millis(50)).await;
        };
        let by_disp = |needle: &str| {
            snap.items
                .iter()
                .find(|i| i.url_display.contains(needle))
                .unwrap_or_else(|| panic!("missing {needle} in {snap:?}"))
        };
        let ok = by_disp("/ok.bin");
        assert_eq!(ok.status, GrabStatus::Available);
        assert_eq!(ok.filename, "renamed.bin");
        assert_eq!(ok.size, Some(4096));
        assert_eq!(ok.resumable, Some(true));
        assert!(ok.expiring_hint);
        assert!(!ok.url_display.contains("supersecret"));

        let nohead = by_disp("/nohead.bin");
        assert_eq!(nohead.status, GrabStatus::Available);
        assert_eq!(nohead.size, Some(8192));
        assert_eq!(nohead.resumable, Some(true));

        let ign = by_disp("/ignores_range.bin");
        assert_eq!(ign.status, GrabStatus::Available);
        assert_eq!(ign.size, Some(52_428_800));
        assert_eq!(ign.resumable, Some(false));

        assert_eq!(by_disp("/missing.bin").status, GrabStatus::Unavailable);
        assert_eq!(by_disp("/secret.bin").status, GrabStatus::AuthRequired);
        assert_eq!(by_disp("/page.html").status, GrabStatus::UnsupportedWebpage);
        assert_eq!(by_disp("/stream.m3u8").status, GrabStatus::UnsupportedWebpage);
        assert_eq!(by_disp("docs.google.com").status, GrabStatus::UnsupportedWebpage);

        // Restart persistence preserves staged links without losing statuses.
        drop(lg);
        let lg2 = Arc::new(LinkGrabber::open(&state, Handle::current()).unwrap());
        assert_eq!(lg2.count(), 8);
        let ok_id = ok.id.clone();
        let desktop = Desktop::open_with_config(
            Handle::current(),
            super::super::DesktopConfig {
                state_dir: Some(state.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        let (tr, _) = lg2.transfer(&[ok_id.clone()], &desktop, true, Some(1)).await.unwrap();
        assert_eq!(tr.transferred_ids, vec![ok_id]);
        assert_eq!(lg2.count(), 7);
        assert_eq!(desktop.snapshot().stats.total_jobs, 1);
        let all = added.added_ids;
        let (batch, _) = lg2.transfer(&all, &desktop, true, Some(1)).await.unwrap();
        assert_eq!(batch.transferred_ids.len(), 2);
        assert_eq!(batch.review, 5);
        assert_eq!(lg2.count(), 5);
        let (again, _) = lg2.transfer(&all, &desktop, true, Some(1)).await.unwrap();
        assert!(again.transferred_ids.is_empty());
        assert_eq!(again.review, 5);
        assert_eq!(desktop.snapshot().stats.total_jobs, 3);
        desktop.shutdown().await.unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn transient_resource_inspection_does_not_stage_or_echo_query() {
        let (port, _) = spawn_probe_server();
        let root = temp_dir("inspect");
        fs::create_dir_all(&root).unwrap();
        let lg = LinkGrabber::open(&root, Handle::current()).unwrap();
        let url = format!("http://127.0.0.1:{port}/ok.bin?token=fixture-private");
        let summary = lg.inspect_resource(&url).await.unwrap();
        assert!(summary.contains("Available"), "{summary}");
        assert!(!summary.contains("fixture-private"));
        assert!(lg.inspect_resource("file:///invalid").await.is_err());
        assert_eq!(lg.count(), 0);
        drop(lg);
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn cancel_check_stops_slow_probe() {
        let (port, _) = spawn_probe_server();
        let root = temp_dir("cancel");
        let state = root.join("state");
        let out = root.join("out");
        fs::create_dir_all(&state).unwrap();
        fs::create_dir_all(&out).unwrap();
        let lg = Arc::new(LinkGrabber::open(&state, Handle::current()).unwrap());
        let res = lg
            .add_links(&format!("http://127.0.0.1:{port}/slow.bin"), None, out, &HashSet::new())
            .unwrap();
        assert_eq!(res.added_ids.len(), 1);
        let n = lg.cancel_checks(&res.added_ids).unwrap();
        assert_eq!(n, 1);
        let snap = lg.snapshot(&HashSet::new());
        assert_eq!(snap.checking, 0);
        assert_eq!(snap.items[0].status, GrabStatus::Unknown);
        lg.cancel_all();
        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn redirects_unknown_length_updates_and_failed_candidates() {
        let (port, _) = spawn_probe_server();
        let root = temp_dir("extra");
        let state = root.join("state");
        let out = root.join("out");
        let out2 = root.join("out2");
        fs::create_dir_all(&state).unwrap();
        fs::create_dir_all(&out).unwrap();
        fs::create_dir_all(&out2).unwrap();
        let lg = Arc::new(LinkGrabber::open(&state, Handle::current()).unwrap());
        let text = format!(
            "http://127.0.0.1:{port}/unknown_len.bin\n\
             http://127.0.0.1:{port}/redir.bin\n\
             http://127.0.0.1:{port}/bad_redir.bin\n\
             http://127.0.0.1:{port}/missing.bin\n"
        );
        let added = lg.add_links(&text, Some("pkg-1".into()), out.clone(), &HashSet::new()).unwrap();
        assert_eq!(added.added_ids.len(), 4);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let snap = loop {
            let s = lg.snapshot(&HashSet::new());
            if s.checking == 0 {
                break s;
            }
            assert!(std::time::Instant::now() < deadline, "inspection hung: {s:?}");
            tokio::time::sleep(Duration::from_millis(50)).await;
        };
        let find = |needle: &str| {
            snap.items
                .iter()
                .find(|i| i.url_display.contains(needle))
                .unwrap_or_else(|| panic!("missing {needle} in {snap:?}"))
        };
        let unk = find("/unknown_len.bin");
        assert_eq!(unk.status, GrabStatus::Available);
        assert_eq!(unk.size, None);
        let redir = find("/redir.bin");
        assert_eq!(redir.status, GrabStatus::Available);
        assert_eq!(redir.filename, "renamed.bin");
        assert_eq!(redir.size, Some(4096));
        let bad = find("/bad_redir.bin");
        assert_eq!(bad.status, GrabStatus::Failed);
        assert!(bad.detail.as_deref().unwrap_or("").contains("redirect"));

        // Update package -> Standalone & folder -> out2.
        lg.update(&[unk.id.clone()], Some(None), Some(out2.clone())).unwrap();
        let after = lg.snapshot(&HashSet::new());
        let unk2 = after.items.iter().find(|i| i.id == unk.id).unwrap();
        assert_eq!(unk2.package_id, None);
        assert_eq!(unk2.folder, out2.to_string_lossy());

        // Transferring one valid item leaves unavailable/failed items in LinkGrabber.
        let desktop = Desktop::open_with_config(
            Handle::current(),
            super::super::DesktopConfig {
                state_dir: Some(state.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        let (tr, _) = lg.transfer(&[redir.id.clone()], &desktop, true, Some(1)).await.unwrap();
        assert_eq!(tr.transferred_ids, vec![redir.id.clone()]);
        assert_eq!(lg.count(), 3);
        desktop.shutdown().await.unwrap();
        let _ = fs::remove_dir_all(&root);
    }
}
