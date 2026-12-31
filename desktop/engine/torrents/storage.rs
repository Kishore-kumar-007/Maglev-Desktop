//! Anchor every component before descending and give rqbit only pinned descriptors.
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{self, Error, Read},
    path::{Component, Path, PathBuf},
};
use serde::Serialize;

pub(super) const MAX_TORRENT_FILES: usize = 16_384;
pub(super) const MAX_PATH_LEN: usize = 1_024;
pub(super) const MAX_PATH_DEPTH: usize = 32;
pub(super) const MAX_AGGREGATE_PATH_BYTES: usize = 4 * 1024 * 1024;
pub(super) const MAX_TOTAL_PAYLOAD_BYTES: u64 = 16u64 << 40;
const MAX_OWNERSHIP_BYTES: u64 = 8 * 1024 * 1024;
const MAX_DIR_CACHE: usize = 128;

#[derive(Serialize)]
struct OwnershipV2<'a> {
    version: u32,
    root: &'a Path,
    entries: Vec<(&'a Path, String)>,
}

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
    let mut agg_bytes = 0usize;
    for path in paths {
        let len = path.as_os_str().len();
        if len == 0 || len > MAX_PATH_LEN {
            return Err(Error::other("Path exceeds safe length limit (1024 bytes)"));
        }
        if files.len() >= MAX_TORRENT_FILES {
            return Err(Error::other(
                "File count exceeds safe limit (16384 files)",
            ));
        }
        agg_bytes = agg_bytes
            .checked_add(len)
            .filter(|&n| n <= MAX_AGGREGATE_PATH_BYTES)
            .ok_or_else(|| Error::other("Aggregate path length exceeds safe limit (4 MiB)"))?;
        let mut key = String::with_capacity(len + 1);
        let mut depth = 0usize;
        for c in path.components() {
            depth += 1;
            if depth > MAX_PATH_DEPTH {
                return Err(Error::other("Path depth exceeds safe limit (32 levels)"));
            }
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
                .open(&p)
                .map_err(|e| {
                    if e.raw_os_error() == Some(libc::EMFILE) {
                        return Error::other(
                            "Open-file limit reached while pinning torrent files. Raise ulimit -n or choose a smaller torrent.",
                        );
                    }
                    e
                })?;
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
pub(crate) fn identity(file: &File) -> io::Result<String> {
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
pub(crate) struct DirCache {
    root: Anchor,
    dirs: HashMap<PathBuf, Anchor>,
}
impl DirCache {
    pub(crate) fn new(root: &Path) -> io::Result<Self> {
        Ok(Self {
            root: Anchor::root(root)?,
            dirs: HashMap::new(),
        })
    }
    pub(crate) fn open_parent(&mut self, parent: &Path, create: bool) -> io::Result<PathBuf> {
        if parent.as_os_str().is_empty() {
            return Ok(self.root.path.clone());
        }
        if let Some(hit) = self.dirs.get(parent) {
            return Ok(hit.path.clone());
        }
        if self.dirs.len() >= MAX_DIR_CACHE {
            self.dirs.clear();
        }
        let mut a = Anchor {
            path: self.root.path.clone(),
            pins: Vec::new(),
        };
        for c in parent.iter() {
            a.descend(c, create)?;
        }
        let dir_path = a.path.clone();
        self.dirs.insert(parent.to_path_buf(), a);
        Ok(dir_path)
    }
}
fn read_bounded(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let f = File::open(path)?;
    let meta = f.metadata()?;
    if !meta.is_file() || meta.len() > limit {
        return Err(Error::other("Ownership receipt exceeds safe limit"));
    }
    let mut out = Vec::with_capacity(meta.len().min(65_536) as usize);
    f.take(limit + 1).read_to_end(&mut out)?;
    if out.len() as u64 > limit {
        return Err(Error::other("Ownership receipt exceeds safe limit"));
    }
    Ok(out)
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
    let mut rels = Vec::with_capacity(paths.len());
    let mut ids = Vec::with_capacity(paths.len());
    let mut handles = Vec::with_capacity(paths.len());
    let mut cache = DirCache::new(root)?;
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
        let parent = rel.parent().unwrap_or_else(|| Path::new(""));
        let dir_path = cache.open_parent(parent, !restore)?;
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
        let f = opts.open(dir_path.join(rel.file_name().unwrap())).map_err(|e| {
            #[cfg(unix)]
            if e.raw_os_error() == Some(libc::EMFILE) {
                return Error::other(
                    "Open-file limit reached while pinning torrent files. Raise ulimit -n or choose a smaller torrent.",
                );
            }
            e
        })?;
        let id = identity(&f)?;
        rels.push(rel);
        ids.push(id);
        handles.push(Some(f));
    }
    let v2 = OwnershipV2 {
        version: 2,
        root,
        entries: rels.iter().zip(ids.iter()).map(|(r, id)| (r.as_path(), id.clone())).collect(),
    };
    let bytes = serde_json::to_vec(&v2)?;
    if bytes.len() as u64 > MAX_OWNERSHIP_BYTES {
        return Err(Error::other("Ownership receipt exceeds safe size limit"));
    }
    if restore {
        let saved = read_bounded(&receipt, MAX_OWNERSHIP_BYTES)?;
        let matches = if saved.first() == Some(&b'[') {
            // Backward compatibility with legacy v1 ownership arrays: [(root, rel, id), ...]
            let legacy: Vec<(&Path, PathBuf, String)> = rels
                .iter()
                .zip(ids.iter())
                .map(|(r, id)| (root, r.clone(), id.clone()))
                .collect();
            serde_json::to_vec(&legacy).ok().is_some_and(|b| b == saved)
        } else {
            saved == bytes
        };
        if !matches {
            return Err(Error::other("Torrent files were replaced"));
        }
    } else {
        crate::meta::write_atomic(&receipt, &bytes).map_err(|e| {
            #[cfg(unix)]
            if e.raw_os_error() == Some(libc::EMFILE) {
                return Error::other(
                    "Open-file limit reached while pinning torrent files. Raise ulimit -n or choose a smaller torrent.",
                );
            }
            e
        })?
    }
    Ok(handles)
}

#[test]
fn scalable_validation_and_receipts() {
    let _ = librqbit::try_increase_nofile_limit();
    let make = |n: usize| -> Vec<PathBuf> {
        (0..n)
            .map(|i| PathBuf::from(format!("dir_{}/item_{i:05}.bin", i / 100)))
            .collect()
    };
    for count in [1, 512, 513, 1_000, 5_000, 10_000] {
        let list = make(count);
        validate(list.iter().map(PathBuf::as_path))
            .unwrap_or_else(|e| panic!("count={count} failed: {e}"));
    }
    let over = make(MAX_TORRENT_FILES + 1);
    assert!(validate(over.iter().map(PathBuf::as_path)).is_err());

    let deep = PathBuf::from(
        (0..=MAX_PATH_DEPTH)
            .map(|i| format!("d{i}"))
            .collect::<Vec<_>>()
            .join("/"),
    );
    assert!(validate([deep.as_path()].into_iter()).is_err());

    // Verify v2 receipt round-trip + legacy v1 compatibility at >512 files.
    let base = std::env::temp_dir().join(format!(
        "maglev-scale-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&base).unwrap();
    let list: Vec<_> = make(1_000)
        .into_iter()
        .map(|p| (p, false, true))
        .collect();
    let opened = open(&base, "scale1k", &base, &list, false).unwrap();
    assert_eq!(opened.len(), 1_000);
    drop(opened);
    let reopened = open(&base, "scale1k", &base, &list, true).unwrap();
    assert_eq!(reopened.len(), 1_000);
    drop(reopened);
    let v2_bytes = fs::read(base.join("scale1k.ownership")).unwrap();
    assert_eq!(v2_bytes.first(), Some(&b'{'));
    // Legacy v1 receipt compatibility
    let v1_path = vec![(PathBuf::from("legacy.bin"), false, true)];
    let opened_v1 = open(&base, "v1test", &base, &v1_path, false).unwrap();
    let id_v1 = identity(opened_v1[0].as_ref().unwrap()).unwrap();
    drop(opened_v1);
    let legacy = vec![(base.as_path(), PathBuf::from("legacy.bin"), id_v1)];
    fs::write(base.join("v1test.ownership"), serde_json::to_vec(&legacy).unwrap()).unwrap();
    assert_eq!(open(&base, "v1test", &base, &v1_path, true).unwrap().len(), 1);
    fs::remove_dir_all(base).unwrap();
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
