use tauri::Url;

#[path = "browser_input.rs"]
pub mod input;

#[path = "browser_filters.rs"]
pub mod filters;

#[cfg(target_os = "linux")]
#[path = "browser_linux.rs"]
mod native;

pub fn close_if_open(app: &tauri::AppHandle) {
    #[cfg(target_os = "linux")]
    let _ = app.run_on_main_thread(native::close_if_open);
    #[cfg(not(target_os = "linux"))]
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
}

#[tauri::command]
pub fn browse(window: tauri::WebviewWindow) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Trusted window required".into());
    }
    #[cfg(target_os = "linux")]
    return native::open(window);
    #[cfg(not(target_os = "linux"))]
    Err("Isolated browsing unavailable".into())
}

#[cfg(any(target_os = "linux", test))]
fn web(s: &str) -> Option<Url> {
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
}
