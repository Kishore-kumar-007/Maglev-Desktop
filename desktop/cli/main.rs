use maglev_core::http_dl::driver::desktop::{
    format::{format_bytes, format_duration, format_percent, format_speed},
    AddRequest, ConcurrencyLimits, Desktop, DesktopConfig, DesktopSnapshot, JobSnapshot, QueueAction, QueueMode,
};
use std::{
    collections::{HashMap, HashSet},
    env,
    io::{self, IsTerminal, Write},
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};

const VERSION: &str = "maglev 0.1.1-alpha";
const HELP: &str = "maglev 0.1.1-alpha
  maglev download URL [URL ...] [--output DIR] [--connections 1..32] [--sha256 HEX]
                  [--priority N] [--max-active N] [--max-global-conns N] [--max-per-host N]
                  [--paused] [--json]
  maglev batch URL [URL ...] [same options as download, without --sha256]
  maglev queue [--max-active N] [--max-global-conns N] [--max-per-host N] [--json]
  maglev list [--json]
  maglev info ID [--json]
  maglev resume ID [--max-active N] [--max-global-conns N] [--max-per-host N] [--json]
  maglev retry ID [--max-active N] [--max-global-conns N] [--max-per-host N] [--json]
  maglev resume-all [--max-active N] [--max-global-conns N] [--max-per-host N] [--json]
  maglev pause ID [--json]
  maglev pause-all [--json]
  maglev cancel ID [--delete-files] [--json]
  maglev remove ID [--json]

Units in human output use decimal SI (1 KB = 1,000 B); --json emits exact raw integers.
Defaults: 3 active downloads, 4 connections each, 12 global, 12 per host.
Press Ctrl+C or enter p + Enter in the owning terminal to pause and save cleanly.
Only one process can own MAGLEV_STATE_DIR at a time (no background daemon).
Direct HTTP(S) file downloads only; media-page extraction (e.g. yt-dlp) is not included.
Explicit --delete-files is required for cancel to delete partial files; remove keeps completed files.";

#[derive(Debug, Default, Clone)]
struct LimitOverrides {
    max_active: Option<u32>,
    max_global_conns: Option<u32>,
    max_per_host: Option<u32>,
}

impl LimitOverrides {
    fn apply(&self, mut limits: ConcurrencyLimits) -> ConcurrencyLimits {
        if let Some(v) = self.max_active {
            limits.max_active = v;
        }
        if let Some(v) = self.max_global_conns {
            limits.max_global_connections = v;
        }
        if let Some(v) = self.max_per_host {
            limits.max_per_host_connections = v;
        }
        limits
    }

