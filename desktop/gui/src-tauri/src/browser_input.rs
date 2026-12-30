//! Pure, cross-platform unified address bar and search classifier.
//! Never logs raw search queries or sends sensitive/local strings to search providers.
use super::web;
use serde::{Deserialize, Serialize};
use tauri::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchEngine {
    #[default]
    DuckDuckGo,
    Google,
    Bing,
    Brave,
    Custom,
}

impl SearchEngine {
    pub const ALL: [Self; 5] = [
        Self::DuckDuckGo,
        Self::Google,
        Self::Bing,
        Self::Brave,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Google => "Google",
            Self::Bing => "Bing",
            Self::Brave => "Brave Search",
            Self::Custom => "Custom HTTPS",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "duck_duck_go",
            Self::Google => "google",
            Self::Bing => "bing",
            Self::Brave => "brave",
            Self::Custom => "custom",
        }
    }

    pub fn from_id(s: &str) -> Option<Self> {
        match s {
            "duck_duck_go" => Some(Self::DuckDuckGo),
            "google" => Some(Self::Google),
            "bing" => Some(Self::Bing),
            "brave" => Some(Self::Brave),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    pub fn template(self, custom: Option<&str>) -> Option<&str> {
        match self {
            Self::DuckDuckGo => Some("https://duckduckgo.com/?q={query}"),
            Self::Google => Some("https://www.google.com/search?q={query}"),
            Self::Bing => Some("https://www.bing.com/search?q={query}"),
            Self::Brave => Some("https://search.brave.com/search?q={query}"),
            Self::Custom => custom.filter(|t| validate_custom_template(t).is_ok()),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum InputAction {
    Navigate(Url),
    Search { engine: SearchEngine, url: Url },
    Magnet(String),
    Refuse(&'static str),
}

pub fn has_unsafe_chars(s: &str) -> bool {
    s.chars()
        .any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}

pub fn validate_custom_template(raw: &str) -> Result<String, &'static str> {
    let t = raw.trim();
    if t.is_empty() || t.len() > 1024 || has_unsafe_chars(t) {
        return Err("Enter an HTTPS search template containing {query}");
    }
    let placeholder = if t.contains("{query}") {
        "{query}"
    } else if t.contains("%s") {
        "%s"
    } else {
        return Err("Template must include {query} or %s");
    };
    let probe = t.replace(placeholder, "test");
    let u = Url::parse(&probe).map_err(|_| "Template is not a valid URL")?;
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() {
        return Err("Custom search template must use HTTPS without credentials");
    }
    let host = u.host_str().ok_or("Template must include a host")?;
    if matches!(host, "tauri.localhost" | "ipc.localhost" | "localhost") {
        return Err("Custom search host cannot be local");
    }
    Ok(t.to_string())
}

pub fn encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            out.push('%');
            out.push(hex_upper(b >> 4));
            out.push(hex_upper(b & 0x0f));
        }
    }
    out
}

fn hex_upper(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        _ => (b'A' + (n - 10)) as char,
    }
}

fn looks_like_local_path(s: &str) -> bool {
    if s.starts_with('/') || s.starts_with('~') || s.starts_with("./") || s.starts_with("../") || s.starts_with("\\\\") {
        return true;
    }
    let b = s.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/')
}

fn has_unsupported_scheme(s: &str) -> bool {
    let Some((prefix, _)) = s.split_once(':') else {
        return false;
    };
    if prefix.is_empty() || prefix.contains(char::is_whitespace) || prefix.contains('/') {
        return false;
    }
    let p = prefix.to_ascii_lowercase();
    // Skip host:port (like localhost:3000 or example.org:8080)
    if p == "localhost" || p.contains('.') {
        return false;
    }
    matches!(
        p.as_str(),
        "file"
            | "javascript"
            | "data"
            | "blob"
            | "about"
            | "chrome"
            | "edge"
            | "firefox"
            | "view-source"
            | "mailto"
            | "ftp"
            | "ftps"
            | "ssh"
            | "sftp"
            | "ws"
            | "wss"
            | "tauri"
            | "ipc"
            | "tel"
    )
}

