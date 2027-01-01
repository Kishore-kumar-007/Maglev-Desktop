//! Bounded, tab-local browser resource discovery model (MD-078).
//! Pure Rust and cross-platform: associates observed network resources strictly with
//! a tab's navigation generation and HTTP method. Rejects POST/tainted redirect chains,
//! unsafe schemes, stream segments, and page chrome. Exposes only opaque IDs, sanitized
//! filenames, host, classification, and known size metadata to trusted UI chrome.
//! Never probes on discovery, persists URLs, forwards cookies/headers, or auto-downloads.

use super::{sanitize_title, web};
use std::collections::{HashMap, VecDeque};

pub const MAX_DISCOVERED_ITEMS: usize = 500;
pub const MAX_DISCOVERED_BYTES: usize = 1024 * 1024; // 1 MiB retained metadata/URL budget
pub const SMALL_FILE_THRESHOLD: u64 = 100_000; // 100 kB decimal SI

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    Audio,
    Video,
    Image,
    Manifest,
    Archive,
    Document,
    Torrent,
    File,
}

impl ResourceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Audio => "Audio",
            Self::Video => "Video",
            Self::Image => "Image",
            Self::Manifest => "Stream",
            Self::Archive => "Archive",
            Self::Document => "Document",
            Self::Torrent => "Torrent",
            Self::File => "File",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceSort {
    Newest,
    Name,
    SizeDesc,
    Kind,
}

#[derive(Debug, Clone, Default)]
pub struct ResourceFilter {
    pub kind: Option<ResourceKind>,
    pub ext: Option<String>,
    pub hide_small: bool,
    pub minimum: Option<u64>,
    pub search: String,
    pub sort: Option<ResourceSort>,
}

/// Sanitized projection safe to render in trusted GTK chrome (never carries raw URL/query).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceView {
    pub id: u64,
    pub name: String,
    pub host: String,
    pub ext: String,
    pub kind: ResourceKind,
    /// Strictly `None` when unknown; never conflated with zero.
    pub size: Option<u64>,
    pub is_attachment: bool,
}

#[derive(Debug, Clone)]
struct PendingRequest {
    generation: u64,
    url: String,
    tainted_non_get: bool,
    seen_method: bool,
}

#[derive(Debug, Clone)]
struct Entry {
    id: u64,
    url: String,
    name: String,
    host: String,
    ext: String,
    kind: ResourceKind,
    size: Option<u64>,
    is_attachment: bool,
    retained_bytes: usize,
}

impl Entry {
    fn view(&self) -> ResourceView {
        ResourceView {
            id: self.id,
            name: self.name.clone(),
            host: self.host.clone(),
            ext: self.ext.clone(),
            kind: self.kind,
            size: self.size,
            is_attachment: self.is_attachment,
        }
    }
}

pub struct ResourceStore {
    generation: u64,
    next_id: u64,
    retained_bytes: usize,
    pending: HashMap<u64, PendingRequest>,
    entries: VecDeque<Entry>,
    by_url: HashMap<String, u64>,
}

