use tauri::Url;

#[cfg(any(test, all(target_os="windows", feature="windows-browser-exp")))]
#[allow(dead_code)]
#[path = "browser_trace.rs"]
pub mod trace;

#[path = "browser_input.rs"]
pub mod input;

#[path = "browser_filters.rs"]
pub mod filters;

#[path = "browser_sites.rs"]
pub mod sites;

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
#[path = "browser_discovery.rs"]
pub mod discovery;

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
#[path = "browser_provenance.rs"]
pub mod provenance;

#[cfg(target_os = "linux")]
#[path = "browser_linux.rs"]
mod native;

#[cfg(all(target_os = "windows", feature = "windows-browser-exp"))]
#[path = "browser_windows.rs"]
mod native;

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
pub const UNSAFE_WEBVIEW2_ENV_VARS: [&str; 4] = [
    "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
    "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
    "WEBVIEW2_USER_DATA_FOLDER",
    "WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER",
];

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
pub fn check_webview2_env_vars(present: &[(&str, bool)]) -> Result<(), String> {
    for &(var, is_set) in present {
        if is_set && UNSAFE_WEBVIEW2_ENV_VARS.contains(&var) {
            return Err(format!("Refusing isolated browser while {var} is set"));
        }
    }
    Ok(())
}

pub fn close_if_open(app: &tauri::AppHandle) {
    #[cfg(any(target_os = "linux", all(target_os = "windows", feature = "windows-browser-exp")))]
    let _ = app.run_on_main_thread(native::close_if_open);
    #[cfg(not(any(target_os = "linux", all(target_os = "windows", feature = "windows-browser-exp"))))]
    let _ = app;
}

pub fn trusted(url: &Url) -> bool {
    let (scheme, host) = if cfg!(windows) {
        ("http", "tauri.localhost")
    } else {
        ("tauri", "localhost")
    };
    url.scheme() == scheme && url.host_str() == Some(host) && url.port().is_none()
}

#[tauri::command]
pub fn supported() -> bool {
    cfg!(target_os = "linux")
        || cfg!(all(target_os = "windows", feature = "windows-browser-exp"))
}

#[tauri::command]
pub async fn browse(window: tauri::WebviewWindow) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Trusted window required".into());
    }
    #[cfg(any(target_os = "linux", all(target_os = "windows", feature = "windows-browser-exp")))]
    {
        // Return from the IPC callback before starting the native controller on the UI thread.
        let (send, recv) = tokio::sync::oneshot::channel();
        #[cfg(all(target_os="windows", feature="windows-browser-exp"))]
        trace::stage("open_requested");
        let host = window.clone();
        window.run_on_main_thread(move || {
            let _ = send.send(native::open(host));
        }).map_err(|_| "Cannot schedule browser startup")?;
        return recv.await.map_err(|_| "Browser startup interrupted")?;
    }
    #[cfg(not(any(target_os = "linux", all(target_os = "windows", feature = "windows-browser-exp"))))]
    Err("Isolated browsing unavailable".into())
}

pub(crate) fn web(s: &str) -> Option<Url> {
    if s.len() > 8192
        || s.chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return None;
    }
    let u = Url::parse(s).ok()?;
    (matches!(u.scheme(), "http" | "https")
        && u.username().is_empty()
        && u.password().is_none()
        && !matches!(u.host_str()?, "tauri.localhost" | "ipc.localhost"))
    .then_some(u)
}

#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) enum ResponseAction {
    Allow,
    OfferReview,
    RefuseUnsupported,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn classify_response(
    url: &Url,
    method: Option<&str>,
    main_frame: bool,
    mime_supported: bool,
    content_disposition: Option<&str>,
) -> ResponseAction {
    let attachment = content_disposition.is_some_and(|h| {
        h.trim_start()
            .to_ascii_lowercase()
            .starts_with("attachment")
    });
    let is_torrent = url.path().to_ascii_lowercase().ends_with(".torrent");
    if !attachment && mime_supported && !is_torrent {
        return ResponseAction::Allow;
    }
    if method == Some("GET") && main_frame {
        ResponseAction::OfferReview
    } else {
        ResponseAction::RefuseUnsupported
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn sanitize_title(raw: &str) -> String {
    raw.chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(120)
        .collect()
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn review_banner_text(url: &str) -> Option<String> {
    let target = if let Some(u) = web(url) {
        u.origin().ascii_serialization()
    } else if url.starts_with("magnet:?")
        && url.len() <= 8192
        && !url.chars().any(char::is_control)
    {
        format!("Magnet · {}", crate::Desktop::magnet_hash(url).ok()?)
    } else {
        return None;
    };
    Some(format!(
        "{target} · URL only, no cookies · Keeps browser open"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separated_origins() {
        for url in [
            "file:///etc/hosts",
            "data:text/plain,a",
            "javascript:1",
            "https://user:p@example.org",
            "http://ipc.localhost",
            "tauri://localhost",
            "https://a.org/\nb",
            "blob:https://x/y",
        ] {
            assert!(web(url).is_none());
        }
        assert!(!trusted(&web("https://example.org/a?x=2").unwrap()));
        assert!(!trusted(
            &Url::parse("http://tauri.localhost.example").unwrap()
        ));
    }

    #[test]
    fn response_policy_gates_post_and_subframes() {
        let html = Url::parse("https://example.org/page").unwrap();
        let tor = Url::parse("https://example.org/file.TORRENT").unwrap();
        assert_eq!(
            classify_response(&html, Some("GET"), true, true, None),
            ResponseAction::Allow
        );
        assert_eq!(
            classify_response(&html, Some("GET"), true, true, Some(" attachment; filename=a.bin")),
            ResponseAction::OfferReview
        );
        assert_eq!(
            classify_response(&html, Some("POST"), true, true, Some("attachment; filename=a.bin")),
            ResponseAction::RefuseUnsupported
        );
        assert_eq!(
            classify_response(&html, None, true, true, Some("attachment; filename=a.bin")),
            ResponseAction::RefuseUnsupported
        );
        assert_eq!(
            classify_response(&html, Some("GET"), false, false, None),
            ResponseAction::RefuseUnsupported
        );
        assert_eq!(
            classify_response(&tor, Some("GET"), true, true, None),
            ResponseAction::OfferReview
        );
        assert_eq!(
            review_banner_text("https://example.org/dl?secret=1"),
            Some("https://example.org · URL only, no cookies · Keeps browser open".into())
        );
        let hash = "0123456789012345678901234567890123456789";
        let banner = review_banner_text(&format!("magnet:?xt=urn:btih:{hash}&dn=private")).unwrap();
        assert!(banner.contains(hash) && !banner.contains("private"));
        assert!(review_banner_text("file:///etc/passwd").is_none());
        assert_eq!(sanitize_title("Hi\u{202e}there\n!"), "Hithere!");
    }

    #[test]
    fn webview2_env_guard_rejects_unsafe_overrides() {
        assert!(check_webview2_env_vars(&[("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", false)]).is_ok());
        assert!(check_webview2_env_vars(&[("UNRELATED_VAR", true)]).is_ok());
        for var in UNSAFE_WEBVIEW2_ENV_VARS {
            assert!(check_webview2_env_vars(&[(var, true)]).is_err(), "{var}");
        }
    }
}

#[cfg(all(target_os = "windows", feature = "windows-browser-exp"))]
pub(crate) use native::drain_profiles;
