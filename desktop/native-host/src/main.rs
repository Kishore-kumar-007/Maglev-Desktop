#[cfg(windows)]
use maglev_native::pipe as linux;
use maglev_native::*;
use std::io;
fn allowed(a: &[String]) -> bool {
    match a {
        [manifest, id] if id == FIREFOX => {
            std::path::Path::new(manifest).is_absolute()
                && manifest.ends_with("org.maglev.desktop.json")
        }
        [origin] => origin == CHROME,
        [origin, arg] => {
            origin == CHROME
                && arg
                    .strip_prefix("--parent-window=")
                    .is_some_and(|n| n.parse::<u64>().is_ok())
        }
        _ => false,
    }
}
fn main() {
    if !allowed(&std::env::args().skip(1).collect::<Vec<_>>()) {
        return;
    }
    let Ok(body) = read(io::stdin().lock()) else {
        return;
    };
    let response = match parse(&body) {
        Err(err) => err,
        Ok(r) => {
            #[cfg(any(target_os = "linux", windows))]
            {
                linux::exchange(&body)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                    .filter(|v| v["id"] == r.id && v["v"] == 1)
                    .unwrap_or_else(|| reply(&r.id, "disconnected"))
            }
            #[cfg(not(any(target_os = "linux", windows)))]
            {
                reply(&r.id, "unsupported")
            }
        }
    };
    let _ = write(io::stdout().lock(), response.to_string().as_bytes());
}
#[test]
fn reject_unknown_extensions() {
    assert!(allowed(&[CHROME.into()]));
    assert!(!allowed(&[format!("{CHROME}bad")]));
    assert!(!allowed(&[
        "/tmp/org.maglev.desktop.json".into(),
        "other".into()
    ]));
}