fn looks_sensitive(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    if lower.contains("-----begin ")
        || lower.starts_with("bearer ")
        || s.contains("ghp_")
        || s.contains("github_pat_")
        || s.contains("AKIA")
        || s.contains("AIza")
        || s.contains("sk-")
    {
        return true;
    }
    if lower.contains("tauri.localhost") || lower.contains("ipc.localhost") {
        return true;
    }
    // Check credentialed URL-like strings without spaces (e.g. user:pass@example.com or ?token=abc)
    if !s.contains(char::is_whitespace) {
        if let Some((before_slash, _)) = s.split_once('/').or(Some((s, ""))) {
            if before_slash.contains('@') && before_slash.contains(':') {
                return true;
            }
        }
        if lower.contains('?') || lower.contains('&') {
            for key in [
                "token=",
                "access_token=",
                "api_key=",
                "apikey=",
                "secret=",
                "password=",
                "passwd=",
                "sig=",
                "x-amz-signature=",
                "session=",
                "sessionid=",
                "auth=",
            ] {
                if lower.contains(key) {
                    return true;
                }
            }
        }
    }
    false
}

fn is_valid_domain(host: &str) -> bool {
    if host.is_empty() || host.len() > 253 || host.starts_with('.') || host.ends_with('.') {
        return false;
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    for label in &labels {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return false;
        }
    }
    let last = labels[labels.len() - 1];
    // Accept IPv4 literals or alpha TLDs (e.g. .org, .io, .xn--...)
    let is_ipv4 = labels.len() == 4
        && labels
            .iter()
            .all(|l| l.len() <= 3 && l.bytes().all(|b| b.is_ascii_digit()));
    is_ipv4
        || (last.len() >= 2 && last.bytes().all(|b| b.is_ascii_alphabetic()))
        || last.to_ascii_lowercase().starts_with("xn--")
}

fn parse_direct_host(raw: &str) -> Option<Url> {
    if raw.contains(char::is_whitespace) || raw.contains('@') {
        return None;
    }
    let lower = raw.to_ascii_lowercase();
    let is_local = lower == "localhost"
        || lower.starts_with("localhost:")
        || lower.starts_with("localhost/")
        || lower.starts_with("127.0.0.1")
        || lower.starts_with("[::1]");
    if is_local {
        let candidate = format!("http://{raw}");
        let u = web(&candidate)?;
        let h = u.host_str()?;
        return matches!(h, "localhost" | "127.0.0.1" | "::1" | "[::1]").then_some(u);
    }
    let authority = raw.split(['/', '?', '#']).next()?;
    let host = if authority.starts_with('[') {
        return None;
    } else if let Some((h, port)) = authority.rsplit_once(':') {
        if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        h
    } else {
        authority
    };
    if !is_valid_domain(host) {
        return None;
    }
    let candidate = format!("https://{raw}");
    web(&candidate)
}

pub fn classify_input(
    raw: &str,
    engine: SearchEngine,
    custom_template: Option<&str>,
) -> InputAction {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return InputAction::Refuse("Enter a search query or web address");
    }
    if trimmed.len() > 8192 || has_unsafe_chars(trimmed) {
        return InputAction::Refuse("Invalid characters or input too long");
    }
    if trimmed
        .get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("magnet:"))
    {
        return if crate::Desktop::magnet_hash(trimmed).is_ok() {
            InputAction::Magnet(format!("magnet:{}", &trimmed[7..]))
        } else {
            InputAction::Refuse("Invalid magnet URI")
        };
    }
    if looks_like_local_path(trimmed) {
        return InputAction::Refuse("Local filesystem paths cannot be opened or searched");
    }
    if trimmed.contains("://") {
        return match web(trimmed) {
            Some(u) => InputAction::Navigate(u),
            None => InputAction::Refuse("Enter a valid HTTP or HTTPS address without credentials"),
        };
    }
    if has_unsupported_scheme(trimmed) {
        return InputAction::Refuse("Unsupported address or protocol");
    }
    if looks_sensitive(trimmed) {
        return InputAction::Refuse("Refusing to send credentials or sensitive text to search");
    }
    if let Some(u) = parse_direct_host(trimmed) {
        return InputAction::Navigate(u);
    }
    let Some(template) = engine.template(custom_template) else {
        return InputAction::Refuse("Configured custom search template is invalid");
    };
    let encoded = encode_query(trimmed);
    let url_str = if template.contains("{query}") {
        template.replace("{query}", &encoded)
    } else {
        template.replace("%s", &encoded)
    };
    match web(&url_str) {
        Some(url) => InputAction::Search { engine, url },
        None => InputAction::Refuse("Could not build search URL"),
    }
}

