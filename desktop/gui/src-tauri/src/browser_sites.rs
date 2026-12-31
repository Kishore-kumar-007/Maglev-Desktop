//! Cross-platform private persistence and policy helpers for browser preferences and sites.
//! Browser views never receive this store or its filesystem path.
use super::filters::{is_host_excepted, normalize_exception_host, MAX_CUSTOM_RULES, MAX_EXCEPTIONS};
use super::input::{url_has_sensitive_query, validate_custom_template, SearchEngine};
use super::web;
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

pub const MAX_BOOKMARKS: usize = 200;
pub const MAX_RECENT_ORIGINS: usize = 50;
pub const MAX_SITES_FILE_BYTES: u64 = 2_000_000;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub bookmarks: Vec<String>,
    pub remember: bool,
    pub recent: Vec<String>,
    pub search_engine: SearchEngine,
    pub custom_search: String,
    pub block_enabled: bool,
    pub block_exceptions: Vec<String>,
    pub custom_rules: Vec<String>,
}

impl Default for Library {
    fn default() -> Self {
        Self {
            bookmarks: Vec::new(),
            remember: false,
            recent: Vec::new(),
            search_engine: SearchEngine::DuckDuckGo,
            custom_search: String::new(),
            block_enabled: true,
            block_exceptions: Vec::new(),
            custom_rules: Vec::new(),
        }
    }
}

pub fn clean_bookmark(raw: &str) -> Option<String> {
    let mut u = web(raw)?;
    // Only preserve bounded pagination and presentation options. Free-form
    // search, identifiers, signatures and unknown keys stay out of storage.
    let mut kept = Vec::new();
    if !url_has_sensitive_query(raw) {
        for (key, value) in u.query_pairs() {
            let safe = match key.as_ref() {
                "page" => value.len() <= 5 && value.parse::<u16>().is_ok_and(|n| n > 0),
                "order" => matches!(value.as_ref(), "asc" | "desc"),
                "view" => matches!(value.as_ref(), "list" | "grid"),
                _ => false,
            };
            if safe && !kept.iter().any(|(k, _)| k == &key) {
                kept.push((key.into_owned(), value.into_owned()));
            }
        }
    }
    u.set_query(None);
    if !kept.is_empty() {
        u.query_pairs_mut().extend_pairs(kept);
    }
    u.set_fragment(None);
    (u.as_str().len() <= 2048).then(|| u.to_string())
}

impl Library {
    pub fn visit(&mut self, raw: &str) -> bool {
        if !self.remember {
            return false;
        }
        let Some(url) = web(raw) else { return false };
        let origin = url.origin().ascii_serialization();
        if self.recent.first() == Some(&origin) {
            return false;
        }
        self.recent.retain(|s| s != &origin);
        self.recent.insert(0, origin);
        self.recent.truncate(MAX_RECENT_ORIGINS);
        true
    }
}

pub type FilterChangeCb = Box<dyn Fn(bool, Vec<String>, Vec<String>)>;

pub struct Sites {
    path: PathBuf,
    data: RefCell<Library>,
    on_filter_change: RefCell<Option<FilterChangeCb>>,
}

fn write_private_atomic(path: &Path, bytes: &[u8]) -> Result<(), ()> {
    let parent = path.parent().ok_or(())?;
    fs::create_dir_all(parent).map_err(|_| ())?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = parent.join(format!(".sites.{}.{nonce:x}.tmp", std::process::id()));
    let write_res = (|| -> std::io::Result<()> {
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts.open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if write_res.is_err() {
        let _ = fs::remove_file(&tmp);
        return Err(());
    }
    Ok(())
}

pub fn parse_exception_list(raw: &str) -> Result<Vec<String>, &'static str> {
    let mut excs = Vec::new();
    for part in raw.split([',', ';', ' ', '\n', '\r']) {
        let t = part.trim();
        if t.is_empty() {
            continue;
        }
        match normalize_exception_host(t) {
            Some(h) if !excs.contains(&h) => excs.push(h),
            Some(_) => {}
            None => return Err("Invalid exception host"),
        }
    }
    if excs.len() > MAX_EXCEPTIONS {
        return Err("Exception limit (200) reached");
    }
    Ok(excs)
}

pub fn parse_custom_rules(raw: &str) -> Result<Vec<String>, &'static str> {
    let rules: Vec<String> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();
    if rules.len() > MAX_CUSTOM_RULES || rules.iter().any(|r| r.len() > 512) {
        return Err("Too many custom rules (max 500, 512 chars each)");
    }
    Ok(rules)
}