impl Default for ResourceStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ResourceStore {
    pub fn new() -> Self {
        Self {
            generation: 1,
            next_id: 1,
            retained_bytes: 0,
            pending: HashMap::new(),
            entries: VecDeque::new(),
            by_url: HashMap::new(),
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Clears all tab-local observations and advances generation so late callbacks are dropped.
    pub fn reset_navigation(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1).max(1);
        self.pending.clear();
        self.entries.clear();
        self.by_url.clear();
        self.retained_bytes = 0;
        self.generation
    }

    pub fn count_kind(&self, kind: ResourceKind) -> usize {
        self.entries.iter().filter(|e| e.kind == kind).count()
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn retained_bytes(&self) -> usize {
        self.retained_bytes
    }

    /// Records the start of a request with its exact observed HTTP method.
    /// Never infers `GET` when method is missing or empty.
    pub fn on_request_started(
        &mut self,
        generation: u64,
        request_id: u64,
        url: &str,
        method: Option<&str>,
    ) {
        if generation != self.generation {
            return;
        }
        // Cap in-flight map so hostile pages cannot exhaust memory.
        if self.pending.len() >= MAX_DISCOVERED_ITEMS * 2 || web(url).is_none() {
            return;
        }
        let Some(clean_method) = method.map(|m| m.trim().to_ascii_uppercase()).filter(|m| !m.is_empty()) else {
            self.pending.insert(
                request_id,
                PendingRequest {
                    generation,
                    url: url.to_string(),
                    tainted_non_get: true,
                    seen_method: false,
                },
            );
            return;
        };
        let tainted = clean_method != "GET";
        self.pending.insert(
            request_id,
            PendingRequest {
                generation,
                url: url.to_string(),
                tainted_non_get: tainted,
                seen_method: true,
            },
        );
    }

    /// Updates a pending request on redirect, propagating non-GET taint and rejecting unsafe schemes.
    pub fn on_redirect(
        &mut self,
        generation: u64,
        request_id: u64,
        next_url: &str,
        method: Option<&str>,
    ) {
        if generation != self.generation {
            return;
        }
        let Some(req) = self.pending.get_mut(&request_id) else {
            return;
        };
        if req.generation != generation {
            self.pending.remove(&request_id);
            return;
        }
        if web(next_url).is_none() {
            req.tainted_non_get = true;
            return;
        }
        match method.map(|m| m.trim().to_ascii_uppercase()) {
            Some(m) if m == "GET" => {}
            _ => req.tainted_non_get = true,
        }
        req.url = next_url.to_string();
    }

    pub fn on_request_done(&mut self, request_id: u64) {
        self.pending.remove(&request_id);
    }

    /// Evaluates a completed response head and inserts/updates an entry if downloadable and safe.
    #[allow(clippy::too_many_arguments)]
    pub fn on_response(
        &mut self,
        generation: u64,
        request_id: u64,
        response_url: &str,
        status_code: u32,
        mime: Option<&str>,
        content_length: Option<u64>,
        content_disposition: Option<&str>,
    ) -> bool {
        if generation != self.generation {
            return false;
        }
        let Some(req) = self.pending.remove(&request_id) else {
            return false;
        };
        if req.url != response_url || req.generation != generation || !req.seen_method || req.tainted_non_get {
            return false;
        }
        // Only accept successful non-partial responses (exclude 3xx redirects, 4xx/5xx, 206 segments).
        if !(200..300).contains(&status_code) || status_code == 206 {
            return false;
        }
        let Some(parsed) = web(response_url) else {
            return false;
        };
        // Reject oversized URLs early so one entry cannot crowd out the whole buffer.
        if response_url.len() > 8192 {
            return false;
        }
        let is_attachment = content_disposition.is_some_and(|h| {
            h.trim_start()
                .to_ascii_lowercase()
                .starts_with("attachment")
        });
        let raw_name = filename_from_disposition(content_disposition)
            .or_else(|| filename_from_url(&parsed))
            .unwrap_or_else(|| "file".to_string());
        let name = sanitize_filename(&raw_name);
        let ext = extension_of(&name);
        let mime_norm = mime
            .map(|m| m.split(';').next().unwrap_or("").trim().to_ascii_lowercase())
            .unwrap_or_default();

        let Some(kind) = classify_resource(&ext, &mime_norm, is_attachment) else {
            return false;
        };
        let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
        let entry_bytes = 2 * response_url.len() + name.len() + host.len() + ext.len() + 64;
        if entry_bytes > MAX_DISCOVERED_BYTES {
            return false;
        }

        // Exact URL identity (preserving query string distinction for signed links).
        if let Some(&existing_id) = self.by_url.get(response_url) {
            if let Some(existing) = self.entries.iter_mut().find(|e| e.id == existing_id) {
                let delta_old = existing.retained_bytes;
                if self.retained_bytes - delta_old + entry_bytes > MAX_DISCOVERED_BYTES {
                    return false;
                }
                existing.name = name;
                existing.host = host;
                existing.ext = ext;
                existing.kind = kind;
                existing.is_attachment = is_attachment;
                if content_length.is_some() {
                    existing.size = content_length;
                }
                existing.retained_bytes = entry_bytes;
                self.retained_bytes = self
                    .retained_bytes
                    .saturating_sub(delta_old)
                    .saturating_add(entry_bytes);
                return true;
            }
        }

        while self.entries.len() >= MAX_DISCOVERED_ITEMS
            || self.retained_bytes.saturating_add(entry_bytes) > MAX_DISCOVERED_BYTES
        {
            let Some(evicted) = self.entries.pop_front() else {
                break;
            };
            self.retained_bytes = self.retained_bytes.saturating_sub(evicted.retained_bytes);
            self.by_url.remove(&evicted.url);
        }

        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.by_url.insert(response_url.to_string(), id);
        self.retained_bytes = self.retained_bytes.saturating_add(entry_bytes);
        self.entries.push_back(Entry {
            id,
            url: response_url.to_string(),
            name,
            host,
            ext,
            kind,
            size: content_length,
            is_attachment,
            retained_bytes: entry_bytes,
        });
        true
    }

    /// Resolves an opaque UI ID back to its exact URL only on explicit user action.
    pub fn resolve_url(&self, id: u64) -> Option<String> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.url.clone())
    }

