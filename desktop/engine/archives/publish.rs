use super::super::torrents::storage::{identity, DirCache};
use super::*;

/// No check-then-rename fallback on filesystems without atomic no-replace support.
pub(super) fn promote_no_replace(src: &Path, dst: &Path) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        let a = CString::new(src.as_os_str().as_bytes())?;
        let b = CString::new(dst.as_os_str().as_bytes())?;
        // SAFETY: both C strings remain live and NUL terminated throughout the call.
        if unsafe {
            libc::syscall(
                libc::SYS_renameat2,
                libc::AT_FDCWD,
                a.as_ptr(),
                libc::AT_FDCWD,
                b.as_ptr(),
                1u32,
            )
        } == 0
        {
            return Ok(());
        }
        let e = io::Error::last_os_error();
        if e.kind() == io::ErrorKind::AlreadyExists || src.is_dir() {
            return Err(e);
        }
    }
    #[cfg(windows)]
    return crate::platform::windows::rename_new(src, dst);
    #[cfg(not(windows))]
    {
        fs::hard_link(src, dst)?;
        if let Err(e) = fs::remove_file(src) {
            if let (Ok(sf), Ok(df)) = (File::open(src), File::open(dst)) {
                if let (Ok(sid), Ok(did)) = (identity(&sf), identity(&df)) {
                    if sid == did && !dst.is_symlink() {
                        let _ = fs::remove_file(dst);
                    }
                }
            }
            return Err(e);
        }
        Ok(())
    }
}

pub(super) fn anchored(path: &Path) -> io::Result<DirCache> {
    let mut root = path;
    while !root.try_exists()? {
        root = root
            .parent()
            .ok_or_else(|| io::Error::other("Invalid destination"))?;
    }
    let mut dirs = DirCache::new(root)?;
    let rel = path.strip_prefix(root).map_err(io::Error::other)?;
    if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(io::Error::other("Invalid directory"));
    }
    dirs.open_parent(rel, true)?;
    DirCache::new(path)
}

pub(super) fn publish(
    staging: &Path,
    target: &mut DirCache,
    dest: &Path,
    dirs: &[PathBuf],
    files: &[PathBuf],
    cancel: &AtomicBool,
) -> io::Result<bool> {
    if cancel.load(Ordering::Acquire) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    let direct = target.open_parent(Path::new(""), false)?.join(dest);
    if !direct.try_exists()? {
        promote_no_replace(staging, &direct)?;
        return Ok(true);
    }
    target.open_parent(dest, false)?;
    for path in dirs {
        target.open_parent(&dest.join(path), true)?;
    }
    let mut promoted = Vec::<(&Path, String)>::new();
    let result = (|| {
        for path in files {
            if cancel.load(Ordering::Acquire) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let parent = target.open_parent(&dest.join(path.parent().unwrap()), true)?;
            let src = staging.join(path);
            let id = identity(&File::open(&src)?)?;
            promote_no_replace(&src, &parent.join(path.file_name().unwrap()))?;
            promoted.push((path, id));
        }
        Ok(())
    })();
    if result.is_err() {
        for (path, id) in promoted.into_iter().rev() {
            let Ok(parent) = target.open_parent(&dest.join(path.parent().unwrap()), false) else {
                continue;
            };
            let dst = parent.join(path.file_name().unwrap());
            if dst.is_symlink() {
                continue;
            }
            if File::open(&dst)
                .and_then(|f| identity(&f))
                .is_ok_and(|current| current == id)
            {
                let _ = fs::remove_file(dst);
            }
        }
    }
    result.map(|()| false)
}
