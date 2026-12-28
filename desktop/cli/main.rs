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
            let (mut out, mut n, mut hash) = (PathBuf::from("."), 4, None);
            if !url.starts_with("http://") && !url.starts_with("https://") {
                return Err("Expected HTTP(S) URL".into());
            }
            for pair in options.chunks(2) {
                let [key, value] = pair else {
                    return Err("Missing option value".into());
                };
                match key.as_str() {
                    "--output" if !value.is_empty() => out = value.into(),
                    "--connections" => {
                        n = value
                            .parse()
                            .ok()
                            .filter(|n| (1..=32).contains(n))
                            .ok_or("Expected 1..32 connections")?
                    }
                    "--sha256"
                        if value.len() == 64 && value.bytes().all(|c| c.is_ascii_hexdigit()) =>
                    {
                        hash = Some(value.clone())
                    }
                    _ => return Err("Invalid option or SHA-256. See maglev --help".into()),
                }
            }
            Ok(Command::Add(url.clone(), out, n, hash))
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