    pub fn remove(&mut self, id: u64) {
        if let Some(i) = self.entries.iter().position(|e| e.id == id) {
            if let Some(e) = self.entries.remove(i) {
                self.by_url.remove(&e.url);
                self.retained_bytes -= e.retained_bytes;
            }
        }
    }

    pub fn extensions(&self) -> Vec<String> {
        let mut set: Vec<String> = self
            .entries
            .iter()
            .filter(|e| !e.ext.is_empty())
            .map(|e| e.ext.clone())
            .collect();
        set.sort();
        set.dedup();
        set
    }

    pub fn views(&self, filter: &ResourceFilter) -> Vec<ResourceView> {
        let mut out: Vec<ResourceView> = self
            .entries
            .iter()
            .filter(|e| {
                if let Some(k) = filter.kind {
                    if e.kind != k {
                        return false;
                    }
                }
                if let Some(ref want_ext) = filter.ext {
                    if !want_ext.is_empty() && !e.ext.eq_ignore_ascii_case(want_ext) {
                        return false;
                    }
                }
                // Unknown size stays visible even when hiding small files.
                if !filter.search.is_empty()
                    && !e.host.contains(&filter.search)
                    && !e.name.to_lowercase().contains(&filter.search)
                {
                    return false;
                }
                if filter.hide_small && e.size.is_some_and(|n| n < filter.minimum.unwrap_or(SMALL_FILE_THRESHOLD)) {
                    return false;
                }
                true
            })
            .map(Entry::view)
            .collect();
        match filter.sort.unwrap_or(ResourceSort::Newest) {
            ResourceSort::Newest => out.reverse(),
            ResourceSort::Name => out.sort_by(|a, b| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
                    .then_with(|| a.id.cmp(&b.id))
            }),
            ResourceSort::SizeDesc => out.sort_by(|a, b| {
                b.size
                    .is_some()
                    .cmp(&a.size.is_some())
                    .then_with(|| b.size.unwrap_or(0).cmp(&a.size.unwrap_or(0)))
                    .then_with(|| a.id.cmp(&b.id))
            }),
            ResourceSort::Kind => out.sort_by(|a, b| {
                a.kind
                    .label()
                    .cmp(b.kind.label())
                    .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
            }),
        }
        out
    }
}

fn sanitize_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
    let cleaned = sanitize_title(base);
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "file".into()
    } else {
        trimmed.chars().take(120).collect()
    }
}

fn extension_of(name: &str) -> String {
    let Some(dot) = name.rfind('.') else {
        return String::new();
    };
    if dot == 0 || dot + 1 >= name.len() {
        return String::new();
    }
    let ext = &name[dot + 1..];
    if ext.len() <= 10 && ext.bytes().all(|b| b.is_ascii_alphanumeric()) {
        ext.to_ascii_lowercase()
    } else {
        String::new()
    }
}

fn filename_from_url(url: &tauri::Url) -> Option<String> {
    let seg = url.path_segments()?.next_back()?.trim();
    if seg.is_empty() {
        return None;
    }
    Some(seg.to_string())
}

