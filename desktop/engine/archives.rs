//! Framework-independent desktop archive extraction service (MD-032).
//!
//! ZIP and TAR family extraction (Stored + Deflate,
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
const MAX_HISTORY_RECORDS: usize = 10_000;
const MAX_DIR_SCAN: usize = 20_000;
const MAX_MESSAGE_BYTES: usize = 1024;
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
    /// Basename of private staging folder while extracting; retained for manual review if interrupted.
    #[serde(default)]
    pub staging_dir: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultipartManifest {
    pub set_key: String,
    pub family: String,
    pub stem: String,
    pub volumes: Vec<(u32, String, u64)>,
    pub total_bytes: u64,
    pub complete_names: bool,
    pub missing_parts: Vec<u32>,
    pub note: String,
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
        if let Some(num) = ext
            .strip_prefix('z')
            .filter(|v| v.len() >= 2 && v.bytes().all(|c| c.is_ascii_digit()))
        {
            ("spanned-zip", &name[..dot], num)
        } else {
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
        }
    } else {
        return None;
    };

    let part_number = part_str.parse::<u32>().ok()?;
    if part_number == 0 {
        return None;
    }
    let digits = part_str.len();
    let mut parts_present = std::collections::BTreeSet::new();
    if let Some(parent) = path.parent() {
        if let Ok(rd) = fs::read_dir(parent) {
            for ent in rd.take(MAX_DIR_SCAN).flatten() {
                let Some(en) = ent.file_name().to_str().map(str::to_owned) else {
                    continue;
                };
                if let Some(num) = match_multipart_member(&en, stem, family) {
                    if num <= MAX_ENTRIES as u32 {
                        parts_present.insert(num);
                    }
                }
            }
        }
    }
    let parts_present: Vec<_> = parts_present.into_iter().collect();
    let max_part = parts_present
        .last()
        .copied()
        .unwrap_or(part_number)
        .max(part_number);
    let missing_parts: Vec<u32> = (1..=max_part.min(MAX_ENTRIES as u32))
        .filter(|n| parts_present.binary_search(n).is_err())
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

