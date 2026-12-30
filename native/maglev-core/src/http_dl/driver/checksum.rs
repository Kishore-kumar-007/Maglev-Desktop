//! Direct HTTP only. Always check the file on disk, including every resumed range.
use super::*;
use crate::platform::FileExt;
use crate::takeover::Stamp;
use same_file::Handle as Identity;
use sha2::{Digest, Sha256};
use std::fs;

pub(super) fn decode(hash: &ExpectedHash) -> Result<[u8; 32], EngineError> {
    if hash.alg != "sha256"
        || hash.hex.len() != 64
        || !hash.hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(EngineError::new(
            ErrorCode::InvalidArgument,
            "Expected sha256 and 64 hexadecimal digits",
        ));
    }
    Ok(std::array::from_fn(|i| {
        u8::from_str_radix(&hash.hex[2 * i..2 * i + 2], 16).unwrap()
    }))
}

fn regular(path: &Path) -> io::Result<()> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(io::Error::other("Expected a regular download file"));
    }
    Ok(())
}

pub(super) fn writable_part(part: &Path, target: &Path) -> bool {
    match fs::symlink_metadata(part) {
        Err(e) => e.kind() == io::ErrorKind::NotFound,
        Ok(meta) => {
            meta.is_file()
                && match fs::symlink_metadata(target) {
                    Err(e) => e.kind() == io::ErrorKind::NotFound,
                    Ok(_) => !same_file::is_same_file(part, target).unwrap_or(true),
                }
        }
    }
}

fn digest(file: &File, size: u64, active: impl Fn() -> bool) -> io::Result<[u8; 32]> {
    let mut buf = vec![0; 128 * 1024];
    let mut hasher = Sha256::new();
    let mut offset = 0;
    while offset < size {
        if !active() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let n = (size - offset).min(buf.len() as u64) as usize;
        file.read_exact_at(&mut buf[..n], offset)?;
        hasher.update(&buf[..n]);
        offset += n as u64;
    }
    Ok(hasher.finalize().into())
}

// Only constructed after a full match. Consumed in the same locked step as HashOk.
pub(super) struct Proof {
    file: Identity,
    stamp: Stamp,
}

impl Proof {
    pub(super) fn publish(self, r: &mut DlRecord) -> io::Result<()> {
        self.publish_with(r, |part, target| fs::hard_link(part, target))
    }

    fn publish_with(
        self,
        r: &mut DlRecord,
        link: impl FnOnce(&Path, &Path) -> io::Result<()>,
    ) -> io::Result<()> {
        let dir = Path::new(&r.folder);
        let part = part_path(dir, &r.name);
        let target = final_path(dir, &r.name);
        regular(&part)?;
        if self.file != Identity::from_path(&part)? || self.stamp != Stamp::of(self.file.as_file())?
        {
            return Err(io::Error::other("Part changed during verification"));
        }
        // Atomic no-replace. Keep the part until Finished is saved so a crash
        // can replay verification even if the final link already exists.
        if let Err(e) = link(&part, &target) {
            if e.kind() != io::ErrorKind::AlreadyExists {
                return Err(e);
            }
            regular(&target)?;
            if self.file != Identity::from_path(&target)? {
                return Err(e);
            }
        }
        r.size = Some(self.stamp.size);
        r.held = self.stamp.size;
        Ok(())
    }
}

pub(super) fn cleanup(r: &DlRecord) {
    if r.state != State::Finished || !r.checksum_required {
        return;
    }
    let dir = Path::new(&r.folder);
    let part = part_path(dir, &r.name);
    let target = final_path(dir, &r.name);
    if regular(&part).is_ok()
        && regular(&target).is_ok()
        && same_file::is_same_file(&part, target).unwrap_or(false)
        && fs::remove_file(part).is_ok()
    {
        let _ = fs::remove_file(sidecar_path(dir, &r.name));
    }
}

impl Downloads {
    pub(super) fn resume_verification(self: &Arc<Self>, id: &str, from: State) -> bool {
        let resumed = self
            .dispatch_if(id, None, None, |r, _| {
                (r.state == from && r.checksum_required && r.verify_pending)
                    .then_some(Event::ResumeVerification)
            })
            .is_some();
        if resumed {
            self.pump();
        }
        resumed
    }