fn filename_from_disposition(header: Option<&str>) -> Option<String> {
    let h = header?;
    for part in h.split(';') {
        let p = part.trim();
        let lower = p.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("filename=") {
            let val = p[p.len() - rest.len()..].trim().trim_matches('"');
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

/// Strictly classifies downloadable resources while suppressing stream segments and web chrome.
fn classify_resource(ext: &str, mime: &str, is_attachment: bool) -> Option<ResourceKind> {
    if ext == "torrent" || mime == "application/x-bittorrent" {
        return Some(ResourceKind::Torrent);
    }
    if matches!(ext, "m3u8" | "mpd")
        || matches!(
            mime,
            "application/vnd.apple.mpegurl" | "application/x-mpegurl" | "application/dash+xml"
        )
    {
        return Some(ResourceKind::Manifest);
    }
    // Suppress segmented streaming chunks even if served as video/mp2t or octet-stream.
    if matches!(ext, "m4s" | "cmfv" | "cmfa" | "ts") && !is_attachment {
        return None;
    }
    if matches!(
        ext,
        "zip" | "tar" | "tgz" | "gz" | "bz2" | "xz" | "7z" | "rar" | "iso" | "img"
    ) {
        return Some(ResourceKind::Archive);
    }
    if mime.starts_with("audio/") || matches!(ext, "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a") {
        return Some(ResourceKind::Audio);
    }
    if mime.starts_with("video/") || matches!(ext, "mp4" | "mkv" | "webm" | "mov" | "avi") {
        return Some(ResourceKind::Video);
    }
    if matches!(ext, "png" | "jpg" | "jpeg" | "webp" | "avif" | "gif")
        || matches!(mime, "image/jpeg" | "image/png" | "image/webp" | "image/avif" | "image/gif")
    {
        return Some(ResourceKind::Image);
    }
    if matches!(ext, "pdf" | "epub" | "djvu" | "doc" | "docx" | "odt" | "csv" | "xlsx")
        || mime == "application/pdf"
    {
        return Some(ResourceKind::Document);
    }
    if is_attachment || mime == "application/octet-stream" {
        return Some(ResourceKind::File);
    }
    if matches!(
        ext,
        "exe" | "msi" | "appimage" | "deb" | "rpm" | "dmg" | "pkg" | "bin" | "apk"
    ) {
        return Some(ResourceKind::File);
    }
    None
}

pub fn format_size(size: Option<u64>) -> String {
    let Some(mut n) = size else {
        return "Unknown".into();
    };
    let units = ["B", "kB", "MB", "GB", "TB"];
    let mut i = 0;
    while n >= 1000 && i + 1 < units.len() {
        n /= 1000;
        i += 1;
    }
    format!("{n} {}", units[i])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_names_distinct_signed_queries_and_opaque_ids() {
        let mut s = ResourceStore::new();
        let g = s.generation();
        let u1 = "https://cdn.example.org/file.zip?sig=alpha";
        let u2 = "https://cdn.example.org/file.zip?sig=beta";
        s.on_request_started(g, 1, u1, Some("GET"));
        s.on_response(g, 1, u1, 200, Some("application/zip"), Some(1_024), None);
        s.on_request_started(g, 2, u2, Some("GET"));
        s.on_response(g, 2, u2, 200, Some("application/zip"), None, None);

        let views = s.views(&ResourceFilter::default());
        assert_eq!(views.len(), 2);
        assert_ne!(views[0].id, views[1].id);
        assert!(!views[0].name.contains("sig=") && !views[1].name.contains("sig="));
        assert_eq!(s.resolve_url(views[0].id).as_deref(), Some(u2));
        assert_eq!(s.resolve_url(views[1].id).as_deref(), Some(u1));
        assert_eq!(views[0].size, None); // Unknown stays distinct from zero
        assert_eq!(views[1].size, Some(1_024));
    }

    #[test]
    fn rejects_post_tainted_redirects_stale_gen_segments_and_unsafe_urls() {
        let mut s = ResourceStore::new();
        let g = s.generation();

        // Direct POST
        s.on_request_started(g, 1, "https://a.example/export.zip", Some("POST"));
        assert!(!s.on_response(g, 1, "https://a.example/export.zip", 200, Some("application/zip"), Some(500), Some("attachment; filename=export.zip")));

        // Missing method -> fail closed
        s.on_request_started(g, 2, "https://a.example/nomethod.zip", None);
        assert!(!s.on_response(g, 2, "https://a.example/nomethod.zip", 200, Some("application/zip"), Some(500), None));

        // POST -> redirect -> GET stays tainted
        s.on_request_started(g, 3, "https://a.example/start", Some("POST"));
        s.on_redirect(g, 3, "https://cdn.example/final.zip", Some("GET"));
        assert!(!s.on_response(g, 3, "https://cdn.example/final.zip", 200, Some("application/zip"), Some(500), None));

        // Unsafe redirect target
        s.on_request_started(g, 4, "https://a.example/ok", Some("GET"));
        s.on_redirect(g, 4, "file:///etc/passwd", Some("GET"));
        assert!(!s.on_response(g, 4, "file:///etc/passwd", 200, Some("application/octet-stream"), Some(10), None));

        // Stream segments suppressed
        s.on_request_started(g, 5, "https://cdn.example/seg01.m4s", Some("GET"));
        assert!(!s.on_response(g, 5, "https://cdn.example/seg01.m4s", 200, Some("video/mp4"), Some(50_000), None));

        // Manifest accepted
        s.on_request_started(g, 6, "https://cdn.example/master.m3u8", Some("GET"));
        assert!(s.on_response(g, 6, "https://cdn.example/master.m3u8", 200, Some("application/vnd.apple.mpegurl"), None, None));

        // Torrent accepted
        s.on_request_started(g, 7, "https://cdn.example/linux.torrent", Some("GET"));
        assert!(s.on_response(g, 7, "https://cdn.example/linux.torrent", 200, Some("application/x-bittorrent"), Some(4096), None));

        // Stale generation dropped after navigation reset
        s.on_request_started(g, 8, "https://cdn.example/late.zip", Some("GET"));
        let g2 = s.reset_navigation();
        assert_ne!(g, g2);
        assert!(!s.on_response(g, 8, "https://cdn.example/late.zip", 200, Some("application/zip"), Some(9000), None));
        assert_eq!(s.count(), 0);
    }

    #[test]
    fn hides_small_known_but_keeps_unknown_and_enforces_eviction_bounds() {
        let mut s = ResourceStore::new();
        let g = s.generation();
        s.on_request_started(g, 1, "https://cdn.example/tiny.zip", Some("GET"));
        s.on_response(g, 1, "https://cdn.example/tiny.zip", 200, Some("application/zip"), Some(1024), None);
        s.on_request_started(g, 2, "https://cdn.example/unk.zip", Some("GET"));
        s.on_response(g, 2, "https://cdn.example/unk.zip", 200, Some("application/zip"), None, None);
        s.on_request_started(g, 3, "https://cdn.example/big.zip", Some("GET"));
        s.on_response(g, 3, "https://cdn.example/big.zip", 200, Some("application/zip"), Some(500_000), None);

        let f = ResourceFilter { hide_small: true, ..Default::default() };
        let views = s.views(&f);
        assert_eq!(views.len(), 2);
        assert!(views.iter().all(|v| v.name != "tiny.zip"));

        // Eviction respects item cap
        let mut bounded = ResourceStore::new();
        let bg = bounded.generation();
        for i in 0..(MAX_DISCOVERED_ITEMS + 25) {
            let url = format!("https://cdn.example/item-{i}.zip");
            bounded.on_request_started(bg, i as u64, &url, Some("GET"));
            bounded.on_response(bg, i as u64, &url, 200, Some("application/zip"), Some(200_000), None);
        }
        assert!(bounded.count() <= MAX_DISCOVERED_ITEMS);
        assert!(bounded.retained_bytes() <= MAX_DISCOVERED_BYTES);
    }

    #[test]
    fn require_observed_redirect_and_bounded_http_source() {
        let mut s = ResourceStore::new();
        let g = s.generation();
        let src = "https://fixture.test/a.zip";
        let dst = "https://fixture.test/b.zip";
        s.on_request_started(g, 1, &"x".repeat(9000), Some("GET"));
        assert!(s.pending.is_empty());
        s.on_request_started(g, 2, src, Some("GET"));
        assert!(!s.on_response(g, 2, dst, 200, None, None, None));
        s.on_request_started(g, 3, src, Some("GET"));
        s.on_redirect(g, 3, dst, Some("GET"));
        assert!(s.on_response(g, 3, dst, 200, None, None, None));
    }

    #[test]
    fn category_search_and_dismiss_are_local() {
        let mut s = ResourceStore::new();
        let g = s.generation();
        for (id, ext, kind) in [
            (1,"jpg", ResourceKind::Image),
            (2,"mp4", ResourceKind::Video),
            (3,"mp3", ResourceKind::Audio),
            (4,"torrent", ResourceKind::Torrent),
            (5,"mpd", ResourceKind::Manifest),
        ] {
            let url = format!("https://fixture.test/demo.{ext}?hidden=yes");
            s.on_request_started(g,id,&url,Some("GET"));
            assert!(s.on_response(g,id,&url,200,None,None,None));
            assert_eq!(s.count_kind(kind),1);
        }
        let search = |q: &str| ResourceFilter {search:q.into(),..Default::default()};
        assert!(s.views(&search("hidden")).is_empty());
        assert_eq!(s.views(&search("fixture")).len(),5);
        let id = s.views(&search(".jpg"))[0].id;
        s.remove(id);
        assert!(s.resolve_url(id).is_none());
        assert_eq!(s.count(),4);
    }
}
