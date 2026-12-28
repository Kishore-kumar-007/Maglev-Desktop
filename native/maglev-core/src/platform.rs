//! File operations shared by direct downloads and provider recovery.
use std::io;

#[cfg(unix)]
pub(crate) use std::os::unix::fs::FileExt;

#[cfg(windows)]
pub(crate) trait FileExt {
    fn read_exact_at(&self, buf: &mut [u8], offset: u64) -> io::Result<()>;
    fn write_all_at(&self, buf: &[u8], offset: u64) -> io::Result<()>;
}

#[cfg(windows)]
impl FileExt for std::fs::File {
    fn read_exact_at(&self, mut buf: &mut [u8], mut offset: u64) -> io::Result<()> {
        use std::os::windows::fs::FileExt;
        while !buf.is_empty() {
            let n = self.seek_read(buf, offset)?;
            if n == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            buf = &mut buf[n..];
            offset = offset
                .checked_add(n as u64)
                .ok_or(io::ErrorKind::InvalidInput)?;
        }
        Ok(())
    }

    fn write_all_at(&self, mut buf: &[u8], mut offset: u64) -> io::Result<()> {
        use std::os::windows::fs::FileExt;
        while !buf.is_empty() {
            let n = self.seek_write(buf, offset)?;
            if n == 0 {
                return Err(io::ErrorKind::WriteZero.into());
            }
            buf = &buf[n..];
            offset = offset
                .checked_add(n as u64)
                .ok_or(io::ErrorKind::InvalidInput)?;
        }
        Ok(())
    }
}

pub(crate) fn storage_full(e: &io::Error) -> bool {
    #[cfg(unix)]
    if matches!(e.raw_os_error(), Some(code) if code == libc::ENOSPC || code == libc::EDQUOT) {
        return true;
    }
    matches!(
        e.kind(),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
    )
}

#[cfg(windows)]
pub(crate) mod windows {
    use std::{io, os::windows::ffi::OsStrExt, path::Path};
    use windows_sys::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetVolumeNameForVolumeMountPointW, GetVolumePathNameW, MoveFileExW,
    };

    fn wide(path: &Path) -> io::Result<Vec<u16>> {
        let mut buf: Vec<_> = path.as_os_str().encode_wide().collect();
        if buf.contains(&0) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        buf.push(0);
        Ok(buf)
    }

    fn directory(path: &Path) -> Option<Vec<u16>> {
        let mut dir = std::path::absolute(path).ok()?;
        loop {
            match dir.metadata() {
                Ok(m) if m.is_dir() => break,
                Err(e) if e.kind() != io::ErrorKind::NotFound => return None,
                _ => {
                    if !dir.pop() {
                        return None;
                    }
                }
            }
        }
        // Resolve junctions before querying the volume. UNC roots require a trailing separator.
        let mut dir = dir.canonicalize().ok()?;
        dir.push("");
        wide(&dir).ok()
    }

    pub(crate) fn space(path: &Path) -> Option<(u64, u64)> {
        let dir = directory(path)?;
        let (mut free, mut total) = (0, 0);
        // SAFETY: terminated UTF-16 input and valid distinct outputs, caller quota respected.
        let ok = unsafe {
            GetDiskFreeSpaceExW(dir.as_ptr(), &mut free, &mut total, std::ptr::null_mut())
        };
        (ok != 0).then_some((free, total))
    }

    pub(crate) fn volume(path: &Path) -> Option<[u16; 64]> {
        let dir = directory(path)?;
        let mut mount = vec![0u16; 32768];
        let mut guid = [0u16; 64];
        // SAFETY: each call receives a terminated input and the output capacity in WCHARs.
        unsafe {
            if GetVolumePathNameW(dir.as_ptr(), mount.as_mut_ptr(), mount.len() as u32) == 0 {
                return None;
            }
            (GetVolumeNameForVolumeMountPointW(
                mount.as_ptr(),
                guid.as_mut_ptr(),
                guid.len() as u32,
            ) != 0)
                .then_some(guid)
        }
    }

    pub(crate) fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
        let (from, to) = (wide(from)?, wide(to)?);
        // SAFETY: both paths are terminated. No replacement or implicit cross-volume copy.
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offsets_and_short_reads_are_exact() {
        let path = std::env::temp_dir().join(format!("maglev-offsets-{}", std::process::id()));
        let f = std::fs::File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        f.write_all_at(b"cd", 2).unwrap();
        f.write_all_at(b"ab", 0).unwrap();
        let mut data = [0; 4];
        f.read_exact_at(&mut data, 0).unwrap();
        assert_eq!(&data, b"abcd");
        assert_eq!(
            f.read_exact_at(&mut data, 1).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        drop(f);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn recovery_distinguishes_changed_timestamps_and_preserves_collisions() {
        use crate::takeover::{rename_no_replace, Stamp};
        use std::fs::{self, File};
        use std::time::{Duration, UNIX_EPOCH};

        let dir = std::env::temp_dir().join(format!("maglev-stamp-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let part = dir.join("resume.part");
        let output = dir.join("resume");
        let file = File::create_new(&part).unwrap();
        file.write_all_at(b"retry", 0).unwrap();
        let at = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        file.set_modified(at).unwrap();
        let before = Stamp::of(&file).unwrap();
        assert_eq!(before.mtime_s, 1_700_000_000);
        file.set_modified(at + Duration::from_secs(4)).unwrap();
        drop(file);
        let after = Stamp::of(&File::open(&part).unwrap()).unwrap();
        assert_eq!(before.size, after.size);
        assert_ne!(before, after);
        fs::write(&output, b"original").unwrap();
        assert!(rename_no_replace(&part, &output).is_err());
        assert_eq!(fs::read(&part).unwrap(), b"retry");
        assert_eq!(fs::read(&output).unwrap(), b"original");
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn locked_partial_is_retained_for_retry() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("maglev-lock-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let part = dir.join("試験.part");
        let target = dir.join("試験");
        std::fs::write(&part, b"bytes").unwrap();
        let lock = std::fs::File::options()
            .read(true)
            .share_mode(0)
            .open(&part)
            .unwrap();
        assert!(windows::rename_new(&part, &target).is_err());
        drop(lock);
        assert!(!target.exists());
        windows::rename_new(&part, &target).unwrap();
        assert_eq!(std::fs::read(target).unwrap(), b"bytes");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn missing_child_uses_parent_volume() {
        let base = std::env::temp_dir();
        let child = base.join("maglev-not-created").join("child");
        let (free, total) = windows::space(&child).unwrap();
        assert!(total > 0 && free <= total);
        assert_eq!(
            windows::volume(&base).unwrap(),
            windows::volume(&child).unwrap()
        );
    }
}