    fn apply_flag(&mut self, key: &str, value: &str) -> Result<bool, String> {
        match key {
            "--max-active" => {
                let parsed: u32 = value
                    .parse()
                    .ok()
                    .filter(|&v| v <= 64)
                    .ok_or("Expected --max-active 0..64")?;
                if self.max_active.replace(parsed).is_some() {
                    return Err("Duplicate --max-active option".into());
                }
                Ok(true)
            }
            "--max-global-conns" => {
                let parsed: u32 = value
                    .parse()
                    .ok()
                    .filter(|&v| v <= 256)
                    .ok_or("Expected --max-global-conns 0..256")?;
                if self.max_global_conns.replace(parsed).is_some() {
                    return Err("Duplicate --max-global-conns option".into());
                }
                Ok(true)
            }
            "--max-per-host" => {
                let parsed: u32 = value
                    .parse()
                    .ok()
                    .filter(|&v| v <= 64)
                    .ok_or("Expected --max-per-host 0..64")?;
                if self.max_per_host.replace(parsed).is_some() {
                    return Err("Duplicate --max-per-host option".into());
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

#[derive(Debug)]
enum Command {
    List {
        json: bool,
    },
    Info {
        id: String,
        json: bool,
    },
    AddRun {
        urls: Vec<String>,
        output: PathBuf,
        connections: Option<u32>,
        sha256: Option<String>,
        priority: i32,
        paused: bool,
        limits: LimitOverrides,
        json: bool,
    },
    QueueRun {
        limits: LimitOverrides,
        json: bool,
    },
    Resume {
        id: String,
        limits: LimitOverrides,
        json: bool,
    },
    Retry {
        id: String,
        limits: LimitOverrides,
        json: bool,
    },
    ResumeAll {
        limits: LimitOverrides,
        json: bool,
    },
    Pause {
        id: String,
        json: bool,
    },
    PauseAll {
        json: bool,
    },
    Cancel {
        id: String,
        delete_files: bool,
        json: bool,
    },
    Remove {
        id: String,
        json: bool,
    },
}

fn parse_limit_flags(rest: &[String]) -> Result<(LimitOverrides, bool), String> {
    let mut limits = LimitOverrides::default();
    let mut json = false;
    let mut i = 0;
    while i < rest.len() {
        match rest[i].as_str() {
            "--json" => {
                if json {
                    return Err("Duplicate --json option".into());
                }
                json = true;
                i += 1;
            }
            flag => {
                let value = rest.get(i + 1).ok_or("Missing option value")?;
                if !limits.apply_flag(flag, value)? {
                    return Err(format!("Invalid option {flag}. See maglev --help"));
                }
                i += 2;
            }
        }
    }
    Ok((limits, json))
}

fn parse_json_only(rest: &[String]) -> Result<bool, String> {
    match rest {
        [] => Ok(false),
        [flag] if flag == "--json" => Ok(true),
        _ => Err("Invalid option. See maglev --help".into()),
    }
}

fn parse_download_like(args: &[String], is_batch: bool) -> Result<Command, String> {
    let mut urls = Vec::new();
    let mut output: Option<PathBuf> = None;
    let mut connections: Option<u32> = None;
    let mut sha256: Option<String> = None;
    let mut priority: Option<i32> = None;
    let mut paused = false;
    let mut json = false;
    let mut limits = LimitOverrides::default();
    let mut i = 0;
    while i < args.len() {
        let token = &args[i];
        if token.starts_with('-') {
            match token.as_str() {
                "--paused" => {
                    if paused {
                        return Err("Duplicate --paused option".into());
                    }
                    paused = true;
                    i += 1;
                }
                "--json" => {
                    if json {
                        return Err("Duplicate --json option".into());
                    }
                    json = true;
                    i += 1;
                }
                "--output" => {
                    let value = args.get(i + 1).ok_or("Missing option value")?;
                    if value.is_empty() {
                        return Err("Invalid option or SHA-256. See maglev --help".into());
                    }
                    if output.replace(PathBuf::from(value)).is_some() {
                        return Err("Duplicate --output option".into());
                    }
                    i += 2;
                }
                "--connections" => {
                    let value = args.get(i + 1).ok_or("Missing option value")?;
                    let parsed = value
                        .parse()
                        .ok()
                        .filter(|n| (1..=32).contains(n))
                        .ok_or("Expected 1..32 connections")?;
                    if connections.replace(parsed).is_some() {
                        return Err("Duplicate --connections option".into());
                    }
                    i += 2;
                }
                "--sha256" => {
                    let value = args.get(i + 1).ok_or("Missing option value")?;
                    if value.len() != 64 || !value.bytes().all(|c| c.is_ascii_hexdigit()) {
                        return Err("Invalid option or SHA-256. See maglev --help".into());
                    }
                    if sha256.replace(value.clone()).is_some() {
                        return Err("Duplicate --sha256 option".into());
                    }
                    i += 2;
                }
                "--priority" => {
                    let value = args.get(i + 1).ok_or("Missing option value")?;
                    let parsed: i32 = value
                        .parse()
                        .ok()
                        .filter(|n| (-1000..=1000).contains(n))
                        .ok_or("Expected --priority -1000..1000")?;
                    if priority.replace(parsed).is_some() {
                        return Err("Duplicate --priority option".into());
                    }
                    i += 2;
                }
                flag => {
                    let value = args.get(i + 1).ok_or("Missing option value")?;
                    if !limits.apply_flag(flag, value)? {
                        return Err("Invalid option or SHA-256. See maglev --help".into());
                    }
                    i += 2;
                }
            }
        } else {
            let saw_option = output.is_some()
                || connections.is_some()
                || sha256.is_some()
                || priority.is_some()
                || paused
                || json
                || limits.max_active.is_some()
                || limits.max_global_conns.is_some()
                || limits.max_per_host.is_some();
            if saw_option {
                return Err("Place all URLs before options".into());
            }
            Desktop::validate_url(token)?;
            urls.push(token.clone());
            i += 1;
        }
    }
    if urls.is_empty() {
        return Err(HELP.into());
    }
    if (is_batch || urls.len() > 1) && sha256.is_some() {
        return Err("--sha256 can only be used with a single URL".into());
    }
    Ok(Command::AddRun {
        urls,
        output: output.unwrap_or_else(|| PathBuf::from(".")),
        connections,
        sha256,
        priority: priority.unwrap_or(0),
        paused,
        limits,
        json,
    })
}

fn parse(args: &[String]) -> Result<Command, String> {
    match args {
        [op, rest @ ..] if op == "list" => Ok(Command::List {
            json: parse_json_only(rest)?,
        }),
        [op, id, rest @ ..] if op == "info" => Ok(Command::Info {
            id: id.clone(),
            json: parse_json_only(rest)?,
        }),
        [op, rest @ ..] if op == "download" || op == "batch" => {
            parse_download_like(rest, op == "batch")
        }
        [op, rest @ ..] if op == "queue" => {
            let (limits, json) = parse_limit_flags(rest)?;
            Ok(Command::QueueRun { limits, json })
        }
        [op, id, rest @ ..] if op == "resume" => {
            let (limits, json) = parse_limit_flags(rest)?;
            Ok(Command::Resume {
                id: id.clone(),
                limits,
                json,
            })
        }
        [op, id, rest @ ..] if op == "retry" => {
            let (limits, json) = parse_limit_flags(rest)?;
            Ok(Command::Retry {
                id: id.clone(),
                limits,
                json,
            })
        }
        [op, rest @ ..] if op == "resume-all" => {
            let (limits, json) = parse_limit_flags(rest)?;
            Ok(Command::ResumeAll { limits, json })
        }
        [op, id, rest @ ..] if op == "pause" => Ok(Command::Pause {
            id: id.clone(),
            json: parse_json_only(rest)?,
        }),
        [op, rest @ ..] if op == "pause-all" => Ok(Command::PauseAll {
            json: parse_json_only(rest)?,
        }),
        [op, id, rest @ ..] if op == "cancel" => {
            let mut delete_files = false;
            let mut json = false;
            for flag in rest {
                match flag.as_str() {
                    "--delete-files" if !delete_files => delete_files = true,
                    "--json" if !json => json = true,
                    _ => return Err("Invalid option. See maglev --help".into()),
                }
            }
            Ok(Command::Cancel {
                id: id.clone(),
                delete_files,
                json,
            })
        }
        [op, id, rest @ ..] if op == "remove" => Ok(Command::Remove {
            id: id.clone(),
            json: parse_json_only(rest)?,
        }),
        _ => Err(HELP.into()),
    }
}

fn describe_error(job: &JobSnapshot) -> Option<String> {
    let err = job.error.as_ref()?;
    let text = match err.code.as_str() {
        "NOT_A_FILE" => format!(
            "{}: This link opened a web page or streaming playlist rather than a direct file. Maglev Desktop currently supports direct HTTP(S) file downloads only (media-page extraction such as yt-dlp is not included in this phase). Copy the direct file URL and try again.",
            err.code
        ),
        "IS_STREAM" => format!(
            "{}: This link points to a streaming playlist (HLS/DASH), not a direct file. Maglev Desktop currently supports direct HTTP(S) file downloads only (media extraction is not included in this phase).",
            err.code
        ),
        _ => format!("{}: {}", err.code, err.message),
    };
    Some(text)
}

fn format_job_line(j: &JobSnapshot) -> String {
    let mut s = format!(
        "{} {} {:?} {}",
        j.id,
        j.state,
        j.name,
        format_bytes(j.downloaded)
    );
    if let Some(size) = j.size {
        s += &format!(" / {}", format_bytes(size));
        if let Some(pct) = format_percent(j.downloaded, Some(size)) {
            s += &format!(" ({pct})");
        }
    }
    if j.state == "queued" {
        if let Some(pos) = j.queue_position {
            s += &format!("  queue #{pos}");
        }
    }
    if j.state == "downloading" {
        s += &format!(
            "  {}  {} active",
            format_speed(j.down_bps),
            j.segments_active
        );
        if let Some(eta) = j.eta {
            s += &format!("  ETA {}", format_duration(eta));
        }
    }
    if j.active_secs > 0 && matches!(j.state.as_str(), "downloading" | "paused" | "finished") {
        s += &format!("  elapsed {}", format_duration(j.active_secs));
    }
    if j.state == "paused" {
        if let Some(reason) = j.paused_by.as_deref().filter(|r| !r.is_empty()) {
            s += &format!("  ({reason})");
            if matches!(reason, "storage_full" | "storage_unavailable") {
                if let Some(notice) = &j.notice {
                    s += &format!("  {notice}");
                }
            }
        }
    }
    if j.state == "finished" {
        if let Some(dest) = j.destination_path.as_deref() {
            s += &format!("  {dest:?}");
        }
        if j.verified {
            s += "  SHA-256 verified";
        }
    }
    if let Some(err) = describe_error(j) {
        s += &format!("  {err}");
    }
    s
}

fn format_summary_line(snap: &DesktopSnapshot) -> String {
    let st = &snap.stats;
    let mut s = format!(
        "{} active ({} conns), {} queued, {} done",
        st.active_jobs, st.active_connections, st.queued_jobs, st.finished_jobs
    );
    if st.paused_jobs > 0 {
        s += &format!(", {} paused", st.paused_jobs);
    }
    if st.failed_jobs > 0 {
        s += &format!(", {} failed", st.failed_jobs);
    }
    if st.total_down_bps > 0 {
        s += &format!("  {}", format_speed(st.total_down_bps));
    }
    if let Some(eta) = st.active_eta_secs {
        s += &format!("  ETA {}", format_duration(eta));
    }
    s
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    println!("{text}");
    Ok(())
}

fn clear_tty_line(tty: bool) {
    if tty {
        eprint!("\r\x1b[2K");
        let _ = io::stderr().flush();
    }
}

fn spawn_pause_listener() -> (tokio::sync::oneshot::Receiver<()>, bool) {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        for input in io::stdin().lines().map_while(Result::ok) {
            if input.trim() == "p" {
                let _ = tx.send(());
                break;
            }
        }
    });
    (rx, true)
}

fn terminal_error_message(job: &JobSnapshot) -> String {
    match job.state.as_str() {
        "error" => match describe_error(job) {
            Some(msg) => format!("Download failed: {msg}"),
            None => "Download failed".into(),
        },
        "needs_link" => match job.error.as_ref() {
            Some(e) => format!("Link needs attention ({}): {}", e.code, e.message),
            None => "Link needs attention".into(),
        },
        "paused" => match job.paused_by.as_deref().filter(|r| !r.is_empty()) {
            Some(reason) => format!("Download paused ({reason})"),
            None => "Download paused".into(),
        },
        other => format!("Download stopped: {other}"),
    }
}

async fn run_foreground(
    db: &Desktop,
    tracked: Option<&[String]>,
    json: bool,
) -> Result<u8, String> {
    let tty = io::stderr().is_terminal() && !json;
    let mut last_lines: HashMap<String, String> = HashMap::new();
    let mut printed_terminal: HashSet<String> = HashSet::new();
    let mut seen_ids: HashSet<String> = match tracked {
        Some(ids) => ids.iter().cloned().collect(),
        None => db
            .snapshot()
            .jobs
            .into_iter()
            .filter(|j| {
                !matches!(
                    j.state.as_str(),
                    "paused" | "finished" | "error" | "needs_link"
                )
            })
            .map(|j| j.id)
            .collect(),
    };
    let mut failed_any = false;
    let mut first_error: Option<String> = None;
    let (mut pause_rx, mut listening) = spawn_pause_listener();
    let interrupt = tokio::signal::ctrl_c();
    tokio::pin!(interrupt);

    loop {
        let snap = db.tick()?;
        if tracked.is_none() {
            for j in &snap.jobs {
                if !matches!(
                    j.state.as_str(),
                    "paused" | "finished" | "error" | "needs_link"
                ) {
                    seen_ids.insert(j.id.clone());
                }
            }
        }
        let jobs: Vec<&JobSnapshot> = snap
            .jobs
            .iter()
            .filter(|j| seen_ids.contains(&j.id))
            .collect();

        let mut pending = 0usize;
        let mut active_lines = Vec::new();
        for job in &jobs {
            let state = job.state.as_str();
            let line = format_job_line(job);
            if matches!(state, "finished" | "error" | "needs_link" | "paused") {
                if printed_terminal.insert(job.id.clone()) {
                    clear_tty_line(tty);
                    if state == "finished" {
                        if !json {
                            println!("{line}");
                        }
                    } else {
                        failed_any = true;
                        let msg = if !json {
                            match job.error.as_ref() {
                                Some(e) => format!("Download failed ({})", e.code),
                                None => terminal_error_message(job),
                            }
                        } else {
                            terminal_error_message(job)
                        };
                        if !json {
                            eprintln!("{line}");
                        }
                        if first_error.is_none() {
                            first_error = Some(msg);
                        }
                    }
                }
            } else {
                pending += 1;
                active_lines.push((job.id.clone(), line));
            }
        }

        if tty && !active_lines.is_empty() {
            let bar = if active_lines.len() == 1 {
                active_lines[0].1.clone()
            } else {
                format_summary_line(&snap)
            };
            eprint!("\r\x1b[2K{bar}");
            let _ = io::stderr().flush();
        } else if !json {
            for (id, line) in active_lines {
                if last_lines.get(&id).map(String::as_str) != Some(line.as_str()) {
                    eprintln!("{line}");
                    last_lines.insert(id, line);
                }
            }
        }

        if pending == 0 {
            clear_tty_line(tty);
            db.shutdown().await?;
            if json {
                if let Some(ids) = tracked {
                    if ids.len() == 1 {
                        print_json(&db.info(&ids[0])?)?;
                    } else {
                        print_json(&db.snapshot())?;
                    }
                } else {
                    print_json(&db.snapshot())?;
                }
            }
            if failed_any {
                return Err(
                    first_error.unwrap_or_else(|| "One or more downloads did not finish".into())
                );
            }
            return Ok(0);
        }

        tokio::select! {
            input = &mut pause_rx, if listening => {
                if input.is_err() {
                    listening = false;
                    continue;
                }
                clear_tty_line(tty);
                let paused_snap = if let Some([single]) = tracked {
                    let job = db.pause(single).await?;
                    db.shutdown().await?;
                    if json {
                        print_json(&job)?;
                    } else {
                        eprintln!("Saved {}", format_job_line(&job));
                    }
                    None
                } else {
                    let snap = db.pause_all().await?;
                    db.shutdown().await?;
                    Some(snap)
                };
                if let Some(snap) = paused_snap {
                    if json {
                        print_json(&snap)?;
                    } else {
                        for j in snap.jobs.iter().filter(|j| j.state == "paused") {
                            eprintln!("Saved {}", format_job_line(j));
                        }
                    }
                }
                return Ok(130);
            }
            signal = &mut interrupt => {
                clear_tty_line(tty);
                if let Some([single]) = tracked {
                    let job = db.pause(single).await?;
                    db.shutdown().await?;
                    signal.map_err(|e| e.to_string())?;
                    if json {
                        print_json(&job)?;
                    } else {
                        eprintln!("Saved {}", format_job_line(&job));
                    }
                } else {
                    let snap = db.pause_all().await?;
                    db.shutdown().await?;
                    signal.map_err(|e| e.to_string())?;
                    if json {
                        print_json(&snap)?;
                    } else {
                        for j in snap.jobs.iter().filter(|j| j.state == "paused") {
                            eprintln!("Saved {}", format_job_line(j));
                        }
                    }
                }
                return Ok(130);
            }
            _ = tokio::time::sleep(Duration::from_millis(200)) => {}
        }
    }
}

async fn run(cmd: Command) -> Result<u8, String> {
    let mut cfg = DesktopConfig::default();
    match &cmd {
        Command::AddRun { limits, .. }
        | Command::QueueRun { limits, .. }
        | Command::Resume { limits, .. }
        | Command::Retry { limits, .. }
        | Command::ResumeAll { limits, .. } => {
            cfg.limits = limits.apply(cfg.limits);
        }
        _ => {}
    }
    let db = Desktop::open_with_config(tokio::runtime::Handle::current(), cfg)?;
    if db.queue_mode() != QueueMode::Running {
        match &cmd {
            Command::QueueRun { .. } => {
                db.control_queue(QueueAction::Start, None).await?;
            }
            Command::ResumeAll { .. } | Command::Retry { .. } | Command::Resume { .. }
            | Command::AddRun { paused: false, .. } => {
                return Err("HTTP queue held. Use maglev queue to start eligible jobs first.".into());
            }
            _ => {}
        }
    }
    let out = match cmd {
        Command::List { json } => {
            let snap = db.snapshot();
            if json {
                print_json(&snap)?;
            } else {
                for j in &snap.jobs {
                    println!("{}", format_job_line(j));
                }
                if !snap.jobs.is_empty() {
                    println!("Summary: {}", format_summary_line(&snap));
                }
            }
            Ok(0)
        }
        Command::Info { id, json } => {
            let job = db.info(&id)?;
            if json {
                print_json(&job)?;
            } else {
                println!("{}", format_job_line(&job));
            }
            Ok(0)
        }
        Command::Pause { id, json } => {
            let job = db.pause(&id).await?;
            if json {
                print_json(&job)?;
            } else {
                println!("Saved {}", format_job_line(&job));
            }
            Ok(0)
        }
        Command::PauseAll { json } => {
            let snap = db.pause_all().await?;
            if json {
                print_json(&snap)?;
            } else {
                println!("Paused all: {}", format_summary_line(&snap));
            }
            Ok(0)
        }
        Command::Cancel {
            id,
            delete_files,
            json,
        } => {
            db.cancel(&id, delete_files).await?;
            if json {
                print_json(&db.snapshot())?;
            } else {
                let note = if delete_files {
                    "and deleted partial files"
                } else {
                    "(partial files kept)"
                };
                println!("Cancelled {id} {note}");
            }
            Ok(0)
        }
        Command::Remove { id, json } => {
            db.remove_completed(&id)?;
            if json {
                print_json(&db.snapshot())?;
            } else {
                println!("Removed history entry {id} (downloaded file kept)");
            }
            Ok(0)
        }
        Command::AddRun {
            urls,
            output,
            connections,
            sha256,
            priority,
            paused,
            json,
            ..
        } => {
            let mut ids = Vec::with_capacity(urls.len());
            for url in urls {
                let id = db
                    .add_request(AddRequest {
                        url,
                        folder: output.clone(),
                        connections,
                        sha256: sha256.clone(),
                        priority,
                        start_paused: paused,
                    })
                    .await?;
                ids.push(id);
            }
            if paused {
                if json {
                    if ids.len() == 1 {
                        print_json(&db.info(&ids[0])?)?;
                    } else {
                        print_json(&db.snapshot())?;
                    }
                } else {
                    for id in &ids {
                        println!("Added paused {}", format_job_line(&db.info(id)?));
                    }
                }
                Ok(0)
            } else {
                run_foreground(&db, Some(&ids), json).await
            }
        }
        Command::QueueRun { json, .. } => run_foreground(&db, None, json).await,
        Command::Resume { id, json, .. } => {
            db.resume(&id)?;
            run_foreground(&db, Some(&[id]), json).await
        }
        Command::Retry { id, json, .. } => {
            db.retry(&id)?;
            run_foreground(&db, Some(&[id]), json).await
        }
        Command::ResumeAll { json, .. } => {
            let ids = db.resume_all()?;
            if ids.is_empty() {
                if json {
                    print_json(&db.snapshot())?;
                } else {
                    println!("No manually paused jobs to resume");
                }
                Ok(0)
            } else {
                run_foreground(&db, Some(&ids), json).await
            }
        }
    };
    let _ = db.shutdown().await;
    out
}

#[tokio::main(worker_threads = 2)]
async fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    if args == ["--help"] || args == ["-h"] {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if args == ["--version"] {
        println!("{VERSION}");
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
            "--priority",
            "10",
            "--max-active",
            "2",
            "--max-global-conns",
            "8",
            "--max-per-host",
            "4",
            "--json",
        ])) {
            Ok(Command::AddRun {
                urls,
                output,
                connections,
                sha256,
                priority,
                limits,
                json,
                paused,
            }) => {
                assert_eq!(urls, vec!["HTTPS://example.com/file.bin"]);
                assert_eq!(output, PathBuf::from("out"));
                assert_eq!(connections, Some(8));
                assert_eq!(sha256.as_deref(), Some(hash.as_str()));
                assert_eq!(priority, 10);
                assert_eq!(limits.max_active, Some(2));
                assert_eq!(limits.max_global_conns, Some(8));
                assert_eq!(limits.max_per_host, Some(4));
                assert!(json);
                assert!(!paused);
            }
            _ => panic!("expected valid AddRun command"),
        }
        assert!(parse(&args(&["download", "HTTP://127.0.0.1:8080/a.bin"])).is_ok());
    }

