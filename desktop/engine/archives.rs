//! Framework-independent desktop archive extraction service (MD-032).
//!
//! Slice 1 implements safe, bounded, pure-Rust ZIP extraction (Stored + Deflate,
//! Zip64, CRC-32, staging + no-replace promotion) using already-locked `flate2`
//! and `crc32fast`. Android builds omit this module entirely via `desktop-cli`.

use super::*;
use flate2::read::DeflateDecoder;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::Semaphore;

pub const MAX_ENTRIES: usize = 10_000;
pub const MAX_SINGLE_FILE_BYTES: u64 = 4 * 1024 * 1024 * 1024; // 4 GiB
pub const MAX_TOTAL_BYTES: u64 = 16 * 1024 * 1024 * 1024; // 16 GiB
pub const MAX_COMPRESSION_RATIO: u64 = 200;
const RATIO_CHECK_MIN_BYTES: u64 = 1024 * 1024; // 1 MiB
const MAX_PATH_LEN: usize = 1024;
const MAX_COMPONENT_LEN: usize = 200;
const MAX_PATH_DEPTH: usize = 32;
const MAX_STATE_BYTES: u64 = 4 * 1024 * 1024;
const CHUNK_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtractState {
    WaitingForDownload,
    WaitingForParts,
    Ready,
    Extracting,
    PasswordRequired,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DestMode {
    #[default]
    Subfolder,
    Beside,
    Custom,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ExtractPolicy {
    /// Disabled by default for existing and new installations.
    pub auto_extract: bool,
    pub mode: DestMode,
    pub custom_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractRecord {
    pub job_id: String,
    pub archive_path: String,
    pub dest_dir: String,
    pub state: ExtractState,
    pub extracted_bytes: u64,
    pub total_bytes: u64,
    pub files_done: usize,
    pub files_total: usize,
    pub message: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultipartInfo {
    pub family: String,
    pub stem: String,
    pub part_number: u32,
    pub digits: usize,
    pub missing_parts: Vec<u32>,
    pub parts_present: Vec<u32>,
    pub note: String,
}

/// Detect recognized multipart naming conventions (`.part01.rar`, `.7z.001`, `.zip.001`).
/// Filename patterns alone never prove archive completeness.
pub fn detect_multipart(path: &Path) -> Option<MultipartInfo> {
    let name = path.file_name()?.to_str()?;
    let lower = name.to_ascii_lowercase();
    let (family, stem, part_str) = if let Some(rest) = lower.strip_suffix(".rar") {
        let idx = rest.rfind(".part")?;
        let num = &rest[idx + 5..];
        if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        ("rar", &name[..idx], num)
    } else if let Some(dot) = lower.rfind('.') {
        let ext = &lower[dot + 1..];
        if ext.len() < 3 || !ext.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let base = &lower[..dot];
        if let Some(stem_len) = base.strip_suffix(".7z").map(str::len) {
            ("7z", &name[..stem_len], ext)
        } else if let Some(stem_len) = base.strip_suffix(".zip").map(str::len) {
            ("zip", &name[..stem_len], ext)
        } else {
            return None;
        }
    } else {
        return None;
    };

    let part_number = part_str.parse::<u32>().ok()?;
    if part_number == 0 {
        return None;
    }
    let digits = part_str.len();
    let mut parts_present = vec![];
    if let Some(parent) = path.parent() {
        if let Ok(rd) = fs::read_dir(parent) {
            for ent in rd.flatten() {
                let Some(en) = ent.file_name().to_str().map(str::to_owned) else {
                    continue;
                };
                if let Some(num) = match_multipart_member(&en, stem, family) {
                    parts_present.push(num);
                }
            }
        }
    }
    parts_present.sort_unstable();
    parts_present.dedup();
    let max_part = parts_present.last().copied().unwrap_or(part_number).max(part_number);
    let missing_parts: Vec<u32> = (1..=max_part)
        .filter(|n| !parts_present.contains(n))
        .collect();
    Some(MultipartInfo {
        family: family.into(),
        stem: stem.into(),
        part_number,
        digits,
        missing_parts,
        parts_present,
        note: "Filename patterns alone do not guarantee archive completeness.".into(),
    })
}

fn match_multipart_member(filename: &str, stem: &str, family: &str) -> Option<u32> {
    let lower = filename.to_ascii_lowercase();
    let stem_l = stem.to_ascii_lowercase();
    match family {
        "rar" => {
            let rest = lower.strip_suffix(".rar")?;
            let prefix = format!("{stem_l}.part");
            let num = rest.strip_prefix(&prefix)?;
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                num.parse::<u32>().ok().filter(|&n| n > 0)
            } else {
                None
            }
        }
        "7z" | "zip" => {
            let prefix = format!("{stem_l}.{family}.");
            let num = lower.strip_prefix(&prefix)?;
            if num.len() >= 3 && num.chars().all(|c| c.is_ascii_digit()) {
                num.parse::<u32>().ok().filter(|&n| n > 0)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn is_supported_zip(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
}

pub fn classify_unsupported_archive(path: &Path) -> Option<String> {
    if let Some(mp) = detect_multipart(path) {
        if !mp.missing_parts.is_empty() {
            return Some(format!(
                "Waiting for missing volume(s) {:?} ({}). {}",
                mp.missing_parts, mp.family, mp.note
            ));
        }
        return Some(format!(
            "Multipart {} extraction is not yet supported. Archive preserved.",
            mp.family.to_ascii_uppercase()
        ));
    }
    let lower = path.file_name()?.to_str()?.to_ascii_lowercase();
    if lower.ends_with(".rar") {
        Some("RAR extraction is not bundled (non-free license incompatible with GPL-3.0). Archive preserved.".into())
    } else if lower.ends_with(".7z") {
        Some("7z extraction is not yet implemented in Slice 1. Archive preserved.".into())
    } else if lower.ends_with(".tar") || lower.ends_with(".tar.gz") || lower.ends_with(".tgz") || lower.ends_with(".tar.xz") {
        Some("TAR archive extraction is planned for a future slice. Archive preserved.".into())
    } else {
        None
    }
}

pub fn safe_component(s: &str) -> bool {
    let upper = s.split('.').next().unwrap_or("").trim_end().to_uppercase();
    !s.is_empty()
        && s != "."
        && s != ".."
        && s.len() <= MAX_COMPONENT_LEN
        && !s.ends_with([' ', '.'])
        && !s
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
        && !matches!(
            upper.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
        )
        && !["COM", "LPT"].iter().any(|p| {
            upper
                .strip_prefix(p)
                .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
        })
}

fn validate_entry_path(raw: &str) -> Result<(PathBuf, bool)> {
    if raw.contains('\0') {
        return Err("Archive entry contains NUL byte".into());
    }
    if raw.starts_with('/') || raw.starts_with('\\') || raw.contains('\\') {
        return Err("Archive entry uses an absolute or backslash path".into());
    }
    let is_dir = raw.ends_with('/');
    let trimmed = raw.trim_end_matches('/');
    if trimmed.is_empty() {
        if is_dir {
            return Ok((PathBuf::new(), true));
        }
        return Err("Archive entry has an empty path".into());
    }
    if trimmed.len() > MAX_PATH_LEN {
        return Err("Archive entry path exceeds 1024 bytes".into());
    }
    let mut clean = PathBuf::new();
    let mut depth = 0usize;
    for part in trimmed.split('/') {
        depth += 1;
        if depth > MAX_PATH_DEPTH {
            return Err("Archive entry exceeds safe path depth (32)".into());
        }
        if !safe_component(part) {
            return Err(format!("Unsafe archive path component rejected"));
        }
        clean.push(part);
    }
    for comp in clean.components() {
        if !matches!(comp, Component::Normal(_)) {
            return Err("Unsafe archive path rejected".into());
        }
    }
    Ok((clean, is_dir))
}

#[derive(Debug)]
struct ZipEntry {
    path: PathBuf,
    is_dir: bool,
    method: u16,
    encrypted: bool,
    crc32: u32,
    compressed_size: u64,
    uncompressed_size: u64,
    local_header_offset: u64,
}

fn read_u16(b: &[u8], off: usize) -> Result<u16> {
    let slice = b.get(off..off + 2).ok_or("Truncated ZIP header")?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}
fn read_u32(b: &[u8], off: usize) -> Result<u32> {
    let slice = b.get(off..off + 4).ok_or("Truncated ZIP header")?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}
fn read_u64(b: &[u8], off: usize) -> Result<u64> {
    let slice = b.get(off..off + 8).ok_or("Truncated ZIP header")?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn parse_zip_central_dir(file: &mut File, file_len: u64) -> Result<(Vec<ZipEntry>, u64)> {
    if file_len < 22 {
        return Err("Corrupt or truncated ZIP archive (too small)".into());
    }
    let search_len = file_len.min(65_557) as usize;
    let search_start = file_len - search_len as u64;
    file.seek(SeekFrom::Start(search_start))
        .map_err(|e| format!("Cannot read ZIP footer: {e}"))?;
    let mut tail = vec![0u8; search_len];
    file.read_exact(&mut tail)
        .map_err(|e| format!("Cannot read ZIP footer: {e}"))?;

    let eocd_rel = (0..=search_len - 22)
        .rev()
        .find(|&i| read_u32(&tail, i).ok() == Some(0x0605_4b50))
        .ok_or("Missing ZIP end-of-central-directory record")?;
    let disk_no = read_u16(&tail, eocd_rel + 4)?;
    let cd_disk = read_u16(&tail, eocd_rel + 6)?;
    if disk_no != 0 || cd_disk != 0 {
        return Err("Split multi-disk ZIP archives are not yet supported".into());
    }
    let mut total_entries = u64::from(read_u16(&tail, eocd_rel + 10)?);
    let mut cd_size = u64::from(read_u32(&tail, eocd_rel + 12)?);
    let mut cd_offset = u64::from(read_u32(&tail, eocd_rel + 16)?);

    // Handle Zip64 EOCD Locator when sentinel values appear.
    if total_entries == 0xFFFF || cd_size == 0xFFFF_FFFF || cd_offset == 0xFFFF_FFFF {
        let eocd_abs = search_start + eocd_rel as u64;
        if eocd_abs < 20 {
            return Err("Missing Zip64 locator".into());
        }
        let mut loc = [0u8; 20];
        file.seek(SeekFrom::Start(eocd_abs - 20))
            .map_err(|e| format!("Cannot seek Zip64 locator: {e}"))?;
        file.read_exact(&mut loc)
            .map_err(|e| format!("Cannot read Zip64 locator: {e}"))?;
        if read_u32(&loc, 0)? != 0x0706_4b50 {
            return Err("Invalid Zip64 locator signature".into());
        }
        let z64_off = read_u64(&loc, 8)?;
        let mut z64 = [0u8; 56];
        file.seek(SeekFrom::Start(z64_off))
            .map_err(|e| format!("Cannot seek Zip64 EOCD: {e}"))?;
        file.read_exact(&mut z64)
            .map_err(|e| format!("Cannot read Zip64 EOCD: {e}"))?;
        if read_u32(&z64, 0)? != 0x0606_4b50 {
            return Err("Invalid Zip64 EOCD signature".into());
        }
        total_entries = read_u64(&z64, 32)?;
        cd_size = read_u64(&z64, 40)?;
        cd_offset = read_u64(&z64, 48)?;
    }

    if total_entries as usize > MAX_ENTRIES {
        return Err(format!("Archive exceeds safe entry limit ({MAX_ENTRIES})"));
    }
    if cd_size > 64 * 1024 * 1024 || cd_offset.saturating_add(cd_size) > file_len {
        return Err("Corrupt ZIP central directory bounds".into());
    }
    file.seek(SeekFrom::Start(cd_offset))
        .map_err(|e| format!("Cannot seek central directory: {e}"))?;
    let mut cd = vec![0u8; cd_size as usize];
    file.read_exact(&mut cd)
        .map_err(|e| format!("Cannot read central directory: {e}"))?;

    let mut pos = 0usize;
    let mut entries = Vec::with_capacity((total_entries as usize).min(1024));
    let mut seen_files = HashSet::new();
    let mut seen_dirs = HashSet::new();
    let mut total_uncompressed = 0u64;

    for _ in 0..total_entries {
        if pos + 46 > cd.len() || read_u32(&cd, pos)? != 0x0201_4b50 {
            return Err("Corrupt ZIP central directory entry".into());
        }
        let version_made_by = read_u16(&cd, pos + 4)?;
        let flags = read_u16(&cd, pos + 8)?;
        let method = read_u16(&cd, pos + 10)?;
        let crc32 = read_u32(&cd, pos + 16)?;
        let mut comp_size = u64::from(read_u32(&cd, pos + 20)?);
        let mut uncomp_size = u64::from(read_u32(&cd, pos + 24)?);
        let name_len = read_u16(&cd, pos + 28)? as usize;
        let extra_len = read_u16(&cd, pos + 30)? as usize;
        let comment_len = read_u16(&cd, pos + 32)? as usize;
        let ext_attrs = read_u32(&cd, pos + 38)?;
        let mut local_off = u64::from(read_u32(&cd, pos + 42)?);

        let name_start = pos + 46;
        let extra_start = name_start + name_len;
        let next = extra_start + extra_len + comment_len;
        if next > cd.len() {
            return Err("Truncated ZIP central directory variable field".into());
        }
        let name = std::str::from_utf8(&cd[name_start..extra_start])
            .map_err(|_| "Archive entry filename is not valid UTF-8")?;

        // Parse Zip64 extra field (0x0001) when sentinels are set.
        let extra = &cd[extra_start..extra_start + extra_len];
        let mut epos = 0usize;
        while epos + 4 <= extra.len() {
            let tag = read_u16(extra, epos)?;
            let sz = read_u16(extra, epos + 2)? as usize;
            let body_start = epos + 4;
            let body_end = body_start + sz;
            if body_end > extra.len() {
                return Err("Truncated Zip64 extra field".into());
            }
            if tag == 0x0001 {
                let mut zpos = body_start;
                if uncomp_size == 0xFFFF_FFFF && zpos + 8 <= body_end {
                    uncomp_size = read_u64(extra, zpos)?;
                    zpos += 8;
                }
                if comp_size == 0xFFFF_FFFF && zpos + 8 <= body_end {
                    comp_size = read_u64(extra, zpos)?;
                    zpos += 8;
                }
                if local_off == 0xFFFF_FFFF && zpos + 8 <= body_end {
                    local_off = read_u64(extra, zpos)?;
                }
            }
            epos = body_end;
        }

        // Reject Unix symlinks, hard links, FIFOs, devices, sockets.
        let host_os = version_made_by >> 8;
        if host_os == 3 {
            let mode = (ext_attrs >> 16) & 0o170000;
            if !matches!(mode, 0 | 0o100000 | 0o040000) {
                return Err("Archive contains unsafe symlink or special file entry".into());
            }
        }

        let (path, is_dir) = validate_entry_path(name)?;
        if path.as_os_str().is_empty() {
            pos = next;
            continue;
        }
        if !is_dir {
            if uncomp_size > MAX_SINGLE_FILE_BYTES {
                return Err("Archive entry exceeds 4 GiB safety limit".into());
            }
            if uncomp_size >= RATIO_CHECK_MIN_BYTES
                && comp_size.max(1).saturating_mul(MAX_COMPRESSION_RATIO) < uncomp_size
            {
                return Err("Archive entry exceeds safe compression ratio (possible zip bomb)".into());
            }
            total_uncompressed = total_uncompressed
                .checked_add(uncomp_size)
                .filter(|&n| n <= MAX_TOTAL_BYTES)
                .ok_or("Archive exceeds 16 GiB total extraction limit")?;
        }

        // Case-insensitive collision check across files and directories.
        let mut key = String::new();
        let parts: Vec<_> = path.components().collect();
        for (idx, c) in parts.iter().enumerate() {
            if let Component::Normal(n) = c {
                key.push('/');
                key.push_str(&n.to_string_lossy().to_uppercase());
                if idx + 1 < parts.len() {
                    if seen_files.contains(&key) {
                        return Err("Archive contains conflicting file/directory paths".into());
                    }
                    seen_dirs.insert(key.clone());
                }
            }
        }
        if is_dir {
            if seen_files.contains(&key) {
                return Err("Archive contains conflicting file/directory paths".into());
            }
            seen_dirs.insert(key);
        } else if seen_dirs.contains(&key) || !seen_files.insert(key) {
            return Err("Archive contains duplicate or conflicting entry names".into());
        }

        let encrypted = flags & 1 != 0;
        entries.push(ZipEntry {
            path,
            is_dir,
            method,
            encrypted,
            crc32,
            compressed_size: comp_size,
            uncompressed_size: uncomp_size,
            local_header_offset: local_off,
        });
        pos = next;
    }

    Ok((entries, total_uncompressed))
}

fn resolve_dest(archive: &Path, policy: &ExtractPolicy, state_dir: &Path) -> Result<PathBuf> {
    let dest = match policy.mode {
        DestMode::Subfolder => {
            let parent = archive
                .parent()
                .ok_or("Archive has no parent directory")?;
            let stem = archive
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| safe_component(s))
                .unwrap_or("extracted");
            parent.join(stem)
        }
        DestMode::Beside => archive
            .parent()
            .ok_or("Archive has no parent directory")?
            .to_path_buf(),
        DestMode::Custom => {
            let raw = policy
                .custom_dir
                .as_deref()
                .ok_or("Choose an extraction directory in Settings → Extraction")?;
            let p = PathBuf::from(raw);
            if !p.is_absolute() {
                return Err("Extraction directory must be absolute".into());
            }
            p
        }
    };
    if let Ok(canon_state) = state_dir.canonicalize() {
        if let Ok(canon_dest) = dest.canonicalize() {
            if canon_dest.starts_with(&canon_state) {
                return Err("Choose an extraction destination outside application state".into());
            }
        } else if dest.starts_with(state_dir) {
            return Err("Choose an extraction destination outside application state".into());
        }
    }
    Ok(dest)
}

fn promote_no_replace(src: &Path, dst: &Path) -> io::Result<()> {
    if dst.exists() || dst.symlink_metadata().is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Destination file already exists; refusing overwrite",
        ));
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    // Atomic hard-link no-replace promotion followed by removing the staged copy.
    if fs::hard_link(src, dst).is_ok() {
        let _ = fs::remove_file(src);
        return Ok(());
    }
    // Fallback strictly using create_new so existing unrelated files are never overwritten.
    let mut reader = File::open(src)?;
    let mut writer = OpenOptions::new().write(true).create_new(true).open(dst)?;
    io::copy(&mut reader, &mut writer)?;
    writer.sync_all()?;
    drop(writer);
    let _ = fs::remove_file(src);
    Ok(())
}

fn remove_staging(staging: &Path) {
    if staging.is_dir() && !staging.is_symlink() {
        let _ = fs::remove_dir_all(staging);
    }
}

/// Perform synchronous bounded ZIP extraction inside a sibling staging directory.
/// Source archive is never deleted or modified.
pub fn extract_zip_sync(
    archive_path: &Path,
    dest_dir: &Path,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(u64, u64, usize, usize),
) -> std::result::Result<(u64, usize), (ExtractState, String)> {
    let meta = archive_path
        .symlink_metadata()
        .map_err(|e| (ExtractState::Failed, format!("Cannot access archive: {e}")))?;
    if !meta.is_file() {
        return Err((ExtractState::Failed, "Archive path is not a regular file".into()));
    }
    let file_len = meta.len();
    let mut file = File::open(archive_path)
        .map_err(|e| (ExtractState::Failed, format!("Cannot open archive: {e}")))?;
    let (entries, total_bytes) = parse_zip_central_dir(&mut file, file_len)
        .map_err(|e| (ExtractState::Failed, e))?;

    if entries.iter().any(|e| e.encrypted) {
        return Err((
            ExtractState::PasswordRequired,
            "Archive contains encrypted entries. Password decryption is not yet bundled; archive preserved.".into(),
        ));
    }
    for e in &entries {
        if !e.is_dir && !matches!(e.method, 0 | 8) {
            return Err((
                ExtractState::Failed,
                format!("Unsupported ZIP compression method ({})", e.method),
            ));
        }
    }

    // Refuse pre-existing collisions before allocating staging files.
    for e in &entries {
        if !e.is_dir {
            let target = dest_dir.join(&e.path);
            if target.exists() || target.symlink_metadata().is_ok() {
                return Err((
                    ExtractState::Failed,
                    "Destination already contains a conflicting file; existing files preserved.".into(),
                ));
            }
        }
    }

    let parent = dest_dir
        .parent()
        .ok_or_else(|| (ExtractState::Failed, "Invalid extraction destination".into()))?;
    fs::create_dir_all(parent)
        .map_err(|e| (ExtractState::Failed, format!("Cannot prepare destination: {e}")))?;
    if !fits(Some(total_bytes), 0, free_space(parent)) {
        return Err((
            ExtractState::Failed,
            "Insufficient free space for extraction. Archive preserved.".into(),
        ));
    }

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let staging = parent.join(format!(".maglev-extract-{}-{stamp}", std::process::id()));
    fs::create_dir(&staging)
        .map_err(|e| (ExtractState::Failed, format!("Cannot create staging folder: {e}")))?;

    let files_total = entries.iter().filter(|e| !e.is_dir).count();
    let mut extracted_bytes = 0u64;
    let mut files_done = 0usize;
    let mut buf = vec![0u8; CHUNK_BYTES];
    let mut staged_files: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(files_total);

    let outcome = (|| -> std::result::Result<(), (ExtractState, String)> {
        for entry in &entries {
            if cancel.load(Ordering::Acquire) {
                return Err((ExtractState::Cancelled, "Extraction cancelled; archive preserved.".into()));
            }
            if entry.is_dir {
                fs::create_dir_all(staging.join(&entry.path))
                    .map_err(|e| (ExtractState::Failed, format!("Cannot create directory: {e}")))?;
                continue;
            }
            let local_target = staging.join(&entry.path);
            if let Some(p) = local_target.parent() {
                fs::create_dir_all(p)
                    .map_err(|e| (ExtractState::Failed, format!("Cannot create directory: {e}")))?;
            }
            // Read local file header to find exact data offset.
            file.seek(SeekFrom::Start(entry.local_header_offset))
                .map_err(|e| (ExtractState::Failed, format!("Cannot seek entry: {e}")))?;
            let mut lfh = [0u8; 30];
            file.read_exact(&mut lfh)
                .map_err(|_| (ExtractState::Failed, "Truncated ZIP local header".into()))?;
            if read_u32(&lfh, 0).map_err(|e| (ExtractState::Failed, e))? != 0x0403_4b50 {
                return Err((ExtractState::Failed, "Invalid ZIP local header signature".into()));
            }
            let l_name = u64::from(read_u16(&lfh, 26).map_err(|e| (ExtractState::Failed, e))?);
            let l_extra = u64::from(read_u16(&lfh, 28).map_err(|e| (ExtractState::Failed, e))?);
            let data_off = entry
                .local_header_offset
                .checked_add(30 + l_name + l_extra)
                .filter(|&n| n.saturating_add(entry.compressed_size) <= file_len)
                .ok_or_else(|| (ExtractState::Failed, "Corrupt ZIP entry data bounds".into()))?;
            file.seek(SeekFrom::Start(data_off))
                .map_err(|e| (ExtractState::Failed, format!("Cannot seek entry data: {e}")))?;

            let limited = (&mut file).take(entry.compressed_size);
            let mut out = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&local_target)
                .map_err(|e| (ExtractState::Failed, format!("Cannot create staged file: {e}")))?;
            let mut hasher = crc32fast::Hasher::new();
            let mut written_entry = 0u64;

            let max_entry_allowed = if entry.compressed_size > 0 && entry.uncompressed_size >= RATIO_CHECK_MIN_BYTES {
                entry.compressed_size.saturating_mul(MAX_COMPRESSION_RATIO).min(MAX_SINGLE_FILE_BYTES)
            } else {
                MAX_SINGLE_FILE_BYTES
            };

            let read_res = match entry.method {
                0 => copy_checked(
                    limited,
                    &mut out,
                    &mut buf,
                    &mut hasher,
                    &mut written_entry,
                    &mut extracted_bytes,
                    max_entry_allowed,
                    cancel,
                    &mut |done| on_progress(done, total_bytes, files_done, files_total),
                ),
                8 => copy_checked(
                    DeflateDecoder::new(limited),
                    &mut out,
                    &mut buf,
                    &mut hasher,
                    &mut written_entry,
                    &mut extracted_bytes,
                    max_entry_allowed,
                    cancel,
                    &mut |done| on_progress(done, total_bytes, files_done, files_total),
                ),
                _ => Err((ExtractState::Failed, "Unsupported compression method".into())),
            };
            read_res?;
            out.sync_all()
                .map_err(|e| (ExtractState::Failed, format!("Sync failed: {e}")))?;
            drop(out);

            if written_entry != entry.uncompressed_size {
                return Err((ExtractState::Failed, "Archive entry size mismatch (corrupt archive)".into()));
            }
            if hasher.finalize() != entry.crc32 {
                return Err((ExtractState::Failed, "Archive CRC-32 mismatch (corrupt archive)".into()));
            }
            files_done += 1;
            on_progress(extracted_bytes, total_bytes, files_done, files_total);
            staged_files.push((local_target, dest_dir.join(&entry.path)));
        }

        // Re-check all final paths before promoting any file.
        for (_, dst) in &staged_files {
            if dst.exists() || dst.symlink_metadata().is_ok() {
                return Err((
                    ExtractState::Failed,
                    "Destination changed during extraction; existing files preserved.".into(),
                ));
            }
        }
        fs::create_dir_all(dest_dir)
            .map_err(|e| (ExtractState::Failed, format!("Cannot create destination folder: {e}")))?;
        for entry in &entries {
            if entry.is_dir {
                fs::create_dir_all(dest_dir.join(&entry.path))
                    .map_err(|e| (ExtractState::Failed, format!("Cannot create folder: {e}")))?;
            }
        }
        for (src, dst) in staged_files {
            if cancel.load(Ordering::Acquire) {
                return Err((ExtractState::Cancelled, "Extraction cancelled before promotion.".into()));
            }
            promote_no_replace(&src, &dst)
                .map_err(|e| (ExtractState::Failed, format!("Cannot finalize extracted file: {e}")))?;
        }
        Ok(())
    })();

    remove_staging(&staging);
    outcome.map(|()| (extracted_bytes, files_done))
}

#[allow(clippy::too_many_arguments)]
fn copy_checked<R: Read>(
    mut reader: R,
    writer: &mut File,
    buf: &mut [u8],
    hasher: &mut crc32fast::Hasher,
    written_entry: &mut u64,
    extracted_total: &mut u64,
    max_entry_allowed: u64,
    cancel: &AtomicBool,
    on_tick: &mut impl FnMut(u64),
) -> std::result::Result<(), (ExtractState, String)> {
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err((ExtractState::Cancelled, "Extraction cancelled; archive preserved.".into()));
        }
        let n = reader
            .read(buf)
            .map_err(|e| (ExtractState::Failed, format!("Archive stream error: {e}")))?;
        if n == 0 {
            return Ok(());
        }
        *written_entry = written_entry
            .checked_add(n as u64)
            .filter(|&v| v <= max_entry_allowed)
            .ok_or_else(|| (ExtractState::Failed, "Decompressed entry exceeded safe size/ratio limit".into()))?;
        *extracted_total = extracted_total
            .checked_add(n as u64)
            .filter(|&v| v <= MAX_TOTAL_BYTES)
            .ok_or_else(|| (ExtractState::Failed, "Total extracted size exceeded 16 GiB limit".into()))?;
        hasher.update(&buf[..n]);
        writer
            .write_all(&buf[..n])
            .map_err(|e| (ExtractState::Failed, format!("Write failed: {e}")))?;
        on_tick(*extracted_total);
    }
}

pub struct ArchiveManager {
    state_dir: PathBuf,
    records: Arc<Mutex<BTreeMap<String, ExtractRecord>>>,
    cancels: Arc<Mutex<BTreeMap<String, Arc<AtomicBool>>>>,
    /// Strictly 1 concurrent extraction worker (conservative for 8 GB RAM laptops).
    gate: Arc<Semaphore>,
}

impl ArchiveManager {
    pub fn open(state_dir: &Path) -> Self {
        let path = state_dir.join("archives.json");
        let mut records: BTreeMap<String, ExtractRecord> = fs::metadata(&path)
            .ok()
            .filter(|m| m.is_file() && m.len() <= MAX_STATE_BYTES)
            .and_then(|_| fs::read(&path).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut dirty = false;
        for r in records.values_mut() {
            if r.state == ExtractState::Extracting {
                r.state = ExtractState::Interrupted;
                r.message = Some("Interrupted by shutdown; retry extraction when ready.".into());
                dirty = true;
            }
        }
        let mgr = Self {
            state_dir: state_dir.to_owned(),
            records: Arc::new(Mutex::new(records)),
            cancels: Default::default(),
            gate: Arc::new(Semaphore::new(1)),
        };
        if dirty {
            mgr.persist();
        }
        mgr
    }

    fn persist(&self) {
        let map = self.records.lock();
        if let Ok(bytes) = serde_json::to_vec(&*map) {
            let _ = crate::meta::write_atomic(&self.state_dir.join("archives.json"), &bytes);
        }
    }

    pub fn records(&self) -> BTreeMap<String, ExtractRecord> {
        self.records.lock().clone()
    }

    pub fn cancel(&self, job_id: &str) -> bool {
        if let Some(flag) = self.cancels.lock().get(job_id) {
            flag.store(true, Ordering::Release);
            true
        } else {
            false
        }
    }

    pub fn cancel_all(&self) {
        for flag in self.cancels.lock().values() {
            flag.store(true, Ordering::Release);
        }
    }

    /// Start (or retry) extraction of a completed archive job on a blocking worker thread.
    pub fn start_extract(
        &self,
        job_id: String,
        archive_path: PathBuf,
        policy: &ExtractPolicy,
        rt: &tokio::runtime::Handle,
    ) -> Result<ExtractRecord> {
        if let Some(msg) = classify_unsupported_archive(&archive_path) {
            let state = if detect_multipart(&archive_path).is_some_and(|m| !m.missing_parts.is_empty()) {
                ExtractState::WaitingForParts
            } else {
                ExtractState::Failed
            };
            let rec = ExtractRecord {
                job_id: job_id.clone(),
                archive_path: archive_path.display().to_string(),
                dest_dir: String::new(),
                state,
                extracted_bytes: 0,
                total_bytes: 0,
                files_done: 0,
                files_total: 0,
                message: Some(msg),
                updated_at: now_secs(),
            };
            self.records.lock().insert(job_id, rec.clone());
            self.persist();
            return Ok(rec);
        }
        if !is_supported_zip(&archive_path) {
            return Err("Only .zip archives are supported in Slice 1".into());
        }
        let dest_dir = resolve_dest(&archive_path, policy, &self.state_dir)?;
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut active = self.cancels.lock();
            if active.contains_key(&job_id) {
                return Err("Extraction already running for this download".into());
            }
            active.insert(job_id.clone(), cancel.clone());
        }
        let initial = ExtractRecord {
            job_id: job_id.clone(),
            archive_path: archive_path.display().to_string(),
            dest_dir: dest_dir.display().to_string(),
            state: ExtractState::Ready,
            extracted_bytes: 0,
            total_bytes: 0,
            files_done: 0,
            files_total: 0,
            message: None,
            updated_at: now_secs(),
        };
        self.records.lock().insert(job_id.clone(), initial.clone());
        self.persist();

        let records = self.records.clone();
        let cancels = self.cancels.clone();
        let gate = self.gate.clone();
        let state_dir = self.state_dir.clone();
        rt.spawn(async move {
            let _permit = match gate.acquire_owned().await {
                Ok(p) => p,
                Err(_) => {
                    cancels.lock().remove(&job_id);
                    return;
                }
            };
            {
                if let Some(r) = records.lock().get_mut(&job_id) {
                    r.state = ExtractState::Extracting;
                    r.updated_at = now_secs();
                }
                if let Ok(bytes) = serde_json::to_vec(&*records.lock()) {
                    let _ = crate::meta::write_atomic(&state_dir.join("archives.json"), &bytes);
                }
            }
            let job_key = job_id.clone();
            let recs_p = records.clone();
            let res = tokio::task::spawn_blocking(move || {
                extract_zip_sync(&archive_path, &dest_dir, &cancel, |done, total, fd, ft| {
                    if let Some(r) = recs_p.lock().get_mut(&job_key) {
                        r.extracted_bytes = done;
                        r.total_bytes = total;
                        r.files_done = fd;
                        r.files_total = ft;
                        r.updated_at = now_secs();
                    }
                })
            })
            .await;

            cancels.lock().remove(&job_id);
            {
                let mut map = records.lock();
                if let Some(r) = map.get_mut(&job_id) {
                    match res {
                        Ok(Ok((bytes, files))) => {
                            r.state = ExtractState::Completed;
                            r.extracted_bytes = bytes;
                            r.total_bytes = bytes;
                            r.files_done = files;
                            r.files_total = files;
                            r.message = None;
                        }
                        Ok(Err((st, msg))) => {
                            r.state = st;
                            r.message = Some(msg);
                        }
                        Err(_) => {
                            r.state = ExtractState::Interrupted;
                            r.message = Some("Extraction worker stopped unexpectedly.".into());
                        }
                    }
                    r.updated_at = now_secs();
                }
                if let Ok(bytes) = serde_json::to_vec(&*map) {
                    let _ = crate::meta::write_atomic(&state_dir.join("archives.json"), &bytes);
                }
            }
        });
        Ok(initial)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::DeflateEncoder, Compression};

    fn build_zip(entries: &[(&str, &[u8], u16, u16, u32)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for &(name, data, method, flags, ext_attrs) in entries {
            let local_off = out.len() as u32;
            let mut crc = crc32fast::Hasher::new();
            crc.update(data);
            let crc32 = crc.finalize();
            let comp = if method == 8 {
                let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
                enc.write_all(data).unwrap();
                enc.finish().unwrap()
            } else {
                data.to_vec()
            };
            let nb = name.as_bytes();
            // Local file header
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&flags.to_le_bytes());
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes()); // time/date
            out.extend_from_slice(&crc32.to_le_bytes());
            out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(nb);
            out.extend_from_slice(&comp);

            // Central dir header
            cd.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            cd.extend_from_slice(&((3u16 << 8) | 20).to_le_bytes()); // Unix
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&flags.to_le_bytes());
            cd.extend_from_slice(&method.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&crc32.to_le_bytes());
            cd.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&ext_attrs.to_le_bytes());
            cd.extend_from_slice(&local_off.to_le_bytes());
            cd.extend_from_slice(nb);
        }
        let cd_off = out.len() as u32;
        out.extend_from_slice(&cd);
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(cd.len() as u32).to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    fn temp_root(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "maglev-zip-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn zip_valid_empty_unicode_collision_corruption_and_guards() {
        let root = temp_root("all");
        let reg = 0o100644u32 << 16;
        let dir_mode = 0o040755u32 << 16;
        let sym_mode = 0o120777u32 << 16;

        // 1. Valid stored + deflate + nested + unicode + empty dir.
        let z = root.join("ok.zip");
        let big = b"maglev-archive-data-".repeat(200);
        fs::write(
            &z,
            build_zip(&[
                ("docs/", b"", 0, 0, dir_mode),
                ("docs/héllo.txt", b"bonjour", 0, 1 << 11, reg),
                ("nested/big.bin", &big, 8, 0, reg),
            ]),
        )
        .unwrap();
        let out = root.join("ok");
        let cancel = AtomicBool::new(false);
        let (n, files) = extract_zip_sync(&z, &out, &cancel, |_, _, _, _| {}).unwrap();
        assert_eq!(files, 2);
        assert_eq!(n, 7 + big.len() as u64);
        assert_eq!(fs::read(out.join("docs/héllo.txt")).unwrap(), b"bonjour");
        assert_eq!(fs::read(out.join("nested/big.bin")).unwrap(), big);
        assert!(z.exists(), "source archive must be preserved");

        // 2. Collision refuses overwrite and leaves unrelated file untouched.
        fs::write(out.join("docs/héllo.txt"), b"keep-me").unwrap();
        assert!(extract_zip_sync(&z, &out, &cancel, |_, _, _, _| {}).is_err());
        assert_eq!(fs::read(out.join("docs/héllo.txt")).unwrap(), b"keep-me");

        // 3. Empty archive succeeds cleanly.
        let empty = root.join("empty.zip");
        fs::write(&empty, build_zip(&[])).unwrap();
        assert_eq!(
            extract_zip_sync(&empty, &root.join("empty"), &cancel, |_, _, _, _| {}).unwrap(),
            (0, 0)
        );

        // 4. Rejects traversal, absolute path, symlink, Windows device name, duplicate names.
        for (label, entries) in [
            ("dotdot", vec![("../evil.txt", b"x".as_slice(), 0, 0, reg)]),
            ("abs", vec![("/etc/evil", b"x".as_slice(), 0, 0, reg)]),
            ("symlink", vec![("link", b"/etc/passwd".as_slice(), 0, 0, sym_mode)]),
            ("device", vec![("CON.txt", b"x".as_slice(), 0, 0, reg)]),
            (
                "dup",
                vec![
                    ("a/File.txt", b"1".as_slice(), 0, 0, reg),
                    ("A/file.txt", b"2".as_slice(), 0, 0, reg),
                ],
            ),
        ] {
            let bad = root.join(format!("{label}.zip"));
            fs::write(&bad, build_zip(&entries)).unwrap();
            assert!(
                extract_zip_sync(&bad, &root.join(label), &cancel, |_, _, _, _| {}).is_err(),
                "{label} must fail"
            );
        }

        // 5. Encrypted entry reports PasswordRequired.
        let enc = root.join("enc.zip");
        fs::write(&enc, build_zip(&[("secret.txt", b"abc", 0, 1, reg)])).unwrap();
        assert_eq!(
            extract_zip_sync(&enc, &root.join("enc"), &cancel, |_, _, _, _| {})
                .unwrap_err()
                .0,
            ExtractState::PasswordRequired
        );

        // 6. Corrupted payload fails CRC-32 check.
        let mut corrupt_bytes = build_zip(&[("a.txt", b"hello-world", 0, 0, reg)]);
        let idx = corrupt_bytes.windows(11).position(|w| w == b"hello-world").unwrap();
        corrupt_bytes[idx] ^= 0xFF;
        let corrupt = root.join("corrupt.zip");
        fs::write(&corrupt, corrupt_bytes).unwrap();
        assert_eq!(
            extract_zip_sync(&corrupt, &root.join("corrupt"), &cancel, |_, _, _, _| {})
                .unwrap_err()
                .0,
            ExtractState::Failed
        );

        // 7. Zip bomb (ratio > 200:1 on >= 1 MiB) is rejected.
        let bomb_data = vec![0u8; 2 * 1024 * 1024];
        let bomb = root.join("bomb.zip");
        fs::write(&bomb, build_zip(&[("zeros.bin", &bomb_data, 8, 0, reg)])).unwrap();
        assert_eq!(
            extract_zip_sync(&bomb, &root.join("bomb"), &cancel, |_, _, _, _| {})
                .unwrap_err()
                .0,
            ExtractState::Failed
        );

        // 8. Cancellation stops cleanly before promotion.
        let cancelled = AtomicBool::new(true);
        assert_eq!(
            extract_zip_sync(&z, &root.join("cancelled"), &cancelled, |_, _, _, _| {})
                .unwrap_err()
                .0,
            ExtractState::Cancelled
        );
        assert!(!root.join("cancelled").exists());

        // 9. Multipart detection (incomplete -> waiting, honest unsupported).
        let p1 = root.join("movie.part01.rar");
        fs::write(&p1, b"r").unwrap();
        fs::write(root.join("movie.part03.rar"), b"r").unwrap();
        let mp = detect_multipart(&p1).unwrap();
        assert_eq!(mp.family, "rar");
        assert_eq!(mp.missing_parts, vec![2]);
        assert!(classify_unsupported_archive(&p1).unwrap().contains("missing volume"));

        let s1 = root.join("set.7z.001");
        fs::write(&s1, b"7").unwrap();
        let mp7 = detect_multipart(&s1).unwrap();
        assert_eq!(mp7.family, "7z");
        assert!(mp7.missing_parts.is_empty());
        assert!(classify_unsupported_archive(&s1).unwrap().contains("not yet supported"));

        // 10. Shutdown interruption recovery via ArchiveManager.
        let state = root.join("state");
        fs::create_dir_all(&state).unwrap();
        fs::write(
            state.join("archives.json"),
            serde_json::to_vec(&BTreeMap::from([(
                "j1".to_string(),
                ExtractRecord {
                    job_id: "j1".into(),
                    archive_path: z.display().to_string(),
                    dest_dir: out.display().to_string(),
                    state: ExtractState::Extracting,
                    extracted_bytes: 10,
                    total_bytes: 100,
                    files_done: 0,
                    files_total: 1,
                    message: None,
                    updated_at: 0,
                },
            )]))
            .unwrap(),
        )
        .unwrap();
        let mgr = ArchiveManager::open(&state);
        assert_eq!(mgr.records()["j1"].state, ExtractState::Interrupted);

        fs::remove_dir_all(root).unwrap();
    }
}
