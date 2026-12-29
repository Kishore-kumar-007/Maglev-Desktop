//! Presentation-independent package metadata. Job state stays in the driver.
use super::{ConcurrencyLimits, Desktop, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Package {
    pub name: String,
    pub folder: String,
}
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Packages {
    #[serde(default)]
    next: u64,
    pub groups: BTreeMap<String, Package>,
    pub membership: BTreeMap<String, String>,
}
impl Packages {
    pub fn put(&mut self, id: Option<String>, name: String, folder: String) -> Result<String> {
        if name.trim().is_empty()
            || name.len() > 160
            || name.chars().any(char::is_control)
            || !Path::new(&folder).is_absolute()
        {
            return Err("Use a package name and absolute destination".into());
        }
        let key = match id {
            Some(k) if self.groups.contains_key(&k) => k,
            Some(_) => return Err("Unknown package".into()),
            None => {
                self.next = self.next.checked_add(1).ok_or("Package limit")?;
                format!("pkg-{}", self.next)
            }
        };
        self.groups.insert(key.clone(), Package { name, folder });
        Ok(key)
    }
    pub fn assign(&mut self, job: String, id: Option<String>) -> Result<()> {
        if let Some(key) = id {
            if !self.groups.contains_key(&key) {
                return Err("Unknown package".into());
            }
            self.membership.insert(job, key);
        } else {
            self.membership.remove(&job);
        }
        Ok(())
    }
    pub fn dissolve(&mut self, key: &str) {
        self.groups.remove(key);
        self.membership.retain(|_, v| v != key);
    }
}

impl Desktop {
    pub fn save_preferences(&self, value: &impl Serialize) -> Result<()> {
        let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
        crate::meta::write_atomic(&self.state_dir().join("desktop.json"), &bytes)
            .map_err(|e| e.to_string())
    }
    pub fn validate_limits(limits: ConcurrencyLimits) -> Result<()> {
        Self::sanitize_limits(limits).map(|_| ())
    }
    pub fn expected_digest(&self, id: &str) -> Option<String> {
        self.jobs
            .update(id, |r, _| r.expected_sha256)
            .flatten()
            .map(|b| b.iter().map(|v| format!("{v:02x}")).collect())
    }
}

#[test]
fn package_roundtrip_and_move_without_file_io() {
    let mut p = Packages::default();
    let folder = std::env::temp_dir().display().to_string();
    let a = p.put(None, "First".into(), folder.clone()).unwrap();
    let b = p.put(None, "Next".into(), folder.clone()).unwrap();
    p.assign("job".into(), Some(a.clone())).unwrap();
    let mut p: Packages = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert_eq!(p.membership["job"], a);
    assert!(p.assign("job".into(), Some("bad".into())).is_err());
    p.assign("job".into(), Some(b.clone())).unwrap();
    p.dissolve(&a);
    assert_eq!(p.membership["job"], b);
    p.dissolve(&b);
    assert!(p.membership.is_empty());
    assert_ne!(p.put(None, "Next".into(), folder).unwrap(), b);
}