    #[test]
    fn accepts_batch_and_management_commands() {
        assert!(matches!(
            parse(&args(&[
                "batch",
                "https://example.com/1",
                "https://example.com/2",
                "--max-active",
                "2",
                "--json"
            ])),
            Ok(Command::AddRun { urls, .. }) if urls.len() == 2
        ));
        assert!(matches!(
            parse(&args(&["queue", "--max-active", "3", "--json"])),
            Ok(Command::QueueRun { json: true, .. })
        ));
        assert!(matches!(
            parse(&args(&["cancel", "dl_123", "--delete-files"])),
            Ok(Command::Cancel {
                delete_files: true,
                ..
            })
        ));
        assert!(matches!(
            parse(&args(&["remove", "dl_123", "--json"])),
            Ok(Command::Remove { json: true, .. })
        ));
        assert!(matches!(
            parse(&args(&["pause-all", "--json"])),
            Ok(Command::PauseAll { json: true })
        ));
        assert!(matches!(
            parse(&args(&["resume-all"])),
            Ok(Command::ResumeAll { .. })
        ));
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
    fn rejects_duplicate_download_flags_and_multi_sha256() {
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
            &[
                "download",
                "https://example.com/a",
                "https://example.com/b",
                "--sha256",
                &hash,
            ][..],
            &["batch", "https://example.com/a", "--sha256", &hash][..],
        ] {
            assert!(parse(&args(items)).is_err(), "{items:?}");
        }
    }

    #[test]
    fn explains_media_links_and_avoids_empty_reason() {
        let web = JobSnapshot {
            id: "dl_1".into(),
            name: "watch".into(),
            state: "error".into(),
            downloaded: 0,
            size: None,
            down_bps: 0,
            eta: None,
            segments_active: 0,
            segments_requested: 4,
            queue_position: None,
            priority: 0,
            checked: false,
            verified: false,
            verification_state: "none".into(),
            error: Some(maglev_core::http_dl::driver::DlErrInfo {
                code: "NOT_A_FILE".into(),
                message: "This link opens a web page, not a file.".into(),
                http_status: None,
            }),
            paused_by: None,
            notice: None,
            added_at: 0,
            finished_at: None,
            active_secs: 0,
            folder: ".".into(),
            destination_path: None,
            url_display: "https://example.com/watch".into(),
            down_limit_bps: 0,
        };
        let line = format_job_line(&web);
        let err = terminal_error_message(&web);
        assert!(
            line.contains("NOT_A_FILE") && line.contains("yt-dlp"),
            "{line}"
        );
        assert!(
            !line.contains("reason -") && !err.contains("reason -"),
            "{err}"
        );
    }
}