impl Sites {
    pub fn load(path: PathBuf) -> Option<Rc<Self>> {
        let data: Library = match fs::metadata(&path) {
            Ok(m) if m.len() <= MAX_SITES_FILE_BYTES => {
                serde_json::from_slice(&fs::read(&path).ok()?).ok()?
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Library::default(),
            _ => return None,
        };
        if data.bookmarks.len() > MAX_BOOKMARKS
            || data.recent.len() > MAX_RECENT_ORIGINS
            || data.block_exceptions.len() > MAX_EXCEPTIONS
            || data.custom_rules.len() > MAX_CUSTOM_RULES
            || data.custom_search.len() > 1024
            || data.custom_rules.iter().any(|r| r.len() > 512)
            || data
                .bookmarks
                .iter()
                .any(|s| clean_bookmark(s).as_ref() != Some(s))
            || data
                .recent
                .iter()
                .any(|s| web(s).is_none_or(|u| u.origin().ascii_serialization() != *s))
            || data
                .block_exceptions
                .iter()
                .any(|h| normalize_exception_host(h).as_ref() != Some(h))
        {
            return None;
        }
        Some(Rc::new(Self {
            path,
            data: RefCell::new(data),
            on_filter_change: RefCell::new(None),
        }))
    }

    pub fn snapshot(&self) -> Library {
        self.data.borrow().clone()
    }

    pub fn search_config(&self) -> (SearchEngine, String) {
        let d = self.data.borrow();
        (d.search_engine, d.custom_search.clone())
    }

    pub fn filter_config(&self) -> (bool, Vec<String>, Vec<String>) {
        let d = self.data.borrow();
        (
            d.block_enabled,
            d.block_exceptions.clone(),
            d.custom_rules.clone(),
        )
    }

    pub fn is_excepted(&self, raw: &str) -> bool {
        let d = self.data.borrow();
        d.block_enabled && is_host_excepted(raw, &d.block_exceptions)
    }

    pub fn set_on_filter_change(&self, cb: FilterChangeCb) {
        self.on_filter_change.replace(Some(cb));
    }

    pub fn config_dir(&self) -> Option<PathBuf> {
        self.path.parent().map(PathBuf::from)
    }

    fn save(&self, data: Library) -> Result<(), ()> {
        let bytes = serde_json::to_vec(&data).map_err(|_| ())?;
        write_private_atomic(&self.path, &bytes)?;
        self.data.replace(data);
        Ok(())
    }

    fn notify_filter(&self) {
        if let Some(cb) = self.on_filter_change.borrow().as_ref() {
            let (enabled, exc, rules) = self.filter_config();
            cb(enabled, exc, rules);
        }
    }

    pub fn record_visit(&self, raw: &str) -> Result<bool, ()> {
        let mut data = self.data.borrow().clone();
        if !data.visit(raw) {
            return Ok(false);
        }
        self.save(data)?;
        Ok(true)
    }

    pub fn add_bookmark(&self, raw: &str) -> Result<(), &'static str> {
        let mut data = self.data.borrow().clone();
        let s = clean_bookmark(raw).ok_or("Invalid or overly long address")?;
        if data.bookmarks.contains(&s) || data.bookmarks.len() >= MAX_BOOKMARKS {
            return Err("Duplicate bookmark or limit reached");
        }
        data.bookmarks.insert(0, s);
        self.save(data)
            .map_err(|_| "Could not save browser preferences")
    }