/// Bounded read-only volume manifest validator (MD-067 foundation).
/// Verifies regular non-symlink files, sequential volume numbering, bounded counts,
/// and aggregate payload limits without decoding or mutating archive files.
pub fn validate_multipart_set(path: &Path) -> Result<MultipartManifest> {
    let mp = detect_multipart(path).ok_or("Not a recognized multipart archive member")?;
    if mp.part_number > MAX_ENTRIES as u32 {
        return Err("Volume number exceeds the 10,000 part limit.".into());
    }
    let parent = path
        .parent()
        .ok_or("Multipart archive has no parent directory")?;
    let mut found: BTreeMap<u32, (String, u64)> = BTreeMap::new();
    let mut total_bytes = 0u64;
    let rd = fs::read_dir(parent).map_err(|e| format!("Cannot inspect archive folder: {e}"))?;
    for (seen, entry) in rd.enumerate() {
        if seen >= MAX_DIR_SCAN {
            return Err(format!("Directory exceeds safe scan limit ({MAX_DIR_SCAN} entries)"));
        }
        let ent = entry.map_err(|e| format!("Cannot read directory entry: {e}"))?;
        let Some(name) = ent.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Some(num) = match_multipart_member(&name, &mp.stem, &mp.family) else {
            continue;
        };
        if num > MAX_ENTRIES as u32 {
            return Err("Volume number exceeds the 10,000 part limit.".into());
        }
        if found.contains_key(&num) {
            return Err(format!("Duplicate volume number {num} detected for {}", mp.stem));
        }
        let meta = fs::symlink_metadata(ent.path())
            .map_err(|e| format!("Cannot stat volume {name}: {e}"))?;
        if !meta.is_file() {
            return Err(format!("Volume {name} is not a regular file (links refused)"));
        }
        let len = meta.len();
        if len == 0 {
            return Err(format!("Volume {name} is empty"));
        }
        total_bytes = total_bytes
            .checked_add(len)
            .filter(|&n| n <= MAX_TOTAL_BYTES)
            .ok_or("Multipart set exceeds 16 GiB safety limit")?;
        found.insert(num, (name, len));
    }
    if found.is_empty() {
        return Err("No readable multipart volumes found".into());
    }
    let max_part = *found.keys().last().unwrap();
    let missing_parts: Vec<u32> = (1..=max_part).filter(|n| !found.contains_key(n)).collect();
    let mut complete_names = missing_parts.is_empty();
    if mp.family == "spanned-zip" {
        let has_zip = path.with_extension("zip").is_file() || path.with_extension("ZIP").is_file();
        if !has_zip {
            complete_names = false;
        }
    }
    let volumes = found.into_iter().map(|(n, (name, len))| (n, name, len)).collect();
    Ok(MultipartManifest {
        set_key: format!("{}:{}", mp.family, mp.stem.to_ascii_lowercase()),
        family: mp.family,
        stem: mp.stem,
        volumes,
        total_bytes,
        complete_names,
        missing_parts,
        note: "Manifest validation confirms filename/size bounds only; it does not authenticate or decode volumes.".into(),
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
        "spanned-zip" => {
            let num = lower.strip_prefix(&format!("{stem_l}.z"))?;
            num.parse::<u32>().ok().filter(|&n| n > 0)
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
        if mp.part_number > MAX_ENTRIES as u32 {
            return Some("Volume number exceeds the 10,000 part limit.".into());
        }
        if !mp.missing_parts.is_empty() {
            return Some(format!(
                "Waiting for missing volume(s) {:?} ({}). {}",
                mp.missing_parts, mp.family, mp.note
            ));
        }
        if mp.family == "spanned-zip" && !path.with_extension("zip").is_file() && !path.with_extension("ZIP").is_file() {
            return Some("Waiting for missing volume (final .zip). Spanned ZIP decoding is unavailable.".into());
        }
        return Some(format!(
            "Multipart {} extraction is not yet supported. Archive preserved.",
            mp.family.to_ascii_uppercase()
        ));
    }
    let lower = path.file_name()?.to_str()?.to_ascii_lowercase();
    if lower.ends_with(".rar") {
        Some("RAR extraction is not bundled. Archive preserved.".into())
    } else if lower.ends_with(".7z") {
        Some("7z extraction is unavailable. Archive preserved.".into())
    } else if lower.ends_with(".tar.xz") {
        Some("XZ decoding is unavailable. Use a trusted external tool. Archive preserved.".into())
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
        if z64_off.checked_add(56).is_none_or(|end| end > file_len) {
            return Err("Corrupt Zip64 EOCD offset".into());
        }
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

    if total_entries > MAX_ENTRIES as u64 {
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
                if uncomp_size == 0xFFFF_FFFF {
                    if zpos + 8 > body_end {
                        return Err("Truncated Zip64 uncompressed size".into());
                    }
                    uncomp_size = read_u64(extra, zpos)?;
                    zpos += 8;
                }
                if comp_size == 0xFFFF_FFFF {
                    if zpos + 8 > body_end {
                        return Err("Truncated Zip64 compressed size".into());
                    }
                    comp_size = read_u64(extra, zpos)?;
                    zpos += 8;
                }
                if local_off == 0xFFFF_FFFF {
                    if zpos + 8 > body_end {
                        return Err("Truncated Zip64 local header offset".into());
                    }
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
        if dest.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err("Extraction directory cannot contain '..' segments".into());
        }
        let mut probe = dest.as_path();
        let inside = loop {
            if let Ok(canon) = probe.canonicalize() {
                break canon.starts_with(&canon_state);
            }
            match probe.parent() {
                Some(p) if p != probe => probe = p,
                _ => break dest.starts_with(state_dir),
            }
        };
        if inside || dest.canonicalize().is_ok_and(|dir| canon_state.starts_with(dir)) {
            return Err("Choose an extraction destination outside application state".into());
        }
    }
    Ok(dest)
}

fn write_private_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}.{n}.tmp", std::process::id()));
    let tmp_path = PathBuf::from(tmp);
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    // Only clean up after exclusive creation succeeds.
    let mut f = opts.open(&tmp_path)?;
    let write_res = (|| -> io::Result<()> {
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    drop(f);
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}

mod publish;
mod tar_stream;
#[cfg(test)]
use publish::promote_no_replace;

fn tar_compression(path: &Path) -> Option<bool> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    if name.ends_with(".tar") {
        Some(false)
    } else if name.ends_with(".tgz") || name.ends_with(".tar.gz") {
        Some(true)
    } else {
        None
    }
}

pub fn is_supported_archive(path: &Path) -> bool {
    is_supported_zip(path) || tar_compression(path).is_some()
}

fn remove_staging(staging: &Path) {
    if staging.is_dir() && !staging.is_symlink() {
        let _ = fs::remove_dir_all(staging);
    }
}

/// Perform synchronous bounded ZIP extraction inside a sibling staging directory.
/// Source archive is never deleted or modified.
pub use extract_archive_sync as extract_zip_sync;

pub fn extract_archive_sync(
    archive_path: &Path,
    dest_dir: &Path,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(u64, u64, usize, usize),
) -> std::result::Result<(u64, usize), (ExtractState, String)> {
    extract_archive_with_stage(archive_path, dest_dir, cancel, &mut on_progress, &mut |_| {})
}

fn extract_archive_with_stage(
    archive_path: &Path,
    dest_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &mut impl FnMut(u64, u64, usize, usize),
    on_stage: &mut impl FnMut(Option<String>),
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
    let tar = tar_compression(archive_path);
    let (entries, total_bytes) = if tar.is_some() { (Vec::new(), 0) } else {
        parse_zip_central_dir(&mut file, file_len).map_err(|e| (ExtractState::Failed, e))?
    };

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
    let mut anchor = publish::anchored(parent)
        .map_err(|e| (ExtractState::Failed, format!("Cannot prepare destination: {e}")))?;
    let pinned = anchor.open_parent(Path::new(""), false).map_err(|e| (ExtractState::Failed, e.to_string()))?;
    let dest = Path::new(dest_dir.file_name().ok_or_else(|| (ExtractState::Failed, "Invalid destination".into()))?);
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
    let staging_name = format!(".maglev-extract-{}-{stamp}", std::process::id());
    let staging = pinned.join(&staging_name);
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&staging)
        .map_err(|e| (ExtractState::Failed, format!("Cannot create staging folder: {e}")))?;
    on_stage(Some(staging_name));

    let files_total = entries.iter().filter(|e| !e.is_dir).count();
    let mut extracted_bytes = 0u64;
    let mut files_done = 0usize;
    let mut buf = vec![0u8; CHUNK_BYTES];
    let mut staged_files = Vec::with_capacity(files_total);
    let mut dirs = Vec::new();

    let mut moved = false;
    let outcome = (|| -> std::result::Result<(), (ExtractState, String)> {
        if let Some(compressed) = tar {
            extracted_bytes = tar_stream::stage(file.try_clone().map_err(|e| (ExtractState::Failed,e.to_string()))?, compressed, file_len, &staging, cancel,
                on_progress, &mut dirs, &mut staged_files)?;
            files_done = staged_files.len();
        }
        for entry in &entries {
            if cancel.load(Ordering::Acquire) {
                return Err((ExtractState::Cancelled, "Extraction cancelled; archive preserved.".into()));
            }
            if entry.is_dir {
                dirs.push(entry.path.clone());
                fs::create_dir_all(staging.join(&entry.path))
                    .map_err(|e| (ExtractState::Failed, format!("Cannot create directory: {e}")))?;
                continue;
            }
            let local_target = staging.join(&entry.path);
            if let Some(p) = local_target.parent() {
                fs::create_dir_all(p)
                    .map_err(|e| (ExtractState::Failed, format!("Cannot create directory: {e}")))?;
            }
            if entry.local_header_offset.checked_add(30).is_none_or(|end| end > file_len) {
                return Err((ExtractState::Failed, "Corrupt ZIP local header offset".into()));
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

            // Never decompress beyond the declared uncompressed size (prevents forged small-header bombs).
            let mut max_entry_allowed = entry.uncompressed_size.min(MAX_SINGLE_FILE_BYTES);
            if entry.compressed_size > 0 && entry.uncompressed_size >= RATIO_CHECK_MIN_BYTES {
                max_entry_allowed = max_entry_allowed
                    .min(entry.compressed_size.saturating_mul(MAX_COMPRESSION_RATIO));
            }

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
            staged_files.push(entry.path.clone());
        }
        moved = publish::publish(&staging, &mut anchor, dest, &dirs, &staged_files, cancel).map_err(|e| {
            if e.kind() == io::ErrorKind::Interrupted {
                (ExtractState::Cancelled, "Cancelled before publication".into())
            } else {
                (ExtractState::Failed, format!("Cannot publish extracted files without overwriting: {e}"))
            }
        })?;
        Ok(())
    })();

    if !moved { remove_staging(&staging); }
    on_stage(None);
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
    /// Set when `archives.json` is corrupt, oversized, non-regular, or unreadable.
    /// While set, mutations refuse to overwrite the existing file (fail closed).
    history_error: Arc<Mutex<Option<String>>>,
    /// Strictly 1 concurrent extraction worker (conservative for 8 GB RAM laptops).
    gate: Arc<Semaphore>,
    changes: watch::Sender<u64>,
}

fn load_records_checked(path: &Path) -> (BTreeMap<String, ExtractRecord>, Option<String>) {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (BTreeMap::new(), None),
        Err(e) => {
            return (
                BTreeMap::new(),
                Some(format!("Extraction history is inaccessible ({e}); existing file preserved.")),
            );
        }
    };
    if !meta.is_file() {
        return (
            BTreeMap::new(),
            Some("Extraction history is not a regular file (link or folder); existing path preserved.".into()),
        );
    }
    if meta.len() > MAX_STATE_BYTES {
        return (
            BTreeMap::new(),
            Some("Extraction history exceeds 4 MiB safety limit; existing file preserved.".into()),
        );
    }
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) => {
            return (
                BTreeMap::new(),
                Some(format!("Cannot open extraction history ({e}); existing file preserved.")),
            );
        }
    };
    let mut bytes = Vec::with_capacity(meta.len().min(65_536) as usize);
    if let Err(e) = file.take(MAX_STATE_BYTES + 1).read_to_end(&mut bytes) {
        return (
            BTreeMap::new(),
            Some(format!("Cannot read extraction history ({e}); existing file preserved.")),
        );
    }
    if bytes.len() as u64 > MAX_STATE_BYTES {
        return (
            BTreeMap::new(),
            Some("Extraction history grew past 4 MiB safety limit; existing file preserved.".into()),
        );
    }
    let parsed: BTreeMap<String, ExtractRecord> = match serde_json::from_slice(&bytes) {
        Ok(m) => m,
        Err(_) => {
            return (
                BTreeMap::new(),
                Some("Extraction history JSON is corrupt; existing file preserved for review.".into()),
            );
        }
    };
    if parsed.len() > MAX_HISTORY_RECORDS {
        return (
            BTreeMap::new(),
            Some(format!("Extraction history exceeds {MAX_HISTORY_RECORDS} records; existing file preserved.")),
        );
    }
    for (k, r) in &parsed {
        if k.is_empty()
            || k != &r.job_id
            || r.message.as_ref().is_some_and(|m| m.len() > MAX_MESSAGE_BYTES)
        {
            return (
                BTreeMap::new(),
                Some("Extraction history contains invalid record metadata; existing file preserved.".into()),
            );
        }
    }
    (parsed, None)
}