pub fn url_has_sensitive_query(raw: &str) -> bool {
    let Ok(u) = Url::parse(raw) else { return true };
    let Some(q) = u.query() else { return false };
    let lower = q.to_ascii_lowercase();
    [
        "token=",
        "access_token=",
        "api_key=",
        "apikey=",
        "secret=",
        "password=",
        "passwd=",
        "sig=",
        "signature=",
        "x-amz-signature=",
        "session=",
        "auth=",
        "code=",
    ]
    .iter()
    .any(|k| lower.contains(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_search_and_navigation() {
        match classify_input("cachyos", SearchEngine::DuckDuckGo, None) {
            InputAction::Search { engine, url } => {
                assert_eq!(engine, SearchEngine::DuckDuckGo);
                assert_eq!(url.as_str(), "https://duckduckgo.com/?q=cachyos");
            }
            other => panic!("expected search, got {other:?}"),
        }
        match classify_input("arch linux iso download", SearchEngine::Brave, None) {
            InputAction::Search { engine, url } => {
                assert_eq!(engine, SearchEngine::Brave);
                assert_eq!(
                    url.as_str(),
                    "https://search.brave.com/search?q=arch+linux+iso+download"
                );
            }
            other => panic!("expected search, got {other:?}"),
        }
        match classify_input("c++ & rust?", SearchEngine::Google, None) {
            InputAction::Search { url, .. } => {
                assert_eq!(url.as_str(), "https://www.google.com/search?q=c%2B%2B+%26+rust%3F");
            }
            other => panic!("expected search, got {other:?}"),
        }
        match classify_input("cachyos.org", SearchEngine::DuckDuckGo, None) {
            InputAction::Navigate(u) => assert_eq!(u.as_str(), "https://cachyos.org/"),
            other => panic!("expected navigate, got {other:?}"),
        }
        match classify_input("https://cachyos.org", SearchEngine::DuckDuckGo, None) {
            InputAction::Navigate(u) => assert_eq!(u.as_str(), "https://cachyos.org/"),
            other => panic!("expected navigate, got {other:?}"),
        }
        match classify_input("localhost:3000", SearchEngine::DuckDuckGo, None) {
            InputAction::Navigate(u) => assert_eq!(u.as_str(), "http://localhost:3000/"),
            other => panic!("expected local navigate, got {other:?}"),
        }
        match classify_input("127.0.0.1:8080/test", SearchEngine::DuckDuckGo, None) {
            InputAction::Navigate(u) => assert_eq!(u.as_str(), "http://127.0.0.1:8080/test"),
            other => panic!("expected loopback navigate, got {other:?}"),
        }
        match classify_input(
            "maglev",
            SearchEngine::Custom,
            Some("https://search.example.org/find?q={query}"),
        ) {
            InputAction::Search { url, .. } => {
                assert_eq!(url.as_str(), "https://search.example.org/find?q=maglev");
            }
            other => panic!("expected custom search, got {other:?}"),
        }
        let mag = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567";
        assert!(matches!(
            classify_input(mag, SearchEngine::DuckDuckGo, None),
            InputAction::Magnet(_)
        ));
    }

    #[test]
    fn refuses_local_paths_protocols_credentials_and_secrets() {
        for bad in [
            "",
            "   ",
            "/etc/passwd",
            "~/Downloads/file.iso",
            "./local.html",
            "C:\\Windows\\System32",
            "file:///etc/hosts",
            "javascript:alert(1)",
            "data:text/html,hi",
            "ftp://example.org/file",
            "https://user:pass@example.org/",
            "user:pass@example.org",
            "http://ipc.localhost/x",
            "tauri://localhost",
            "example.org/api?token=secret123",
            "Bearer eyJhbGciOiJIUzI1NiJ9",
            "ghp_1234567890abcdef",
            "cachyos\nnewline",
        ] {
            assert!(
                matches!(classify_input(bad, SearchEngine::DuckDuckGo, None), InputAction::Refuse(_)),
                "should refuse {bad:?}"
            );
        }
    }

    #[test]
    fn validates_custom_search_templates() {
        assert!(validate_custom_template("https://search.example.org/?q={query}").is_ok());
        assert!(validate_custom_template("https://search.example.org/?q=%s").is_ok());
        assert!(validate_custom_template("http://search.example.org/?q={query}").is_err());
        assert!(validate_custom_template("https://u:p@search.example.org/?q={query}").is_err());
        assert!(validate_custom_template("https://localhost/?q={query}").is_err());
        assert!(validate_custom_template("https://search.example.org/").is_err());
    }
}