    pub fn update_bookmark(&self, index: usize, raw: &str) -> Result<(), &'static str> {
        let mut data = self.data.borrow().clone();
        if index >= data.bookmarks.len() {
            return Err("Select a bookmark first");
        }
        let s = clean_bookmark(raw).ok_or("Invalid or overly long address")?;
        data.bookmarks.remove(index);
        if data.bookmarks.contains(&s) || data.bookmarks.len() >= MAX_BOOKMARKS {
            return Err("Duplicate bookmark or limit reached");
        }
        data.bookmarks.insert(0, s);
        self.save(data)
            .map_err(|_| "Could not save browser preferences")
    }

    pub fn remove_bookmark(&self, index: usize) -> Result<(), &'static str> {
        let mut data = self.data.borrow().clone();
        if index >= data.bookmarks.len() {
            return Err("Select a bookmark first");
        }
        data.bookmarks.remove(index);
        self.save(data)
            .map_err(|_| "Could not save browser preferences")
    }

    pub fn set_remember(&self, remember: bool) -> Result<(), &'static str> {
        let mut data = self.data.borrow().clone();
        data.remember = remember;
        self.save(data)
            .map_err(|_| "Could not save browser preferences")
    }

    pub fn clear_history(&self) -> Result<(), &'static str> {
        let mut data = self.data.borrow().clone();
        data.recent.clear();
        self.save(data)
            .map_err(|_| "Could not save browser preferences")
    }

    pub fn set_search(&self, engine: SearchEngine, custom_raw: &str) -> Result<(), &'static str> {
        let tmpl = custom_raw.trim();
        if engine == SearchEngine::Custom || !tmpl.is_empty() {
            validate_custom_template(tmpl)?;
        }
        let mut data = self.data.borrow().clone();
        data.search_engine = engine;
        data.custom_search = tmpl.to_string();
        self.save(data)
            .map_err(|_| "Could not save browser preferences")
    }

    pub fn set_filter_prefs(
        &self,
        enabled: bool,
        raw_exceptions: &str,
        raw_rules: &str,
    ) -> Result<(), &'static str> {
        let excs = parse_exception_list(raw_exceptions)?;
        let rules = parse_custom_rules(raw_rules)?;
        let mut data = self.data.borrow().clone();
        data.block_enabled = enabled;
        data.block_exceptions = excs;
        data.custom_rules = rules;
        self.save(data)
            .map_err(|_| "Could not save browser preferences")?;
        self.notify_filter();
        Ok(())
    }

    pub fn toggle_site_exception(&self, raw_url: &str) -> Result<bool, &'static str> {
        let host = web(raw_url)
            .and_then(|u| u.host_str().and_then(normalize_exception_host))
            .ok_or("Open a web page first to toggle a site exception")?;
        let mut data = self.data.borrow().clone();
        let added = if let Some(pos) = data.block_exceptions.iter().position(|h| h == &host) {
            data.block_exceptions.remove(pos);
            false
        } else if data.block_exceptions.len() < MAX_EXCEPTIONS {
            data.block_exceptions.push(host);
            true
        } else {
            return Err("Exception limit reached");
        };
        self.save(data)
            .map_err(|_| "Could not save browser preferences")?;
        self.notify_filter();
        Ok(added)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_path(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("maglev-sites-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("sites.json")
    }

    #[test]
    fn privacy_defaults() {
        let mut lib = Library::default();
        let raw = "https://example.org/file?secret=123#private";
        assert!(!lib.visit(raw));
        assert_eq!(clean_bookmark(raw).unwrap(), "https://example.org/file");
        assert_eq!(clean_bookmark("https://example.org/?page=3&view=grid&q=private#id").unwrap(),
                   "https://example.org/?page=3&view=grid");
        assert_eq!(clean_bookmark("https://example.org/?page=3&token=x").unwrap(), "https://example.org/");
        lib.remember = true;
        assert!(lib.visit(raw));
        assert!(!lib.visit(raw));
        assert_eq!(lib.recent, ["https://example.org"]);
        for i in 0..70 {
            assert!(lib.visit(&format!("https://{i}.example.org")));
        }
        assert_eq!(lib.recent.len(), 50);
        assert!(clean_bookmark("https://a:b@example.org").is_none());
    }

    #[test]
    fn site_file_roundtrip_mutations_and_invalid_data() {
        let path = tmp_path("roundtrip");
        let sites = Sites::load(path.clone()).unwrap();
        let raw = "https://example.org/a?token=sensitive#frag";
        assert!(sites.add_bookmark(raw).is_ok());
        assert!(sites.add_bookmark(raw).is_err());
        assert!(sites.set_remember(true).is_ok());
        assert_eq!(sites.record_visit(raw), Ok(true));
        assert!(sites.set_search(SearchEngine::Brave, "").is_ok());
        assert!(sites
            .set_search(SearchEngine::Custom, "http://insecure.example/?q={query}")
            .is_err());
        assert!(sites
            .set_filter_prefs(true, "https://Example.ORG/p, 127.0.0.1", "/blocked-ad.js\n")
            .is_ok());
        assert!(sites.is_excepted("https://sub.example.org/page"));
        assert_eq!(sites.toggle_site_exception("http://127.0.0.1:8080/x"), Ok(false));
        assert!(!sites.is_excepted("http://127.0.0.1:8080/x"));

        let restored = Sites::load(path.clone()).unwrap();
        assert_eq!(restored.snapshot().recent, ["https://example.org"]);
        assert_eq!(restored.snapshot().bookmarks, ["https://example.org/a"]);
        assert_eq!(restored.search_config().0, SearchEngine::Brave);
        assert_eq!(restored.filter_config().1, vec!["example.org"]);
        assert_eq!(restored.filter_config().2, vec!["/blocked-ad.js"]);

        // Backward compatibility with v0.3.x sites.json lacking search/filter fields.
        fs::write(
            &path,
            br#"{"bookmarks":["https://example.org/"],"remember":false,"recent":[]}"#,
        )
        .unwrap();
        let legacy = Sites::load(path.clone()).unwrap();
        assert_eq!(legacy.search_config().0, SearchEngine::DuckDuckGo);
        assert!(legacy.filter_config().0);

        // Corrupt files fail closed without overwriting user data.
        fs::write(&path, b"broken").unwrap();
        assert!(Sites::load(path.clone()).is_none());
        assert_eq!(fs::read(&path).unwrap(), b"broken");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