fn persist_map(
    state_dir: &Path,
    map: &BTreeMap<String, ExtractRecord>,
    history_error: &Mutex<Option<String>>,
) -> io::Result<()> {
    if let Some(reason) = history_error.lock().as_deref() {
        return Err(io::Error::other(reason.to_owned()));
    }
    let bytes = serde_json::to_vec(map).map_err(|e| io::Error::other(e.to_string()))?;
    if bytes.len() as u64 > MAX_STATE_BYTES {
        return Err(io::Error::other(
            "Extraction history would exceed 4 MiB safety limit; existing history preserved.",
        ));
    }
    write_private_atomic(&state_dir.join("archives.json"), &bytes)
}

impl ArchiveManager {
    pub fn open(state_dir: &Path) -> Self {
        let path = state_dir.join("archives.json");
        let (mut records, load_err) = load_records_checked(&path);
        let mut dirty = false;
        if load_err.is_none() {
            for r in records.values_mut() {
                if matches!(r.state, ExtractState::Extracting | ExtractState::Ready) {
                    r.state = ExtractState::Interrupted;
                    r.message = Some(if let Some(stage) = r.staging_dir.as_deref() {
                        format!("Interrupted by shutdown; private staging folder ({stage}) retained for review before retry.")
                    } else {
                        "Interrupted by shutdown; retry extraction when ready.".into()
                    });
                    dirty = true;
                }
            }
        }
        let (changes, _) = watch::channel(0u64);
        let history_error = Arc::new(Mutex::new(load_err));
        let mgr = Self {
            state_dir: state_dir.to_owned(),
            records: Arc::new(Mutex::new(records)),
            cancels: Default::default(),
            history_error,
            gate: Arc::new(Semaphore::new(1)),
            changes,
        };
        if dirty {
            // Leave Interrupted state in memory even if state_dir is temporarily read-only.
            let _ = mgr.persist();
        }
        mgr
    }

