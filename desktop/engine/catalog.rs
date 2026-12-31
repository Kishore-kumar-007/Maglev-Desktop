//! Presentation-independent package metadata. Job state stays in the driver.
use super::{ConcurrencyLimits, Desktop, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Package {
    pub name: String,
    pub folder: String,
    #[serde(default)]
    pub options: PackageOptions,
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
        let options = self
            .groups
            .get(&key)
            .map(|g| g.options.clone())
            .unwrap_or_default();
        self.groups.insert(
            key.clone(),
            Package {
                name,
                folder,
                options,
            },
        );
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
use super::archives::{DestMode, ExtractPolicy};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Destination {
    #[default]
    Inherit,
    Beside,
    Subfolder,
    Package,
    Custom,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PackageOptions {
    pub automatic: Option<bool>,
    pub destination: Destination,
    pub directory: String,
    pub wait_all: bool,
    pub comment: String,
    pub priority: i32,
}

impl PackageOptions {
    pub fn validate(&self) -> Result<()> {
        if self.comment.len() > 1024
            || self.comment.chars().any(char::is_control)
            || !(-100..=100).contains(&self.priority)
        {
            return Err("Use a short single-line comment and priority from -100 to 100".into());
        }
        if matches!(self.destination, Destination::Custom)
            && (!Path::new(&self.directory).is_absolute() || self.directory.contains('\0'))
        {
            return Err("Choose an absolute extraction directory".into());
        }
        Ok(())
    }
}

impl Packages {
    pub fn extraction(
        &self,
        job: &str,
        global: &ExtractPolicy,
        package_ready: bool,
    ) -> ExtractPolicy {
        let mut policy = global.clone();
        if let Some(group) = self
            .membership
            .get(job)
            .and_then(|key| self.groups.get(key))
        {
            let options = &group.options;
            policy.auto_extract = options.automatic.unwrap_or(global.auto_extract)
                && (!options.wait_all || package_ready);
            match options.destination {
                Destination::Inherit => (),
                Destination::Subfolder => policy.mode = DestMode::Subfolder,
                Destination::Beside => policy.mode = DestMode::Beside,
                Destination::Package | Destination::Custom => {
                    policy.mode = DestMode::Custom;
                    policy.custom_dir =
                        Some(if matches!(options.destination, Destination::Package) {
                            group.folder.clone()
                        } else {
                            options.directory.clone()
                        });
                }
            }
        }
        policy
    }
}
#[test]
fn package_policy_inherits_moves_and_roundtrips() {
    let folder = std::env::temp_dir().display().to_string();
    let mut packages: Packages = serde_json::from_value(serde_json::json!({
        "groups":{"old":{"name":"Legacy","folder":folder}},"membership":{"a":"old"}
    }))
    .unwrap();
    let mut global = ExtractPolicy::default();
    assert_eq!(packages.extraction("a", &global, false), global);
    let opts = &mut packages.groups.get_mut("old").unwrap().options;
    opts.automatic = Some(true);
    opts.wait_all = true;
    opts.destination = Destination::Package;
    opts.comment = "sample".into();
    packages
        .put(Some("old".into()), "Renamed".into(), folder.clone())
        .unwrap();
    let mut packages: Packages =
        serde_json::from_slice(&serde_json::to_vec(&packages).unwrap()).unwrap();
    assert_eq!(packages.groups["old"].options.comment, "sample");
    assert!(!packages.extraction("a", &global, false).auto_extract);
    let resolved = packages.extraction("a", &global, true);
    assert!(resolved.auto_extract);
    assert_eq!(resolved.custom_dir, Some(folder));
    global.auto_extract = true;
    let opts = &mut packages.groups.get_mut("old").unwrap().options;
    opts.automatic = Some(false);
    opts.destination = Destination::Custom;
    assert!(opts.validate().is_err());
    assert!(!packages.extraction("a", &global, true).auto_extract);
    packages.dissolve("old");
    assert_eq!(packages.extraction("a", &global, false), global);
}
