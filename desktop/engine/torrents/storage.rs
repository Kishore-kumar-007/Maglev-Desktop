//! Anchor every component before descending and give rqbit only pinned descriptors.
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{self, Error},
    path::{Component, Path, PathBuf},
};

pub(super) fn component(s: &str) -> bool {
    let upper = s.split('.').next().unwrap_or("").trim_end().to_uppercase();
    !s.is_empty()
        && s.len() <= 200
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
        && !s.eq_ignore_ascii_case(".maglev-parts")
}
pub(super) fn validate<'a>(paths: impl Iterator<Item = &'a Path>) -> io::Result<()> {
    let mut files = HashSet::new();
    let mut dirs = HashSet::new();
    for path in paths {
        if path.as_os_str().is_empty() || path.as_os_str().len() > 1024 || files.len() >= 512 {
            return Err(Error::other(
                "Path or file count exceeds safe limit (512 files)",
            ));
        }
        let mut key = String::new();
        for c in path.components() {
            let Component::Normal(n) = c else {
                return Err(Error::other("Unsafe path"));
            };
            let name = n
                .to_str()
                .filter(|s| component(s))
                .ok_or(Error::other("Unsupported file name"))?;
            if !key.is_empty() {
                dirs.insert(key.clone());
            }
            key.push('/');
            key.push_str(&name.to_uppercase());
            if files.contains(&key) {
                return Err(Error::other("Conflicting paths"));
            }
        }
        if dirs.contains(&key) || !files.insert(key) {
            return Err(Error::other("Conflicting paths"));
        }
    }
    Ok(())
}

struct Anchor {
    path: PathBuf,
    // Windows denies rename of ancestors while walking. Linux uses descriptor-relative paths.
    pins: Vec<File>,
}
impl Anchor {
    fn root(path: &Path) -> io::Result<Self> {
        if !path.is_absolute() {
            return Err(Error::other("Choose an absolute destination"));
        }
        let mut a = Self {
            path: PathBuf::new(),
            pins: vec![],
        };
        for c in path.components() {
            match c {
                Component::Prefix(_) | Component::RootDir => a.path.push(c),
                Component::Normal(name) => a.descend(name, false)?,
                _ => return Err(Error::other("Unsupported destination")),
            }
        }
        Ok(a)
    }
    fn descend(&mut self, n: &std::ffi::OsStr, create: bool) -> io::Result<()> {
        let p = self.path.join(n);
        if create {
            match fs::create_dir(&p) {
                Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
                _ => (),
            }
        }
        #[cfg(unix)]
        {
            use std::os::{fd::AsRawFd, unix::fs::OpenOptionsExt};
            let fd = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
                .open(&p)?;
            self.path = PathBuf::from(format!("/proc/self/fd/{}", fd.as_raw_fd()));
            self.pins.push(fd);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
            let fd = OpenOptions::new()
                .access_mode(0x80)
                .share_mode(3)
                .custom_flags(0x02200000)
                .open(&p)?;
            let m = fd.metadata()?;
            if !m.is_dir() || m.file_attributes() & 0x400 != 0 {
                return Err(Error::other("Refusing reparse point"));
            }
            self.path = p;
            self.pins.push(fd);
        }
        Ok(())
    }
}
pub(super) fn reserve(parent: &Path, name: &str) -> io::Result<PathBuf> {
    if !component(name) {
        return Err(Error::other("Unsafe torrent folder name"));
    }
    let a = Anchor::root(parent)?;
    fs::create_dir(a.path.join(name))?;
    Ok(parent.join(name))
}
fn identity(file: &File) -> io::Result<String> {
    let m = file.metadata()?;
    if !m.is_file() {
        return Err(Error::other("Not a regular file"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if m.nlink() != 1 {
            return Err(Error::other("Refusing hard links"));
        }
        Ok(format!("{}:{}:{:?}", m.dev(), m.ino(), m.created()?))
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::*;
        let mut info = unsafe { std::mem::zeroed::<BY_HANDLE_FILE_INFORMATION>() };
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err(Error::last_os_error());
        }
        if info.nNumberOfLinks != 1 || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(Error::other("Refusing file links"));
        }
        Ok(format!(
            "{}:{}:{}:{:?}",
            info.dwVolumeSerialNumber,
            info.nFileIndexHigh,
            info.nFileIndexLow,
            m.created()?
        ))
    }
}
pub(super) fn open(
    state: &Path,
    hash: &str,
    root: &Path,
    paths: &[(PathBuf, bool, bool)],
    restore: bool,
) -> io::Result<Vec<Option<File>>> {
    validate(
        paths
            .iter()
            .filter(|(_, pad, _)| !*pad)
            .map(|(p, _, _)| p.as_path()),
    )?;
    let receipt = state.join(format!("{hash}.ownership"));
    let mut ids = vec![];
    let mut handles = Vec::new();
    for (i, (path, pad, selected)) in paths.iter().enumerate() {
        if *pad {
            handles.push(None);
            continue;
        }
        let rel = if *selected {
            path.clone()
        } else {
            PathBuf::from(".maglev-parts").join(i.to_string())
        };
        let mut a = Anchor::root(root)?;
        for c in rel.parent().unwrap().iter() {
            a.descend(c, !restore)?
        }
        let mut opts = OpenOptions::new();
        opts.read(true).write(true).create_new(!restore);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            opts.share_mode(1).custom_flags(0x00200000);
        }
        let f = opts.open(a.path.join(rel.file_name().unwrap()))?;
        ids.push((root, rel, identity(&f)?));
        handles.push(Some(f));
    }
    let bytes = serde_json::to_vec(&ids)?;
    if restore {
        if fs::read(receipt)? != bytes {
            return Err(Error::other("Torrent files were replaced"));
        }
    } else {
        crate::meta::write_atomic(&receipt, &bytes)?
    }
    Ok(handles)
}

#[test]
fn refuse_aliases_replacements_and_collisions() {
    // A backslash inside one metainfo component must never become a path
    // separator when Windows later constructs a PathBuf.
    assert!(!component(r"a\b"));
    assert!(!component("a/b"));
    for bad in [
        "../x",
        "/root",
        "NUL.txt",
        "nested/CON",
        "C:/data",
        "folder/bad.",
        "x:ss",
    ] {
        assert!(validate([Path::new(bad)].into_iter()).is_err(), "{bad}");
    }
    assert!(validate([Path::new("a/X"), Path::new("A/x")].into_iter()).is_err());
    let base = std::env::temp_dir().join(format!(
        "maglev-proof-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&base).unwrap();
    let paths = [(PathBuf::from("test"), false, true)];
    drop(open(&base, "hash", &base, &paths, false).unwrap());
    let target = base.join("test");
    fs::rename(&target, base.join("old")).unwrap();
    fs::write(&target, b"foreign").unwrap();
    assert!(open(&base, "hash", &base, &paths, true).is_err());
    assert!(open(&base, "hash", &base, &paths, false).is_err());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&target, base.join("link")).unwrap();
        assert!(open(
            &base,
            "hash",
            &base,
            &[(PathBuf::from("link"), false, true)],
            true
        )
        .is_err());
    }
    assert_eq!(fs::read(target).unwrap(), b"foreign");
    fs::remove_dir_all(base).unwrap();
}