    pub fn history_issue(&self) -> Option<String> {
        self.history_error.lock().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    fn bump(tx: &watch::Sender<u64>) {
        tx.send_modify(|n| *n = n.wrapping_add(1));
    }

    fn persist(&self) -> io::Result<()> {
        let map = self.records.lock();
        persist_map(&self.state_dir, &map, &self.history_error)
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
    /// Wait until all queued and running jobs persist terminal status before releasing state ownership.
    pub async fn shutdown(&self) {
        let mut rx = self.subscribe();
        self.cancel_all();
        while !self.cancels.lock().is_empty() {
            if rx.changed().await.is_err() { break; }
        }
    }

    pub fn start_extract(
        &self,
        job_id: String,
        archive_path: PathBuf,
        policy: &ExtractPolicy,
        rt: &tokio::runtime::Handle,
    ) -> Result<ExtractRecord> {
        if let Some(reason) = self.history_issue() {
            return Err(reason);
        }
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
                staging_dir: None,
            };
            let prev = {
                let mut map = self.records.lock();
                if !map.contains_key(&job_id) && map.len() >= MAX_HISTORY_RECORDS {
                    return Err(format!("Extraction history reached {MAX_HISTORY_RECORDS} record limit."));
                }
                map.insert(job_id.clone(), rec.clone())
            };
            if let Err(e) = self.persist() {
                let mut map = self.records.lock();
                match prev {
                    Some(old) => { map.insert(job_id, old); }
                    None => { map.remove(&job_id); }
                }
                return Err(format!("Cannot save extraction history: {e}"));
            }
            Self::bump(&self.changes);
            return Ok(rec);
        }
        if !is_supported_archive(&archive_path) {
            return Err("Choose a ZIP, TAR, TAR.GZ or TGZ archive".into());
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
            staging_dir: None,
        };
        let prev = {
            let mut map = self.records.lock();
            if !map.contains_key(&job_id) && map.len() >= MAX_HISTORY_RECORDS {
                self.cancels.lock().remove(&job_id);
                return Err(format!("Extraction history reached {MAX_HISTORY_RECORDS} record limit."));
            }
            map.insert(job_id.clone(), initial.clone())
        };
        if let Err(e) = self.persist() {
            let mut map = self.records.lock();
            match prev {
                Some(old) => { map.insert(job_id.clone(), old); }
                None => { map.remove(&job_id); }
            }
            self.cancels.lock().remove(&job_id);
            return Err(format!("Cannot save extraction history: {e}"));
        }
        Self::bump(&self.changes);

        let records = self.records.clone();
        let cancels = self.cancels.clone();
        let history_error = self.history_error.clone();
        let gate = self.gate.clone();
        let state_dir = self.state_dir.clone();
        let changes = self.changes.clone();
        rt.spawn(async move {
            let _permit = match gate.acquire_owned().await {
                Ok(p) => p,
                Err(_) => {
                    cancels.lock().remove(&job_id);
                    return;
                }
            };
            if cancel.load(Ordering::Acquire) {
                {
                    let mut map = records.lock();
                    if let Some(r) = map.get_mut(&job_id) {
                        r.state = ExtractState::Cancelled;
                        r.message = Some("Extraction cancelled before starting; archive preserved.".into());
                        r.staging_dir = None;
                        r.updated_at = now_secs();
                    }
                    let _ = persist_map(&state_dir, &map, &history_error);
                }
                cancels.lock().remove(&job_id);
                Self::bump(&changes);
                return;
            }
            {
                let mut map = records.lock();
                if let Some(r) = map.get_mut(&job_id) {
                    r.state = ExtractState::Extracting;
                    r.updated_at = now_secs();
                }
                let _ = persist_map(&state_dir, &map, &history_error);
            }
            Self::bump(&changes);
            let job_key = job_id.clone();
            let recs_p = records.clone();
            let changes_p = changes.clone();
            let state_dir_s = state_dir.clone();
            let hist_err_s = history_error.clone();
            let res = tokio::task::spawn_blocking(move || {
                let mut last_emit = Instant::now() - Duration::from_secs(1);
                extract_archive_with_stage(
                    &archive_path,
                    &dest_dir,
                    &cancel,
                    &mut |done, total, fd, ft| {
                        if let Some(r) = recs_p.lock().get_mut(&job_key) {
                            r.extracted_bytes = done;
                            r.total_bytes = total;
                            r.files_done = fd;
                            r.files_total = ft;
                            r.updated_at = now_secs();
                        }
                        if last_emit.elapsed() >= Duration::from_millis(250) {
                            last_emit = Instant::now();
                            Self::bump(&changes_p);
                        }
                    },
                    &mut |stage_name| {
                        let mut map = recs_p.lock();
                        if let Some(r) = map.get_mut(&job_key) {
                            r.staging_dir = stage_name;
                            r.updated_at = now_secs();
                        }
                        let _ = persist_map(&state_dir_s, &map, &hist_err_s);
                    },
                )
            })
            .await;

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
                            r.staging_dir = None;
                        }
                        Ok(Err((st, msg))) => {
                            r.state = st;
                            r.message = Some(msg);
                            r.staging_dir = None;
                        }
                        Err(_) => {
                            r.state = ExtractState::Interrupted;
                            r.message = Some(if let Some(stage) = r.staging_dir.as_deref() {
                                format!("Extraction worker stopped unexpectedly; private staging folder ({stage}) retained for review.")
                            } else {
                                "Extraction worker stopped unexpectedly.".into()
                            });
                        }
                    }
                    r.updated_at = now_secs();
                }
                let _ = persist_map(&state_dir, &map, &history_error);
            }
            cancels.lock().remove(&job_id);
            Self::bump(&changes);
        });
        Ok(initial)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::DeflateEncoder, Compression};

    fn build_zip_opts(
        entries: &[(&str, &[u8], u16, u16, u32)],
        data_desc: bool,
        zip64: bool,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for &(name, data, method, base_flags, ext_attrs) in entries {
            let local_off = out.len() as u64;
            let flags = if data_desc { base_flags | (1 << 3) } else { base_flags };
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
            // Local file header (zeroed crc/sizes when data descriptor bit is set).
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&(if zip64 { 45u16 } else { 20u16 }).to_le_bytes());
            out.extend_from_slice(&flags.to_le_bytes());
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            let (lf_crc, lf_comp, lf_uncomp) = if data_desc {
                (0u32, 0u32, 0u32)
            } else {
                (crc32, comp.len() as u32, data.len() as u32)
            };
            out.extend_from_slice(&lf_crc.to_le_bytes());
            out.extend_from_slice(&lf_comp.to_le_bytes());
            out.extend_from_slice(&lf_uncomp.to_le_bytes());
            out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(nb);
            out.extend_from_slice(&comp);
            if data_desc {
                out.extend_from_slice(&0x0807_4b50u32.to_le_bytes());
                out.extend_from_slice(&crc32.to_le_bytes());
                out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
                out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            }

            let mut extra = Vec::new();
            let (cd_comp, cd_uncomp, cd_off) = if zip64 {
                extra.extend_from_slice(&0x0001u16.to_le_bytes());
                extra.extend_from_slice(&24u16.to_le_bytes());
                extra.extend_from_slice(&(data.len() as u64).to_le_bytes());
                extra.extend_from_slice(&(comp.len() as u64).to_le_bytes());
                extra.extend_from_slice(&local_off.to_le_bytes());
                (0xFFFF_FFFFu32, 0xFFFF_FFFFu32, 0xFFFF_FFFFu32)
            } else {
                (comp.len() as u32, data.len() as u32, local_off as u32)
            };

            // Central dir header
            cd.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            cd.extend_from_slice(&((3u16 << 8) | 45).to_le_bytes());
            cd.extend_from_slice(&(if zip64 { 45u16 } else { 20u16 }).to_le_bytes());
            cd.extend_from_slice(&flags.to_le_bytes());
            cd.extend_from_slice(&method.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&crc32.to_le_bytes());
            cd.extend_from_slice(&cd_comp.to_le_bytes());
            cd.extend_from_slice(&cd_uncomp.to_le_bytes());
            cd.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            cd.extend_from_slice(&(extra.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&ext_attrs.to_le_bytes());
            cd.extend_from_slice(&cd_off.to_le_bytes());
            cd.extend_from_slice(nb);
            cd.extend_from_slice(&extra);
        }
        let cd_off = out.len() as u64;
        let cd_len = cd.len() as u64;
        out.extend_from_slice(&cd);
        if zip64 {
            let z64_off = out.len() as u64;
            out.extend_from_slice(&0x0606_4b50u32.to_le_bytes());
            out.extend_from_slice(&44u64.to_le_bytes());
            out.extend_from_slice(&45u16.to_le_bytes());
            out.extend_from_slice(&45u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
            out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
            out.extend_from_slice(&cd_len.to_le_bytes());
            out.extend_from_slice(&cd_off.to_le_bytes());
            // Zip64 EOCD Locator
            out.extend_from_slice(&0x0706_4b50u32.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&z64_off.to_le_bytes());
            out.extend_from_slice(&1u32.to_le_bytes());
            // EOCD with sentinels
            out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0xFFFFu16.to_le_bytes());
            out.extend_from_slice(&0xFFFFu16.to_le_bytes());
            out.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
            out.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
        } else {
            out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
            out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
            out.extend_from_slice(&(cd_len as u32).to_le_bytes());
            out.extend_from_slice(&(cd_off as u32).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
        }
        out
    }

    fn build_zip(entries: &[(&str, &[u8], u16, u16, u32)]) -> Vec<u8> {
        build_zip_opts(entries, false, false)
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

    const REG: u32 = 0o100644u32 << 16;
    const DIR_MODE: u32 = 0o040755u32 << 16;
    const SYM_MODE: u32 = 0o120777u32 << 16;

    #[test]
    fn zip_stored_and_deflate_match_reference() {
        let root = temp_root("valid");
        let z = root.join("ok.zip");
        let big = b"maglev-archive-data-".repeat(200);
        fs::write(
            &z,
            build_zip(&[
                ("empty_dir/", b"", 0, 0, DIR_MODE),
                ("docs/", b"", 0, 0, DIR_MODE),
                ("docs/héllo world.txt", b"bonjour", 0, 1 << 11, REG),
                ("docs/日本語.txt", b"utf8-content", 8, 1 << 11, REG),
                ("nested/big.bin", &big, 8, 0, REG),
            ]),
        )
        .unwrap();
        let out = root.join("ok");
        let cancel = AtomicBool::new(false);
        let (n, files) = extract_zip_sync(&z, &out, &cancel, |_, _, _, _| {}).unwrap();
        assert_eq!(files, 3);
        assert_eq!(n, 7 + 12 + big.len() as u64);
        assert!(out.join("empty_dir").is_dir());
        assert_eq!(fs::read(out.join("docs/héllo world.txt")).unwrap(), b"bonjour");
        assert_eq!(fs::read(out.join("docs/日本語.txt")).unwrap(), b"utf8-content");
        assert_eq!(fs::read(out.join("nested/big.bin")).unwrap(), big);
        assert!(z.exists(), "source archive must be preserved");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn zip_empty_archive() {
        let root = temp_root("empty");
        let z = root.join("empty.zip");
        fs::write(&z, build_zip(&[])).unwrap();
        let (n, files) =
            extract_zip_sync(&z, &root.join("out"), &AtomicBool::new(false), |_, _, _, _| {})
                .unwrap();
        assert_eq!((n, files), (0, 0));
        assert!(root.join("out").is_dir());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn zip_zip64_end_and_extra_field() {
        let root = temp_root("zip64");
        let payload = b"zip64-payload-".repeat(128);
        let z = root.join("z64.zip");
        fs::write(
            &z,
            build_zip_opts(&[("dir/data.bin", &payload, 8, 0, REG)], false, true),
        )
        .unwrap();
        let out = root.join("out");
        let (n, files) =
            extract_zip_sync(&z, &out, &AtomicBool::new(false), |_, _, _, _| {}).unwrap();
        assert_eq!((n, files), (payload.len() as u64, 1));
        assert_eq!(fs::read(out.join("dir/data.bin")).unwrap(), payload);

        // Truncated Zip64 EOCD offset must fail cleanly.
        let mut bad = build_zip_opts(&[("a.bin", b"123", 0, 0, REG)], false, true);
        let loc_pos = bad.windows(4).rposition(|w| w == 0x0706_4b50u32.to_le_bytes()).unwrap();
        bad[loc_pos + 8..loc_pos + 16].copy_from_slice(&999_999u64.to_le_bytes());
        let bz = root.join("bad64.zip");
        fs::write(&bz, bad).unwrap();
        assert!(extract_zip_sync(&bz, &root.join("badout"), &AtomicBool::new(false), |_, _, _, _| {}).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn zip_data_descriptor_entries() {
        let root = temp_root("dd");
        let content = b"streamed-with-data-descriptor-".repeat(50);
        let z = root.join("dd.zip");
        fs::write(
            &z,
            build_zip_opts(
                &[
                    ("a.txt", b"stored-dd", 0, 0, REG),
                    ("b.bin", &content, 8, 0, REG),
                ],
                true,
                false,
            ),
        )
        .unwrap();
        let out = root.join("out");
        let (n, files) =
            extract_zip_sync(&z, &out, &AtomicBool::new(false), |_, _, _, _| {}).unwrap();
        assert_eq!(files, 2);
        assert_eq!(n, 9 + content.len() as u64);
        assert_eq!(fs::read(out.join("a.txt")).unwrap(), b"stored-dd");
        assert_eq!(fs::read(out.join("b.bin")).unwrap(), content);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn zip_large_single_file_and_many_small_files() {
        let root = temp_root("scale");
        // Deterministic pseudo-random payload (xorshift64) avoids artificial >200:1 deflate ratio.
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let big_data: Vec<u8> = (0..(4 * 1024 * 1024))
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 56) as u8
            })
            .collect();
        let z_big = root.join("big.zip");
        fs::write(&z_big, build_zip(&[("large.bin", &big_data, 8, 0, REG)])).unwrap();
        let out_big = root.join("big");
        let (n, files) =
            extract_zip_sync(&z_big, &out_big, &AtomicBool::new(false), |_, _, _, _| {}).unwrap();
        assert_eq!((n, files), (big_data.len() as u64, 1));
        assert_eq!(fs::read(out_big.join("large.bin")).unwrap(), big_data);

        let names: Vec<String> = (0..500).map(|i| format!("sub_{}/f_{i:04}.txt", i / 50)).collect();
        let body = b"small-file-body";
        let entries: Vec<_> = names
            .iter()
            .map(|n| (n.as_str(), body.as_slice(), 8u16, 0u16, REG))
            .collect();
        let z_many = root.join("many.zip");
        fs::write(&z_many, build_zip(&entries)).unwrap();
        let out_many = root.join("many");
        let (n2, files2) =
            extract_zip_sync(&z_many, &out_many, &AtomicBool::new(false), |_, _, _, _| {}).unwrap();
        assert_eq!((n2, files2), ((500 * body.len()) as u64, 500));
        assert_eq!(fs::read(out_many.join("sub_9/f_0499.txt")).unwrap(), body);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn zip_corrupt_crc_truncated_and_missing_eocd() {
        let root = temp_root("corrupt");
        let cancel = AtomicBool::new(false);

        let mut corrupt_bytes = build_zip(&[("a.txt", b"hello-world", 0, 0, REG)]);
        let idx = corrupt_bytes.windows(11).position(|w| w == b"hello-world").unwrap();
        corrupt_bytes[idx] ^= 0xFF;
        let corrupt = root.join("corrupt.zip");
        fs::write(&corrupt, &corrupt_bytes).unwrap();
        assert_eq!(
            extract_zip_sync(&corrupt, &root.join("c1"), &cancel, |_, _, _, _| {})
                .unwrap_err()
                .0,
            ExtractState::Failed
        );

        let trunc = root.join("trunc.zip");
        fs::write(&trunc, &corrupt_bytes[..corrupt_bytes.len() / 2]).unwrap();
        assert_eq!(
            extract_zip_sync(&trunc, &root.join("c2"), &cancel, |_, _, _, _| {})
                .unwrap_err()
                .0,
            ExtractState::Failed
        );

        let no_eocd = root.join("none.zip");
        fs::write(&no_eocd, b"not-a-zip-file-at-all-just-bytes").unwrap();
        assert_eq!(
            extract_zip_sync(&no_eocd, &root.join("c3"), &cancel, |_, _, _, _| {})
                .unwrap_err()
                .0,
            ExtractState::Failed
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn zip_password_required_and_unsupported_method() {
        let root = temp_root("enc");
        let cancel = AtomicBool::new(false);

        let enc = root.join("enc.zip");
        fs::write(&enc, build_zip(&[("secret.txt", b"abc", 0, 1, REG)])).unwrap();
        assert_eq!(
            extract_zip_sync(&enc, &root.join("enc"), &cancel, |_, _, _, _| {})
                .unwrap_err()
                .0,
            ExtractState::PasswordRequired
        );

        let mut bzip = build_zip(&[("x.txt", b"abc", 0, 0, REG)]);
        // Patch compression method to 12 (BZip2) in both local header and central dir.
        bzip[8..10].copy_from_slice(&12u16.to_le_bytes());
        let cd_pos = bzip.windows(4).position(|w| w == 0x0201_4b50u32.to_le_bytes()).unwrap();
        bzip[cd_pos + 10..cd_pos + 12].copy_from_slice(&12u16.to_le_bytes());
        let bz = root.join("bzip.zip");
        fs::write(&bz, bzip).unwrap();
        let err = extract_zip_sync(&bz, &root.join("bz"), &cancel, |_, _, _, _| {}).unwrap_err();
        assert_eq!(err.0, ExtractState::Failed);
        assert!(err.1.contains("Unsupported ZIP compression method"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn zip_forged_size_mismatch_and_zip_bomb_rejected() {
        let root = temp_root("bomb");
        let cancel = AtomicBool::new(false);

        // Declared ratio > 200:1 on >= 1 MiB.
        let bomb_data = vec![0u8; 2 * 1024 * 1024];
        let bomb = root.join("bomb.zip");
        fs::write(&bomb, build_zip(&[("zeros.bin", &bomb_data, 8, 0, REG)])).unwrap();
        assert_eq!(
            extract_zip_sync(&bomb, &root.join("bomb"), &cancel, |_, _, _, _| {})
                .unwrap_err()
                .0,
            ExtractState::Failed
        );

        // Forged header claiming uncompressed_size = 100 bytes when stream expands to 64 KiB.
        let expanding = vec![0u8; 64 * 1024];
        let mut forged = build_zip(&[("lie.bin", &expanding, 8, 0, REG)]);
        let cd_pos = forged.windows(4).position(|w| w == 0x0201_4b50u32.to_le_bytes()).unwrap();
        forged[cd_pos + 24..cd_pos + 28].copy_from_slice(&100u32.to_le_bytes());
        let fz = root.join("forged.zip");
        fs::write(&fz, forged).unwrap();
        let err = extract_zip_sync(&fz, &root.join("forged"), &cancel, |_, _, _, _| {}).unwrap_err();
        assert_eq!(err.0, ExtractState::Failed);
        assert!(err.1.contains("size/ratio limit") || err.1.contains("mismatch"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn zip_path_traversal_symlinks_collisions_and_reserved_names() {
        let root = temp_root("guards");
        let cancel = AtomicBool::new(false);
        for (label, entries) in [
            ("dotdot", vec![("../evil.txt", b"x".as_slice(), 0, 0, REG)]),
            ("abs", vec![("/etc/evil", b"x".as_slice(), 0, 0, REG)]),
            ("bslash", vec![(r"a\b.txt", b"x".as_slice(), 0, 0, REG)]),
            ("symlink", vec![("link", b"/etc/passwd".as_slice(), 0, 0, SYM_MODE)]),
            ("device_con", vec![("CON.txt", b"x".as_slice(), 0, 0, REG)]),
            ("device_com1", vec![("COM1.bin", b"x".as_slice(), 0, 0, REG)]),
            ("device_nul", vec![("dir/nul", b"x".as_slice(), 0, 0, REG)]),
            ("trailing_dot", vec![("bad.", b"x".as_slice(), 0, 0, REG)]),
            ("trailing_space", vec![("bad ", b"x".as_slice(), 0, 0, REG)]),
            (
                "dup_case",
                vec![
                    ("a/File.txt", b"1".as_slice(), 0, 0, REG),
                    ("A/file.txt", b"2".as_slice(), 0, 0, REG),
                ],
            ),
            (
                "dup_exact",
                vec![
                    ("dup.txt", b"1".as_slice(), 0, 0, REG),
                    ("dup.txt", b"2".as_slice(), 0, 0, REG),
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

        // Pre-existing file collision leaves existing data untouched.
        let z = root.join("ok.zip");
        fs::write(&z, build_zip(&[("keep.txt", b"new", 0, 0, REG)])).unwrap();
        let out = root.join("out");
        fs::create_dir_all(&out).unwrap();
        fs::write(out.join("keep.txt"), b"keep-me").unwrap();
        assert!(extract_zip_sync(&z, &out, &cancel, |_, _, _, _| {}).is_err());
        assert_eq!(fs::read(out.join("keep.txt")).unwrap(), b"keep-me");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn zip_readonly_dest_and_promotion_guards() {
        let root = temp_root("perm");
        let z = root.join("ok.zip");
        fs::write(&z, build_zip(&[("a.txt", b"alpha", 0, 0, REG)])).unwrap();
        let src = root.join("src.bin");
        let dst = root.join("dst.bin");
        fs::write(&src, b"new-data").unwrap();
        fs::write(&dst, b"existing-data").unwrap();
        assert!(promote_no_replace(&src, &dst).is_err());
        assert_eq!(fs::read(&dst).unwrap(), b"existing-data");
        assert!(src.exists());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let is_root = unsafe { libc::geteuid() } == 0;
            if !is_root {
                let ro = root.join("ro");
                fs::create_dir_all(&ro).unwrap();
                fs::set_permissions(&ro, fs::Permissions::from_mode(0o555)).unwrap();
                let res = extract_zip_sync(&z, &ro.join("sub"), &AtomicBool::new(false), |_, _, _, _| {});
                fs::set_permissions(&ro, fs::Permissions::from_mode(0o755)).unwrap();
                assert!(res.is_err());
            }
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn zip_cancellation_queued_cancel_and_restart_recovery() {
        let root = temp_root("cancel");
        let z = root.join("ok.zip");
        fs::write(&z, build_zip(&[("a.txt", b"data", 0, 0, REG)])).unwrap();

        let cancelled = AtomicBool::new(true);
        assert_eq!(
            extract_zip_sync(&z, &root.join("cancelled"), &cancelled, |_, _, _, _| {})
                .unwrap_err()
                .0,
            ExtractState::Cancelled
        );
        assert!(!root.join("cancelled").exists());

        let state = root.join("state");
        fs::create_dir_all(&state).unwrap();
        let rec = |id: &str, st: ExtractState| ExtractRecord {
            job_id: id.into(),
            archive_path: z.display().to_string(),
            dest_dir: root.join(id).display().to_string(),
            state: st,
            extracted_bytes: 10,
            total_bytes: 100,
            files_done: 0,
            files_total: 1,
            message: None,
            updated_at: 0,
            staging_dir: None,
        };
        write_private_atomic(
            &state.join("archives.json"),
            &serde_json::to_vec(&BTreeMap::from([
                ("j1".to_string(), rec("j1", ExtractState::Extracting)),
                ("j2".to_string(), rec("j2", ExtractState::Ready)),
            ]))
            .unwrap(),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(state.join("archives.json")).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let mgr = ArchiveManager::open(&state);
        assert_eq!(mgr.records()["j1"].state, ExtractState::Interrupted);
        assert_eq!(mgr.records()["j2"].state, ExtractState::Interrupted);

        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let mut rx = mgr.subscribe();
        rt.block_on(async {
            mgr.start_extract("live".into(), z.clone(), &ExtractPolicy::default(), rt.handle())
                .unwrap();
            let mut saw_done = false;
            for _ in 0..20 {
                let _ = tokio::time::timeout(Duration::from_secs(2), rx.changed()).await;
                if mgr.records().get("live").is_some_and(|r| r.state == ExtractState::Completed) {
                    saw_done = true;
                    break;
                }
            }
            assert!(saw_done, "ArchiveManager subscriber must observe completion");
            let permit = mgr.gate.acquire().await.unwrap();
            mgr.start_extract("queued".into(), z.clone(), &ExtractPolicy::default(), rt.handle()).unwrap();
            mgr.cancel_all();
            drop(permit);
            mgr.shutdown().await;
            assert!(mgr.cancels.lock().is_empty());
            assert_eq!(ArchiveManager::open(&state).records()["queued"].state, ExtractState::Cancelled);
        });
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn zip_dest_blocks_state_dir_and_parent_traversal() {
        let root = temp_root("dest");
        let state = root.join("state");
        fs::create_dir_all(&state).unwrap();
        let archive = root.join("a.zip");
        let inside_existing = ExtractPolicy {
            auto_extract: false,
            mode: DestMode::Custom,
            custom_dir: Some(state.display().to_string()),
        };
        assert!(resolve_dest(&archive, &inside_existing, &state).is_err());

        let inside_new = ExtractPolicy {
            auto_extract: false,
            mode: DestMode::Custom,
            custom_dir: Some(state.join("new/nested").display().to_string()),
        };
        assert!(resolve_dest(&archive, &inside_new, &state).is_err());

        let traversal = ExtractPolicy {
            auto_extract: false,
            mode: DestMode::Custom,
            custom_dir: Some(root.join("out/../state/escape").display().to_string()),
        };
        assert!(resolve_dest(&archive, &traversal, &state).is_err());

        let outside = ExtractPolicy {
            auto_extract: false,
            mode: DestMode::Custom,
            custom_dir: Some(root.join("clean_out").display().to_string()),
        };
        assert!(resolve_dest(&archive, &outside, &state).is_ok());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn multipart_detection_incomplete_and_unsupported() {
        let root = temp_root("multi");
        let part = root.join("set.z01");
        fs::write(&part, b"part").unwrap();
        assert!(classify_unsupported_archive(&part).unwrap().contains("final .zip"));
        let huge = root.join("set.zip.4294967295");
        assert!(classify_unsupported_archive(&huge).unwrap().contains("limit"));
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

        let z1 = root.join("pack.zip.001");
        fs::write(&z1, b"z").unwrap();
        let mpz = detect_multipart(&z1).unwrap();
        assert_eq!(mpz.family, "zip");
        assert!(classify_unsupported_archive(&z1).unwrap().contains("ZIP"));
        fs::remove_dir_all(root).unwrap();
    }
    fn make_tar(entries: &[(&str, &[u8], tar::EntryType)]) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for (name, data, ty) in entries {
            let mut header = tar::Header::new_ustar();
            header.set_entry_type(*ty);
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            builder.append_data(&mut header, name, *data).unwrap();
        }
        builder.into_inner().unwrap()
    }

    #[test]
    fn tar_plain_gzip_crc_and_preservation() {
        use tar::EntryType::{Directory, Regular};
        let root = temp_root("tgz");
        let data = make_tar(&[("empty/", b"", Directory), ("d/π.txt", b"test", Regular)]);
        let mut w = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        w.write_all(&data).unwrap();
        let mut gzip = w.finish().unwrap();
        for (name, bytes) in [("t.tar", &data), ("a.tar.gz", &gzip), ("b.tgz", &gzip)] {
            let src = root.join(name);
            let dst = root.join(format!("{name}.out"));
            fs::write(&src, bytes).unwrap();
            let run = || extract_archive_sync(&src, &dst, &AtomicBool::new(false), |_, _, _, _| {});
            assert_eq!(run().unwrap(), (4, 1));
            assert!(dst.join("empty").is_dir());
            assert_eq!(fs::read(dst.join("d/π.txt")).unwrap(), b"test");
            assert!(run().is_err());
            assert_eq!(&fs::read(src).unwrap(), bytes);
        }
        let i = gzip.len() - 8;
        gzip[i] ^= 1;
        let src = root.join("bad.tgz");
        fs::write(&src, gzip).unwrap();
        let dst = root.join("bad");
        assert!(
            extract_archive_sync(&src, &dst, &AtomicBool::new(false), |_, _, _, _| {}).is_err()
        );
        assert!(!dst.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn tar_refuses_unsafe_entries_and_incomplete_streams() {
        use tar::EntryType::{Link, Regular, Symlink};
        let root = temp_root("tar-errors");
        let src = root.join("bad.tar");
        let dst = root.join("out");
        for data in [
            make_tar(&[("a", b"", Symlink)]),
            make_tar(&[("a", b"", Link)]),
            make_tar(&[("CON.dat", b"", Regular)]),
            make_tar(&[("A", b"x", Regular), ("a", b"y", Regular)]),
            make_tar(&[("a", b"data", Regular)])[..1024].to_vec(),
        ] {
            fs::write(&src, data).unwrap();
            assert!(
                extract_archive_sync(&src, &dst, &AtomicBool::new(false), |_, _, _, _| {}).is_err()
            );
            assert!(!dst.exists());
        }
        let flag = AtomicBool::new(false);
        fs::write(
            &src,
            make_tar(&[("a", &vec![42; CHUNK_BYTES * 3], Regular)]),
        )
        .unwrap();
        let result = extract_archive_sync(&src, &dst, &flag, |_, _, _, _| {
            flag.store(true, Ordering::Release)
        });
        assert_eq!(result.unwrap_err().0, ExtractState::Cancelled);
        assert!(!dst.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn merged_archive_refuses_linked_parent_and_rolls_back() {
        let root = temp_root("linked");
        let dst = root.join("dest");
        fs::create_dir(&dst).unwrap();
        std::os::unix::fs::symlink(&root, dst.join("escape")).unwrap();
        let src = root.join("test.zip");
        fs::write(
            &src,
            build_zip(&[("first", b"x", 0, 0, REG), ("escape/out", b"y", 0, 0, REG)]),
        )
        .unwrap();
        assert!(
            extract_archive_sync(&src, &dst, &AtomicBool::new(false), |_, _, _, _| {}).is_err()
        );
        assert!(!root.join("out").exists());
        assert!(!dst.join("first").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn history_corrupt_oversized_and_invalid_fail_closed() {
        let root = temp_root("hist-bad");
        let z = root.join("ok.zip");
        fs::write(&z, build_zip(&[("a.txt", b"ok", 0, 0, REG)])).unwrap();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();

        // 1. Corrupt JSON must fail closed and preserve exact original bytes.
        let corrupt_state = root.join("corrupt");
        fs::create_dir_all(&corrupt_state).unwrap();
        let bad_bytes = b"{not-valid-json".to_vec();
        fs::write(corrupt_state.join("archives.json"), &bad_bytes).unwrap();
        let mgr = ArchiveManager::open(&corrupt_state);
        assert!(mgr.history_issue().unwrap().contains("corrupt"));
        assert!(mgr.records().is_empty());
        assert!(mgr
            .start_extract("j1".into(), z.clone(), &ExtractPolicy::default(), rt.handle())
            .is_err());
        assert_eq!(fs::read(corrupt_state.join("archives.json")).unwrap(), bad_bytes);

        // 2. Oversized history (> MAX_STATE_BYTES) fails closed and preserves file.
        let big_state = root.join("big");
        fs::create_dir_all(&big_state).unwrap();
        let big_file = big_state.join("archives.json");
        let f = File::create(&big_file).unwrap();
        f.set_len(MAX_STATE_BYTES + 1).unwrap();
        drop(f);
        let mgr_big = ArchiveManager::open(&big_state);
        assert!(mgr_big.history_issue().unwrap().contains("4 MiB"));
        assert!(mgr_big
            .start_extract("j1".into(), z.clone(), &ExtractPolicy::default(), rt.handle())
            .is_err());
        assert_eq!(fs::metadata(&big_file).unwrap().len(), MAX_STATE_BYTES + 1);

        // 3. Key mismatch invalidates history without overwriting it.
        let mis_state = root.join("mismatch");
        fs::create_dir_all(&mis_state).unwrap();
        let mis_bytes = serde_json::to_vec(&BTreeMap::from([(
            "key-a".to_string(),
            ExtractRecord {
                job_id: "key-b".into(),
                archive_path: z.display().to_string(),
                dest_dir: root.join("out").display().to_string(),
                state: ExtractState::Completed,
                extracted_bytes: 0,
                total_bytes: 0,
                files_done: 0,
                files_total: 0,
                message: None,
                updated_at: 0,
                staging_dir: None,
            },
        )]))
        .unwrap();
        fs::write(mis_state.join("archives.json"), &mis_bytes).unwrap();
        let mgr_mis = ArchiveManager::open(&mis_state);
        assert!(mgr_mis.history_issue().unwrap().contains("invalid record"));
        assert!(mgr_mis
            .start_extract("j1".into(), z.clone(), &ExtractPolicy::default(), rt.handle())
            .is_err());
        assert_eq!(fs::read(mis_state.join("archives.json")).unwrap(), mis_bytes);

        // 4. Directory or symlink at archives.json fails closed.
        let dir_state = root.join("dir");
        fs::create_dir_all(dir_state.join("archives.json")).unwrap();
        assert!(ArchiveManager::open(&dir_state).history_issue().is_some());
        #[cfg(unix)]
        {
            let sym_state = root.join("sym");
            fs::create_dir_all(&sym_state).unwrap();
            let target = root.join("outside.json");
            fs::write(&target, b"{}").unwrap();
            std::os::unix::fs::symlink(&target, sym_state.join("archives.json")).unwrap();
            let mgr_sym = ArchiveManager::open(&sym_state);
            assert!(mgr_sym.history_issue().unwrap().contains("not a regular file"));
            assert!(mgr_sym
                .start_extract("j1".into(), z, &ExtractPolicy::default(), rt.handle())
                .is_err());
            assert_eq!(fs::read(&target).unwrap(), b"{}");
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn history_readonly_state_dir_surfaces_persist_error() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if unsafe { libc::geteuid() } == 0 {
                return;
            }
            let root = temp_root("hist-ro");
            let state = root.join("state");
            fs::create_dir_all(&state).unwrap();
            let z = root.join("ok.zip");
            fs::write(&z, build_zip(&[("a.txt", b"ok", 0, 0, REG)])).unwrap();
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .unwrap();
            let mgr = ArchiveManager::open(&state);
            fs::set_permissions(&state, fs::Permissions::from_mode(0o555)).unwrap();
            let res = mgr.start_extract("j1".into(), z, &ExtractPolicy::default(), rt.handle());
            fs::set_permissions(&state, fs::Permissions::from_mode(0o755)).unwrap();
            assert!(res.unwrap_err().contains("Cannot save extraction history"));
            assert!(mgr.records().is_empty());
            assert!(mgr.cancels.lock().is_empty());
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn interrupted_promotion_into_existing_folder_rolls_back_and_preserves_unrelated() {
        let root = temp_root("merge-rollback");
        let dst = root.join("existing");
        fs::create_dir_all(&dst).unwrap();
        fs::write(dst.join("unrelated.txt"), b"keep-unrelated").unwrap();
        fs::write(dst.join("second.txt"), b"keep-existing-second").unwrap();
        let src = root.join("merge.zip");
        fs::write(
            &src,
            build_zip(&[
                ("first.txt", b"new-first", 0, 0, REG),
                ("second.txt", b"overwrite-attempt", 0, 0, REG),
            ]),
        )
        .unwrap();
        assert_eq!(
            extract_archive_sync(&src, &dst, &AtomicBool::new(false), |_, _, _, _| {})
                .unwrap_err()
                .0,
            ExtractState::Failed
        );
        assert!(!dst.join("first.txt").exists(), "rolled-back file must be removed");
        assert_eq!(fs::read(dst.join("second.txt")).unwrap(), b"keep-existing-second");
        assert_eq!(fs::read(dst.join("unrelated.txt")).unwrap(), b"keep-unrelated");
        assert!(src.exists(), "source archive must be preserved");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stale_staging_ownership_retained_for_review_and_symlink_safe() {
        let root = temp_root("stale-stage");
        let state = root.join("state");
        let parent = root.join("downloads");
        fs::create_dir_all(&state).unwrap();
        fs::create_dir_all(&parent).unwrap();
        let owned_stage = parent.join(".maglev-extract-1234-99");
        let other_stage = parent.join(".maglev-extract-other-42");
        fs::create_dir_all(&owned_stage).unwrap();
        fs::create_dir_all(&other_stage).unwrap();
        fs::write(owned_stage.join("partial.bin"), b"partial").unwrap();
        fs::write(other_stage.join("foreign.bin"), b"foreign").unwrap();

        let rec = ExtractRecord {
            job_id: "j1".into(),
            archive_path: parent.join("pack.zip").display().to_string(),
            dest_dir: parent.join("pack").display().to_string(),
            state: ExtractState::Extracting,
            extracted_bytes: 7,
            total_bytes: 100,
            files_done: 0,
            files_total: 1,
            message: None,
            updated_at: 0,
            staging_dir: Some(".maglev-extract-1234-99".into()),
        };
        write_private_atomic(
            &state.join("archives.json"),
            &serde_json::to_vec(&BTreeMap::from([("j1".to_string(), rec)])).unwrap(),
        )
        .unwrap();

        let mgr = ArchiveManager::open(&state);
        let loaded = &mgr.records()["j1"];
        assert_eq!(loaded.state, ExtractState::Interrupted);
        assert!(loaded.message.as_deref().unwrap().contains(".maglev-extract-1234-99"));
        assert!(owned_stage.join("partial.bin").is_file(), "never auto-delete stale staging");
        assert!(other_stage.join("foreign.bin").is_file(), "never delete unrelated staging");

        #[cfg(unix)]
        {
            let real = root.join("real-target");
            fs::create_dir_all(&real).unwrap();
            fs::write(real.join("keep.txt"), b"keep").unwrap();
            let link = parent.join(".maglev-extract-sym");
            std::os::unix::fs::symlink(&real, &link).unwrap();
            remove_staging(&link);
            assert!(real.join("keep.txt").is_file(), "remove_staging must never follow symlinks");
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn multipart_manifest_validation_bounds_and_dedup() {
        let root = temp_root("mp-manifest");
        let p1 = root.join("Bundle.part01.rar");
        let p2 = root.join("Bundle.part02.rar");
        fs::write(&p1, b"vol1").unwrap();
        let m_inc = validate_multipart_set(&p1).unwrap();
        // Single part alone has no gap in 1..=1 but is honestly noted as unauthenticated.
        assert_eq!(m_inc.set_key, "rar:bundle");
        assert_eq!(m_inc.total_bytes, 4);
        assert!(m_inc.missing_parts.is_empty());

        let p3 = root.join("Bundle.part03.rar");
        fs::write(&p3, b"vol33").unwrap();
        let m_gap = validate_multipart_set(&p1).unwrap();
        assert!(!m_gap.complete_names);
        assert_eq!(m_gap.missing_parts, vec![2]);
        assert_eq!(m_gap.total_bytes, 9);

        fs::write(&p2, b"vol22").unwrap();
        let m_ok = validate_multipart_set(&p3).unwrap();
        assert!(m_ok.complete_names);
        assert_eq!(m_ok.set_key, "rar:bundle");
        assert_eq!(m_ok.volumes.len(), 3);
        assert_eq!(m_ok.total_bytes, 14);

        // Empty volume is refused.
        let e1 = root.join("Zero.7z.001");
        fs::write(&e1, b"").unwrap();
        assert!(validate_multipart_set(&e1).unwrap_err().contains("empty"));

        // Spanned zip requires final .zip to mark complete_names.
        let z01 = root.join("Disk.z01");
        fs::write(&z01, b"abc").unwrap();
        assert!(!validate_multipart_set(&z01).unwrap().complete_names);
        fs::write(root.join("Disk.zip"), b"end").unwrap();
        assert!(validate_multipart_set(&z01).unwrap().complete_names);

        #[cfg(unix)]
        {
            let tgt = root.join("real.bin");
            fs::write(&tgt, b"abc").unwrap();
            let s1 = root.join("Link.7z.001");
            std::os::unix::fs::symlink(&tgt, &s1).unwrap();
            assert!(validate_multipart_set(&s1).unwrap_err().contains("not a regular file"));
        }
        fs::remove_dir_all(root).unwrap();
    }
}
