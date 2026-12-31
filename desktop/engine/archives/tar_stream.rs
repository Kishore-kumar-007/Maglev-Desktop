//! Never use unpack(). Only regular file bytes and validated paths leave this reader.
use super::*;

fn bad(e: impl std::fmt::Display) -> (ExtractState, String) {
    (ExtractState::Failed, format!("TAR stream: {e}"))
}

pub(super) fn stage(
    file: File,
    compressed: bool,
    len: u64,
    staging: &Path,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(u64, u64, usize, usize),
    dirs: &mut Vec<PathBuf>,
    files: &mut Vec<PathBuf>,
) -> std::result::Result<u64, (ExtractState, String)> {
    let reader: Box<dyn Read> = if compressed {
        Box::new(flate2::read::MultiGzDecoder::new(file))
    } else {
        Box::new(file)
    };
    let ceiling = len
        .saturating_mul(MAX_COMPRESSION_RATIO)
        .max(RATIO_CHECK_MIN_BYTES)
        .min(MAX_TOTAL_BYTES + (32 << 20));
    let mut input = reader.take(ceiling + 1);
    let mut archive = tar::Archive::new(&mut input);
    let mut seen = HashSet::new();
    let mut pending = None;
    let mut end = 0;
    let mut total = 0u64;
    let mut buf = vec![0; CHUNK_BYTES];
    let mut available = free_space(staging).ok_or_else(|| bad("Cannot check available space"))?;
    for (index, item) in archive.entries().map_err(bad)?.raw(true).enumerate() {
        if cancel.load(Ordering::Acquire) {
            return Err((ExtractState::Cancelled, "Extraction cancelled".into()));
        }
        if index >= MAX_ENTRIES {
            return Err(bad("Too many archive headers"));
        }
        let mut entry = item.map_err(bad)?;
        let kind = entry.header().entry_type();
        let size = entry.size();
        if size > MAX_SINGLE_FILE_BYTES {
            return Err(bad("Entry exceeds 4 GiB"));
        }
        let padded = size
            .checked_next_multiple_of(512)
            .ok_or_else(|| bad("Entry size overflow"))?;
        end = entry
            .raw_file_position()
            .checked_add(padded)
            .ok_or_else(|| bad("Archive offset overflow"))?;
        if end > ceiling {
            return Err(bad("Stream size or compression ratio exceeds limit"));
        }
        if kind.is_pax_local_extensions() {
            if size > 16384 || pending.is_some() {
                return Err(bad("Oversized or repeated PAX header"));
            }
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(bad)?;
            if data.len() as u64 != size {
                return Err(bad("Truncated PAX header"));
            }
            let mut path = None;
            for field in tar::PaxExtensions::new(&data) {
                let f = field.map_err(bad)?;
                match f.key_bytes() {
                    b"path" if path.is_none() => path = Some(f.value().map_err(bad)?.to_owned()),
                    b"mtime" | b"atime" | b"ctime" | b"uid" | b"gid" | b"uname" | b"gname" => (),
                    _ => return Err(bad("Unsupported PAX attribute")),
                }
            }
            pending = Some(path);
            continue;
        }
        if !kind.is_file() && !kind.is_dir() {
            return Err(bad("Links, devices and extension records are unsupported"));
        }
        let raw = entry.path_bytes();
        let name = pending
            .take()
            .flatten()
            .unwrap_or(std::str::from_utf8(&raw).map_err(bad)?.to_owned());
        if kind.is_dir() && size == 0 && name == "./" {
            continue;
        }
        let (path, slash) =
            validate_entry_path(name.strip_prefix("./").unwrap_or(&name)).map_err(bad)?;
        if !seen.insert(path.to_string_lossy().to_lowercase()) {
            return Err(bad("Duplicate path"));
        }
        let dest = staging.join(&path);
        if kind.is_dir() {
            if size != 0 {
                return Err(bad("Nonempty directory entry"));
            }
            fs::create_dir_all(dest).map_err(bad)?;
            dirs.push(path);
            continue;
        }
        if slash || size > MAX_TOTAL_BYTES - total {
            return Err(bad("Invalid path or aggregate size limit"));
        }
        if !fits(Some(size), 0, Some(available)) {
            return Err(bad("Insufficient free space"));
        }
        available = available.saturating_sub(size);
        fs::create_dir_all(dest.parent().unwrap()).map_err(bad)?;
        let mut out = File::create_new(dest).map_err(bad)?;
        let mut written = 0;
        copy_checked(
            entry,
            &mut out,
            &mut buf,
            &mut crc32fast::Hasher::new(),
            &mut written,
            &mut total,
            size,
            cancel,
            &mut |done| progress(done, 0, files.len(), 0),
        )?;
        if written != size {
            return Err(bad("Truncated entry"));
        }
        out.sync_all().map_err(bad)?;
        files.push(path);
        progress(total, 0, files.len(), 0);
    }
    // The raw iterator consumes the first zero block, or stops at EOF.
    // Require both terminal blocks and force gzip trailer verification.
    let input = archive.into_inner();
    if pending.is_some() || ceiling + 1 - input.limit() != end + 512 {
        return Err(bad("Missing end marker"));
    }
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err((ExtractState::Cancelled, "Extraction cancelled".into()));
        }
        let n = input.read(&mut buf).map_err(bad)?;
        if n == 0 {
            break;
        }
        if buf[..n].iter().any(|b| *b != 0) {
            return Err(bad("Unexpected data after archive"));
        }
    }
    let bytes = ceiling + 1 - input.limit();
    if bytes < end + 1024 || bytes % 512 != 0 || bytes > ceiling {
        return Err(bad("Invalid padding or size limit"));
    }
    Ok(total)
}
