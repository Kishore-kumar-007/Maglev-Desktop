//! Version 1: one bounded request and response per connection.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{self, Read, Write};
pub const MAX: usize = 128 * 1024;
pub const FIREFOX: &str = "maglev-desktop@extensions.invalid";
pub const CHROME: &str = "chrome-extension://dokdagpkpajnflfdblodkflikgcbcoai/";

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub v: u8,
    pub id: String,
    pub op: String,
    #[serde(default)]
    pub links: Vec<String>,
}

fn is_magnet(s: &str) -> bool {
    s.get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("magnet:"))
}

fn is_valid_btih(h: &str) -> bool {
    (h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        || (h.len() == 32
            && h.bytes()
                .all(|b| b.is_ascii_alphabetic() || (b'2'..=b'7').contains(&b)))
}

pub fn valid_link(s: &str) -> bool {
    if s.len() > 8192
        || s.contains('\\')
        || s.chars().any(|c| {
            c.is_control()
                || c.is_whitespace()
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
    {
        return false;
    }
    let Ok(u) = url::Url::parse(s) else {
        return false;
    };
    if is_magnet(s) {
        if !s
            .get(..8)
            .is_some_and(|p| p.eq_ignore_ascii_case("magnet:?"))
        {
            return false;
        }
        let mut has_valid_btih = false;
        for (k, v) in u.query_pairs() {
            if k.eq_ignore_ascii_case("xt") {
                if let Some(h) = v
                    .get(..9)
                    .filter(|p| p.eq_ignore_ascii_case("urn:btih:"))
                    .and_then(|_| v.get(9..))
                {
                    if !is_valid_btih(h) {
                        return false;
                    }
                    has_valid_btih = true;
                }
            }
        }
        return has_valid_btih;
    }
    matches!(u.scheme(), "http" | "https")
        && s.get(u.scheme().len()..)
            .is_some_and(|p| p.starts_with("://"))
        && u.host_str().is_some()
        && u.username().is_empty()
        && u.password().is_none()
        && !s.contains('#')
}
pub fn reply(id: &str, status: &str) -> Value {
    json!({"v":1,"id":id,"status":status})
}
pub fn parse(bytes: &[u8]) -> Result<Request, Value> {
    if bytes.len() > MAX {
        return Err(reply("", "oversize"));
    }
    let r: Request = serde_json::from_slice(bytes).map_err(|_| reply("", "invalid"))?;
    if !(1..=64).contains(&r.id.len())
        || !r.id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return Err(reply("", "invalid"));
    }
    if r.v != 1 {
        return Err(reply(&r.id, "version_mismatch"));
    }
    let ok = match r.op.as_str() {
        "status" | "focus" | "open" => r.links.is_empty(),
        "stage" => {
            (1..=100).contains(&r.links.len())
                && r.links.iter().all(|s| valid_link(s) && !is_magnet(s))
        }
        "magnet" => r.links.len() == 1 && is_magnet(&r.links[0]) && valid_link(&r.links[0]),
        _ => false,
    };
    if !ok {
        return Err(reply(&r.id, "invalid"));
    }
    Ok(r)
}
pub fn read(mut input: impl Read) -> io::Result<Vec<u8>> {
    let mut hdr = [0; 4];
    input.read_exact(&mut hdr)?;
    let n = u32::from_ne_bytes(hdr) as usize;
    if n == 0 || n > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut body = vec![0; n];
    input.read_exact(&mut body)?;
    Ok(body)
}
pub fn write(mut out: impl Write, bytes: &[u8]) -> io::Result<()> {
    if bytes.is_empty() || bytes.len() > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    out.write_all(&(bytes.len() as u32).to_ne_bytes())?;
    out.write_all(bytes)?;
    out.flush()
}
#[cfg(target_os = "linux")]
pub mod linux {
    use super::*;
    use rustix::{net::sockopt::socket_peercred, process::geteuid};
    use std::os::{
        linux::net::SocketAddrExt,
        unix::net::{SocketAddr, UnixStream},
    };
    pub fn uid() -> u32 {
        geteuid().as_raw()
    }
    pub fn address() -> io::Result<SocketAddr> {
        let scope = std::env::var("MAGLEV_BRIDGE_TEST_ID").unwrap_or_default();
        if scope.len() > 40 || !scope.bytes().all(|x| x.is_ascii_alphanumeric()) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        SocketAddr::from_abstract_name(format!(
            "org.maglev.desktop.v1.{}.{scope}",
            geteuid().as_raw()
        ))
    }
    pub fn exchange(bytes: &[u8]) -> io::Result<Vec<u8>> {
        let s = UnixStream::connect_addr(&address()?)?;
        if socket_peercred(&s)?.uid != geteuid() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let timeout = Some(std::time::Duration::from_secs(4));
        s.set_read_timeout(timeout)?;
        s.set_write_timeout(timeout)?;
        write(&s, bytes)?;
        read(&s)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_bounds() {
        let mut buf = vec![];
        write(&mut buf, b"hello").unwrap();
        assert_eq!(read(&buf[..]).unwrap(), b"hello");
        for n in 0..buf.len() {
            assert!(read(&buf[..n]).is_err());
        }
        assert!(read(&u32::MAX.to_ne_bytes()[..]).is_err());
        assert!(write(Vec::new(), &vec![1; MAX + 1]).is_err());
    }
    #[test]
    fn schema() {
        let mut req = json!({"id":"abc","v":1,"op":"stage","links":["https://example.test/a"]});
        assert!(parse(req.to_string().as_bytes()).is_ok());
        for (k, v) in [
            ("v", json!(2)),
            ("op", json!("run")),
            ("cookie", json!("no")),
            ("links", json!(vec!["https://a.test"; 101])),
        ] {
            let mut bad = req.clone();
            bad[k] = v;
            assert!(parse(bad.to_string().as_bytes()).is_err());
        }
        for u in [
            "data:x",
            "https://x:y@a/",
            "file:///abc",
            "https://a/\nhttps://b",
            "https://a/#key",
            "magnet:?xt=bad",
        ] {
            req["links"] = json!([u]);
            assert!(parse(req.to_string().as_bytes()).is_err());
        }
    }
    #[test]
    fn magnet_case_and_mixed_xt() {
        let hex = "0123456789abcdef0123456789abcdef01234567";
        let b32 = "AERUKZ4JVPG66AJDIVTYTK6N54ASGRLH";
        for ok in [
            format!("magnet:?xt=urn:btih:{hex}"),
            format!("MAGNET:?XT=URN:BTIH:{hex}"),
            format!("Magnet:?xt=Urn:Btih:{b32}"),
            format!("magnet:?xt=urn:btih:{hex}&xt=urn:btmh:1220deadbeef"),
        ] {
            assert!(valid_link(&ok), "expected valid: {ok}");
            let mag = json!({"id":"m1","v":1,"op":"magnet","links":[ok]});
            assert!(parse(mag.to_string().as_bytes()).is_ok());
            let stage = json!({"id":"s1","v":1,"op":"stage","links":[ok]});
            assert!(parse(stage.to_string().as_bytes()).is_err());
        }
        for bad in [
            format!("magnet:?xt=urn:btih:bad&xt=urn:btih:{hex}"),
            format!("magnet:?xt=urn:btih:{hex}&xt=urn:btih:bad"),
            format!("MAGNET:?xt=URN:BTIH:nothex&xt=urn:btih:{hex}"),
            format!("MAGNET:xt=urn:btih:{hex}"),
        ] {
            assert!(!valid_link(&bad), "expected invalid: {bad}");
            let mag = json!({"id":"m2","v":1,"op":"magnet","links":[bad]});
            assert!(parse(mag.to_string().as_bytes()).is_err());
        }
    }
}

#[cfg(windows)]
pub mod pipe;
