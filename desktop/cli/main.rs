use maglev_core::http_dl::driver::desktop::Desktop;
use serde_json::Value;
use std::{
    env,
    io::{self, IsTerminal, Write},
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};

const HELP: &str = "maglev 0.1.0-alpha
  maglev download URL [--output DIR] [--connections 1..32] [--sha256 HEX]
  maglev list
  maglev info ID
  maglev resume ID
  maglev retry ID

Output defaults to the current directory. Ctrl+C or p followed by Enter pauses and saves.
Only one process can own MAGLEV_STATE_DIR. Retry may restart from zero.";
enum Command {
    List,
    Info(String),
    Run(String, bool),
    Add(String, PathBuf, u32, Option<String>),
}
fn parse(args: &[String]) -> Result<Command, String> {
    match args {
        [op] if op == "list" => Ok(Command::List),
        [op, id] if op == "info" => Ok(Command::Info(id.clone())),
        [op, id] if op == "resume" || op == "retry" => Ok(Command::Run(id.clone(), op == "retry")),
        [op, url, options @ ..] if op == "download" => {
            Desktop::validate_url(url)?;
            let (mut out, mut n, mut hash) = (None, None, None);
            for pair in options.chunks(2) {
                let [key, value] = pair else {
                    return Err("Missing option value".into());
                };
                match key.as_str() {
                    "--output" if !value.is_empty() => {
                        if out.replace(PathBuf::from(value)).is_some() {
                            return Err("Duplicate --output option".into());
                        }
                    }
                    "--connections" => {
                        let parsed = value
                            .parse()
                            .ok()
                            .filter(|n| (1..=32).contains(n))
                            .ok_or("Expected 1..32 connections")?;
                        if n.replace(parsed).is_some() {
                            return Err("Duplicate --connections option".into());
                        }
                    }
                    "--sha256"
                        if value.len() == 64 && value.bytes().all(|c| c.is_ascii_hexdigit()) =>
                    {
                        if hash.replace(value.clone()).is_some() {
                            return Err("Duplicate --sha256 option".into());
                        }
                    }
                    _ => return Err("Invalid option or SHA-256. See maglev --help".into()),
                }
            }
            Ok(Command::Add(
                url.clone(),
                out.unwrap_or_else(|| PathBuf::from(".")),
                n.unwrap_or(4),
                hash,
            ))
        }
        _ => Err(HELP.into()),
    }
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("-")
}
fn line(v: &Value) -> String {
    let bytes = v["downloaded"].as_u64().unwrap_or(0);
    let mut s = format!(
        "{} {} {:?} {bytes}",
        text(&v["id"]),
        text(&v["state"]),
        text(&v["name"])
    );
    if let Some(size) = v["size"].as_u64() {
        s += &format!("/{size}");
        if size > 0 {
            s += &format!(" ({:.1}%)", 100. * bytes as f64 / size as f64)
        }
    }
    s += " bytes";
    if v["state"] == "downloading" {
        s += &format!("  {} B/s  {} active", v["down_bps"], v["segments_active"]);
        if let Some(eta) = v["eta"].as_u64() {
            s += &format!("  ETA {eta}s")
        }
    }
    if v["state"] == "finished" {
        s += &format!(
            "  {:?}",
            PathBuf::from(text(&v["folder"])).join(text(&v["name"]))
        );
        if v["checked"] == true {
            s += "  SHA-256 verified"
        }
    }
    if !v["error"].is_null() {
        s += &format!(
            "  {}: {}",
            text(&v["error"]["code"]),
            text(&v["error"]["message"])
        )
    }
    s
}
async fn run(cmd: Command) -> Result<u8, String> {
    let db = Desktop::open(tokio::runtime::Handle::current())?;
    let id = match cmd {
        Command::List => {
            for v in db.list() {
                println!("{}", line(&v))
            }
            return Ok(0);
        }
        Command::Info(id) => {
            println!("{}", line(&db.info(&id)?));
            return Ok(0);
        }
        Command::Run(id, retry) => {
            db.restart(&id, retry)?;
            id
        }
        Command::Add(url, out, n, hash) => db.add(&url, &out, n, hash)?,
    };
    let tty = io::stderr().is_terminal();
    let mut last = String::new();
    let (tx, mut pause) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        for input in io::stdin().lines().map_while(Result::ok) {
            if input.trim() == "p" {
                let _ = tx.send(());
                break;
            }
        }
    });
    let interrupt = tokio::signal::ctrl_c();
    tokio::pin!(interrupt);
    let mut listening = true;
    loop {
        let v = db.poll(&id)?;
        let state = text(&v["state"]);
        let msg = line(&v);
        if tty {
            eprint!("\r\x1b[2K{msg}");
            let _ = io::stderr().flush();
        } else if msg != last && state != "finished" {
            eprintln!("{msg}");
            last.clone_from(&msg);
        }
        if matches!(state, "finished" | "paused" | "needs_link" | "error") {
            if tty {
                eprintln!()
            }
            db.stop(&id).await?;
            if state == "finished" {
                println!("{msg}");
                return Ok(0);
            }
            if v["checked"] == true && v["error"]["code"] == "PERMISSION" {
                eprintln!("Check permissions, destination collisions and hard-link support (exFAT/FAT32 unsupported).")
            }
            return Err(format!(
                "Download stopped: {state}, reason {}",
                text(&v["paused_by"])
            ));
        }
        tokio::select! {
            input=&mut pause, if listening=>{
                if input.is_err(){listening=false;continue}
                db.stop(&id).await?;
                eprintln!("Saved {}",line(&db.info(&id)?));
                return Ok(130)
            }
            signal=&mut interrupt=>{
                db.stop(&id).await?;
                signal.map_err(|e|e.to_string())?;
                eprintln!("\nSaved {}",line(&db.info(&id)?));
                return Ok(130)
            }
            _=tokio::time::sleep(Duration::from_millis(250))=>{}
        }
    }
}
#[tokio::main(worker_threads = 2)]
async fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    if args == ["--help"] || args == ["-h"] {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if args == ["--version"] {
        println!("maglev 0.1.0-alpha");
        return ExitCode::SUCCESS;
    }
    let cmd = match parse(&args) {
        Ok(cmd) => cmd,
        Err(e) => {
            eprintln!("{e}");
            return 2.into();
        }
    };
    match run(cmd).await {
        Ok(n) => n.into(),
        Err(e) => {
            eprintln!("maglev: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn accepts_valid_http_and_uppercase_schemes() {
        let hash = "A".repeat(64);
        match parse(&args(&[
            "download",
            "HTTPS://example.com/file.bin",
            "--output",
            "out",
            "--connections",
            "8",
            "--sha256",
            &hash,
        ])) {
            Ok(Command::Add(url, out, n, got)) => {
                assert_eq!(url, "HTTPS://example.com/file.bin");
                assert_eq!(out, PathBuf::from("out"));
                assert_eq!(n, 8);
                assert_eq!(got.as_deref(), Some(hash.as_str()));
            }
            _ => panic!("expected valid Add command"),
        }
        assert!(parse(&args(&["download", "HTTP://127.0.0.1:8080/a.bin"])).is_ok());
    }

    #[test]
    fn rejects_invalid_urls_and_embedded_credentials() {
        for bad in [
            "ftp://example.com/a",
            "file:///etc/passwd",
            "http://",
            "https:///",
            "https:///missing-host",
            "https:example.com/a",
            " http://example.com/a",
            "http://user:pass@example.com/a",
            "https://token@example.com/a",
            "not-a-url",
        ] {
            assert!(parse(&args(&["download", bad])).is_err(), "{bad}");
        }
    }

    #[test]
    fn rejects_duplicate_download_flags() {
        let hash = "0".repeat(64);
        for items in [
            &[
                "download",
                "https://example.com/a",
                "--output",
                "a",
                "--output",
                "b",
            ][..],
            &[
                "download",
                "https://example.com/a",
                "--connections",
                "2",
                "--connections",
                "4",
            ][..],
            &[
                "download",
                "https://example.com/a",
                "--sha256",
                &hash,
                "--sha256",
                &hash,
            ][..],
        ] {
            assert!(parse(&args(items)).is_err(), "{items:?}");
        }
    }
}
