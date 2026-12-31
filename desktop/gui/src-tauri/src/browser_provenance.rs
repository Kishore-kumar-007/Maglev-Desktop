//! Pure cross-platform download provenance tracker for browsers whose download callback
//! does not carry HTTP method or frame depth (such as WebView2 `DownloadStarting`).
//!
//! Fails closed on missing, stale, non-GET, subframe, redirected-from-POST, repeated/ambiguous,
//! or unsupported-scheme requests. Never stores cookies, authorization headers, or logs raw URLs.
use super::{classify_response, web, ResponseAction};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

pub const MAX_PROVENANCE_ENTRIES: usize = 64;
pub const PROVENANCE_TTL: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
struct ActiveNav {
    nav_id: u64,
    uri: String,
    tainted_non_get: bool,
    started_at: Instant,
}

#[derive(Debug, Clone)]
struct RequestRecord {
    uri: String,
    method: String,
    is_document: bool,
    is_main_source: bool,
    tainted_non_get: bool,
    disposition: Option<String>,
    seen_at: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProvenanceVerdict {
    OfferReview(String),
    Refuse(&'static str),
}

#[derive(Default)]
pub struct DownloadProvenance {
    active_nav: Option<ActiveNav>,
    in_flight_docs: VecDeque<(String, Instant)>,
    responses: VecDeque<RequestRecord>,
}

impl DownloadProvenance {
    pub fn clear(&mut self) {
        self.active_nav = None;
        self.in_flight_docs.clear();
        self.responses.clear();
    }

    fn prune(&mut self, now: Instant) {
        if self
            .active_nav
            .as_ref()
            .is_some_and(|n| now.duration_since(n.started_at) > PROVENANCE_TTL)
        {
            self.active_nav = None;
        }
        self.in_flight_docs
            .retain(|(_, ts)| now.duration_since(*ts) <= PROVENANCE_TTL);
        self.responses
            .retain(|r| now.duration_since(r.seen_at) <= PROVENANCE_TTL);
    }

    /// Record a top-level `NavigationStarting` event (including redirects preserving `nav_id`).
    pub fn on_navigation_starting(&mut self, nav_id: u64, uri: &str, is_redirected: bool, now: Instant) {
        self.prune(now);
        if !is_redirected {
            self.clear();
        }
        let tainted = is_redirected
            && self
                .active_nav
                .as_ref()
                .is_some_and(|n| n.nav_id == nav_id && n.tainted_non_get);
        self.active_nav = Some(ActiveNav {
            nav_id,
            uri: uri.to_string(),
            tainted_non_get: tainted,
            started_at: now,
        });
    }

    /// Mark the active navigation finished or cancelled (e.g. `NavigationCompleted`).
    /// Purges unconsumed request/response records associated with that navigation so stale
    /// records cannot authorize a later download after cancellation or completion.
    pub fn on_navigation_finished(&mut self, nav_id: u64) {
        if let Some(nav) = self.active_nav.as_ref().filter(|n| n.nav_id == nav_id) {
            let uri = nav.uri.clone();
            self.in_flight_docs.retain(|(u, _)| u != &uri);
            self.responses.retain(|r| !(r.uri == uri && r.is_main_source));
            self.active_nav = None;
        }
    }

    /// Record a `WebResourceRequested` observation. Only `DOCUMENT` context + `DOCUMENT` source
    /// counts as a top-level main-frame request; non-GET taints the active navigation chain.
    pub fn on_request_started(
        &mut self,
        uri: &str,
        method: &str,
        is_document_context: bool,
        is_document_source: bool,
        now: Instant,
    ) {
        self.prune(now);
        let m = method.trim().to_ascii_uppercase();
        if is_document_context && is_document_source {
            if let Some(nav) = self.active_nav.as_mut() {
                if nav.uri == uri && m != "GET" {
                    nav.tainted_non_get = true;
                }
            }
            if self.in_flight_docs.len() >= MAX_PROVENANCE_ENTRIES {
                self.in_flight_docs.pop_front();
            }
            self.in_flight_docs.push_back((uri.to_string(), now));
        }
    }

    /// Record a `WebResourceResponseReceived` observation (without storing cookies or auth headers).
    pub fn on_response_received(
        &mut self,
        uri: &str,
        method: &str,
        status: u16,
        content_disposition: Option<&str>,
        location_header: Option<&str>,
        now: Instant,
    ) {
        self.prune(now);
        let m = method.trim().to_ascii_uppercase();
        // Pop matching in-flight top-level document marker if present.
        let doc_idx = self.in_flight_docs.iter().position(|(u, _)| u == uri);
        let is_document = doc_idx.is_some();
        if let Some(i) = doc_idx {
            self.in_flight_docs.remove(i);
        }
        let matches_active_nav = self.active_nav.as_ref().is_some_and(|n| n.uri == uri);
        let mut tainted_non_get = self
            .active_nav
            .as_ref()
            .is_some_and(|n| n.uri == uri && n.tainted_non_get)
            || m != "GET";

        // Propagate taint across 3xx redirects so POST -> 303 -> GET cannot disguise itself as GET.
        if (300..400).contains(&status) {
            if let (Some(nav), Some(loc)) = (self.active_nav.as_mut(), location_header) {
                if nav.uri == uri {
                    nav.tainted_non_get |= m != "GET";
                    if let Ok(base) = tauri::Url::parse(uri) {
                        if let Ok(next) = base.join(loc.trim()) {
                            nav.uri = next.to_string();
                            nav.started_at = now;
                            if is_document {
                                if self.in_flight_docs.len() >= MAX_PROVENANCE_ENTRIES {
                                    self.in_flight_docs.pop_front();
                                }
                                self.in_flight_docs.push_back((next.to_string(), now));
                            }
                        }
                    }
                }
            }
            return;
        }

        if let Some(nav) = self.active_nav.as_ref() {
            if nav.uri == uri && nav.tainted_non_get {
                tainted_non_get = true;
            }
        }

        if self.responses.len() >= MAX_PROVENANCE_ENTRIES {
            self.responses.pop_front();
        }
        self.responses.push_back(RequestRecord {
            uri: uri.to_string(),
            method: m,
            is_document,
            is_main_source: matches_active_nav,
            tainted_non_get,
            disposition: content_disposition.map(str::to_string),
            seen_at: now,
        });
    }

    /// Evaluate and consume provenance for a `DownloadStarting` event.
    /// Consuming prevents repeated identical URLs from reusing a previous GET record.
    pub fn consume_for_download(
        &mut self,
        uri: &str,
        op_disposition: Option<&str>,
        now: Instant,
    ) -> ProvenanceVerdict {
        self.prune(now);
        let Some(url) = web(uri) else {
            return ProvenanceVerdict::Refuse("Unsupported download address or scheme");
        };
        if !self.active_nav.as_ref().is_some_and(|nav| nav.uri == uri) {
            return ProvenanceVerdict::Refuse("Navigation no longer active");
        }
        let mut indices: Vec<usize> = Vec::new();
        for (i, r) in self.responses.iter().enumerate() {
            if r.uri == uri {
                indices.push(i);
            }
        }
        if indices.is_empty() {
            return ProvenanceVerdict::Refuse("Cannot verify GET request provenance");
        }
        if indices.len() > 1 {
            // Multiple concurrent/unconsumed records for the same URL: remove all and fail closed
            // unless every single one is an untainted top-level GET with identical attachment intent.
            let all_safe_get = indices.iter().all(|&i| {
                let r = &self.responses[i];
                r.method == "GET" && r.is_document && r.is_main_source && !r.tainted_non_get
            });
            let first_disp = self.responses[indices[0]].disposition.clone();
            for i in indices.into_iter().rev() {
                self.responses.remove(i);
            }
            if !all_safe_get {
                return ProvenanceVerdict::Refuse("Ambiguous concurrent download request refused");
            }
            let disp = first_disp.as_deref().or(op_disposition);
            return if classify_response(&url, Some("GET"), true, false, disp)
                == ResponseAction::OfferReview
            {
                ProvenanceVerdict::OfferReview(uri.to_string())
            } else {
                ProvenanceVerdict::Refuse("Cannot transfer embedded or POST downloads")
            };
        }

        let rec = self.responses.remove(indices[0]).unwrap();
        if rec.tainted_non_get || rec.method != "GET" {
            return ProvenanceVerdict::Refuse("Cannot transfer POST or redirected POST downloads");
        }
        if !rec.is_document || !rec.is_main_source {
            return ProvenanceVerdict::Refuse("Cannot transfer embedded or background downloads");
        }
        let disp = rec.disposition.as_deref().or(op_disposition);
        if classify_response(&url, Some("GET"), true, false, disp) == ResponseAction::OfferReview {
            ProvenanceVerdict::OfferReview(uri.to_string())
        } else {
            ProvenanceVerdict::Refuse("Cannot transfer unsupported download")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_get_attachment_missing_length_and_signed_query() {
        let mut p = DownloadProvenance::default();
        let t = Instant::now();
        let uri = "https://files.example.org/app.zip?sig=secret123";
        p.on_navigation_starting(1, uri, false, t);
        p.on_request_started(uri, "GET", true, true, t);
        p.on_response_received(uri, "GET", 200, Some("attachment; filename=app.zip"), None, t);
        assert_eq!(
            p.consume_for_download(uri, None, t),
            ProvenanceVerdict::OfferReview(uri.into())
        );
        // Consumed: a repeated download without a fresh GET observation fails closed.
        assert!(matches!(
            p.consume_for_download(uri, Some("attachment; filename=app.zip"), t),
            ProvenanceVerdict::Refuse(_)
        ));
    }

    #[test]
    fn redirected_get_succeeds_while_post_and_post_redirect_fail() {
        let mut p = DownloadProvenance::default();
        let t = Instant::now();
        let start = "https://example.org/dl";
        let final_u = "https://cdn.example.org/file.bin";
        p.on_navigation_starting(1, start, false, t);
        p.on_request_started(start, "GET", true, true, t);
        p.on_response_received(start, "GET", 302, None, Some(final_u), t);
        p.on_navigation_starting(1, final_u, true, t);
        p.on_response_received(final_u, "GET", 200, Some("attachment; filename=file.bin"), None, t);
        assert_eq!(
            p.consume_for_download(final_u, None, t),
            ProvenanceVerdict::OfferReview(final_u.into())
        );

        // Direct POST download refused.
        let post_u = "https://example.org/export";
        p.on_navigation_starting(2, post_u, false, t);
        p.on_request_started(post_u, "POST", true, true, t);
        p.on_response_received(post_u, "POST", 200, Some("attachment; filename=out.csv"), None, t);
        assert!(matches!(
            p.consume_for_download(post_u, None, t),
            ProvenanceVerdict::Refuse(_)
        ));

        // POST -> 303 -> GET must remain tainted and refused.
        let p_start = "https://example.org/submit";
        let p_end = "https://example.org/result.bin";
        p.on_navigation_starting(3, p_start, false, t);
        p.on_request_started(p_start, "POST", true, true, t);
        p.on_response_received(p_start, "POST", 303, None, Some(p_end), t);
        p.on_navigation_starting(3, p_end, true, t);
        p.on_response_received(p_end, "GET", 200, Some("attachment; filename=result.bin"), None, t);
        assert!(matches!(
            p.consume_for_download(p_end, None, t),
            ProvenanceVerdict::Refuse(_)
        ));
    }

    #[test]
    fn replacement_navigation_invalidates_unclaimed_response() {
        let mut p = DownloadProvenance::default();
        let now = Instant::now();
        let url = "https://example.org/download";
        p.on_navigation_starting(1, url, false, now);
        p.on_request_started(url, "GET", true, true, now);
        p.on_response_received(url, "GET", 200, Some("attachment"), None, now);
        p.on_navigation_starting(2, url, false, now);
        assert!(matches!(p.consume_for_download(url, None, now), ProvenanceVerdict::Refuse(_)));
    }

    #[test]
    fn iframe_concurrent_mixed_methods_scheme_cancel_and_ttl() {
        let mut p = DownloadProvenance::default();
        let t = Instant::now();
        // Iframe / non-document request refused.
        let frame_u = "https://ads.example.org/drop.exe";
        p.on_navigation_starting(1, "https://example.org/", false, t);
        p.on_request_started(frame_u, "GET", false, false, t);
        p.on_response_received(frame_u, "GET", 200, Some("attachment; filename=drop.exe"), None, t);
        assert!(matches!(
            p.consume_for_download(frame_u, None, t),
            ProvenanceVerdict::Refuse(_)
        ));

        // Concurrent GET + POST for the same URI fails closed as ambiguous.
        let same = "https://example.org/same";
        p.on_navigation_starting(2, same, false, t);
        p.on_request_started(same, "GET", true, true, t);
        p.on_response_received(same, "GET", 200, Some("attachment; filename=s.bin"), None, t);
        p.on_request_started(same, "POST", true, true, t);
        p.on_response_received(same, "POST", 200, Some("attachment; filename=s.bin"), None, t);
        assert!(matches!(
            p.consume_for_download(same, None, t),
            ProvenanceVerdict::Refuse(_)
        ));

        // Unsupported schemes always refused.
        assert!(matches!(
            p.consume_for_download("file:///etc/passwd", Some("attachment"), t),
            ProvenanceVerdict::Refuse(_)
        ));
        assert!(matches!(
            p.consume_for_download("https://u:p@example.org/a", Some("attachment"), t),
            ProvenanceVerdict::Refuse(_)
        ));

        // Navigation finished / cancelled clears active_nav -> fails closed.
        let nav_u = "https://example.org/cancel.bin";
        p.on_navigation_starting(3, nav_u, false, t);
        p.on_request_started(nav_u, "GET", true, true, t);
        p.on_response_received(nav_u, "GET", 200, Some("attachment"), None, t);
        p.on_navigation_finished(3);
        assert!(matches!(
            p.consume_for_download(nav_u, None, t),
            ProvenanceVerdict::Refuse(_)
        ));

        // Stale record beyond TTL refused.
        let stale = "https://example.org/old.bin";
        p.on_navigation_starting(4, stale, false, t);
        p.on_request_started(stale, "GET", true, true, t);
        p.on_response_received(stale, "GET", 200, Some("attachment"), None, t);
        assert!(matches!(
            p.consume_for_download(stale, None, t + PROVENANCE_TTL + Duration::from_secs(1)),
            ProvenanceVerdict::Refuse(_)
        ));

        // Clear simulates browser/tab close during review.
        p.on_navigation_starting(5, stale, false, t);
        p.clear();
        assert!(matches!(
            p.consume_for_download(stale, None, t),
            ProvenanceVerdict::Refuse(_)
        ));
    }
}
