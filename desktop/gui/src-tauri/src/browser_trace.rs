// Only fixed stage names and numeric status. Never serialize exception messages.
use std::{
    fs::File,
    io::Write,
    sync::{Mutex, OnceLock},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
struct Trace {
    start: Instant,
    file: Option<File>,
    last: &'static str,
}
static TRACE: OnceLock<Mutex<Trace>> = OnceLock::new();
fn enabled() -> bool {
    std::env::var("MAGLEV_WV2_DIAGNOSTICS").as_deref() == Ok("1")
        && std::env::var_os("MAGLEV_STATE_DIR").is_some()
}
fn target(port: &str) -> Option<String> {
    let port = port.parse::<u16>().ok()?;
    (port != 0).then(|| format!("http://127.0.0.1:{port}/"))
}
pub fn probe() -> Option<String> {
    enabled().then_some(())?;
    target(&std::env::var("MAGLEV_WV2_SELFTEST_PORT").ok()?)
}
pub fn last() -> &'static str {
    TRACE
        .get()
        .and_then(|m| m.lock().ok())
        .map(|t| t.last)
        .unwrap_or("dispatch")
}
pub fn stage(s: &'static str) {
    record(s, 0)
}
pub fn record(s: &'static str, hr: i32) {
    let Ok(mut t) = TRACE
        .get_or_init(|| {
            Mutex::new(Trace {
                start: Instant::now(),
                last: "none",
                file: if enabled() {
                    let dir =
                        std::path::PathBuf::from(std::env::var_os("MAGLEV_STATE_DIR").unwrap());
                    File::create_new(dir.join(format!("wv2-{}.jsonl", std::process::id()))).ok()
                } else {
                    None
                },
            })
        })
        .lock()
    else {
        return;
    };
    let code = hr as u32;
    let symbol = match code {
        0 => "S_OK",
        1 => "S_FALSE",
        0x80070005 => "E_ACCESSDENIED",
        0x80070057 => "E_INVALIDARG",
        0x80004002 => "E_NOINTERFACE",
        0x80010106 => "RPC_E_CHANGED_MODE",
        0x800705b4 => "ERROR_TIMEOUT",
        0x80004004 => "E_ABORT",
        0x80004005 => "E_FAIL",
        _ => "OTHER",
    };
    if hr >= 0 {
        t.last = s;
    }
    let row = serde_json::json!({"stage":s,"unix_ms":SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis(),"elapsed_ms":t.start.elapsed().as_millis(),"last":t.last,"hresult":format!("0x{code:08X}"),"win32":(code>>16==0x8007).then_some(code&65535),"symbol":symbol,"arch":std::env::consts::ARCH});
    if let Some(f) = &mut t.file {
        let _ = writeln!(f, "{row}");
        let _ = f.flush();
    }
}
#[test]
fn loopback_only() {
    assert_eq!(target("8111").unwrap(), "http://127.0.0.1:8111/");
    for s in ["0", "65536", "80@example.org", "8080/a", ""] {
        assert!(target(s).is_none())
    }
}