    pub(super) fn verify_checksum(self: &Arc<Self>, id: &str, original: Option<&File>) {
        let Some(worker) = tokio::task::try_id() else {
            return;
        };
        let current = |r: &DlRecord, l: &Live| {
            r.state == State::Verifying && l.task.as_ref().is_some_and(|t| t.id() == worker)
        };
        let Some((expected, part, size)) = self
            .update(id, |r, l| {
                current(r, l).then(|| {
                    (
                        r.expected_sha256,
                        part_path(Path::new(&r.folder), &r.name),
                        r.size,
                    )
                })
            })
            .flatten()
        else {
            return;
        };
        let result = tokio::task::block_in_place(|| -> io::Result<Option<Proof>> {
            if !self.save() || expected.is_none() {
                return Err(io::Error::other("Missing persistent checksum"));
            }
            regular(&part)?;
            let file = match original {
                Some(f) => f.try_clone()?,
                None => OpenOptions::new().read(true).write(true).open(&part)?,
            };
            file.sync_all()?;
            let stamp = Stamp::of(&file)?;
            if size.is_some_and(|n| n != stamp.size) {
                return Err(io::Error::other("Unexpected part length"));
            }
            let actual = digest(&file, stamp.size, || {
                self.update(id, |r, l| current(r, l)) == Some(true)
            })?;
            if Some(actual) != expected {
                return Ok(None);
            }
            Ok(Some(Proof {
                file: Identity::from_file(file)?,
                stamp,
            }))
        });
        self.dispatch_if(id, None, None, |r, l| {
            if !current(r, l) || r.expected_sha256 != expected {
                return None;
            }
            Some(match result {
                Ok(Some(proof)) => {
                    l.verified = Some(proof);
                    Event::HashOk
                }
                Ok(None) => Event::HashBad,
                Err(_) => Event::Eacces,
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn checksum_requires_sha256_hex_and_consistent_storage() {
        let hash = |alg: &str, hex: &str| {
            decode(&ExpectedHash {
                alg: alg.into(),
                hex: hex.into(),
            })
        };
        assert_eq!(hash("sha256", &"AB".repeat(32)).unwrap(), [0xab; 32]);
        assert!(hash("sha1", &"ab".repeat(32)).is_err());
        for bad in [
            "ab".to_string(),
            "GG".repeat(32),
            "é".repeat(32),
            "0".repeat(65),
        ] {
            assert!(hash("sha256", &bad).is_err());
        }
        let store = json!({"downloads":[{"id":"lost","checksum_required":true},
            {"id":"old"},{"id":"invalid","expected_sha256":vec![0;32]}]});
        let parsed = parse_store(store.to_string().as_bytes());
        assert_eq!(parsed.skipped, 2);
        assert_eq!(parsed.records[0].id, "old");
    }

    #[test]
    fn checksum_empty_and_cancellation_between_chunks() {
        let path = std::env::temp_dir().join(format!(
            "maglev-checksum-{}-{}",
            std::process::id(),
            now_secs()
        ));
        let f = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        assert_eq!(
            digest(&f, 0, || true).unwrap(),
            decode(&ExpectedHash {
                alg: "sha256".into(),
                hex: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".into()
            })
            .unwrap()
        );
        f.set_len(200_000).unwrap();
        let first = Cell::new(true);
        assert_eq!(
            digest(&f, 200_000, || first.replace(false))
                .unwrap_err()
                .kind(),
            io::ErrorKind::Interrupted
        );
        drop(f);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn checksum_rejects_replaced_and_already_published_parts_before_writing() {
        let dir = std::env::temp_dir().join(format!("maglev-substitution-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let part = part_path(&dir, "file");
        let target = dir.join("file");
        fs::write(&part, b"abc").unwrap();
        let file = Identity::from_path(&part).unwrap();
        let proof = Proof {
            stamp: Stamp::of(file.as_file()).unwrap(),
            file,
        };
        fs::rename(&part, dir.join("old")).unwrap();
        fs::write(&part, b"xyz").unwrap();
        let mut r = DlRecord {
            name: "file".into(),
            folder: dir.to_string_lossy().into_owned(),
            ..DlRecord::default()
        };
        assert!(proof.publish(&mut r).is_err());
        assert!(!target.exists());
        assert!(writable_part(&part, &target));
        fs::hard_link(&part, &target).unwrap();
        assert!(!writable_part(&part, &target));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn checksum_publication_faults_preserve_ownership() {
        use io::ErrorKind::*;
        let dir = std::env::temp_dir().join(format!(
            "maglev-publish-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir(&dir).unwrap();
        let part = part_path(&dir, "file");
        let target = final_path(&dir, "file");
        fs::write(&part, b"abc").unwrap();
        let mut rec = DlRecord {
            folder: dir.to_string_lossy().into_owned(),
            name: "file".into(),
            state: State::Verifying,
            checksum_required: true,
            verify_pending: true,
            expected_sha256: Some(Sha256::digest(b"abc").into()),
            ..DlRecord::default()
        };
        let proof = || {
            let file = Identity::from_path(&part).unwrap();
            assert_eq!(
                digest(file.as_file(), 3, || true).unwrap(),
                <[u8; 32]>::from(Sha256::digest(b"abc"))
            );
            Proof {
                stamp: Stamp::of(file.as_file()).unwrap(),
                file,
            }
        };
        for kind in [
            Unsupported,
            PermissionDenied,
            StorageFull,
            FileTooLarge,
            Interrupted,
        ] {
            let err = proof()
                .publish_with(&mut rec, |_, _| Err(kind.into()))
                .unwrap_err();
            assert_eq!(err.kind(), kind);
            assert_eq!(rec.state, State::Verifying);
            assert!(rec.verify_pending && !target.exists());
            assert_eq!(fs::read(&part).unwrap(), b"abc");
        }
        for foreign in [b"abc", b"xyz"] {
            let err = proof()
                .publish_with(&mut rec, |src, dst| {
                    fs::write(dst, foreign)?;
                    fs::hard_link(src, dst)
                })
                .unwrap_err();
            assert_eq!(err.kind(), AlreadyExists);
            assert_eq!(fs::read(&target).unwrap(), foreign);
            assert_eq!(fs::read(&part).unwrap(), b"abc");
            fs::remove_file(&target).unwrap();
        }
        let stale = proof();
        fs::rename(&part, dir.join("saved")).unwrap();
        assert_eq!(stale.publish(&mut rec).unwrap_err().kind(), NotFound);
        assert!(!target.exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
